//! Application state and input handling. Keys are translated to actions by the keymap; the
//! actions are executed here.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::address::{CellAddr, MAX_COLS, MAX_ROWS, col_to_letters, split_rect};
use crate::chart::{self, CellKind, Chart};
use crate::clipboard;
use crate::conditional::{CondFormat, RuleKind};
use crate::config::{self, Settings};
use crate::date;
use crate::dialog::{
  CalcDialog, DedupDialog, FilterDialog, GoalSeekDialog, PivotDialog, PrintDialog, ReplaceDialog,
  ReplaceScope, SUBTOTAL_FUNCS, SolveGoal, SolverDialog, SplitDialog, SubtotalDialog, TableDialog,
  ValidationDialog,
};
use crate::dialog::{
  ChartDialog, FormatDialog, Level, NameDialog, Outcome, RuleDialog, SettingsDialog, SortDialog,
  SortKey, TransferDialog,
};
use crate::file;
use crate::format::{Format, NumberKind, NumberSettings, RangeFormat, display_value};
use crate::formula::help;
use crate::formula::{
  self as formula, Axis, BlockMove, Expr, Shift, adjust_references, move_references,
  remove_sheet_references, rename_sheet_references, shift_references,
};
use crate::graphics::Graphics;
use crate::history::{History, Location, Op};
use crate::keymap::{Action, Chord, KeyMode, Keymap, sequence_to_string};
use crate::manual::HelpView;
use crate::menu::{CONTEXT, MENUS};
use crate::pdf;
use crate::pivot::Pivot;
use crate::series;
use crate::theme::Styles;
use crate::transfer::{self, DataFormat, Item, Layout};
use crate::value::{Value, compare};
use crate::workbook::{MAX_COL_WIDTH, MIN_COL_WIDTH, Sheet, SheetId, Workbook};
use ratatui::crossterm::event::{MouseButton, MouseEventKind};

pub const FILE_EXT: &str = ".sheet.yaml";

/// Commands matching a typed name: the exact name alone, otherwise every name it is a prefix
/// of (`-` counts as `_`, case is ignored).
pub fn command_matches(word: &str) -> Vec<(&'static str, Action)> {
  let w = word.to_lowercase().replace('-', "_");
  if let Some(exact) = Action::commands().find(|(n, _)| *n == w) {
    return vec![exact];
  }
  Action::commands()
    .filter(|(n, _)| n.starts_with(&w))
    .collect()
}

/// A row being sorted: original row, key values, and (raw, cell format) of each cell.
type SortRow = (u32, Vec<Value>, Vec<(String, Format)>);

/// Sort order like common spreadsheets: numbers < text (case-insensitive) < booleans < errors; empty cells
/// last in both directions.
fn sort_order(a: &Value, b: &Value, descending: bool) -> std::cmp::Ordering {
  use std::cmp::Ordering;
  let rank = |v: &Value| match v {
    Value::Empty => 4,
    Value::Error(_) => 3,
    Value::Bool(_) => 2,
    Value::Text(_) => 1,
    Value::Number(_) => 0,
  };
  let (ra, rb) = (rank(a), rank(b));
  if ra == 4 || rb == 4 {
    return ra.cmp(&rb);
  }
  let ord = if ra != rb || ra == 3 {
    ra.cmp(&rb)
  } else {
    compare(a, b).unwrap_or(Ordering::Equal)
  };
  if descending { ord.reverse() } else { ord }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
  Navigate,
  Edit,
  Prompt(PromptKind),
  /// An open menu: index into `menu::MENUS` and the selected item.
  Menu {
    menu: usize,
    item: usize,
  },
  /// The Format dialog (`App::dialog`).
  Dialog,
  /// The range manager: list of the sheet's range formats, `item` selected.
  Ranges {
    item: usize,
  },
  /// The Sort dialog (`App::sort_dialog`).
  Sort,
  /// The conditional formats manager: list of the sheet's rules, `item` selected.
  Conditional {
    item: usize,
  },
  /// The conditional rule dialog (`App::rule_dialog`).
  Rule,
  /// The setup dialog (`App::settings_dialog`).
  Settings,
  /// The help window (`App::help_view`).
  Help,
  /// A chart of the active sheet is selected (`item`): arrows move it, shift+arrows resize.
  Chart {
    item: usize,
  },
  /// The Chart dialog (`App::chart_dialog`).
  ChartDialog,
  /// The Import or Export dialog (`App::transfer_dialog`).
  Transfer {
    export: bool,
  },
  /// The list of named ranges, `item` selected.
  Names {
    item: usize,
  },
  /// The name dialog (`App::name_dialog`).
  NameEdit,
  /// The Find & Replace dialog (`App::replace_dialog`).
  Replace,
  /// The AutoFilter dialog of a column (`App::filter_dialog`).
  Filter,
  /// The data validation dialog (`App::validation_dialog`).
  Validation,
  /// The Print dialog (`App::print_dialog`).
  Print,
  /// The pivot table dialog (`App::pivot_dialog`).
  Pivot,
  /// Remove duplicates (`App::dedup_dialog`).
  Dedup,
  /// Data › Subtotals (`App::subtotal_dialog`).
  Subtotal,
  /// Calculation options (`App::calc_dialog`).
  Calc,
  /// Format as table (`App::table_dialog`).
  TableEdit,
  /// Goal seek (`App::goal_dialog`) and solver (`App::solver_dialog`).
  GoalSeek,
  Solver,
  /// Text to columns (`App::split_dialog`).
  Split,
  /// The context menu (`menu::CONTEXT`) opened at screen position `x`, `y`, `item`
  /// selected.
  Context {
    item: usize,
    x: u16,
    y: u16,
  },
  /// Picking a value of a list rule (`App::pick_items`), `item` selected.
  Pick {
    item: usize,
  },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptKind {
  /// File name to save to; `overwrite` once the user was told the file exists.
  SaveAs {
    overwrite: bool,
  },
  Open,
  RenameSheet,
  GoTo,
  Find,
  /// Command line: an action name, optionally with an argument.
  Command,
  /// CSV file name; `overwrite` once the user was told the file exists.
  ExportCsv {
    overwrite: bool,
  },
  /// The note of the cursor cell (empty removes it).
  Note,
  /// PDF file name for printing; `overwrite` once the user was told the file exists.
  PrintPdf {
    overwrite: bool,
  },
  /// PNG file name for chart `item` of the active sheet.
  ExportChart {
    item: usize,
    overwrite: bool,
  },
}

impl PromptKind {
  pub fn label(self) -> &'static str {
    match self {
      PromptKind::SaveAs { overwrite: false } => "Save as: ",
      PromptKind::SaveAs { overwrite: true } => "File exists, Enter overwrites: ",
      PromptKind::Open => "Open: ",
      PromptKind::RenameSheet => "Rename sheet: ",
      PromptKind::GoTo => "Go to: ",
      PromptKind::Find => "Find: ",
      PromptKind::Command => ":",
      PromptKind::Note => "Note: ",
      PromptKind::PrintPdf { overwrite: false } => "Print to PDF: ",
      PromptKind::PrintPdf { overwrite: true } => "File exists, Enter overwrites: ",
      PromptKind::ExportCsv { overwrite: false } => "Export CSV: ",
      PromptKind::ExportCsv { overwrite: true } => "File exists, Enter overwrites: ",
      PromptKind::ExportChart {
        overwrite: false, ..
      } => "Export chart: ",
      PromptKind::ExportChart {
        overwrite: true, ..
      } => "File exists, Enter overwrites: ",
    }
  }
}

impl Mode {
  pub fn label(self) -> &'static str {
    match self {
      Mode::Navigate => "NAVIGATE",
      Mode::Edit => "EDIT",
      Mode::Prompt(_) => "PROMPT",
      Mode::Menu { .. } | Mode::Context { .. } => "MENU",
      Mode::Dialog => "FORMAT",
      Mode::Ranges { .. } => "RANGES",
      Mode::Sort => "SORT",
      Mode::Conditional { .. } => "CONDITIONAL",
      Mode::Rule => "RULE",
      Mode::Settings => "SETTINGS",
      Mode::Help => "HELP",
      Mode::Chart { .. } => "CHART",
      Mode::ChartDialog => "CHART SETUP",
      Mode::Transfer { export: true } => "EXPORT",
      Mode::Transfer { export: false } => "IMPORT",
      Mode::Names { .. } => "NAMES",
      Mode::NameEdit => "NAME",
      Mode::Replace => "REPLACE",
      Mode::Filter => "FILTER",
      Mode::Validation => "VALIDATION",
      Mode::Print => "PRINT",
      Mode::Pivot => "PIVOT",
      Mode::Dedup => "DUPLICATES",
      Mode::Subtotal => "SUBTOTALS",
      Mode::Calc => "CALCULATION",
      Mode::TableEdit => "TABLE",
      Mode::GoalSeek => "GOAL SEEK",
      Mode::Solver => "SOLVER",
      Mode::Split => "SPLIT",
      Mode::Pick { .. } => "PICK",
    }
  }

  fn key_mode(self) -> KeyMode {
    match self {
      Mode::Navigate => KeyMode::Navigate,
      Mode::Edit | Mode::Prompt(_) => KeyMode::Edit,
      Mode::Menu { .. } | Mode::Context { .. } => KeyMode::Menu,
      Mode::Dialog
      | Mode::Ranges { .. }
      | Mode::Sort
      | Mode::Conditional { .. }
      | Mode::Rule
      | Mode::Settings
      | Mode::Help
      | Mode::ChartDialog
      | Mode::Transfer { .. }
      | Mode::Names { .. }
      | Mode::NameEdit
      | Mode::Replace
      | Mode::Filter
      | Mode::Validation
      | Mode::Print
      | Mode::Pivot
      | Mode::Dedup
      | Mode::Subtotal
      | Mode::Calc
      | Mode::TableEdit
      | Mode::GoalSeek
      | Mode::Solver
      | Mode::Split
      | Mode::Pick { .. } => KeyMode::Dialog,
      Mode::Chart { .. } => KeyMode::Chart,
    }
  }
}

/// What a paste writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PasteKind {
  Both,
  Content,
  Format,
}

/// One copied cell: raw content and effective format (all levels resolved).
#[derive(Debug, Clone)]
struct ClipCell {
  raw: String,
  format: Format,
}

/// Internal clipboard: a rectangle of cells, row-major.
#[derive(Debug, Clone)]
struct Clipboard {
  /// Top-left source cell (formulas are shifted by the distance to the target).
  origin: CellAddr,
  width: u32,
  height: u32,
  cells: Vec<ClipCell>,
  /// Set by cut: the source sheet, cleared on paste.
  cut: Option<SheetId>,
}

/// Split panes of the active sheet (like the usual Split): a horizontal and/or vertical
/// split line; the left/right panes share their rows, the top/bottom panes their columns.
/// View state only (not saved, no undo).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Split {
  /// Screen lines of the top panes (with their column header); `None` = no top/bottom split.
  pub top: Option<u16>,
  /// Screen columns of the left panes (with their row header); `None` = no left/right split.
  pub left: Option<u16>,
  /// The active pane: (row 0 = top / 1 = bottom, column 0 = left / 1 = right).
  pub active: (usize, usize),
  /// First row shown in the top/bottom panes, first column in the left/right panes (the
  /// active pane's live in `App::scroll` while it is active).
  pub rows: [u32; 2],
  pub cols: [u32; 2],
  /// The cursor each pane had when it was left.
  pub cursors: [[Option<CellAddr>; 2]; 2],
}

impl Split {
  /// The panes that exist, in F6 order (top-left, top-right, bottom-left, bottom-right).
  pub fn panes(&self) -> Vec<(usize, usize)> {
    let rows: &[usize] = if self.top.is_some() { &[0, 1] } else { &[0] };
    let cols: &[usize] = if self.left.is_some() { &[0, 1] } else { &[0] };
    rows
      .iter()
      .flat_map(|r| cols.iter().map(move |c| (*r, *c)))
      .collect()
  }
}

/// A shown sheet tab: sheet index (or a scroll mark), x range (end exclusive).
pub type SheetTab = (usize, u16, u16);

/// A reference put into the formula being edited by clicking cells: where it is in the
/// edit line, the pointed cells, and the edit text right after it was put there (it stays
/// replaceable only while the text is unchanged).
#[derive(Debug, Clone)]
pub struct Point {
  start: usize,
  len: usize,
  /// The sheet of the pointed cells.
  sheet: usize,
  lo: CellAddr,
  hi: CellAddr,
  text: Vec<char>,
}

/// A menu box on screen: x, y, width, height and the first item shown.
pub type MenuBox = (u16, u16, u16, u16, usize);

/// What automatic row heights were fitted for: the history version and the sheet.
type HeightsKey = ((usize, usize, Option<u64>), SheetId);

/// Where the table put its cells on screen (set by the UI, used for the mouse).
#[derive(Debug, Clone, Default)]
pub struct TableLayout {
  /// Visible columns: (column, screen x, shown width).
  pub cols: Vec<(u32, u16, u16)>,
  /// Visible rows: (row, screen y), one entry per screen line (taller rows repeat).
  pub rows: Vec<(u32, u16)>,
}

/// What a held left mouse button does.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Drag {
  /// Selecting cells from `start`.
  Select { start: CellAddr },
  /// Pointing at cells for a formula (edit mode), from `start`.
  Point { start: CellAddr },
  /// The fill handle of the block `lo`..`hi`, dragged to extend it to `to` (`None`: not
  /// outside the block yet).
  Fill {
    lo: CellAddr,
    hi: CellAddr,
    to: Option<(CellAddr, CellAddr)>,
  },
  /// Moving chart `item`, grabbed `dx` screen columns and `dy` rows from its top-left.
  /// `from_navigate`: the drag started chart mode, so releasing ends it again.
  Move {
    item: usize,
    dx: u64,
    dy: u32,
    from_navigate: bool,
  },
  /// Resizing chart `item` by its bottom-right corner.
  Resize { item: usize, from_navigate: bool },
}

/// A chart selected for moving/resizing: the sheet's charts and the cursor before, so the
/// whole session becomes one undo step and the cursor returns when it ends.
#[derive(Debug, Clone)]
struct ChartSession {
  before: Vec<Chart>,
  cursor: CellAddr,
}

/// Destructive actions that need the key pressed twice when there are unsaved changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Confirm {
  Quit,
  Open,
  New,
}

/// Single-line text editor used for the edit line and prompts. Cursor is a char index.
#[derive(Debug, Default)]
pub struct EditLine {
  pub text: Vec<char>,
  pub cursor: usize,
}

impl EditLine {
  fn start(&mut self, s: &str) {
    self.text = s.chars().collect();
    self.cursor = self.text.len();
  }

  pub fn as_string(&self) -> String {
    self.text.iter().collect()
  }

  fn insert(&mut self, c: char) {
    self.text.insert(self.cursor, c);
    self.cursor += 1;
  }

  /// Run a cursor/deletion action; returns false for actions that are not line editing.
  fn apply(&mut self, a: Action) -> bool {
    match a {
      Action::CursorLeft => self.cursor = self.cursor.saturating_sub(1),
      Action::CursorRight => self.cursor = (self.cursor + 1).min(self.text.len()),
      Action::WordLeft => self.cursor = self.word_left(),
      Action::WordRight => self.cursor = self.word_right(),
      Action::LineStart => self.cursor = 0,
      Action::LineEnd => self.cursor = self.text.len(),
      Action::DeleteBack => {
        if self.cursor > 0 {
          self.cursor -= 1;
          self.text.remove(self.cursor);
        }
      }
      Action::DeleteForward => {
        if self.cursor < self.text.len() {
          self.text.remove(self.cursor);
        }
      }
      _ => return false,
    }
    true
  }

  fn word_left(&self) -> usize {
    let mut i = self.cursor;
    while i > 0 && !self.text[i - 1].is_alphanumeric() {
      i -= 1;
    }
    while i > 0 && self.text[i - 1].is_alphanumeric() {
      i -= 1;
    }
    i
  }

  fn word_right(&self) -> usize {
    let n = self.text.len();
    let mut i = self.cursor;
    while i < n && self.text[i].is_alphanumeric() {
      i += 1;
    }
    while i < n && !self.text[i].is_alphanumeric() {
      i += 1;
    }
    i
  }
}

pub struct App {
  pub book: Workbook,
  history: History,
  pub active_sheet: usize,
  pub cursor: CellAddr,
  /// Other corner of the selection; `None` = only the cursor cell is selected.
  pub anchor: Option<CellAddr>,
  /// Top-left visible cell, adjusted by the UI to keep the cursor visible.
  pub scroll: CellAddr,
  /// Visible table rows, set by the UI; used for page up/down.
  pub page_rows: u32,
  /// Width of the row numbers in the last frame.
  pub row_hdr_width: u16,
  /// Scroll state of a drop-down taller than the screen: (menu, first visible item), kept by
  /// the UI.
  pub menu_scroll: std::cell::Cell<(usize, usize)>,
  /// Where the UI drew the context menu: x, y, width, height of the box and the first
  /// item shown (for mouse clicks).
  pub context_box: std::cell::Cell<Option<MenuBox>>,
  /// Where the UI drew the open drop-down menu (like `context_box`).
  pub menu_box: std::cell::Cell<Option<MenuBox>>,
  /// The menu bar: its screen line and each title's x range (start, end exclusive).
  pub menu_titles: std::cell::RefCell<(u16, Vec<(u16, u16)>)>,
  /// Screen position of the fill handle drawn in the last frame.
  pub fill_handle: std::cell::Cell<Option<(u16, u16)>>,
  /// The sheet tab line: its screen line and the shown tabs (sheet index, x range;
  /// `usize::MAX` / `usize::MAX - 1` for the `‹` / `›` scroll marks).
  pub sheet_tabs: std::cell::RefCell<(u16, Vec<SheetTab>)>,
  /// Last search text (Find, find next/previous).
  find_query: String,
  /// Remembered cursor/scroll of sheets that are not active.
  views: HashMap<SheetId, (CellAddr, CellAddr)>,
  pub mode: Mode,
  pub edit: EditLine,
  pub prompt: EditLine,
  clipboard: Option<Clipboard>,
  system_clipboard: bool,
  /// Autosave: interval, when the next one is due, the history version written last, and
  /// the recovery file written for this document.
  autosave_every: Option<Duration>,
  autosave_due: Option<Instant>,
  autosaved: Option<(usize, usize, Option<u64>)>,
  recovery_file: Option<PathBuf>,
  backup_on_save: bool,
  /// Autocomplete in Edit mode (`autocomplete` in config.yaml) and the current suggestion:
  /// the column value that starts with the typed text (accepting it takes its spelling).
  autocomplete: bool,
  pub suggestion: Option<String>,
  /// The reference last put into the formula by clicking (see `Point`).
  point: Option<Point>,
  /// While a formula is edited and another sheet is shown (a tab was clicked to point at
  /// its cells): the sheet of the edited cell, which commit and cancel return to.
  edit_home: Option<usize>,
  /// Escape sequences for the terminal (OSC 52), written by the main loop.
  pub outbox: Vec<String>,
  /// State of the Format dialog while it is open.
  pub dialog: Option<FormatDialog>,
  /// State of the conditional rule dialog (also while its Format dialog is open).
  pub rule_dialog: Option<RuleDialog>,
  /// State of the Sort dialog while it is open.
  pub sort_dialog: Option<SortDialog>,
  /// What the automatic row heights were last fitted for (history version, sheet).
  heights_key: Option<HeightsKey>,
  /// State of the Print dialog while it is open.
  pub print_dialog: Option<PrintDialog>,
  /// State of the pivot table dialog while it is open.
  pub pivot_dialog: Option<PivotDialog>,
  /// State of the remove duplicates / text to columns dialogs while open.
  pub dedup_dialog: Option<DedupDialog>,
  pub subtotal_dialog: Option<SubtotalDialog>,
  pub split_dialog: Option<SplitDialog>,
  pub calc_dialog: Option<CalcDialog>,
  pub table_dialog: Option<TableDialog>,
  /// Format painter: the formats taken from a selection, waiting for the target.
  painter: Option<Clipboard>,
  /// Split panes of the active sheet, and of the other sheets (by id).
  pub split: Option<Split>,
  splits: HashMap<SheetId, Split>,
  /// Where each pane was drawn (for mouse clicks).
  pub pane_rects: Vec<((usize, usize), ratatui::layout::Rect)>,
  /// The table's screen area in the last frame.
  pub table_area: ratatui::layout::Rect,
  pub goal_dialog: Option<GoalSeekDialog>,
  pub solver_dialog: Option<SolverDialog>,
  /// State of the validation dialog while it is open; values of the list picker.
  pub validation_dialog: Option<ValidationDialog>,
  pub pick_items: Vec<String>,
  /// State of the AutoFilter dialog while it is open.
  pub filter_dialog: Option<FilterDialog>,
  /// State of the Find & Replace dialog while it is open.
  pub replace_dialog: Option<ReplaceDialog>,
  /// State of the name dialog while it is open.
  pub name_dialog: Option<NameDialog>,
  /// State of the Import/Export dialog while it is open.
  pub transfer_dialog: Option<TransferDialog>,
  /// State of the Chart dialog while it is open.
  pub chart_dialog: Option<ChartDialog>,
  /// The copied chart and the sheet it came from.
  chart_clip: Option<(SheetId, Chart)>,
  /// The open help window.
  pub help_view: Option<HelpView>,
  /// The existing file that Save as may replace (the user was asked about it).
  overwrite_ok: Option<PathBuf>,
  /// Set while a chart is selected (`Mode::Chart`, also while its dialog is open).
  chart_session: Option<ChartSession>,
  /// Mouse input is on (`mouse` in config.yaml).
  pub mouse: bool,
  /// The table's screen layout from the last frame.
  pub table_layout: TableLayout,
  drag: Option<Drag>,
  /// Terminal graphics (Kitty protocol) for charts.
  pub graphics: Graphics,
  /// Image id per chart of the active sheet, set by `prepare_charts` before each frame
  /// (`None`: no graphics, or rendering failed).
  pub chart_images: Vec<Option<u32>>,
  /// State of the setup dialog while it is open, and the styles to restore on cancel.
  pub settings_dialog: Option<SettingsDialog>,
  styles_before: Option<Styles>,
  /// Config directory (where the setup dialog saves).
  pub config_dir: Option<PathBuf>,
  pub path: Option<PathBuf>,
  /// One-shot message for the status line, cleared on the next key.
  pub message: Option<String>,
  confirm: Option<Confirm>,
  /// Keys of an unfinished key sequence and when the last one was pressed.
  pending: Vec<Chord>,
  pending_since: Option<Instant>,
  pub keymap: Keymap,
  pub styles: Styles,
  pub numbers: NumberSettings,
  undo_limit: usize,
  key_timeout: Duration,
  pub quit: bool,
}

impl App {
  pub fn new(settings: Settings) -> Self {
    let message = (!settings.messages.is_empty()).then(|| settings.messages.join(" | "));
    Self {
      book: Workbook::new(),
      history: History::new(settings.undo_limit),
      active_sheet: 0,
      cursor: CellAddr::default(),
      anchor: None,
      scroll: CellAddr::default(),
      page_rows: 20,
      row_hdr_width: crate::ui::ROW_HDR_WIDTH,
      menu_scroll: Default::default(),
      context_box: Default::default(),
      menu_box: Default::default(),
      menu_titles: Default::default(),
      fill_handle: Default::default(),
      sheet_tabs: Default::default(),
      find_query: String::new(),
      views: HashMap::new(),
      mode: Mode::Navigate,
      edit: EditLine::default(),
      prompt: EditLine::default(),
      dialog: None,
      rule_dialog: None,
      sort_dialog: None,
      chart_dialog: None,
      transfer_dialog: None,
      name_dialog: None,
      replace_dialog: None,
      filter_dialog: None,
      validation_dialog: None,
      print_dialog: None,
      pivot_dialog: None,
      dedup_dialog: None,
      subtotal_dialog: None,
      split_dialog: None,
      calc_dialog: None,
      table_dialog: None,
      painter: None,
      split: None,
      splits: HashMap::new(),
      pane_rects: Vec::new(),
      table_area: Default::default(),
      goal_dialog: None,
      solver_dialog: None,
      heights_key: None,
      pick_items: Vec::new(),
      chart_clip: None,
      help_view: None,
      overwrite_ok: None,
      chart_session: None,
      mouse: settings.mouse,
      table_layout: TableLayout::default(),
      drag: None,
      graphics: Graphics::none(),
      chart_images: Vec::new(),
      settings_dialog: None,
      styles_before: None,
      config_dir: settings.dir.clone(),
      clipboard: None,
      system_clipboard: settings.system_clipboard,
      autosave_every: settings.autosave,
      autosave_due: None,
      autosaved: None,
      recovery_file: None,
      backup_on_save: settings.backup_on_save,
      autocomplete: settings.autocomplete,
      suggestion: None,
      point: None,
      edit_home: None,
      outbox: Vec::new(),
      path: None,
      message,
      confirm: None,
      pending: Vec::new(),
      pending_since: None,
      keymap: settings.keymap,
      styles: settings.styles,
      numbers: settings.numbers.clone(),
      undo_limit: settings.undo_limit,
      key_timeout: settings.key_timeout,
      quit: false,
    }
  }

  /// Open `path`; a path that does not exist yet starts an empty workbook saved there.
  pub fn open(&mut self, path: &Path) -> anyhow::Result<()> {
    if path.exists() {
      self.load_document(path)?;
    } else {
      self.set_document(Workbook::new(), Some(path.to_path_buf()));
      self.message = Some(format!("New file {}", path.display()));
    }
    Ok(())
  }

  /// Replace the workbook and reset everything that belongs to the document.
  fn set_document(&mut self, book: Workbook, path: Option<PathBuf>) {
    // The old document's changes were saved or discarded: its recovery file goes.
    self.drop_recovery();
    self.book = book;
    if self.book.base_dir.is_none() {
      self.book.base_dir = path
        .as_deref()
        .and_then(Path::parent)
        .map(Path::to_path_buf);
    }
    self.heights_key = None;
    self.path = path;
    self.history = History::new(self.undo_limit);
    self.active_sheet = 0;
    self.cursor = CellAddr::default();
    self.scroll = CellAddr::default();
    self.views.clear();
    self.split = None;
    self.splits.clear();
    self.painter = None;
    self.mode = Mode::Navigate;
    self.dialog = None;
    self.sort_dialog = None;
    self.rule_dialog = None;
    self.chart_dialog = None;
    self.chart_session = None;
  }

  pub fn is_modified(&self) -> bool {
    self.history.is_modified()
  }

  pub fn current_raw(&self) -> &str {
    self.book.raw(self.active_sheet, self.cursor)
  }

  /// The cursor cell's content as shown in the edit line (numbers with the configured decimal
  /// separator).
  pub fn current_display_raw(&self) -> String {
    self.numbers.localize(self.current_raw())
  }

  /// Keys typed so far of an unfinished sequence and what can follow, for the status line:
  /// `Ctrl+Space … b bold  i italic  s …`.
  pub fn pending_help(&self) -> Option<String> {
    if self.pending.is_empty() {
      return None;
    }
    let next: Vec<String> = self
      .keymap
      .continuations(self.mode.key_mode(), &self.pending)
      .iter()
      .map(|c| match (c.action, c.more) {
        (Some(a), true) => format!("{} {}/…", c.key, a.label()),
        (Some(a), false) => format!("{} {}", c.key, a.label()),
        (None, _) => format!("{} …", c.key),
      })
      .collect();
    Some(format!(
      "{} … {}",
      sequence_to_string(&self.pending),
      next.join("  ")
    ))
  }

  /// Key hint for the status line, using the current bindings.
  pub fn hint(&self, action: Action) -> Option<String> {
    self.keymap.key_for(KeyMode::Navigate, action)
  }

  /// Key of an edit-mode action, for hints.
  pub fn edit_hint(&self, action: Action) -> Option<String> {
    self.keymap.key_for(KeyMode::Edit, action)
  }

  fn active_id(&self) -> SheetId {
    self.book.sheets[self.active_sheet].id
  }

  fn location(&self) -> Location {
    Location {
      sheet: self.active_id(),
      cursor: self.cursor,
      anchor: self.anchor,
    }
  }

  // ---- input

  /// Time left until an unfinished key sequence times out or the next autosave is due.
  pub fn timeout(&self) -> Option<Duration> {
    let now = Instant::now();
    let keys = self
      .pending_since
      .map(|t| (t + self.key_timeout).saturating_duration_since(now));
    let save = self.autosave_due.map(|t| t.saturating_duration_since(now));
    match (keys, save) {
      (Some(a), Some(b)) => Some(a.min(b)),
      (a, b) => a.or(b),
    }
  }

  /// Whether an unfinished key sequence has waited longer than the key timeout (the wait
  /// may also end because an autosave is due).
  pub fn sequence_timed_out(&self) -> bool {
    self
      .pending_since
      .is_some_and(|t| t + self.key_timeout <= Instant::now())
  }

  /// The key sequence timed out: run it if it is bound by itself, otherwise drop it.
  pub fn on_timeout(&mut self) {
    self.pending_since = None;
    let seq = std::mem::take(&mut self.pending);
    let confirm = self.confirm.take();
    if let Some(a) = self.keymap.lookup(self.mode.key_mode(), &seq).exact {
      self.run(a, confirm);
    }
  }

  pub fn handle_key(&mut self, chord: Chord) {
    if self.mode == Mode::Navigate {
      self.snap_cursor();
    }
    self.message = None;
    let confirm = self.confirm.take();
    self.pending.push(chord);
    let m = self.keymap.lookup(self.mode.key_mode(), &self.pending);
    if m.longer {
      // More keys may follow; wait (an exact match runs on timeout).
      self.confirm = confirm;
      self.pending_since = Some(Instant::now());
      return;
    }
    self.pending_since = None;
    let seq = std::mem::take(&mut self.pending);
    match m.exact {
      Some(a) => self.run(a, confirm),
      None if seq.len() == 1 => self.unbound(chord),
      None => self.message = Some(format!("{} is not bound", sequence_to_string(&seq))),
    }
  }

  /// A key without binding: printable characters type text.
  fn unbound(&mut self, chord: Chord) {
    let Some(c) = chord.char() else { return };
    match self.mode {
      Mode::Navigate => {
        // Typing starts editing and replaces the content (like common spreadsheets).
        self.edit.start(&c.to_string());
        self.mode = Mode::Edit;
        self.suggest();
      }
      Mode::Edit => {
        self.edit.insert(c);
        self.suggest();
      }
      Mode::Prompt(_) => self.prompt.insert(c),
      Mode::Context { x, y, .. } => {
        if let Some(item) = CONTEXT.item_for_key(c) {
          self.mode = Mode::Context { item, x, y };
          self.select_context_item();
        }
      }
      // A letter selects the item with that accelerator.
      Mode::Menu { menu, .. } => {
        if let Some(item) = MENUS[menu].item_for_key(c) {
          self.mode = Mode::Menu { menu, item };
          self.select_menu_item();
        }
      }
      Mode::Dialog => {
        if let Some(d) = self.dialog.as_mut()
          && d.type_char(c) == Outcome::LevelChanged
        {
          self.load_dialog_level();
        }
      }
      Mode::Ranges { .. } => {}
      Mode::Conditional { .. } => {
        if c == 'n' {
          self.run_conditional(Action::DialogNew, 0);
        }
      }
      Mode::Rule => {
        if let Some(d) = self.rule_dialog.as_mut() {
          d.type_char(c);
        }
      }
      Mode::Settings => {
        let theme = self
          .settings_dialog
          .as_ref()
          .map(|d| d.config.theme.clone());
        if let Some(d) = self.settings_dialog.as_mut() {
          d.type_char(c);
        }
        self.preview_theme(theme);
      }
      Mode::Sort => {
        if c == ' '
          && let Some(d) = self.sort_dialog.as_mut()
        {
          d.change(1);
        }
      }
      Mode::Chart { .. } => {}
      Mode::ChartDialog => {
        if let Some(d) = self.chart_dialog.as_mut() {
          d.type_char(c);
        }
        self.refresh_dialog_series();
      }
      Mode::Transfer { .. } => {
        if let Some(d) = self.transfer_dialog.as_mut() {
          d.type_char(c);
        }
      }
      Mode::Names { item } => {
        if c == 'n' {
          self.run_names(Action::DialogNew, item);
        }
      }
      Mode::NameEdit => {
        if let Some(d) = self.name_dialog.as_mut() {
          d.type_char(c);
        }
      }
      Mode::Replace => {
        if let Some(d) = self.replace_dialog.as_mut() {
          d.type_char(c);
        }
      }
      Mode::Filter => {
        if let Some(d) = self.filter_dialog.as_mut() {
          d.type_char(c);
        }
      }
      Mode::Validation => {
        if let Some(d) = self.validation_dialog.as_mut() {
          d.type_char(c);
        }
      }
      Mode::Print => {
        if let Some(d) = self.print_dialog.as_mut() {
          d.type_char(c);
        }
      }
      Mode::Pivot => {
        if let Some(d) = self.pivot_dialog.as_mut() {
          d.type_char(c);
        }
        self.refresh_pivot_names();
      }
      Mode::Dedup => {
        if c == ' '
          && let Some(d) = self.dedup_dialog.as_mut()
        {
          d.toggle();
        }
      }
      Mode::Subtotal => {
        if c == ' '
          && let Some(d) = self.subtotal_dialog.as_mut()
        {
          d.change(1);
        }
      }
      Mode::Split => {
        if let Some(d) = self.split_dialog.as_mut() {
          d.type_char(c);
        }
      }
      Mode::Calc => {
        if let Some(d) = self.calc_dialog.as_mut() {
          d.type_char(c);
        }
      }
      Mode::TableEdit => {
        if let Some(d) = self.table_dialog.as_mut() {
          d.type_char(c);
        }
      }
      Mode::GoalSeek => {
        if let Some(d) = self.goal_dialog.as_mut() {
          d.text().push(c);
        }
      }
      Mode::Solver => {
        if let Some(d) = self.solver_dialog.as_mut() {
          match d.text() {
            Some(t) => t.push(c),
            None if c == ' ' => d.change(1),
            None => {}
          }
        }
      }
      Mode::Pick { .. } => {}
      Mode::Help => {
        if let Some(v) = self.help_view.as_mut() {
          v.type_char(c);
        }
      }
    }
  }

  fn run(&mut self, a: Action, confirm: Option<Confirm>) {
    match self.mode {
      Mode::Navigate => self.run_navigate(a, confirm),
      Mode::Edit => match a {
        Action::Cancel => {
          self.suggestion = None;
          self.return_home();
          self.mode = Mode::Navigate;
        }
        Action::CommitDown | Action::CommitRight if self.suggestion.is_some() => {
          // Take the suggestion (in its own spelling), then commit.
          let full = self.suggestion.take().unwrap_or_default();
          self.edit.start(&full);
          let (dx, dy) = if a == Action::CommitDown {
            (0, 1)
          } else {
            (1, 0)
          };
          if self.commit_edit() {
            self.move_cursor(dx, dy);
          }
        }
        Action::CommitDown => {
          if self.commit_edit() {
            self.move_cursor(0, 1);
          }
        }
        Action::CommitRight => {
          // In a formula, `tab` completes the function name being typed (like common spreadsheets).
          if let Some((start, names)) = help::completions(&self.edit.text, self.edit.cursor) {
            let name: Vec<char> = format!("{}(", names[0]).chars().collect();
            let n = name.len();
            self.edit.text.splice(start..self.edit.cursor, name);
            self.edit.cursor = start + n;
            return;
          }
          if self.commit_edit() {
            self.move_cursor(1, 0);
          }
        }
        _ => {
          // Backspace drops a suggestion first; other editing drops it too.
          if a == Action::DeleteBack && self.suggestion.take().is_some() {
            return;
          }
          self.suggestion = None;
          self.edit.apply(a);
        }
      },
      Mode::Prompt(kind) => match a {
        Action::Cancel => self.mode = Mode::Navigate,
        Action::CommitRight if kind == PromptKind::Command => self.complete_command(),
        Action::CommitDown | Action::CommitRight => self.accept_prompt(kind),
        _ => {
          self.prompt.apply(a);
        }
      },
      Mode::Menu { menu, item } => {
        let n = MENUS.len();
        match a {
          Action::MenuLeft => self.open_menu((menu + n - 1) % n),
          Action::MenuRight => self.open_menu((menu + 1) % n),
          Action::MenuUp => {
            let item = MENUS[menu].next_item(item, -1);
            self.mode = Mode::Menu { menu, item };
          }
          Action::MenuDown => {
            let item = MENUS[menu].next_item(item, 1);
            self.mode = Mode::Menu { menu, item };
          }
          Action::MenuSelect => self.select_menu_item(),
          Action::MenuClose => self.mode = Mode::Navigate,
          _ => {}
        }
      }
      Mode::Context { item, x, y } => match a {
        Action::MenuUp | Action::MenuDown => {
          let step = if a == Action::MenuUp { -1 } else { 1 };
          let item = CONTEXT.next_item(item, step);
          self.mode = Mode::Context { item, x, y };
        }
        Action::MenuSelect => self.select_context_item(),
        Action::MenuClose | Action::MenuLeft | Action::MenuRight => self.mode = Mode::Navigate,
        _ => {}
      },
      Mode::Dialog => self.run_dialog(a),
      Mode::Ranges { item } => self.run_ranges(a, item),
      Mode::Conditional { item } => self.run_conditional(a, item),
      Mode::Rule => self.run_rule_dialog(a),
      Mode::Settings => self.run_settings_dialog(a),
      Mode::Sort => self.run_sort_dialog(a),
      Mode::Chart { item } => self.run_chart(a, item),
      Mode::ChartDialog => {
        self.run_chart_dialog(a);
        self.refresh_dialog_series();
      }
      Mode::Transfer { .. } => self.run_transfer(a),
      Mode::Names { item } => self.run_names(a, item),
      Mode::NameEdit => self.run_name_dialog(a),
      Mode::Replace => self.run_replace(a),
      Mode::Filter => self.run_filter(a),
      Mode::Validation => self.run_validation(a),
      Mode::Print => self.run_print(a),
      Mode::Pivot => self.run_pivot(a),
      Mode::Dedup => self.run_dedup(a),
      Mode::Subtotal => self.run_subtotals(a),
      Mode::Split => self.run_split(a),
      Mode::Calc => self.run_calc(a),
      Mode::TableEdit => self.run_table(a),
      Mode::GoalSeek => self.run_goal_seek(a),
      Mode::Solver => self.run_solver(a),
      Mode::Pick { item } => self.run_pick(a, item),
      Mode::Help => self.run_help(a),
    }
  }

  // ---- format dialog and range manager

  /// Open the Format dialog for the selection, on cell level.
  fn open_format_dialog(&mut self) {
    let range = self.selection();
    let mut d = FormatDialog::new(Level::Cells, range, self.styles.truecolor);
    // An existing range format with exactly this rectangle is edited, not duplicated.
    d.range_index = self.book.sheets[self.active_sheet]
      .ranges
      .iter()
      .rposition(|r| (r.lo, r.hi) == range);
    self.dialog = Some(d);
    self.load_dialog_level();
    self.mode = Mode::Dialog;
  }

  /// Load the format of the dialog's level: the cursor cell's own format, the range format
  /// being edited (empty for a new one), or the sheet format.
  fn load_dialog_level(&mut self) {
    let Some(d) = self.dialog.as_mut() else {
      return;
    };
    let sheet = &self.book.sheets[self.active_sheet];
    let f = match d.level {
      Level::Cells => self.book.format(self.active_sheet, self.cursor),
      Level::Range => d
        .range_index
        .and_then(|i| sheet.ranges.get(i))
        .map(|r| r.format)
        .unwrap_or_default(),
      Level::Sheet => sheet.format,
    };
    d.load(f);
  }

  fn run_dialog(&mut self, a: Action) {
    let Some(d) = self.dialog.as_mut() else {
      self.mode = Mode::Navigate;
      return;
    };
    let outcome = match a {
      Action::DialogNext => {
        d.move_field(1);
        Outcome::None
      }
      Action::DialogPrev => {
        d.move_field(-1);
        Outcome::None
      }
      Action::DialogLeft => d.change(-1),
      Action::DialogRight => d.change(1),
      Action::DialogDelete => {
        d.delete();
        Outcome::None
      }
      Action::DialogOk => {
        match d.result() {
          Ok(f) if d.for_rule.is_some() => {
            if f.is_empty() {
              self.message = Some("Choose a format for the rule".into());
            } else {
              self.dialog = None;
              self.finish_rule(f);
            }
          }
          Ok(f) => {
            let d = self.dialog.take().expect("open");
            self.apply_dialog(&d, f);
            self.close_dialog(&d);
          }
          Err(e) => self.message = Some(e),
        }
        return;
      }
      Action::DialogCancel => {
        let d = self.dialog.take().expect("open");
        if d.for_rule.is_some() {
          // Back to the rule dialog.
          self.mode = Mode::Rule;
        } else {
          self.close_dialog(&d);
        }
        return;
      }
      _ => Outcome::None,
    };
    if outcome == Outcome::LevelChanged {
      self.load_dialog_level();
    }
  }

  fn close_dialog(&mut self, d: &FormatDialog) {
    self.mode = if d.from_manager {
      Mode::Ranges {
        item: d.range_index.unwrap_or(0),
      }
    } else {
      Mode::Navigate
    };
  }

  /// Apply the dialog's format to its level as one undo step.
  fn apply_dialog(&mut self, d: &FormatDialog, f: Format) {
    let loc = self.location();
    let sheet = self.active_sheet;
    let id = loc.sheet;
    let mut ops = Vec::new();
    match d.level {
      Level::Cells => {
        for addr in self.selected_cells() {
          let old = self.book.format(sheet, addr);
          let new = old.with_changes(&d.initial, &f);
          if new != old {
            self.book.set_format(sheet, addr, new);
            ops.push(Op::SetFormat {
              sheet: id,
              addr,
              old,
              new,
            });
          }
        }
      }
      Level::Range => {
        let mut ranges = self.book.sheets[sheet].ranges.clone();
        match d.range_index.filter(|i| *i < ranges.len()) {
          Some(i) if f.is_empty() => {
            ranges.remove(i);
          }
          Some(i) => ranges[i].format = f,
          None if f.is_empty() => {}
          None => ranges.push(RangeFormat::new(d.range.0, d.range.1, f)),
        }
        if ranges != self.book.sheets[sheet].ranges {
          let old = self.book.set_ranges(sheet, ranges.clone());
          ops.push(Op::SetRanges {
            sheet: id,
            old,
            new: ranges,
          });
        }
      }
      Level::Sheet => {
        let old = self.book.set_sheet_format(sheet, f);
        if old != f {
          ops.push(Op::SetSheetFormat {
            sheet: id,
            old,
            new: f,
          });
        }
      }
    }
    self.history.record(ops, loc);
  }

  /// The conditional formats manager: `n`/insert new rule for the selection, enter edit,
  /// delete remove, shift+up/down change priority.
  fn run_conditional(&mut self, a: Action, item: usize) {
    let sheet = self.active_sheet;
    let rules = self.book.sheets[sheet].conditional.clone();
    let n = rules.len();
    let item = item.min(n.saturating_sub(1));
    match a {
      Action::DialogNext | Action::DialogRight => {
        self.mode = Mode::Conditional {
          item: (item + 1).min(n.saturating_sub(1)),
        }
      }
      Action::DialogPrev | Action::DialogLeft => {
        self.mode = Mode::Conditional {
          item: item.saturating_sub(1),
        }
      }
      Action::DialogCancel => self.mode = Mode::Navigate,
      Action::DialogNew => {
        let (lo, hi) = self.selection();
        let mut d = RuleDialog::new(format!("{lo}:{hi}"));
        d.from_manager = true;
        self.rule_dialog = Some(d);
        self.mode = Mode::Rule;
      }
      Action::DialogOk if n > 0 => {
        self.rule_dialog = Some(RuleDialog::edit(&rules[item], item));
        self.mode = Mode::Rule;
      }
      Action::DialogDelete if n > 0 => {
        let mut new = rules;
        new.remove(item);
        self.change_conditional(new);
        self.mode = Mode::Conditional {
          item: item.min(n.saturating_sub(2)),
        };
      }
      Action::DialogMoveUp if item > 0 => {
        let mut new = rules;
        new.swap(item, item - 1);
        self.change_conditional(new);
        self.mode = Mode::Conditional { item: item - 1 };
      }
      Action::DialogMoveDown if item + 1 < n => {
        let mut new = rules;
        new.swap(item, item + 1);
        self.change_conditional(new);
        self.mode = Mode::Conditional { item: item + 1 };
      }
      _ => {}
    }
  }

  /// Replace the active sheet's conditional formats as one undo step.
  fn change_conditional(&mut self, rules: Vec<CondFormat>) {
    let loc = self.location();
    let old = self.book.set_conditional(self.active_sheet, rules.clone());
    if old != rules {
      self.history.record(
        vec![Op::SetConditional {
          sheet: loc.sheet,
          old,
          new: rules,
        }],
        loc,
      );
    }
  }

  /// Keys of the rule dialog; OK checks the rule and opens the Format dialog for its format.
  fn run_rule_dialog(&mut self, a: Action) {
    let Some(d) = self.rule_dialog.as_mut() else {
      self.mode = Mode::Navigate;
      return;
    };
    match a {
      Action::DialogNext => d.move_field(1),
      Action::DialogPrev => d.move_field(-1),
      Action::DialogLeft => d.change(-1),
      Action::DialogRight => d.change(1),
      Action::DialogDelete => d.delete(),
      Action::DialogOk => match d.rule(d.format) {
        // Color scales, data bars and icons need no format: stored right away.
        Ok(rule) if rule.kind.is_visual() => self.finish_rule(rule.format),
        Ok(rule) => {
          let range = (rule.lo, rule.hi);
          let mut f = FormatDialog::new(Level::Range, range, self.styles.truecolor);
          f.for_rule = Some(rule.describe());
          f.field = 1;
          f.load(d.format);
          self.dialog = Some(f);
          self.mode = Mode::Dialog;
        }
        Err(e) => self.message = Some(e),
      },
      Action::DialogCancel => {
        let from_manager = d.from_manager;
        let item = d.index.unwrap_or(0);
        self.rule_dialog = None;
        self.mode = if from_manager {
          Mode::Conditional { item }
        } else {
          Mode::Navigate
        };
      }
      _ => {}
    }
  }

  /// The Format dialog of a rule was confirmed: store the rule (a new one at the top).
  fn finish_rule(&mut self, format: Format) {
    let Some(d) = self.rule_dialog.take() else {
      self.mode = Mode::Navigate;
      return;
    };
    let Ok(rule) = d.rule(format) else {
      self.mode = Mode::Navigate;
      return;
    };
    let mut rules = self.book.sheets[self.active_sheet].conditional.clone();
    let item = match d.index.filter(|i| *i < rules.len()) {
      Some(i) => {
        rules[i] = rule;
        i
      }
      None => {
        rules.insert(0, rule);
        0
      }
    };
    self.change_conditional(rules);
    self.mode = if d.from_manager {
      Mode::Conditional { item }
    } else {
      self.message = Some("Conditional format added (Format › Conditional formats…)".into());
      Mode::Navigate
    };
  }

  fn run_ranges(&mut self, a: Action, item: usize) {
    let sheet = self.active_sheet;
    let n = self.book.sheets[sheet].ranges.len();
    let item = item.min(n.saturating_sub(1));
    match a {
      Action::DialogNext | Action::DialogRight => {
        self.mode = Mode::Ranges {
          item: (item + 1).min(n.saturating_sub(1)),
        }
      }
      Action::DialogPrev | Action::DialogLeft => {
        self.mode = Mode::Ranges {
          item: item.saturating_sub(1),
        }
      }
      Action::DialogCancel => self.mode = Mode::Navigate,
      Action::DialogOk if n > 0 => {
        let r = &self.book.sheets[sheet].ranges[item];
        let mut d = FormatDialog::new(Level::Range, (r.lo, r.hi), self.styles.truecolor);
        d.range_index = Some(item);
        d.from_manager = true;
        d.field = 1; // the level is fixed to this range; start at the first attribute
        self.dialog = Some(d);
        self.load_dialog_level();
        self.mode = Mode::Dialog;
      }
      Action::DialogDelete if n > 0 => {
        let mut ranges = self.book.sheets[sheet].ranges.clone();
        ranges.remove(item);
        self.change_ranges(ranges);
        self.mode = Mode::Ranges {
          item: item.min(n.saturating_sub(2)),
        };
      }
      Action::DialogMoveUp if item > 0 => {
        let mut ranges = self.book.sheets[sheet].ranges.clone();
        ranges.swap(item, item - 1);
        self.change_ranges(ranges);
        self.mode = Mode::Ranges { item: item - 1 };
      }
      Action::DialogMoveDown if item + 1 < n => {
        let mut ranges = self.book.sheets[sheet].ranges.clone();
        ranges.swap(item, item + 1);
        self.change_ranges(ranges);
        self.mode = Mode::Ranges { item: item + 1 };
      }
      _ => {}
    }
  }

  /// Replace the active sheet's range formats as one undo step.
  fn change_ranges(&mut self, ranges: Vec<RangeFormat>) {
    let loc = self.location();
    let old = self.book.set_ranges(self.active_sheet, ranges.clone());
    self.history.record(
      vec![Op::SetRanges {
        sheet: loc.sheet,
        old,
        new: ranges,
      }],
      loc,
    );
  }

  fn open_menu(&mut self, menu: usize) {
    let item = MENUS[menu].first_item();
    self.mode = Mode::Menu { menu, item };
  }

  /// Open the context menu at a screen position.
  fn open_context(&mut self, x: u16, y: u16) {
    self.mode = Mode::Context {
      item: CONTEXT.first_item(),
      x,
      y,
    };
  }

  /// Close the context menu and run the selected item on the selection (or cursor cell).
  fn select_context_item(&mut self) {
    let Mode::Context { item, .. } = self.mode else {
      return;
    };
    if let Some(a) = CONTEXT.items.get(item).and_then(|i| i.action) {
      self.mode = Mode::Navigate;
      self.run_navigate(a, None);
    }
  }

  /// Close the menu and run the selected item's action (disabled items do nothing).
  fn select_menu_item(&mut self) {
    let Mode::Menu { menu, item } = self.mode else {
      return;
    };
    if let Some(a) = MENUS[menu].items[item].action {
      self.mode = Mode::Navigate;
      self.run_navigate(a, None);
    }
  }

  /// Ask for confirmation if there are unsaved changes, unless the user just did confirm.
  fn confirmed(&mut self, what: Confirm, previous: Option<Confirm>, action: Action) -> bool {
    if !self.is_modified() || previous == Some(what) {
      return true;
    }
    self.confirm = Some(what);
    let key = self
      .hint(action)
      .unwrap_or_else(|| action.name().to_string());
    self.message = Some(format!(
      "Unsaved changes! Press {key} again to discard them"
    ));
    false
  }

  fn run_navigate(&mut self, a: Action, confirm: Option<Confirm>) {
    let page = self.page_rows.max(1) as i64;
    // An armed format painter: `enter` applies it to the selection, `esc` drops it.
    if self.painter.is_some() {
      match a {
        Action::EditCell => return self.apply_painter(),
        Action::ClearSelection => {
          self.painter = None;
          self.message = Some("Format painter cancelled".into());
          return;
        }
        _ => {}
      }
    }
    match a {
      Action::Quit => {
        if self.confirmed(Confirm::Quit, confirm, a) {
          self.drop_recovery();
          self.quit = true;
        }
      }
      Action::RecoverAutosave => self.recover_autosave(),
      Action::NewFile => {
        if self.confirmed(Confirm::New, confirm, a) {
          self.set_document(Workbook::new(), None);
        }
      }
      Action::OpenMenu => self.open_menu(0),
      Action::MenuFile => self.open_menu(0),
      Action::MenuEdit => self.open_menu(1),
      Action::MenuSheet => self.open_menu(2),
      Action::MenuFormat => self.open_menu(3),
      Action::MenuData => self.open_menu(4),
      Action::Save => self.save(),
      Action::SaveAs => {
        let current = self
          .path
          .as_ref()
          .map(|p| p.display().to_string())
          .unwrap_or_default();
        self.start_prompt(PromptKind::SaveAs { overwrite: false }, &current);
      }
      Action::Open => {
        if self.confirmed(Confirm::Open, confirm, a) {
          self.start_prompt(PromptKind::Open, "");
        }
      }
      Action::Undo => self.undo(),
      Action::Redo => self.redo(),
      Action::NewSheet => self.add_sheet(),
      Action::RenameSheet => {
        let name = self.book.sheets[self.active_sheet].name.clone();
        self.start_prompt(PromptKind::RenameSheet, &name);
      }
      Action::DeleteSheet => self.delete_sheet(),
      Action::MoveSheetLeft => self.move_sheet(-1),
      Action::MoveSheetRight => self.move_sheet(1),
      Action::NextSheet => self.switch_sheet((self.active_sheet + 1) % self.book.sheets.len()),
      Action::PrevSheet => {
        let n = self.book.sheets.len();
        self.switch_sheet((self.active_sheet + n - 1) % n);
      }
      Action::MoveLeft => self.move_to(-1, 0, false),
      Action::MoveRight => self.move_to(1, 0, false),
      Action::MoveUp => self.move_to(0, -1, false),
      Action::MoveDown => self.move_to(0, 1, false),
      Action::SelectLeft => self.move_to(-1, 0, true),
      Action::SelectRight => self.move_to(1, 0, true),
      Action::SelectUp => self.move_to(0, -1, true),
      Action::SelectDown => self.move_to(0, 1, true),
      Action::ClearSelection => self.anchor = None,
      Action::PageUp => {
        self.move_to(0, -page, false);
        self.scroll.row = self.scroll.row.saturating_sub(page as u32);
      }
      Action::PageDown => {
        self.move_to(0, page, false);
        self.scroll.row = (self.scroll.row + page as u32).min(MAX_ROWS - 1);
      }
      Action::RowStart => {
        self.anchor = None;
        self.cursor.col = 0;
      }
      Action::GoTo => self.start_prompt(PromptKind::GoTo, ""),
      Action::Command => self.start_prompt(PromptKind::Command, ""),
      Action::Settings => self.open_settings(),
      Action::Help => self.open_help(""),
      Action::PrintPdf => self.open_print_dialog(),
      Action::ExportCsv => {
        let name = self.csv_suggestion();
        self.start_prompt(PromptKind::ExportCsv { overwrite: false }, &name);
      }
      Action::Find => {
        let q = self.find_query.clone();
        self.start_prompt(PromptKind::Find, &q);
      }
      Action::FindNext => self.find(true, false),
      Action::FindPrev => self.find(false, false),
      Action::FillDown => self.fill(Axis::Row),
      Action::FillSeriesDown => self.fill_series(Axis::Row),
      Action::FillSeriesRight => self.fill_series(Axis::Col),
      Action::FillRight => self.fill(Axis::Col),
      Action::FirstCell => {
        self.anchor = None;
        self.cursor = CellAddr::default();
      }
      Action::EditCell => {
        self.anchor = None;
        let raw = self.current_display_raw();
        self.edit.start(&raw);
        self.mode = Mode::Edit;
      }
      Action::ClearCell => self.clear_selection_contents(),
      Action::Copy => self.copy(false),
      Action::Cut => self.copy(true),
      Action::Paste => self.paste(PasteKind::Both),
      Action::PasteContent => self.paste(PasteKind::Content),
      Action::PasteFormat => self.paste(PasteKind::Format),
      // Toggles follow the cursor cell, like common spreadsheets: if it is bold, the selection becomes
      // not bold, otherwise all of it becomes bold.
      Action::ToggleBold => self.change_format(|cur, f| Format {
        bold: Some(!cur.bold.unwrap_or(false)),
        ..f
      }),
      Action::ToggleItalic => self.change_format(|cur, f| Format {
        italic: Some(!cur.italic.unwrap_or(false)),
        ..f
      }),
      Action::ToggleUnderline => self.change_format(|cur, f| Format {
        underline: Some(!cur.underline.unwrap_or(false)),
        ..f
      }),
      // From the keyboard: at the cursor cell (just below its first line).
      Action::ContextMenu => {
        let l = &self.table_layout;
        let x = l
          .cols
          .iter()
          .find(|c| c.0 == self.cursor.col)
          .map_or(6, |c| c.1 + 1);
        let y = l
          .rows
          .iter()
          .find(|r| r.0 == self.cursor.row)
          .map_or(3, |r| r.1);
        self.open_context(x, y);
      }
      Action::MergeCells => self.merge(false),
      Action::MergeCenter => self.merge(true),
      Action::Unmerge => self.unmerge(),
      Action::RemoveDuplicates => self.open_dedup(),
      Action::FormatTable => self.open_table_dialog(),
      Action::FormatPainter => self.take_painter(),
      Action::Subtotals => self.open_subtotals(),
      Action::RemoveSubtotals => {
        let (lo, hi, _) = self.sort_target();
        let index = self.active_sheet;
        let loc = self.location();
        let before = self.book.sheet_data(index);
        let mut ops = Vec::new();
        let (removed, new_hi) = self.strip_subtotals(index, lo, hi, &mut ops);
        if removed == 0 {
          self.message = Some("No subtotals here".into());
          return;
        }
        let after = self.book.sheet_data(index);
        ops.insert(
          0,
          Op::SetSheetContent {
            sheet: loc.sheet,
            old: Box::new(before),
            new: Box::new(after),
          },
        );
        self.history.record(ops, loc);
        self.drop_cut();
        self.cursor = lo;
        self.anchor = Some(new_hi);
        self.message = Some(format!("Removed {removed} subtotal row(s)"));
      }
      Action::SplitPanes => self.toggle_split(),
      Action::NextPane => self.cycle_pane(1),
      Action::PrevPane => self.cycle_pane(-1),
      Action::GroupRows | Action::GroupCols => self.group(a == Action::GroupRows),
      Action::UngroupRows | Action::UngroupCols => self.ungroup(a == Action::UngroupRows),
      Action::CollapseGroup => self.collapse_group(),
      Action::ExpandGroup => {
        let (r, c) = (self.cursor.row, self.cursor.col);
        if !self.expand_before(true, r) && !self.expand_before(false, c) {
          self.message = Some("No collapsed group next to the cursor".into());
        }
      }
      Action::GoalSeek => {
        let formula = self
          .book
          .raw(self.active_sheet, self.cursor)
          .starts_with('=');
        self.goal_dialog = Some(GoalSeekDialog {
          target: if formula {
            self.cursor.to_string()
          } else {
            String::new()
          },
          field: if formula { 1 } else { 0 },
          ..GoalSeekDialog::default()
        });
        self.mode = Mode::GoalSeek;
      }
      Action::Solver => {
        let d = self.solver_dialog.clone().unwrap_or(SolverDialog {
          objective: String::new(),
          goal: SolveGoal::Max,
          value: String::new(),
          variables: String::new(),
          constraints: Default::default(),
          field: 0,
        });
        self.solver_dialog = Some(d);
        self.mode = Mode::Solver;
      }
      Action::RemoveTable => {
        let sheet = self.active_sheet;
        match self.book.table_at(sheet, self.cursor) {
          Some(i) => {
            let loc = self.location();
            let old = self.book.sheets[sheet].tables.clone();
            let mut new = old.clone();
            let t = new.remove(i);
            self.book.set_tables(sheet, new.clone());
            self.history.record(
              vec![Op::SetTables {
                sheet: loc.sheet,
                old,
                new,
              }],
              loc,
            );
            self.message = Some(format!("Table {} converted to a range", t.name));
          }
          None => self.message = Some("The cursor is not in a table".into()),
        }
      }
      Action::RefreshLinks => {
        let n = self.book.refresh_links();
        self.message = Some(format!("Reloaded {n} linked workbook(s)"));
      }
      Action::CalcOptions => {
        self.calc_dialog = Some(CalcDialog::new(self.book.calc));
        self.mode = Mode::Calc;
      }
      Action::TextToColumns => self.open_split(),
      Action::NewPivot => self.open_pivot_dialog(None),
      Action::EditPivot => match self.pivot_at_cursor() {
        Some(i) => self.open_pivot_dialog(Some(i)),
        None => self.message = Some("The cursor is not in a pivot table".into()),
      },
      Action::RefreshPivots => self.refresh_pivots(),
      Action::DeletePivot => match self.pivot_at_cursor() {
        Some(i) => {
          let loc = self.location();
          let mut ops = Vec::new();
          let sheet = self.active_sheet;
          let p = self.book.sheets[sheet].pivots[i].clone();
          self.clear_pivot_output(&mut ops, sheet, &p);
          let mut list = self.book.sheets[sheet].pivots.clone();
          list.remove(i);
          self.set_pivots(&mut ops, sheet, list);
          self.history.record(ops, loc);
          self.message = Some("Pivot table deleted".into());
        }
        None => self.message = Some("The cursor is not in a pivot table".into()),
      },
      Action::ToggleWrap => self.change_format(|cur, f| Format {
        wrap: Some(!cur.wrap.unwrap_or(false)),
        ..f
      }),
      Action::RowTaller | Action::RowShorter | Action::RowAuto => self.row_heights(a),
      // Removes cell-level formats only; range and sheet formats stay.
      Action::ClearFormat => self.change_format(|_, _| Format::default()),
      Action::BorderOutline
      | Action::BorderAll
      | Action::BorderBottom
      | Action::BorderTop
      | Action::BorderLeft
      | Action::BorderRight
      | Action::BorderNone => self.borders(a),
      Action::FormatDialog => self.open_format_dialog(),
      Action::SortAscending => self.sort(false),
      Action::SortDescending => self.sort(true),
      Action::SortDialog => self.open_sort_dialog(),
      Action::FreezePanes | Action::FreezeTopRow | Action::FreezeFirstColumn
        if self.split.is_some() =>
      {
        self.message = Some("Remove the split first (Sheet › Split/unsplit panes)".into());
      }
      Action::FreezePanes => {
        let frozen = self.book.sheets[self.active_sheet].freeze != CellAddr::default();
        if frozen {
          self.set_freeze(CellAddr::default());
        } else if self.cursor == CellAddr::default() {
          self.message = Some("Move the cursor below/right of the rows/columns to freeze".into());
        } else {
          self.set_freeze(self.cursor);
        }
      }
      Action::FreezeTopRow => self.set_freeze(CellAddr::new(0, 1)),
      Action::FreezeFirstColumn => self.set_freeze(CellAddr::new(1, 0)),
      Action::InsertRows => self.insert_delete(Axis::Row, true),
      Action::InsertCols => self.insert_delete(Axis::Col, true),
      Action::DeleteRows => self.insert_delete(Axis::Row, false),
      Action::DeleteCols => self.insert_delete(Axis::Col, false),
      Action::WidenColumn => self.change_col_widths(|app, col| Some(app.col_width(col) + 1)),
      Action::NarrowColumn => {
        self.change_col_widths(|app, col| Some(app.col_width(col).saturating_sub(1)))
      }
      Action::FitColumn => self.change_col_widths(|app, col| app.fitting_width(col)),
      Action::RangeManager => self.mode = Mode::Ranges { item: 0 },
      Action::ConditionalFormats => self.mode = Mode::Conditional { item: 0 },
      Action::NewConditionalRule => {
        let (lo, hi) = self.selection();
        self.rule_dialog = Some(RuleDialog::new(format!("{lo}:{hi}")));
        self.mode = Mode::Rule;
      }
      Action::NewChart => self.new_chart(),
      Action::SelectChart => {
        if let Some(i) = self.pick_chart() {
          self.select_chart(i);
        }
      }
      Action::EditChart => {
        if let Some(i) = self.pick_chart() {
          let c = self.book.sheets[self.active_sheet].charts[i].clone();
          self.chart_dialog = Some(ChartDialog::new(c, Some(i)));
          self.mode = Mode::ChartDialog;
          self.refresh_dialog_series();
        }
      }
      Action::DeleteChart => match self.book.chart_at(self.active_sheet, self.cursor) {
        Some(i) => self.delete_chart(i),
        None => self.message = Some("No chart at the cursor".into()),
      },
      Action::CopyChart => {
        if let Some(i) = self.pick_chart() {
          self.copy_chart(i);
        }
      }
      Action::PasteChart => self.paste_chart(),
      Action::DuplicateChart => {
        if let Some(i) = self.pick_chart() {
          self.duplicate_chart(i);
        }
      }
      Action::ExportChart => {
        if let Some(i) = self.pick_chart() {
          self.start_export_chart(i);
        }
      }
      Action::ExportData => {
        let (lo, hi) = self.selection();
        let selection = self.has_range().then(|| format!("{lo}:{hi}"));
        let path = self.export_suggestion(".csv");
        self.transfer_dialog = Some(TransferDialog::export(path, selection));
        self.mode = Mode::Transfer { export: true };
      }
      Action::Replace => {
        let sel = self.has_range().then(|| self.selection());
        self.replace_dialog = Some(ReplaceDialog::new(self.find_query.clone(), sel));
        self.mode = Mode::Replace;
      }
      Action::EditNote => {
        let note = self.book.sheets[self.active_sheet]
          .notes
          .get(&self.cursor)
          .cloned()
          .unwrap_or_default();
        self.start_prompt(PromptKind::Note, &note);
      }
      Action::DeleteNote => self.set_note(""),
      Action::Validation => {
        let sheet = self.active_sheet;
        let rules = &self.book.sheets[sheet].validation;
        let d = match rules.iter().position(|v| v.contains(self.cursor)) {
          Some(i) => ValidationDialog::edit(&rules[i], i),
          None => {
            let (lo, hi) = self.selection();
            ValidationDialog::new(format!("{lo}:{hi}"))
          }
        };
        self.validation_dialog = Some(d);
        self.mode = Mode::Validation;
      }
      Action::PickFromList => {
        let sheet = self.active_sheet;
        match self.book.validation_at(sheet, self.cursor).cloned() {
          Some(rule) if rule.kind == crate::validation::ValidationKind::List => {
            self.pick_items = self.book.validation_items(sheet, &rule);
            let current = self.book.value(sheet, self.cursor).display();
            let item = self
              .pick_items
              .iter()
              .position(|i| i.eq_ignore_ascii_case(&current))
              .unwrap_or(0);
            if self.pick_items.is_empty() {
              self.message = Some("The list is empty".into());
            } else {
              self.mode = Mode::Pick { item };
            }
          }
          _ => self.message = Some("This cell has no list of allowed values".into()),
        }
      }
      Action::AutoFilter => self.toggle_autofilter(),
      Action::FilterColumn => {
        let sheet = self.active_sheet;
        match self.book.sheets[sheet].filter.clone() {
          Some(f) if f.has_column(self.cursor.col) => {
            let col = self.cursor.col;
            let values = self.book.filter_values(sheet, &f, col);
            self.filter_dialog = Some(FilterDialog::new(col, values, f.columns.get(&col)));
            self.mode = Mode::Filter;
          }
          Some(_) => self.message = Some("The cursor is not in a column of the AutoFilter".into()),
          None => {
            let key = self.hint(Action::AutoFilter).unwrap_or_default();
            self.message = Some(format!("No AutoFilter on this sheet ({key} adds one)"));
          }
        }
      }
      Action::ClearFilters => {
        if let Some(mut f) = self.book.sheets[self.active_sheet].filter.clone()
          && !f.columns.is_empty()
        {
          f.columns.clear();
          self.change_filter(Some(f));
          self.message = Some("All rows shown".into());
        }
      }
      Action::HideRows | Action::HideCols | Action::Unhide | Action::UnhideAll => {
        self.hide(a);
      }
      Action::DefineName => self.open_name_dialog(None, false),
      Action::NameManager => self.mode = Mode::Names { item: 0 },
      Action::ImportData => {
        // Start in the workbook's folder.
        let dir = self
          .path
          .as_ref()
          .and_then(|p| p.parent())
          .filter(|p| !p.as_os_str().is_empty())
          .map_or(String::new(), |p| format!("{}/", p.display()));
        self.transfer_dialog = Some(TransferDialog::import(dir, self.cursor.to_string()));
        self.mode = Mode::Transfer { export: false };
      }
      // Actions of other modes cannot be bound in navigate mode (rejected by the keymap).
      _ => {}
    }
  }

  fn accept_prompt(&mut self, kind: PromptKind) {
    self.mode = Mode::Navigate;
    let text = self.prompt.as_string();
    if kind == PromptKind::Note {
      return self.set_note(text.trim());
    }
    if text.trim().is_empty() {
      return;
    }
    match kind {
      PromptKind::RenameSheet => return self.rename_sheet(text.trim()),
      PromptKind::GoTo => return self.go_to_target(text.trim()),
      PromptKind::Find => {
        self.find_query = text;
        return self.find(true, true);
      }
      PromptKind::Command => return self.run_command(text.trim()),
      PromptKind::ExportCsv { overwrite } => return self.export_csv(text.trim(), overwrite),
      PromptKind::PrintPdf { overwrite } => return self.print_pdf(text.trim(), overwrite),
      PromptKind::ExportChart { item, overwrite } => {
        return self.export_chart(item, text.trim(), overwrite);
      }
      _ => {}
    }
    let path = expand_path(text.trim());
    match kind {
      PromptKind::SaveAs { overwrite } => self.save_as(path, overwrite),
      PromptKind::RenameSheet
      | PromptKind::GoTo
      | PromptKind::Find
      | PromptKind::Command
      | PromptKind::Note
      | PromptKind::PrintPdf { .. }
      | PromptKind::ExportCsv { .. }
      | PromptKind::ExportChart { .. } => {}
      PromptKind::Open => {
        if let Err(e) = self.load_document(&path) {
          self.message = Some(format!("{e:#}"));
        }
      }
    }
  }

  /// Save under a new name. An existing file other than the workbook's own is replaced only
  /// after asking; the answer counts for the file that was asked about (`overwrite_ok`).
  fn save_as(&mut self, path: PathBuf, overwrite: bool) {
    let own = self.path.as_ref().is_some_and(|p| {
      *p == path || matches!((p.canonicalize(), path.canonicalize()), (Ok(a), Ok(b)) if a == b)
    });
    let agreed = overwrite && self.overwrite_ok.as_ref() == Some(&path);
    self.overwrite_ok = None;
    if path.exists() && !own && !agreed {
      let name = self.prompt.as_string();
      self.overwrite_ok = Some(path);
      self.start_prompt(PromptKind::SaveAs { overwrite: true }, &name);
      return;
    }
    self.path = Some(path);
    self.save();
  }

  fn start_prompt(&mut self, kind: PromptKind, initial: &str) {
    self.prompt.start(initial);
    self.mode = Mode::Prompt(kind);
  }

  /// Store the edit line in the cursor cell. A value its validation rule refuses (stop) is
  /// taken back and editing goes on (`false`); with a warning rule it is kept with a message.
  /// The autocomplete suggestion for the typed text (like the usual AutoComplete): the text
  /// values of the filled cells right above and below the cursor in its column (up to the
  /// first empty cell) that start with what was typed, case-insensitively; shown only when
  /// they all complete to the same text. Not for formulas, numbers or with the cursor
  /// inside the text.
  fn suggest(&mut self) {
    self.suggestion = None;
    let typed = self.edit.as_string();
    if !self.autocomplete
      || self.edit.cursor != self.edit.text.len()
      || typed.is_empty()
      || typed.starts_with(['=', '\''])
      || typed
        .chars()
        .all(|c| c.is_ascii_digit() || ".,-+%$ ".contains(c))
    {
      return;
    }
    let (sheet, cell) = (self.active_sheet, self.cursor);
    let low = typed.to_lowercase();
    let mut found: Option<String> = None;
    let mut ambiguous = false;
    let mut visit = |row: u32| -> bool {
      let a = CellAddr::new(cell.col, row);
      if self.book.raw(sheet, a).is_empty() {
        return false;
      }
      if let Value::Text(t) = self.book.value(sheet, a)
        && t.chars().count() > typed.chars().count()
        && t.to_lowercase().starts_with(&low)
      {
        match &found {
          Some(f) if f.to_lowercase() != t.to_lowercase() => ambiguous = true,
          Some(_) => {}
          None => found = Some(t.to_string()),
        }
      }
      true
    };
    let mut row = cell.row;
    while row > 0 && cell.row - row < 10_000 && visit(row - 1) {
      row -= 1;
    }
    let mut row = cell.row + 1;
    while row - cell.row < 10_000 && visit(row) {
      row += 1;
    }
    if ambiguous {
      return;
    }
    self.suggestion = found;
  }

  fn commit_edit(&mut self) -> bool {
    // The edited cell may be on another sheet than the one shown (pointing).
    self.return_home();
    let text = self.edit.as_string();
    let loc = self.location();
    let mut ops = Vec::new();
    let (sheet, cell) = (self.active_sheet, self.cursor);
    // Typing right below a table (or right of its header) makes it bigger.
    if !text.is_empty()
      && let Some(op) = self.grow_table(sheet, cell)
    {
      ops.push(op);
    }
    self.store_typed(&mut ops, sheet, cell, &text);
    if let Some(rule) = self.book.validation_at(sheet, cell).cloned()
      && !self.book.validation_ok(sheet, &rule, cell)
    {
      let why = format!("Not allowed here: {}", rule.describe());
      if rule.stop {
        for op in ops.iter().rev() {
          op.revert(&mut self.book);
        }
        self.message = Some(why);
        return false;
      }
      self.message = Some(format!("Warning: {why}"));
    }
    self.history.record(ops, loc);
    self.mode = Mode::Navigate;
    true
  }

  /// Store typed (or terminal-pasted) input in a cell. Numbers are stored canonically ('.'
  /// decimal point, no grouping, also before a `%`), dates in the configured style as ISO,
  /// currency as the plain number. A date, time, percentage or currency gets the matching
  /// number format when the cell has none yet (like common spreadsheets).
  fn store_typed(&mut self, ops: &mut Vec<Op>, sheet: usize, addr: CellAddr, text: &str) {
    let mut raw = text.to_string();
    if !text.starts_with(['=', '\'']) {
      let mut kind = None;
      if let Some(canonical) = self.numbers.canonicalize(text) {
        raw = canonical;
      } else if let Some(p) = text.trim().strip_suffix('%')
        && let Some(canonical) = self.numbers.canonicalize(p)
      {
        raw = format!("{canonical}%");
      } else if let Some(iso) = date::canonicalize(text, self.numbers.date) {
        raw = iso;
      } else if let Some(n) = self.numbers.parse_currency(text) {
        raw = n;
        kind = Some(NumberKind::Currency);
      }
      let kind = kind.or_else(|| date::parse_literal(&raw).map(|(_, k)| NumberKind::of_literal(k)));
      if let Some(kind) = kind
        && self.book.effective_format(sheet, addr).number.is_none()
      {
        let mut f = self.book.format(sheet, addr);
        f.number = Some(kind);
        self.set_format_op(ops, sheet, addr, f);
      }
    }
    self.set_cell_op(ops, sheet, addr, &raw);
    // A date, time or amount of money that does not fit widens its column (like common spreadsheets).
    let f = self.book.effective_format(sheet, addr);
    if matches!(
      f.number,
      Some(NumberKind::Date | NumberKind::Time | NumberKind::DateTime | NumberKind::Currency)
    ) {
      let need = display_value(self.book.value(sheet, addr), &f, &self.numbers)
        .chars()
        .count() as u16
        + 1;
      if need > self.book.col_width(sheet, addr.col) {
        let old = self.book.set_col_width(sheet, addr.col, Some(need));
        ops.push(Op::SetColWidth {
          sheet: self.book.sheets[sheet].id,
          col: addr.col,
          old,
          new: Some(need.clamp(MIN_COL_WIDTH, MAX_COL_WIDTH)),
        });
      }
    }
  }

  /// Selected range as (top-left, bottom-right).
  pub fn selection(&self) -> (CellAddr, CellAddr) {
    let a = self.anchor.unwrap_or(self.cursor);
    let c = self.cursor;
    (
      CellAddr::new(a.col.min(c.col), a.row.min(c.row)),
      CellAddr::new(a.col.max(c.col), a.row.max(c.row)),
    )
  }

  /// More than one cell selected.
  pub fn has_range(&self) -> bool {
    self.anchor.is_some_and(|a| a != self.cursor)
  }

  /// Whether a cell is in the range pointed at for the formula being edited.
  pub fn is_pointed(&self, addr: CellAddr) -> bool {
    self
      .point_valid()
      .then_some(self.point.as_ref())
      .flatten()
      .is_some_and(|p| {
        p.sheet == self.active_sheet
          && (p.lo.col..=p.hi.col).contains(&addr.col)
          && (p.lo.row..=p.hi.row).contains(&addr.row)
      })
  }

  /// The pointed reference is still the last thing in the edit line (nothing typed since).
  fn point_valid(&self) -> bool {
    self.mode == Mode::Edit
      && self
        .point
        .as_ref()
        .is_some_and(|p| p.text == self.edit.text && self.edit.cursor == p.start + p.len)
  }

  /// Whether a reference can go at the edit cursor of a formula: after `=`, `(`, `,`, an
  /// operator or `:`.
  fn can_point(&self) -> bool {
    let t = &self.edit.text;
    if t.first() != Some(&'=') {
      return false;
    }
    let before = t[..self.edit.cursor]
      .iter()
      .rev()
      .find(|c| !c.is_whitespace());
    matches!(
      before,
      Some('=' | '(' | ',' | ';' | '+' | '-' | '*' | '/' | '^' | '&' | '<' | '>' | ':' | '{')
    )
  }

  /// Put a reference to `a`..`b` (a merged area: all of it) into the formula at the edit
  /// cursor, replacing the reference pointed at before when nothing was typed since.
  fn point_at(&mut self, a: CellAddr, b: CellAddr) {
    let sheet = self.active_sheet;
    let mut lo = CellAddr::new(a.col.min(b.col), a.row.min(b.row));
    let mut hi = CellAddr::new(a.col.max(b.col), a.row.max(b.row));
    for c in [lo, hi] {
      if let Some((mlo, mhi)) = self.book.merge_at(sheet, c) {
        lo = CellAddr::new(lo.col.min(mlo.col), lo.row.min(mlo.row));
        hi = CellAddr::new(hi.col.max(mhi.col), hi.row.max(mhi.row));
      }
    }
    // On another sheet than the edited cell's, with the sheet's name.
    let prefix = match self.edit_home {
      Some(home) if home != sheet => format!(
        "{}!",
        crate::formula::quote_sheet_name(&self.book.sheets[sheet].name)
      ),
      _ => String::new(),
    };
    let text: Vec<char> = if lo == hi {
      format!("{prefix}{lo}")
    } else {
      format!("{prefix}{lo}:{hi}")
    }
    .chars()
    .collect();
    let start = match (self.point_valid(), &self.point) {
      (true, Some(p)) => {
        self.edit.text.drain(p.start..p.start + p.len);
        p.start
      }
      _ => self.edit.cursor,
    };
    let len = text.len();
    self.edit.text.splice(start..start, text);
    self.edit.cursor = start + len;
    self.suggestion = None;
    self.point = Some(Point {
      start,
      len,
      sheet,
      lo,
      hi,
      text: self.edit.text.clone(),
    });
  }

  /// The mouse in edit mode: in a formula where a reference can go, a click puts the
  /// clicked cell there and dragging makes it a range (a further click replaces it);
  /// otherwise a click confirms the entry and moves to the clicked cell.
  fn edit_mouse(&mut self, kind: MouseEventKind, x: u16, y: u16) {
    // A sheet tab: while writing a formula it shows that sheet for pointing at its cells
    // (references get its name); otherwise the entry is confirmed and the sheet switched.
    let tabs_y = self.sheet_tabs.borrow().0;
    if y == tabs_y && tabs_y > 0 {
      if kind != MouseEventKind::Down(MouseButton::Left) {
        return;
      }
      let hit = self
        .sheet_tabs
        .borrow()
        .1
        .iter()
        .find(|(_, x0, x1)| (*x0..*x1).contains(&x))
        .map(|t| t.0);
      let Some(i) = hit else { return };
      let n = self.book.sheets.len();
      let target = match i {
        usize::MAX => self.active_sheet.saturating_sub(1),
        i if i == usize::MAX - 1 => (self.active_sheet + 1).min(n - 1),
        i => i,
      };
      if self.edit.text.first() == Some(&'=') {
        if target != self.active_sheet {
          self.edit_home.get_or_insert(self.active_sheet);
          self.view_sheet(target);
        }
      } else if self.commit_edit() && target != self.active_sheet {
        self.switch_sheet(target);
      }
      return;
    }
    match kind {
      MouseEventKind::Down(MouseButton::Left) => {
        let Some((addr, _)) = self.hit(x, y) else {
          return;
        };
        if self.point_valid() || self.can_point() {
          self.point_at(addr, addr);
          self.drag = Some(Drag::Point { start: addr });
        } else if self.commit_edit() {
          self.anchor = None;
          self.cursor = addr;
          self.snap_cursor();
        }
      }
      MouseEventKind::Drag(MouseButton::Left) => {
        if let Some(Drag::Point { start }) = self.drag
          && let Some((addr, _)) = self.hit(x, y)
        {
          self.point_at(start, addr);
        }
      }
      MouseEventKind::Up(MouseButton::Left) => {
        if matches!(self.drag, Some(Drag::Point { .. })) {
          self.drag = None;
        }
      }
      _ => {}
    }
  }

  /// Show another sheet while a formula is edited (to point at its cells); the edit and
  /// the pointed reference stay. Back on the edited cell's sheet, nothing is pending.
  fn view_sheet(&mut self, index: usize) {
    let (text, cursor, point) = (self.edit.text.clone(), self.edit.cursor, self.point.clone());
    self.switch_sheet(index);
    self.mode = Mode::Edit;
    self.edit.text = text;
    self.edit.cursor = cursor;
    self.point = point;
    if self.edit_home == Some(index) {
      self.edit_home = None;
    }
  }

  /// Back to the sheet of the edited cell (after pointing at another sheet's cells).
  fn return_home(&mut self) {
    if let Some(home) = self.edit_home.take()
      && home != self.active_sheet
    {
      let mode = self.mode;
      self.switch_sheet(home);
      self.mode = mode;
    }
  }

  /// The sheet of the edited cell when another sheet is shown for pointing.
  pub fn edit_home(&self) -> Option<usize> {
    self.edit_home.filter(|_| self.mode == Mode::Edit)
  }

  /// The edited cell while another sheet is shown (kept in its sheet's saved view).
  pub fn edit_home_cell(&self) -> Option<CellAddr> {
    let home = self.edit_home()?;
    self.views.get(&self.book.sheets[home].id).map(|v| v.0)
  }

  pub fn is_selected(&self, addr: CellAddr) -> bool {
    let (lo, hi) = self.selection();
    (lo.col..=hi.col).contains(&addr.col) && (lo.row..=hi.row).contains(&addr.row)
  }

  fn selected_cells(&self) -> impl Iterator<Item = CellAddr> + use<> {
    let (lo, hi) = self.selection();
    (lo.row..=hi.row).flat_map(move |r| (lo.col..=hi.col).map(move |c| CellAddr::new(c, r)))
  }

  /// Clear the content of all selected cells as one undo step (formats are kept).
  fn clear_selection_contents(&mut self) {
    let loc = self.location();
    let id = loc.sheet;
    let mut addrs: Vec<CellAddr> = self.book.sheets[self.active_sheet]
      .cells
      .keys()
      .copied()
      .filter(|a| self.is_selected(*a))
      .collect();
    addrs.sort_by_key(|a| (a.row, a.col));
    let ops = addrs
      .into_iter()
      .map(|addr| {
        let old = self.book.set_cell(self.active_sheet, addr, "");
        Op::SetCell {
          sheet: id,
          addr,
          old,
          new: String::new(),
        }
      })
      .collect();
    self.history.record(ops, loc);
  }

  // ---- copy and paste

  fn copy(&mut self, cut: bool) {
    let (lo, hi) = self.selection();
    let sheet = self.active_sheet;
    let cells = self
      .selected_cells()
      .map(|a| ClipCell {
        raw: self.book.raw(sheet, a).to_string(),
        format: self.book.effective_format(sheet, a),
      })
      .collect();
    self.clipboard = Some(Clipboard {
      origin: lo,
      width: hi.col - lo.col + 1,
      height: hi.row - lo.row + 1,
      cells,
      cut: cut.then(|| self.active_id()),
    });
    if self.system_clipboard {
      // As displayed (formatted values), like common spreadsheets.
      let rows: Vec<Vec<String>> = (lo.row..=hi.row)
        .map(|r| {
          (lo.col..=hi.col)
            .map(|c| {
              let a = CellAddr::new(c, r);
              let f = self.book.display_format(sheet, a);
              display_value(self.book.value(sheet, a), &f, &self.numbers)
            })
            .collect()
        })
        .collect();
      self
        .outbox
        .push(clipboard::osc52(&clipboard::to_tsv(&rows)));
    }
    let what = if cut { "Cut" } else { "Copied" };
    let range = if lo == hi {
      lo.to_string()
    } else {
      format!("{lo}:{hi}")
    };
    self.message = Some(format!("{what} {range}"));
  }

  /// Paste at the selection as one undo step. A single copied cell fills the whole selection;
  /// otherwise the block goes to the selection's top-left corner. After a cut the block is
  /// moved instead (`move_block`).
  fn paste(&mut self, kind: PasteKind) {
    let Some(clip) = self.clipboard.clone() else {
      self.message = Some("Clipboard is empty".into());
      return;
    };
    if let Some(src_id) = clip.cut {
      if !self.check_room(self.selection().0, clip.width, clip.height) {
        return;
      }
      self.clipboard = None;
      self.move_block(&clip, src_id, kind);
      return;
    }
    let loc = self.location();
    let sheet = self.active_sheet;
    let (lo, hi) = self.selection();
    let (w, h) = if clip.width == 1 && clip.height == 1 {
      (hi.col - lo.col + 1, hi.row - lo.row + 1)
    } else {
      (clip.width, clip.height)
    };
    if !self.check_room(lo, w, h) {
      return;
    }
    let content = kind != PasteKind::Format;
    let format = kind != PasteKind::Content;
    let mut ops = Vec::new();
    for r in 0..h {
      for c in 0..w {
        let addr = CellAddr::new(lo.col + c, lo.row + r);
        let cell = &clip.cells[((r % clip.height) * clip.width + c % clip.width) as usize];
        if content {
          let source = CellAddr::new(
            clip.origin.col + c % clip.width,
            clip.origin.row + r % clip.height,
          );
          let new = match cell.raw.strip_prefix('=') {
            Some(f) => {
              let dc = addr.col as i64 - source.col as i64;
              let dr = addr.row as i64 - source.row as i64;
              format!("={}", shift_references(f, dc, dr))
            }
            None => cell.raw.clone(),
          };
          self.set_cell_op(&mut ops, sheet, addr, &new);
        }
        if format {
          let new = cell.format;
          self.set_visible_format_op(&mut ops, sheet, addr, new);
        }
      }
    }
    self.history.record(ops, loc);
    self.select_pasted(lo, w, h);
  }

  /// Text pasted by the terminal (bracketed paste, e.g. `Ctrl+Shift+V`): typed into the edit
  /// line or a prompt; in Navigate mode tab-separated text fills cells from the cursor on, as
  /// one undo step, read like typed input (numbers with the configured separators).
  pub fn paste_text(&mut self, text: &str) {
    self.message = None;
    match self.mode {
      Mode::Edit | Mode::Prompt(_) => {
        let line = if self.mode == Mode::Edit {
          &mut self.edit
        } else {
          &mut self.prompt
        };
        // A copied cell ends with a line end; inner line ends and tabs become spaces.
        let text = text.trim_end_matches(['\r', '\n']);
        for c in text.chars().map(|c| if c.is_control() { ' ' } else { c }) {
          line.insert(c);
        }
      }
      Mode::Navigate => {
        let rows = clipboard::parse_tsv(text);
        if rows.is_empty() {
          return;
        }
        let loc = self.location();
        let sheet = self.active_sheet;
        let lo = self.selection().0;
        let mut ops = Vec::new();
        let width = rows.iter().map(Vec::len).max().unwrap_or(1) as u32;
        if !self.check_room(lo, width, rows.len() as u32) {
          return;
        }
        for (r, row) in rows.iter().enumerate() {
          for (c, field) in row.iter().enumerate() {
            let addr = CellAddr::new(lo.col + c as u32, lo.row + r as u32);
            self.store_typed(&mut ops, sheet, addr, field);
          }
        }
        self.history.record(ops, loc);
        self.select_pasted(lo, width, rows.len() as u32);
      }
      Mode::Help => {
        if let Some(v) = self.help_view.as_mut() {
          text
            .trim()
            .chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .for_each(|c| v.query.push(c));
          self.help_view = self.help_view.take().map(|v| HelpView::new(&v.query));
        }
      }
      _ => {}
    }
  }

  /// Whether a block fits on the sheet from `lo` on; says so when it does not.
  fn check_room(&mut self, lo: CellAddr, w: u32, h: u32) -> bool {
    let ok = lo.has_room(w, h);
    if !ok {
      self.message = Some(no_room(lo, w, h));
    }
    ok
  }

  /// Select a pasted block.
  fn select_pasted(&mut self, lo: CellAddr, w: u32, h: u32) {
    self.cursor = lo;
    self.anchor = (w > 1 || h > 1).then(|| CellAddr::new(lo.col + w - 1, lo.row + h - 1));
  }

  /// Set a cell and record the op if it changed.
  fn set_cell_op(&mut self, ops: &mut Vec<Op>, sheet: usize, addr: CellAddr, new: &str) {
    let old = self.book.set_cell(sheet, addr, new);
    if old != new {
      ops.push(Op::SetCell {
        sheet: self.book.sheets[sheet].id,
        addr,
        old,
        new: new.to_string(),
      });
    }
  }

  /// Give a cell the look of `visible` (an effective format) with a cell-level format, leaving
  /// out what it inherits anyway; record the op if it changed.
  fn set_visible_format_op(
    &mut self,
    ops: &mut Vec<Op>,
    sheet: usize,
    addr: CellAddr,
    visible: Format,
  ) {
    let inherited = self.book.inherited_format(sheet, addr);
    self.set_format_op(ops, sheet, addr, visible.without_inherited(&inherited));
  }

  fn set_format_op(&mut self, ops: &mut Vec<Op>, sheet: usize, addr: CellAddr, new: Format) {
    let old = self.book.set_format(sheet, addr, new);
    if old != new {
      ops.push(Op::SetFormat {
        sheet: self.book.sheets[sheet].id,
        addr,
        old,
        new,
      });
    }
  }

  /// Move a cut block to the cursor like common spreadsheets, as one undo step: references in all formulas
  /// that point into the block follow it (also to another sheet), references to the cells it
  /// is pasted over become `#REF!`, range formats completely inside the block move with it.
  /// `PasteKind::Content` moves only content, `PasteKind::Format` only formats.
  fn move_block(&mut self, clip: &Clipboard, src_id: SheetId, kind: PasteKind) {
    let Some(src) = self.book.index_of(src_id) else {
      self.message = Some("The sheet of the cut cells no longer exists".into());
      return;
    };
    let loc = self.location();
    let dst = self.active_sheet;
    let to_lo = self.selection().0;
    let (w, h) = (clip.width, clip.height);
    let from_lo = clip.origin;
    if src == dst && to_lo == from_lo {
      return;
    }
    let from_name = self.book.sheets[src].name.clone();
    let to_name = self.book.sheets[dst].name.clone();
    let mv = BlockMove {
      from_sheet: &from_name,
      from_lo,
      from_hi: CellAddr::new(from_lo.col + w - 1, from_lo.row + h - 1),
      to_sheet: &to_name,
      to_lo,
    };
    let content = kind != PasteKind::Format;
    let format = kind != PasteKind::Content;
    // The block as it is now (it may have changed since the cut).
    let cells: Vec<(CellAddr, String, Format)> = (0..h)
      .flat_map(|r| (0..w).map(move |c| CellAddr::new(from_lo.col + c, from_lo.row + r)))
      .map(|a| {
        let raw = self.book.raw(src, a).to_string();
        (a, raw, self.book.effective_format(src, a))
      })
      .collect();
    let mut ops = Vec::new();
    if format {
      self.move_block_formats(&mut ops, &mv, src, dst);
    }

    if content {
      // Named ranges inside the block follow it.
      self.rewrite_names(&mut ops, |n| {
        let inside = n.sheet.eq_ignore_ascii_case(&from_name)
          && n.lo.col >= from_lo.col
          && n.lo.row >= from_lo.row
          && n.hi.col <= mv.from_hi.col
          && n.hi.row <= mv.from_hi.row;
        inside.then(|| crate::workbook::NamedRange {
          sheet: to_name.clone(),
          lo: mv.moved(n.lo),
          hi: mv.moved(n.hi),
          ..n.clone()
        })
      });
      // Charts whose data range lies inside the block follow it, like references.
      let (from_hi, from_id) = (mv.from_hi, self.book.sheets[src].id);
      let dst_id = self.book.sheets[dst].id;
      self.rewrite_charts(&mut ops, |sheet, c| {
        let data_on_src = match c.data_sheet.as_deref() {
          None => sheet.id == from_id,
          Some(n) => n.eq_ignore_ascii_case(&from_name),
        };
        let inside = c.lo.col >= from_lo.col
          && c.lo.row >= from_lo.row
          && c.hi.col <= from_hi.col
          && c.hi.row <= from_hi.row;
        (data_on_src && inside).then(|| {
          Some(Chart {
            lo: mv.moved(c.lo),
            hi: mv.moved(c.hi),
            data_sheet: (sheet.id != dst_id).then(|| to_name.clone()),
            ..c.clone()
          })
        })
      });
      // Formulas outside the block and outside the area pasted over (and in rules not in
      // the block, see `move_block_formats`).
      ops.extend(self.rewrite_formulas(|sheet, addr, f| {
        if mv.in_source(&sheet.name, addr) || mv.in_target(&sheet.name, addr) {
          f.to_string()
        } else {
          move_references(f, &sheet.name, &sheet.name, &mv)
        }
      }));
    }
    for (addr, ..) in &cells {
      if content {
        self.set_cell_op(&mut ops, src, *addr, "");
      }
      if format {
        self.set_format_op(&mut ops, src, *addr, Format::default());
      }
    }
    for (addr, raw, visible) in cells {
      let target = mv.moved(addr);
      if content {
        let new = match raw.strip_prefix('=') {
          Some(f) => format!("={}", move_references(f, &from_name, &to_name, &mv)),
          None => raw,
        };
        self.set_cell_op(&mut ops, dst, target, &new);
      }
      if format {
        self.set_visible_format_op(&mut ops, dst, target, visible);
      }
    }
    self.history.record(ops, loc);
    self.select_pasted(to_lo, w, h);
  }

  /// Range formats and conditional rules of a moved block (cut + paste) go with its cells:
  /// each is split at the block's border, the part inside moves (range formats at the end of
  /// the target's list, rules at the top of it), the rest stays. Rules lose the area pasted
  /// over, like common spreadsheets. Rule formulas of moved parts follow the block like the formulas in it.
  fn move_block_formats(&mut self, ops: &mut Vec<Op>, mv: &BlockMove, src: usize, dst: usize) {
    let block = (mv.from_lo, mv.from_hi);
    let target = (mv.to_lo, mv.moved(mv.from_hi));
    // Range formats.
    let mut staying = Vec::new();
    let mut moving = Vec::new();
    for r in &self.book.sheets[src].ranges {
      let (inside, rest) = split_rect((r.lo, r.hi), block);
      staying.extend(
        rest
          .into_iter()
          .map(|(lo, hi)| RangeFormat::new(lo, hi, r.format)),
      );
      if let Some((lo, hi)) = inside {
        moving.push(RangeFormat::new(mv.moved(lo), mv.moved(hi), r.format));
      }
    }
    if !moving.is_empty() {
      self.change_ranges_of(ops, src, staying);
      let mut ranges = self.book.sheets[dst].ranges.clone();
      ranges.extend(moving);
      self.change_ranges_of(ops, dst, ranges);
    }
    // Conditional rules.
    let mut staying = Vec::new();
    let mut moving = Vec::new();
    for c in &self.book.sheets[src].conditional {
      let (inside, rest) = split_rect((c.lo, c.hi), block);
      staying.extend(rest.into_iter().map(|(lo, hi)| c.piece(lo, hi)));
      if let Some((lo, hi)) = inside {
        let p = c.piece(lo, hi);
        let values = p.values.clone().map(|v| {
          let moved = |f: &str| move_references(f, mv.from_sheet, mv.to_sheet, mv);
          match v.strip_prefix('=') {
            Some(f) => format!("={}", moved(f)),
            None if c.kind == RuleKind::Formula => moved(&v),
            None => v,
          }
        });
        moving.push(p.with_values(values).with_rect(mv.moved(lo), mv.moved(hi)));
      }
    }
    let others = if src == dst {
      staying
    } else {
      self.change_conditional_of(ops, src, staying);
      self.book.sheets[dst].conditional.clone()
    };
    let rest = others.iter().flat_map(|c| {
      let (_, rest) = split_rect((c.lo, c.hi), target);
      rest.into_iter().map(|(lo, hi)| c.piece(lo, hi))
    });
    let rules = moving.into_iter().chain(rest).collect();
    self.change_conditional_of(ops, dst, rules);
  }

  /// Replace a sheet's conditional rules, recording the op.
  fn change_conditional_of(&mut self, ops: &mut Vec<Op>, sheet: usize, rules: Vec<CondFormat>) {
    let old = self.book.set_conditional(sheet, rules.clone());
    if old != rules {
      ops.push(Op::SetConditional {
        sheet: self.book.sheets[sheet].id,
        old,
        new: rules,
      });
    }
  }

  /// Replace a sheet's range formats, recording the op.
  fn change_ranges_of(&mut self, ops: &mut Vec<Op>, sheet: usize, ranges: Vec<RangeFormat>) {
    let old = self.book.set_ranges(sheet, ranges.clone());
    if old != ranges {
      ops.push(Op::SetRanges {
        sheet: self.book.sheets[sheet].id,
        old,
        new: ranges,
      });
    }
  }

  // ---- merged cells

  /// The cursor stands on the top-left cell of a merged area, never inside it.
  pub fn snap_cursor(&mut self) {
    if let Some((lo, _)) = self.book.merge_at(self.active_sheet, self.cursor) {
      self.cursor = lo;
    }
  }

  /// Merge the selection into one cell (only the top-left value stays, like common spreadsheets); with
  /// `center` its text is centered. Merged areas inside the selection are replaced, partly
  /// overlapping ones refused. One undo step.
  fn merge(&mut self, center: bool) {
    let sheet = self.active_sheet;
    let (lo, hi) = self.selection();
    if lo == hi {
      self.message = Some("Select the cells to merge".into());
      return;
    }
    let inside = |(a, b): &(CellAddr, CellAddr)| {
      a.col >= lo.col && a.row >= lo.row && b.col <= hi.col && b.row <= hi.row
    };
    let overlaps = |(a, b): &(CellAddr, CellAddr)| {
      a.col <= hi.col && b.col >= lo.col && a.row <= hi.row && b.row >= lo.row
    };
    if let Some((a, b)) = self.book.sheets[sheet]
      .merges
      .iter()
      .find(|m| overlaps(m) && !inside(m))
    {
      self.message = Some(format!("The selection overlaps the merged cells {a}:{b}"));
      return;
    }
    let loc = self.location();
    let mut ops = Vec::new();
    let mut dropped = 0;
    for row in lo.row..=hi.row {
      for col in lo.col..=hi.col {
        let a = CellAddr::new(col, row);
        if a != lo && !self.book.raw(sheet, a).is_empty() {
          dropped += 1;
          self.set_cell_op(&mut ops, sheet, a, "");
        }
      }
    }
    let mut merges: Vec<(CellAddr, CellAddr)> = self.book.sheets[sheet]
      .merges
      .iter()
      .filter(|m| !inside(m))
      .copied()
      .collect();
    merges.push((lo, hi));
    let old = std::mem::replace(&mut self.book.sheets[sheet].merges, merges.clone());
    ops.push(Op::SetMerges {
      sheet: loc.sheet,
      old,
      new: merges,
    });
    if center {
      let f = Format {
        align: Some(crate::format::Align::Center),
        ..self.book.format(sheet, lo)
      };
      let f = f.without_inherited(&self.book.inherited_format(sheet, lo));
      self.set_format_op(&mut ops, sheet, lo, f);
    }
    self.history.record(ops, loc);
    self.anchor = None;
    self.cursor = lo;
    self.message = Some(if dropped > 0 {
      format!("Merged {lo}:{hi}; kept the top-left value ({dropped} other value(s) removed)")
    } else {
      format!("Merged {lo}:{hi}")
    });
  }

  /// Unmerge the merged areas in the selection (or at the cursor); one undo step.
  fn unmerge(&mut self) {
    let sheet = self.active_sheet;
    let (lo, hi) = self.selection();
    let old = self.book.sheets[sheet].merges.clone();
    let new: Vec<(CellAddr, CellAddr)> = old
      .iter()
      .filter(|(a, b)| !(a.col <= hi.col && b.col >= lo.col && a.row <= hi.row && b.row >= lo.row))
      .copied()
      .collect();
    if new.len() == old.len() {
      self.message = Some("No merged cells here".into());
      return;
    }
    let loc = self.location();
    self.book.sheets[sheet].merges = new.clone();
    self.history.record(
      vec![Op::SetMerges {
        sheet: loc.sheet,
        old,
        new,
      }],
      loc,
    );
    self.message = Some("Cells unmerged".into());
  }

  // ---- autosave

  /// The recovery file of a document: `<config dir>/autosave/<stem>-<hash of the absolute
  /// path>.sheet.yaml`, or `untitled-<process id>.sheet.yaml` without a file name.
  fn recovery_path(&self, path: Option<&Path>) -> Option<PathBuf> {
    let dir = self.config_dir.as_ref()?.join("autosave");
    Some(match path {
      Some(p) => {
        let abs = std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf());
        // FNV-1a: stable across runs and Rust versions.
        let hash = abs
          .to_string_lossy()
          .bytes()
          .fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
          });
        let name = p.file_name().map(|n| n.to_string_lossy().to_string());
        let stem = name
          .as_deref()
          .and_then(|n| n.split('.').next())
          .filter(|s| !s.is_empty())
          .unwrap_or("workbook");
        dir.join(format!("{stem}-{hash:016x}.sheet.yaml"))
      }
      None => dir.join(format!("untitled-{}.sheet.yaml", std::process::id())),
    })
  }

  /// Called before every wait for input: schedule an autosave after unsaved changes, write
  /// it when due.
  pub fn tick(&mut self) {
    let Some(every) = self.autosave_every else {
      self.autosave_due = None;
      return;
    };
    let version = self.history.version();
    if !self.is_modified() || self.autosaved == Some(version) {
      self.autosave_due = None;
      return;
    }
    let now = Instant::now();
    match self.autosave_due {
      None => self.autosave_due = Some(now + every),
      Some(t) if t <= now => self.autosave_now(),
      Some(_) => {}
    }
  }

  /// Write the workbook into its recovery file (never over the workbook itself).
  pub fn autosave_now(&mut self) {
    self.autosave_due = None;
    self.autosaved = Some(self.history.version());
    let Some(target) = self.recovery_path(self.path.as_deref()) else {
      return;
    };
    let of = self
      .path
      .as_ref()
      .map_or("(untitled)".to_string(), |p| p.display().to_string());
    let result = file::to_yaml(&self.book).and_then(|yaml| {
      if let Some(dir) = target.parent() {
        std::fs::create_dir_all(dir)?;
        // The workbook may be private: only the user may read the copies.
        #[cfg(unix)]
        {
          use std::os::unix::fs::PermissionsExt;
          std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
        }
      }
      file::write_bytes_atomic(
        &target,
        format!("# calcrs autosave of {of}\n{yaml}").as_bytes(),
      )
    });
    match result {
      Ok(()) => {
        if let Some(old) = self.recovery_file.replace(target.clone())
          && old != target
        {
          let _ = std::fs::remove_file(old);
        }
      }
      Err(e) => self.message = Some(format!("Autosave failed: {e:#}")),
    }
  }

  /// Remove the recovery file of this document (saved, discarded or closed).
  fn drop_recovery(&mut self) {
    if let Some(f) = self.recovery_file.take() {
      let _ = std::fs::remove_file(f);
    }
    self.autosave_due = None;
    self.autosaved = None;
  }

  /// A recovery file left for this document by a session that ended without saving: for a
  /// file, its recovery file when newer than the file; without one, the newest untitled
  /// one of a process that no longer runs.
  fn find_recovery(&self) -> Option<PathBuf> {
    match &self.path {
      Some(p) => {
        let r = self.recovery_path(Some(p))?;
        let saved = r.metadata().and_then(|m| m.modified()).ok()?;
        match p.metadata().and_then(|m| m.modified()) {
          Ok(file) if file > saved => None,
          _ => (Some(&r) != self.recovery_file.as_ref()).then_some(r),
        }
      }
      None => {
        let dir = self.config_dir.as_ref()?.join("autosave");
        std::fs::read_dir(dir)
          .ok()?
          .flatten()
          .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            let pid: u32 = name
              .strip_prefix("untitled-")?
              .strip_suffix(".sheet.yaml")?
              .parse()
              .ok()?;
            let alive = pid == std::process::id() || Path::new(&format!("/proc/{pid}")).exists();
            (!alive)
              .then(|| Some((e.metadata().ok()?.modified().ok()?, e.path())))
              .flatten()
          })
          .max()
          .map(|(_, p)| p)
      }
    }
  }

  /// Say when autosaved changes of this document are waiting (after a crash).
  pub fn check_recovery(&mut self) {
    if let Some(r) = self.find_recovery() {
      let when = r
        .metadata()
        .and_then(|m| m.modified())
        .map(|t| {
          chrono::DateTime::<chrono::Local>::from(t)
            .format("%Y-%m-%d %H:%M")
            .to_string()
        })
        .unwrap_or_default();
      self.message = Some(format!(
        "Unsaved changes from {when} were autosaved: File › Recover autosave ({})",
        self.hint(Action::RecoverAutosave).unwrap_or_default()
      ));
    }
  }

  /// Open the autosaved version of this document in its place (still unsaved).
  fn recover_autosave(&mut self) {
    if self.is_modified() {
      self.message = Some("Save or discard the current changes first".into());
      return;
    }
    let Some(r) = self.find_recovery() else {
      self.message = Some("No autosaved changes found".into());
      return;
    };
    let loaded = std::fs::read_to_string(&r)
      .map_err(anyhow::Error::from)
      .and_then(|t| file::from_yaml(&t));
    match loaded {
      Ok(mut book) => {
        let path = self.path.clone();
        book.base_dir = path
          .as_deref()
          .and_then(Path::parent)
          .map(Path::to_path_buf);
        book.refresh_links();
        self.set_document(book, path.clone());
        self.history.mark_unsaved();
        if path.is_none() {
          // Another session's untitled file: from now on this session autosaves its own.
          let _ = std::fs::remove_file(&r);
        } else {
          self.recovery_file = Some(r);
        }
        self.message = Some("Recovered the autosaved changes; save to keep them".into());
      }
      Err(e) => self.message = Some(format!("Cannot recover: {e:#}")),
    }
  }

  // ---- format painter

  /// Whether the format painter waits for its target.
  pub fn painting(&self) -> bool {
    self.painter.is_some() && self.mode == Mode::Navigate
  }

  /// Take the selection's formats (as shown: cell, range and sheet levels) for the format
  /// painter.
  fn take_painter(&mut self) {
    let (lo, hi) = self.selection();
    let sheet = self.active_sheet;
    let cells = self
      .selected_cells()
      .map(|a| ClipCell {
        raw: String::new(),
        format: self.book.effective_format(sheet, a),
      })
      .collect();
    self.painter = Some(Clipboard {
      origin: lo,
      width: hi.col - lo.col + 1,
      height: hi.row - lo.row + 1,
      cells,
      cut: None,
    });
    self.anchor = None;
    self.message = Some(format!(
      "Format painter: select the target ({} applies, {} cancels)",
      self.hint(Action::EditCell).unwrap_or_default(),
      self.hint(Action::ClearSelection).unwrap_or_default()
    ));
  }

  /// Apply the format painter to the selection (or the cursor cell) as one undo step: the
  /// taken block from its top-left, repeated over a larger selection (like common spreadsheets).
  fn apply_painter(&mut self) {
    let Some(p) = self.painter.take() else { return };
    let loc = self.location();
    let sheet = self.active_sheet;
    let (lo, hi) = self.selection();
    let sel = (hi.col - lo.col + 1, hi.row - lo.row + 1);
    let (w, h) = if sel == (1, 1) {
      (p.width, p.height)
    } else {
      sel
    };
    if !self.check_room(lo, w, h) {
      return;
    }
    let mut ops = Vec::new();
    for r in 0..h {
      for c in 0..w {
        let cell = &p.cells[((r % p.height) * p.width + c % p.width) as usize];
        let addr = CellAddr::new(lo.col + c, lo.row + r);
        self.set_visible_format_op(&mut ops, sheet, addr, cell.format);
      }
    }
    self.history.record(ops, loc);
    self.select_pasted(lo, w, h);
    self.message = Some("Formats painted".into());
  }

  // ---- split panes

  /// Split the window at the cursor (above and left of it, like common spreadsheets; in the first shown
  /// row only left/right, in the first shown column only top/bottom, at the top-left in
  /// the middle both), or remove the split.
  fn toggle_split(&mut self) {
    if self.split.take().is_some() {
      self.message = Some("Split removed".into());
      return;
    }
    if self.book.sheets[self.active_sheet].freeze != CellAddr::default() {
      self.message =
        Some("Unfreeze the panes first (split and frozen panes exclude each other)".into());
      return;
    }
    let area = self.table_area;
    let l = &self.table_layout;
    let y = l
      .rows
      .iter()
      .find(|(r, _)| *r == self.cursor.row)
      .map(|(_, y)| *y);
    let x = l
      .cols
      .iter()
      .find(|(c, _, _)| *c == self.cursor.col)
      .map(|(_, x, _)| *x);
    let first_row = l.rows.first().map(|(r, _)| *r);
    let first_col = l.cols.first().map(|(c, _, _)| *c);
    let mut top = y
      .filter(|_| Some(self.cursor.row) != first_row)
      .map(|y| y - area.y);
    let mut left = x
      .filter(|_| Some(self.cursor.col) != first_col)
      .map(|x| x - area.x);
    let mut cursor_row = self.cursor.row;
    let mut cursor_col = self.cursor.col;
    if top.is_none() && left.is_none() {
      // At the view's top-left: split in the middle.
      top = Some(area.height / 2);
      left = Some(area.width / 2);
      cursor_row = l
        .rows
        .iter()
        .find(|(_, y)| *y > area.y + area.height / 2)
        .map_or(self.scroll.row, |(r, _)| *r);
      cursor_col = l
        .cols
        .iter()
        .find(|(_, x, _)| *x >= area.x + area.width / 2 + self.row_hdr_width)
        .map_or(self.scroll.col, |(c, _, _)| *c);
    }
    let top = top.filter(|t| *t >= 2 && *t + 2 <= area.height);
    let left = left.filter(|w| *w > self.row_hdr_width && *w + self.row_hdr_width < area.width);
    if top.is_none() && left.is_none() {
      self.message = Some("The window is too small to split".into());
      return;
    }
    let active = (usize::from(top.is_some()), usize::from(left.is_some()));
    let rows = [
      self.scroll.row,
      if top.is_some() {
        cursor_row
      } else {
        self.scroll.row
      },
    ];
    let cols = [
      self.scroll.col,
      if left.is_some() {
        cursor_col
      } else {
        self.scroll.col
      },
    ];
    self.split = Some(Split {
      top,
      left,
      active,
      rows,
      cols,
      cursors: Default::default(),
    });
    self.scroll = CellAddr::new(cols[active.1], rows[active.0]);
    if (cursor_col, cursor_row) != (self.cursor.col, self.cursor.row) {
      self.cursor = CellAddr::new(cursor_col, cursor_row);
      self.anchor = None;
    }
    self.message = Some(format!(
      "Split; {} switches panes",
      self.hint(Action::NextPane).unwrap_or_default()
    ));
  }

  /// Make `pane` the active one: the current pane keeps its cursor and scroll, the new one
  /// gets its own back (or its top-left cell).
  fn activate_pane(&mut self, pane: (usize, usize)) {
    let Some(mut s) = self.split else { return };
    let (r, c) = s.active;
    s.rows[r] = self.scroll.row;
    s.cols[c] = self.scroll.col;
    s.cursors[r][c] = Some(self.cursor);
    s.active = pane;
    self.scroll = CellAddr::new(s.cols[pane.1], s.rows[pane.0]);
    self.cursor = s.cursors[pane.0][pane.1].unwrap_or(self.scroll);
    self.anchor = None;
    self.split = Some(s);
  }

  /// F6 / Shift+F6: the next / previous pane.
  fn cycle_pane(&mut self, step: isize) {
    let Some(s) = self.split else {
      self.message = Some("The window is not split".into());
      return;
    };
    let panes = s.panes();
    let i = panes.iter().position(|p| *p == s.active).unwrap_or(0);
    let next = panes[(i as isize + step).rem_euclid(panes.len() as isize) as usize];
    self.activate_pane(next);
  }

  // ---- outline groups

  /// Replace a sheet's groups as one undo step.
  fn set_groups(&mut self, rows: Vec<crate::workbook::Group>, cols: Vec<crate::workbook::Group>) {
    let loc = self.location();
    let s = &mut self.book.sheets[self.active_sheet];
    let old = (s.row_groups.clone(), s.col_groups.clone());
    s.row_groups = rows.clone();
    s.col_groups = cols.clone();
    self.history.record(
      vec![Op::SetGroups {
        sheet: loc.sheet,
        old,
        new: (rows, cols),
      }],
      loc,
    );
  }

  /// Group the selection's rows (or columns): nested in or apart from other groups, at most
  /// 7 levels.
  fn group(&mut self, rows: bool) {
    let (lo, hi) = self.selection();
    let (a, b) = if rows {
      (lo.row, hi.row)
    } else {
      (lo.col, hi.col)
    };
    let s = &self.book.sheets[self.active_sheet];
    let list = if rows { &s.row_groups } else { &s.col_groups };
    if list.iter().any(|g| g.lo == a && g.hi == b) {
      self.message = Some("Already grouped".into());
      return;
    }
    let partly = list
      .iter()
      .any(|g| g.lo <= b && g.hi >= a && !(g.lo <= a && g.hi >= b) && !(a <= g.lo && b >= g.hi));
    if partly {
      self.message = Some("A group must lie inside another group or apart from it".into());
      return;
    }
    if (a..=b).any(|i| list.iter().filter(|g| g.contains(i)).count() >= 7) {
      self.message = Some("At most 7 levels of groups".into());
      return;
    }
    let (mut rg, mut cg) = (s.row_groups.clone(), s.col_groups.clone());
    let g = crate::workbook::Group {
      lo: a,
      hi: b,
      collapsed: false,
    };
    if rows {
      rg.push(g)
    } else {
      cg.push(g)
    }
    self.set_groups(rg, cg);
    let what = if rows {
      format!("rows {}-{}", a + 1, b + 1)
    } else {
      format!("columns {}-{}", col_to_letters(a), col_to_letters(b))
    };
    self.message = Some(format!("Grouped {what}"));
  }

  /// Remove the innermost group of rows (columns) at the cursor.
  fn ungroup(&mut self, rows: bool) {
    let i = if rows {
      self.cursor.row
    } else {
      self.cursor.col
    };
    let s = &self.book.sheets[self.active_sheet];
    let (mut rg, mut cg) = (s.row_groups.clone(), s.col_groups.clone());
    let list = if rows { &mut rg } else { &mut cg };
    let Some(k) = (0..list.len())
      .filter(|k| list[*k].contains(i))
      .min_by_key(|k| list[*k].hi - list[*k].lo)
    else {
      self.message = Some("No group here".into());
      return;
    };
    list.remove(k);
    self.set_groups(rg, cg);
    self.message = Some("Ungrouped".into());
  }

  /// Collapse the innermost expanded group around the cursor (rows first, then columns);
  /// the cursor goes to the row (column) after it.
  fn collapse_group(&mut self) {
    let s = &self.book.sheets[self.active_sheet];
    let (mut rg, mut cg) = (s.row_groups.clone(), s.col_groups.clone());
    let pick = |list: &[crate::workbook::Group], i: u32| {
      (0..list.len())
        .filter(|k| !list[*k].collapsed && list[*k].contains(i))
        .min_by_key(|k| list[*k].hi - list[*k].lo)
    };
    if let Some(k) = pick(&rg, self.cursor.row) {
      rg[k].collapsed = true;
      let next = rg[k].hi + 1;
      self.set_groups(rg, cg);
      self.anchor = None;
      self.cursor.row = next;
    } else if let Some(k) = pick(&cg, self.cursor.col) {
      cg[k].collapsed = true;
      let next = cg[k].hi + 1;
      self.set_groups(rg, cg);
      self.anchor = None;
      self.cursor.col = next;
    } else {
      self.message = Some("No group at the cursor".into());
    }
  }

  /// Expand the collapsed groups ending right before row (column) `i`; false if none.
  fn expand_before(&mut self, rows: bool, i: u32) -> bool {
    let s = &self.book.sheets[self.active_sheet];
    let (mut rg, mut cg) = (s.row_groups.clone(), s.col_groups.clone());
    let list = if rows { &mut rg } else { &mut cg };
    // The outermost one first: inner collapsed groups stay collapsed.
    let Some(k) = (0..list.len())
      .filter(|k| list[*k].collapsed && list[*k].hi + 1 == i)
      .max_by_key(|k| list[*k].hi - list[*k].lo)
    else {
      return false;
    };
    list[k].collapsed = false;
    self.set_groups(rg, cg);
    true
  }

  // ---- goal seek and solver

  fn run_goal_seek(&mut self, a: Action) {
    let Some(d) = self.goal_dialog.as_mut() else {
      self.mode = Mode::Navigate;
      return;
    };
    match a {
      Action::DialogNext => d.move_field(1),
      Action::DialogPrev => d.move_field(-1),
      Action::DialogDelete => {
        d.text().pop();
      }
      Action::DialogCancel => {
        self.goal_dialog = None;
        self.mode = Mode::Navigate;
      }
      Action::DialogOk => {
        let d = d.clone();
        match self.goal_seek(&d) {
          Ok(msg) => {
            self.goal_dialog = None;
            self.mode = Mode::Navigate;
            self.message = Some(msg);
          }
          Err(e) => self.message = Some(e),
        }
      }
      _ => {}
    }
  }

  /// A cell of the active sheet from dialog text.
  fn cell_arg(text: &str, what: &str) -> Result<CellAddr, String> {
    CellAddr::parse(&text.trim().replace('$', "").to_ascii_uppercase())
      .ok_or_else(|| format!("{what}: not a cell: {text}"))
  }

  /// A number typed in a dialog (configured separators, dates, ...).
  fn number_arg(&self, text: &str, what: &str) -> Result<f64, String> {
    let t = self
      .numbers
      .canonicalize(text.trim())
      .unwrap_or(text.trim().to_string());
    match Value::from_literal(&t) {
      Value::Number(n) => Ok(n),
      _ => Err(format!("{what}: not a number: {text}")),
    }
  }

  /// A number rounded to 12 significant digits (cleaner cell content).
  fn tidy(v: f64) -> String {
    let r: f64 = format!("{v:.11e}").parse().unwrap_or(v);
    transfer::number_text(if r.abs() < 1e-12 { 0.0 } else { r })
  }

  /// Goal seek: change one constant cell until a formula cell has the wanted value; the
  /// result is one undo step (nothing changes when no value is found).
  fn goal_seek(&mut self, d: &GoalSeekDialog) -> Result<String, String> {
    let sheet = self.active_sheet;
    let target = Self::cell_arg(&d.target, "Set cell")?;
    let goal = self.number_arg(&d.value, "To value")?;
    let var = Self::cell_arg(&d.changing, "By changing")?;
    if !self.book.raw(sheet, target).starts_with('=') {
      return Err(format!("{target} must hold a formula"));
    }
    let old = self.book.raw(sheet, var).to_string();
    if old.starts_with('=') {
      return Err(format!("{var} must hold a value, not a formula"));
    }
    let x0 = self.book.value(sheet, var).as_number().unwrap_or(0.0);
    let book = &mut self.book;
    let mut f = |x: f64| {
      book.set_cell(sheet, var, &transfer::number_text(x));
      book.value(sheet, target).as_number().unwrap_or(f64::NAN) - goal
    };
    let found = crate::solver::goal_seek(&mut f, x0, goal);
    self.book.set_cell(sheet, var, &old);
    let Some(x) = found else {
      return Err(format!(
        "Goal seek found no value of {var} that makes {target} = {goal}"
      ));
    };
    let loc = self.location();
    let mut ops = Vec::new();
    self.set_cell_op(&mut ops, sheet, var, &Self::tidy(x));
    self.history.record(ops, loc);
    Ok(format!(
      "Goal seek: {var} = {}, {target} = {}",
      Self::tidy(x),
      self.book.value(sheet, target).display()
    ))
  }

  fn run_solver(&mut self, a: Action) {
    let Some(d) = self.solver_dialog.as_mut() else {
      self.mode = Mode::Navigate;
      return;
    };
    match a {
      Action::DialogNext => d.move_field(1),
      Action::DialogPrev => d.move_field(-1),
      Action::DialogLeft => d.change(-1),
      Action::DialogRight => d.change(1),
      Action::DialogDelete => {
        if let Some(t) = d.text() {
          t.pop();
        }
      }
      Action::DialogCancel => self.mode = Mode::Navigate,
      Action::DialogOk => {
        let d = d.clone();
        match self.solve(&d) {
          Ok(msg) => {
            self.mode = Mode::Navigate;
            self.message = Some(msg);
          }
          Err(e) => self.message = Some(e),
        }
      }
      _ => {}
    }
  }

  /// Solver: change the variable cells to make the objective cell as large / small as
  /// possible (or equal to a value) while the constraints hold. Nelder–Mead on the
  /// objective plus growing penalties for violated constraints; one undo step, nothing
  /// changes when no values meeting the constraints are found.
  fn solve(&mut self, d: &SolverDialog) -> Result<String, String> {
    let sheet = self.active_sheet;
    let objective = Self::cell_arg(&d.objective, "Objective")?;
    if !self.book.raw(sheet, objective).starts_with('=') {
      return Err(format!("The objective {objective} must hold a formula"));
    }
    let goal_value = match d.goal {
      SolveGoal::Value => Some(self.number_arg(&d.value, "Value")?),
      _ => None,
    };
    let (vlo, vhi) =
      crate::file::parse_range(&d.variables.trim().replace('$', "").to_ascii_uppercase())
        .ok_or_else(|| format!("Variable cells: not a range: {}", d.variables))?;
    let vars: Vec<CellAddr> = (vlo.row..=vhi.row)
      .flat_map(|r| (vlo.col..=vhi.col).map(move |c| CellAddr::new(c, r)))
      .collect();
    if vars.len() > 200 {
      return Err("At most 200 variable cells".into());
    }
    if let Some(a) = vars
      .iter()
      .find(|a| self.book.raw(sheet, **a).starts_with('='))
    {
      return Err(format!("Variable cell {a} holds a formula"));
    }
    // Constraints: cell or range, operator, number or cell.
    enum Rhs {
      Num(f64),
      Cell(CellAddr),
    }
    let mut cons: Vec<(Vec<CellAddr>, &str, Rhs)> = Vec::new();
    for text in d
      .constraints
      .iter()
      .map(|c| c.trim())
      .filter(|c| !c.is_empty())
    {
      let (lhs, op, rhs) = ["<=", ">=", "="]
        .iter()
        .find_map(|op| text.split_once(op).map(|(l, r)| (l, *op, r)))
        .ok_or_else(|| format!("Constraint '{text}': use <=, >= or ="))?;
      let (lo, hi) = crate::file::parse_range(&lhs.trim().replace('$', "").to_ascii_uppercase())
        .ok_or_else(|| format!("Constraint '{text}': not a cell or range: {lhs}"))?;
      let cells = (lo.row..=hi.row)
        .flat_map(|r| (lo.col..=hi.col).map(move |c| CellAddr::new(c, r)))
        .collect();
      let rhs = match Self::cell_arg(rhs, "") {
        Ok(a) => Rhs::Cell(a),
        Err(_) => Rhs::Num(self.number_arg(rhs, &format!("Constraint '{text}'"))?),
      };
      cons.push((cells, op, rhs));
    }
    let originals: Vec<String> = vars
      .iter()
      .map(|a| self.book.raw(sheet, *a).to_string())
      .collect();
    let x0: Vec<f64> = vars
      .iter()
      .map(|a| self.book.value(sheet, *a).as_number().unwrap_or(0.0))
      .collect();
    // Largest relative violation of the constraints at the current values.
    let violation = |book: &Workbook| -> f64 {
      let num = |a: CellAddr| book.value(sheet, a).as_number().unwrap_or(f64::NAN);
      let mut worst: f64 = 0.0;
      for (cells, op, rhs) in &cons {
        let r = match rhs {
          Rhs::Num(n) => *n,
          Rhs::Cell(a) => num(*a),
        };
        for a in cells {
          let v = num(*a);
          let d = match *op {
            "<=" => v - r,
            ">=" => r - v,
            _ => (v - r).abs(),
          };
          let d = if d.is_nan() {
            f64::INFINITY
          } else {
            d.max(0.0)
          };
          worst = worst.max(d / (1.0 + r.abs()));
        }
      }
      worst
    };
    let mut best = x0.clone();
    for weight in [1e2, 1e5, 1e8, 1e11] {
      let book = &mut self.book;
      let mut f = |x: &[f64]| -> f64 {
        for (a, v) in vars.iter().zip(x) {
          book.set_cell(sheet, *a, &transfer::number_text(*v));
        }
        let obj = book.value(sheet, objective).as_number().unwrap_or(f64::NAN);
        let base = match (d.goal, goal_value) {
          (SolveGoal::Max, _) => -obj,
          (SolveGoal::Min, _) => obj,
          (_, Some(t)) => (obj - t).powi(2),
          _ => obj,
        };
        let v = violation(book);
        base + weight * v * v * (1.0 + base.abs())
      };
      let max_evals = 3000 + 600 * vars.len();
      best = crate::solver::minimize(&mut f, &best, max_evals).0;
    }
    // Check the result, then put the old values back and apply it as one step.
    for (a, v) in vars.iter().zip(&best) {
      self.book.set_cell(sheet, *a, &Self::tidy(*v));
    }
    let feasible = violation(&self.book) <= 1e-6;
    let reached = self.book.value(sheet, objective).display();
    for (a, old) in vars.iter().zip(&originals) {
      self.book.set_cell(sheet, *a, old);
    }
    if !feasible {
      return Err("Solver found no values that meet all constraints".into());
    }
    let loc = self.location();
    let mut ops = Vec::new();
    for (a, v) in vars.iter().zip(&best) {
      self.set_cell_op(&mut ops, sheet, *a, &Self::tidy(*v));
    }
    self.history.record(ops, loc);
    Ok(format!(
      "Solver: {objective} = {reached} ({} undoes)",
      self.hint(Action::Undo).unwrap_or_default()
    ))
  }

  // ---- tables

  /// Format as table: edit the table at the cursor, or make one of the selection (or the
  /// table around the cursor) with a new name.
  fn open_table_dialog(&mut self) {
    let sheet = self.active_sheet;
    let d = match self.book.table_at(sheet, self.cursor) {
      Some(i) => {
        let t = &self.book.sheets[sheet].tables[i];
        TableDialog {
          range: format!("{}:{}", t.lo, t.hi),
          name: t.name.clone(),
          totals: t.totals,
          banded: t.banded,
          field: TableDialog::NAME,
          editing: Some(i),
        }
      }
      None => {
        let (lo, hi) = if self.has_range() {
          self.selection()
        } else {
          self.current_region(self.cursor)
        };
        if lo.row == hi.row {
          self.message = Some("Select a range with a header row and data below it".into());
          return;
        }
        let mut k = 1;
        while self.book.table_named(&format!("Table{k}")).is_some() {
          k += 1;
        }
        TableDialog {
          range: format!("{lo}:{hi}"),
          name: format!("Table{k}"),
          totals: false,
          banded: true,
          field: TableDialog::NAME,
          editing: None,
        }
      }
    };
    self.table_dialog = Some(d);
    self.mode = Mode::TableEdit;
  }

  fn run_table(&mut self, a: Action) {
    let Some(d) = self.table_dialog.as_mut() else {
      self.mode = Mode::Navigate;
      return;
    };
    match a {
      Action::DialogNext => d.move_field(1),
      Action::DialogPrev => d.move_field(-1),
      Action::DialogLeft | Action::DialogRight => d.toggle(),
      Action::DialogDelete => d.delete(),
      Action::DialogCancel => {
        self.table_dialog = None;
        self.mode = Mode::Navigate;
      }
      Action::DialogOk => {
        let d = d.clone();
        match self.apply_table(&d) {
          Ok(msg) => {
            self.table_dialog = None;
            self.mode = Mode::Navigate;
            self.message = Some(msg);
          }
          Err(e) => self.message = Some(e),
        }
      }
      _ => {}
    }
  }

  /// OK in the table dialog: check the name and range, add or change the table; the totals
  /// row is added below the data (with "Total" and SUBTOTAL formulas) or removed. A renamed
  /// table's references in formulas follow. One undo step.
  fn apply_table(&mut self, d: &TableDialog) -> Result<String, String> {
    let sheet = self.active_sheet;
    let name = d.name.trim().to_string();
    if !crate::table::Table::valid_name(&name) {
      return Err(format!("Invalid table name: {name}"));
    }
    let taken = self.book.sheets.iter().enumerate().any(|(si, s)| {
      s.tables.iter().enumerate().any(|(ti, t)| {
        t.name.eq_ignore_ascii_case(&name) && !(si == sheet && Some(ti) == d.editing)
      })
    }) || self
      .book
      .names
      .iter()
      .any(|n| n.name.eq_ignore_ascii_case(&name));
    if taken {
      return Err(format!("The name {name} is already used"));
    }
    let (lo, mut hi) = crate::file::parse_range(&d.range.trim().to_ascii_uppercase())
      .ok_or_else(|| format!("Invalid range: {}", d.range))?;
    let old_table = d.editing.map(|i| self.book.sheets[sheet].tables[i].clone());
    let had_totals = old_table.as_ref().is_some_and(|t| t.totals);
    let loc = self.location();
    let mut ops = Vec::new();
    // The totals row: switched on below the data, switched off removes it.
    if d.totals && !had_totals {
      let row = hi.row + 1;
      if row == MAX_ROWS {
        return Err("No row left for the totals: the table ends in the last one".into());
      }
      if (lo.col..=hi.col).any(|c| !self.book.raw(sheet, CellAddr::new(c, row)).is_empty()) {
        return Err(format!("The totals row needs row {} to be empty", row + 1));
      }
      hi.row = row;
    } else if !d.totals && had_totals {
      for c in lo.col..=hi.col {
        self.set_cell_op(&mut ops, sheet, CellAddr::new(c, hi.row), "");
      }
      hi.row -= 1;
    }
    if hi.row <= lo.row + u32::from(d.totals) {
      for op in ops.iter().rev() {
        op.revert(&mut self.book);
      }
      return Err("A table needs a header row and data below it".into());
    }
    let overlaps = self.book.sheets[sheet]
      .tables
      .iter()
      .enumerate()
      .any(|(i, t)| {
        Some(i) != d.editing
          && t.lo.col <= hi.col
          && t.hi.col >= lo.col
          && t.lo.row <= hi.row
          && t.hi.row >= lo.row
      });
    if overlaps {
      for op in ops.iter().rev() {
        op.revert(&mut self.book);
      }
      return Err("The range overlaps another table".into());
    }
    let table = crate::table::Table {
      name: name.clone(),
      lo,
      hi,
      totals: d.totals,
      banded: d.banded,
    };
    let old = self.book.sheets[sheet].tables.clone();
    let mut new = old.clone();
    match d.editing {
      Some(i) => new[i] = table.clone(),
      None => new.push(table.clone()),
    }
    self.book.set_tables(sheet, new.clone());
    ops.push(Op::SetTables {
      sheet: loc.sheet,
      old,
      new,
    });
    // Totals formulas: "Total" in the first column, SUBTOTAL of each other column.
    if d.totals && !had_totals {
      let headers = self.book.table_headers(sheet, &table);
      let (d0, d1) = table.data_rows();
      for (k, h) in headers.iter().enumerate() {
        let col = lo.col + k as u32;
        let numeric = (d0..=d1).any(|r| {
          matches!(
            self.book.value(sheet, CellAddr::new(col, r)),
            Value::Number(_)
          )
        });
        let content = if k == 0 {
          "Total".to_string()
        } else if numeric {
          format!("=SUBTOTAL(109,{name}[{h}])")
        } else {
          continue;
        };
        self.set_cell_op(&mut ops, sheet, CellAddr::new(col, hi.row), &content);
      }
    }
    // A renamed table: formulas follow.
    if let Some(t) = &old_table
      && !t.name.eq_ignore_ascii_case(&name)
    {
      let (oldn, newn) = (t.name.clone(), name.clone());
      let more = self
        .rewrite_formulas(|_, _, src| crate::formula::rename_table_references(src, &oldn, &newn));
      ops.extend(more);
    }
    self.history.record(ops, loc);
    Ok(match old_table {
      Some(_) => format!("Table {name} changed"),
      None => format!("Table {name}: {}:{}", lo, hi),
    })
  }

  /// A value typed right below a table (or right of its header) extends it; returns the op.
  fn grow_table(&mut self, sheet: usize, a: CellAddr) -> Option<Op> {
    let tables = &self.book.sheets[sheet].tables;
    let i = tables.iter().position(|t| {
      (!t.totals && a.row == t.hi.row + 1 && (t.lo.col..=t.hi.col).contains(&a.col))
        || (a.row == t.lo.row && a.col == t.hi.col + 1)
    })?;
    let old = tables.clone();
    let mut new = old.clone();
    let t = &mut new[i];
    if a.row == t.lo.row {
      t.hi.col += 1;
    } else {
      t.hi.row += 1;
    }
    let overlaps = new.iter().enumerate().any(|(k, o)| {
      k != i
        && o.lo.col <= new[i].hi.col
        && o.hi.col >= new[i].lo.col
        && o.lo.row <= new[i].hi.row
        && o.hi.row >= new[i].lo.row
    });
    if overlaps {
      return None;
    }
    self.book.set_tables(sheet, new.clone());
    Some(Op::SetTables {
      sheet: self.book.sheets[sheet].id,
      old,
      new,
    })
  }

  /// Keys of the calculation options dialog: OK stores them (one undo step) and
  /// recalculates.
  fn run_calc(&mut self, a: Action) {
    let Some(d) = self.calc_dialog.as_mut() else {
      self.mode = Mode::Navigate;
      return;
    };
    match a {
      Action::DialogNext => d.move_field(1),
      Action::DialogPrev => d.move_field(-1),
      Action::DialogLeft | Action::DialogRight if d.field == CalcDialog::ITERATIVE => {
        d.iterative = !d.iterative;
      }
      Action::DialogDelete => d.delete(),
      Action::DialogCancel => {
        self.calc_dialog = None;
        self.mode = Mode::Navigate;
      }
      Action::DialogOk => {
        let new = match d.result() {
          Ok(c) => c,
          Err(e) => {
            self.message = Some(e);
            return;
          }
        };
        self.calc_dialog = None;
        self.mode = Mode::Navigate;
        let old = self.book.calc;
        if old != new {
          let loc = self.location();
          self.book.set_calc(new);
          self.history.record(vec![Op::SetCalc { old, new }], loc);
        }
        self.message = Some(if new.iterative {
          format!(
            "Iterative calculation on ({} iterations, change below {})",
            new.max_iterations,
            crate::transfer::number_text(new.max_change)
          )
        } else {
          "Iterative calculation off".into()
        });
      }
      _ => {}
    }
  }

  // ---- remove duplicates, text to columns

  fn open_dedup(&mut self) {
    let (lo, hi, header) = self.sort_target();
    if lo.row == hi.row && !self.has_range() {
      self.message = Some("Select a table (or put the cursor in one)".into());
      return;
    }
    let sheet = self.active_sheet;
    let cols = (lo.col..=hi.col)
      .map(|c| {
        (
          self.book.value(sheet, CellAddr::new(c, lo.row)).display(),
          true,
        )
      })
      .collect();
    self.dedup_dialog = Some(DedupDialog {
      lo,
      hi,
      header,
      cols,
      cursor: 2,
    });
    self.mode = Mode::Dedup;
  }

  fn run_dedup(&mut self, a: Action) {
    let Some(d) = self.dedup_dialog.as_mut() else {
      self.mode = Mode::Navigate;
      return;
    };
    match a {
      Action::DialogNext => d.move_cursor(1),
      Action::DialogPrev => d.move_cursor(-1),
      Action::DialogLeft | Action::DialogRight => d.toggle(),
      Action::DialogCancel => {
        self.dedup_dialog = None;
        self.mode = Mode::Navigate;
      }
      Action::DialogOk => {
        let d = d.clone();
        let keys: Vec<u32> = (0..d.cols.len() as u32)
          .filter(|i| d.cols[*i as usize].1)
          .collect();
        if keys.is_empty() {
          self.message = Some("Choose at least one column".into());
          return;
        }
        self.dedup_dialog = None;
        self.mode = Mode::Navigate;
        self.remove_duplicates(d.lo, d.hi, d.header, &keys);
      }
      _ => {}
    }
  }

  /// Remove the rows of a range whose values in the `keys` columns (offsets) repeat an
  /// earlier row (text without case); the rows below move up within the range, the freed
  /// rows at its bottom are cleared. Formulas move like sorted ones. One undo step.
  fn remove_duplicates(&mut self, lo: CellAddr, hi: CellAddr, header: bool, keys: &[u32]) {
    let sheet = self.active_sheet;
    if self.book.merges_in(sheet, lo, hi) {
      self.message = Some("Cannot remove rows of a range with merged cells".into());
      return;
    }
    let top = lo.row + u32::from(header);
    if top > hi.row {
      self.message = Some("Nothing below the header".into());
      return;
    }
    // A row's key: the compared values, text in lower case.
    let key = |r: u32| -> Vec<String> {
      keys
        .iter()
        .map(
          |k| match self.book.value(sheet, CellAddr::new(lo.col + k, r)) {
            Value::Text(t) => format!("t{}", t.to_lowercase()),
            Value::Number(n) => format!("n{n}"),
            Value::Bool(b) => format!("b{b}"),
            Value::Empty => "e".into(),
            Value::Error(e) => format!("x{}", e.as_str()),
          },
        )
        .collect()
    };
    let mut seen = std::collections::HashSet::new();
    let kept: Vec<u32> = (top..=hi.row).filter(|r| seen.insert(key(*r))).collect();
    let removed = (hi.row - top + 1) as usize - kept.len();
    if removed == 0 {
      self.message = Some("No duplicate rows found".into());
      return;
    }
    // Content and formats of the kept rows, read before anything changes.
    let rows: Vec<(u32, Vec<(String, Format)>)> = kept
      .iter()
      .map(|&r| {
        let cells = (lo.col..=hi.col)
          .map(|c| {
            let a = CellAddr::new(c, r);
            (
              self.book.raw(sheet, a).to_string(),
              self.book.format(sheet, a),
            )
          })
          .collect();
        (r, cells)
      })
      .collect();
    let loc = self.location();
    let mut ops = Vec::new();
    for (i, (src, cells)) in rows.iter().enumerate() {
      let row = top + i as u32;
      let dr = row as i64 - *src as i64;
      for (k, (raw, format)) in cells.iter().enumerate() {
        let addr = CellAddr::new(lo.col + k as u32, row);
        let new = match raw.strip_prefix('=') {
          Some(f) if dr != 0 => format!("={}", shift_references(f, 0, dr)),
          _ => raw.clone(),
        };
        self.set_cell_op(&mut ops, sheet, addr, &new);
        self.set_format_op(&mut ops, sheet, addr, *format);
      }
    }
    for row in top + kept.len() as u32..=hi.row {
      for col in lo.col..=hi.col {
        let addr = CellAddr::new(col, row);
        self.set_cell_op(&mut ops, sheet, addr, "");
        self.set_format_op(&mut ops, sheet, addr, Format::default());
      }
    }
    self.history.record(ops, loc);
    self.anchor = Some(lo);
    self.cursor = hi;
    self.message = Some(format!(
      "Removed {removed} duplicate row(s); {} unique row(s) remain",
      kept.len()
    ));
  }

  /// Text to columns for the selection (one column) or the cursor's column of the table
  /// around it.
  fn open_split(&mut self) {
    let (lo, hi) = if self.has_range() {
      self.selection()
    } else {
      let (lo, hi) = self.current_region(self.cursor);
      (
        CellAddr::new(self.cursor.col, lo.row),
        CellAddr::new(self.cursor.col, hi.row),
      )
    };
    if lo.col != hi.col {
      self.message = Some("Select cells of one column to split".into());
      return;
    }
    self.split_dialog = Some(SplitDialog::new(lo, hi));
    self.mode = Mode::Split;
  }

  /// The pieces of every cell of the split dialog's column (with the delimiter used).
  fn split_rows(&self, d: &SplitDialog) -> Result<Vec<Vec<String>>, String> {
    let sheet = self.active_sheet;
    let text = |r: u32| self.book.value(sheet, CellAddr::new(d.lo.col, r)).display();
    let sample = text(d.lo.row);
    let delim = d.delimiter(&sample).ok_or("Type the delimiter character")?;
    Ok(
      (d.lo.row..=d.hi.row)
        .map(|r| d.pieces(&text(r), delim))
        .collect(),
    )
  }

  fn run_split(&mut self, a: Action) {
    let Some(d) = self.split_dialog.as_mut() else {
      self.mode = Mode::Navigate;
      return;
    };
    match a {
      Action::DialogNext => d.move_field(1),
      Action::DialogPrev => d.move_field(-1),
      Action::DialogLeft => d.change(-1),
      Action::DialogRight => d.change(1),
      Action::DialogDelete => d.delete(),
      Action::DialogCancel => {
        self.split_dialog = None;
        self.mode = Mode::Navigate;
      }
      Action::DialogOk => {
        let d = d.clone();
        match self.split_text(&d) {
          Ok(true) => {
            self.split_dialog = None;
            self.mode = Mode::Navigate;
          }
          Ok(false) => {
            if let Some(d) = self.split_dialog.as_mut() {
              d.confirmed = true;
            }
          }
          Err(e) => self.message = Some(e),
        }
      }
      _ => {}
    }
  }

  /// Split: write the pieces from the destination cell on (each read like typed input);
  /// cells to the right with content are only replaced after a second OK (`Ok(false)`
  /// asks). One undo step.
  fn split_text(&mut self, d: &SplitDialog) -> Result<bool, String> {
    let sheet = self.active_sheet;
    let dest = CellAddr::parse(&d.dest.trim().to_ascii_uppercase())
      .ok_or_else(|| format!("Invalid destination: {}", d.dest))?;
    let rows = self.split_rows(d)?;
    let width = rows.iter().map(Vec::len).max().unwrap_or(0).max(1) as u32;
    if !dest.has_room(width, rows.len() as u32) {
      return Err(no_room(dest, width, rows.len() as u32));
    }
    // Cells in the target area other than the source cells.
    let busy = (0..rows.len() as u32)
      .flat_map(|r| (0..width).map(move |c| CellAddr::new(dest.col + c, dest.row + r)))
      .filter(|a| {
        let source = a.col == d.lo.col && (d.lo.row..=d.hi.row).contains(&a.row);
        !source && !self.book.raw(sheet, *a).is_empty()
      })
      .count();
    if busy > 0 && !d.confirmed {
      let key = self
        .keymap
        .key_for(KeyMode::Dialog, Action::DialogOk)
        .unwrap_or_default();
      self.message = Some(format!(
        "This replaces {busy} cell(s) with content: {key} again replaces them"
      ));
      return Ok(false);
    }
    let loc = self.location();
    let mut ops = Vec::new();
    for (r, pieces) in rows.iter().enumerate() {
      for c in 0..width {
        let addr = CellAddr::new(dest.col + c, dest.row + r as u32);
        let text = pieces.get(c as usize).map_or("", String::as_str);
        self.store_typed(&mut ops, sheet, addr, text);
      }
    }
    self.history.record(ops, loc);
    let hi = CellAddr::new(dest.col + width - 1, dest.row + rows.len() as u32 - 1);
    self.anchor = Some(dest);
    self.cursor = hi;
    self.message = Some(format!("Split into {width} column(s): {dest}:{hi}"));
    Ok(true)
  }

  // ---- pivot tables

  /// The pivot table whose output contains the cursor (active sheet).
  fn pivot_at_cursor(&self) -> Option<usize> {
    self.book.sheets[self.active_sheet]
      .pivots
      .iter()
      .position(|p| p.covers(self.cursor))
  }

  /// Open the pivot dialog: for a new pivot from the selection (or the table around the
  /// cursor), or for pivot `i` of the active sheet.
  fn open_pivot_dialog(&mut self, edit: Option<usize>) {
    let sheet = self.active_sheet;
    if let Some(i) = edit {
      let p = self.book.sheets[sheet].pivots[i].clone();
      let source = format!(
        "{}!{}:{}",
        crate::formula::quote_sheet_name(&p.src_sheet),
        p.src_lo,
        p.src_hi
      );
      let place = format!(
        "{}!{}",
        crate::formula::quote_sheet_name(&self.book.sheets[sheet].name),
        p.anchor
      );
      let mut d = PivotDialog::new(source, place);
      d.editing = Some((sheet, i));
      self.pivot_dialog = Some(d);
      self.refresh_pivot_names();
      let d = self.pivot_dialog.as_mut().expect("just set");
      d.rows = p.rows as usize;
      d.cols = p.cols.map(|c| c as usize);
      for (k, v) in d.values.iter_mut().enumerate() {
        *v = p.values.get(k).map(|(off, agg)| (*off as usize, *agg));
      }
      self.mode = Mode::Pivot;
      return;
    }
    let (lo, hi) = if self.has_range() {
      self.selection()
    } else {
      self.current_region(self.cursor)
    };
    if lo.row == hi.row {
      self.message = Some("Select a table with a header row (or put the cursor in it)".into());
      return;
    }
    self.pivot_dialog = Some(PivotDialog::new(format!("{lo}:{hi}"), String::new()));
    self.refresh_pivot_names();
    self.mode = Mode::Pivot;
  }

  /// The source range of the dialog: sheet index and corners.
  fn pivot_source(&self, text: &str) -> Option<(usize, CellAddr, CellAddr)> {
    let (sheet, lo, hi) = chart::parse_data_range(text)?;
    let si = match sheet {
      None => self.active_sheet,
      Some(n) => self
        .book
        .sheets
        .iter()
        .position(|s| s.name.eq_ignore_ascii_case(&n))?,
    };
    Some((si, lo, hi))
  }

  /// Read the field names of the dialog's source when its text changed.
  fn refresh_pivot_names(&mut self) {
    let Some(d) = self.pivot_dialog.as_ref() else {
      return;
    };
    if d.names_for == d.source {
      return;
    }
    let (names, numeric) = match self.pivot_source(&d.source) {
      Some((si, lo, hi)) if hi.row > lo.row => {
        let probe = Pivot {
          src_sheet: self.book.sheets[si].name.clone(),
          src_lo: lo,
          src_hi: hi,
          rows: 0,
          cols: None,
          values: Vec::new(),
          anchor: lo,
          out_hi: lo,
        };
        let numeric = (lo.col..=hi.col)
          .map(|c| {
            matches!(
              self.book.value(si, CellAddr::new(c, lo.row + 1)),
              Value::Number(_)
            )
          })
          .collect();
        (probe.field_names(&self.book), numeric)
      }
      _ => (Vec::new(), Vec::new()),
    };
    if let Some(d) = self.pivot_dialog.as_mut() {
      d.set_names(names, numeric);
    }
  }

  /// Keys of the pivot dialog.
  fn run_pivot(&mut self, a: Action) {
    let Some(d) = self.pivot_dialog.as_mut() else {
      self.mode = Mode::Navigate;
      return;
    };
    match a {
      Action::DialogNext => d.move_field(1),
      Action::DialogPrev => d.move_field(-1),
      Action::DialogLeft => d.change(-1),
      Action::DialogRight => d.change(1),
      Action::DialogDelete => d.delete(),
      Action::DialogCancel => {
        self.pivot_dialog = None;
        self.mode = Mode::Navigate;
      }
      Action::DialogOk => {
        let d = d.clone();
        if let Err(e) = self.apply_pivot(&d) {
          self.message = Some(e);
          return;
        }
        self.pivot_dialog = None;
        self.mode = Mode::Navigate;
      }
      _ => {}
    }
    self.refresh_pivot_names();
  }

  /// Clear the output cells (contents and cell formats) a pivot wrote last.
  fn clear_pivot_output(&mut self, ops: &mut Vec<Op>, sheet: usize, p: &Pivot) {
    let id = self.book.sheets[sheet].id;
    for row in p.anchor.row..=p.out_hi.row {
      for col in p.anchor.col..=p.out_hi.col {
        let addr = CellAddr::new(col, row);
        self.set_cell_op(ops, sheet, addr, "");
        let old = self.book.format(sheet, addr);
        if !old.is_empty() {
          self.book.set_format(sheet, addr, Format::default());
          ops.push(Op::SetFormat {
            sheet: id,
            addr,
            old,
            new: Format::default(),
          });
        }
      }
    }
  }

  /// Write a pivot's output (after clearing its old one) and return it with the new extent.
  fn write_pivot(
    &mut self,
    ops: &mut Vec<Op>,
    sheet: usize,
    old: Option<&Pivot>,
    p: &Pivot,
  ) -> Result<Pivot, String> {
    let (cells, hi) = p.build(&self.book)?;
    let (w, h) = (hi.col - p.anchor.col + 1, hi.row - p.anchor.row + 1);
    if !p.anchor.has_room(w, h) {
      return Err(no_room(p.anchor, w, h));
    }
    // Cells with content in the new area that are not the old output would be lost.
    let mut busy = Vec::new();
    for row in p.anchor.row..=hi.row {
      for col in p.anchor.col..=hi.col {
        let a = CellAddr::new(col, row);
        if !self.book.raw(sheet, a).is_empty() && !old.is_some_and(|o| o.covers(a)) {
          busy.push(a);
        }
      }
    }
    if let Some(a) = busy.first() {
      return Err(format!(
        "The pivot table would overwrite {a} (and {} more cells); choose another place",
        busy.len() - 1
      ));
    }
    if let Some(o) = old {
      self.clear_pivot_output(ops, sheet, o);
    }
    let id = self.book.sheets[sheet].id;
    for (addr, content, fmt) in cells {
      self.set_cell_op(ops, sheet, addr, &content);
      let old = self.book.format(sheet, addr);
      if old != fmt {
        self.book.set_format(sheet, addr, fmt);
        ops.push(Op::SetFormat {
          sheet: id,
          addr,
          old,
          new: fmt,
        });
      }
    }
    Ok(Pivot {
      out_hi: hi,
      ..p.clone()
    })
  }

  /// Replace the pivot list of a sheet (recorded).
  fn set_pivots(&mut self, ops: &mut Vec<Op>, sheet: usize, new: Vec<Pivot>) {
    let old = std::mem::replace(&mut self.book.sheets[sheet].pivots, new.clone());
    if old != new {
      ops.push(Op::SetPivots {
        sheet: self.book.sheets[sheet].id,
        old,
        new,
      });
    }
  }

  /// OK in the pivot dialog: create or change the pivot table and write its output; one
  /// undo step. A new pivot without a place goes to a new sheet `Pivot`.
  fn apply_pivot(&mut self, d: &PivotDialog) -> Result<(), String> {
    let (si, lo, hi) = self
      .pivot_source(&d.source)
      .ok_or_else(|| format!("Invalid source: {}", d.source))?;
    let values: Vec<(u32, crate::pivot::Agg)> = d
      .values
      .iter()
      .take(if d.cols.is_some() { 1 } else { 3 })
      .flatten()
      .map(|(k, agg)| (*k as u32, *agg))
      .collect();
    let mut p = Pivot {
      src_sheet: self.book.sheets[si].name.clone(),
      src_lo: lo,
      src_hi: hi,
      rows: d.rows as u32,
      cols: d.cols.map(|c| c as u32),
      values,
      anchor: CellAddr::default(),
      out_hi: CellAddr::default(),
    };
    p.build(&self.book)?;
    let loc = self.location();
    let mut ops = Vec::new();
    let old = d
      .editing
      .map(|(s, i)| (s, self.book.sheets[s].pivots[i].clone()));
    // Where the output goes.
    let (target, anchor) = match d.place.trim() {
      "" => match &old {
        Some((s, o)) => (*s, o.anchor),
        None => {
          let mut name = "Pivot".to_string();
          let mut k = 2;
          while !self.book.sheet_name_free(&name, None) {
            name = format!("Pivot {k}");
            k += 1;
          }
          let index = self.book.add_sheet(&name);
          let id = self.book.sheets[index].id;
          ops.push(Op::AddSheet { id, index, name });
          (index, CellAddr::default())
        }
      },
      t => {
        let (sheet, a, _) =
          chart::parse_data_range(t).ok_or_else(|| format!("Invalid place: {t}"))?;
        let s = match sheet {
          None => self.active_sheet,
          Some(n) => self
            .book
            .sheets
            .iter()
            .position(|s| s.name.eq_ignore_ascii_case(&n))
            .ok_or_else(|| format!("No sheet {n}"))?,
        };
        (s, a)
      }
    };
    p.anchor = anchor;
    p.out_hi = anchor;
    // Moving a pivot to another sheet clears its old output there.
    let same_sheet = old.as_ref().is_some_and(|(s, _)| *s == target);
    if let Some((s, o)) = &old
      && !same_sheet
    {
      self.clear_pivot_output(&mut ops, *s, o);
      let mut list = self.book.sheets[*s].pivots.clone();
      list.retain(|q| q != o);
      self.set_pivots(&mut ops, *s, list);
    }
    let prev = old.as_ref().filter(|_| same_sheet).map(|(_, o)| o.clone());
    let written = match self.write_pivot(&mut ops, target, prev.as_ref(), &p) {
      Ok(w) => w,
      Err(e) => {
        // Nothing is kept: take back what was done so far.
        for op in ops.iter().rev() {
          op.revert(&mut self.book);
        }
        return Err(e);
      }
    };
    let mut list = self.book.sheets[target].pivots.clone();
    match prev.and_then(|o| list.iter().position(|q| *q == o)) {
      Some(i) => list[i] = written.clone(),
      None => list.push(written.clone()),
    }
    self.set_pivots(&mut ops, target, list);
    self.history.record(ops, loc);
    if target != self.active_sheet {
      self.switch_sheet(target);
    }
    self.anchor = Some(written.anchor);
    self.cursor = written.out_hi;
    self.message = Some(format!(
      "Pivot table at {}!{}:{}",
      self.book.sheets[target].name, written.anchor, written.out_hi
    ));
    Ok(())
  }

  /// Rebuild every pivot table of the workbook (new categories); one undo step.
  fn refresh_pivots(&mut self) {
    let loc = self.location();
    let mut ops = Vec::new();
    let mut errors = Vec::new();
    let mut count = 0;
    for s in 0..self.book.sheets.len() {
      let list = self.book.sheets[s].pivots.clone();
      let mut new = Vec::new();
      for p in &list {
        match self.write_pivot(&mut ops, s, Some(p), p) {
          Ok(w) => {
            count += 1;
            new.push(w);
          }
          Err(e) => {
            errors.push(format!("{}!{}: {e}", self.book.sheets[s].name, p.anchor));
            new.push(p.clone());
          }
        }
      }
      self.set_pivots(&mut ops, s, new);
    }
    self.history.record(ops, loc);
    self.message = Some(if errors.is_empty() {
      format!("{count} pivot table(s) refreshed")
    } else {
      errors.join(" | ")
    });
  }

  /// Rows of the selection one line taller / shorter (set by hand), or back to fitting
  /// their wrapped text; one undo step.
  fn row_heights(&mut self, a: Action) {
    let loc = self.location();
    let sheet = self.active_sheet;
    let (lo, hi) = self.selection();
    let mut ops = Vec::new();
    for row in lo.row..=hi.row {
      let old = self.book.sheets[sheet].row_heights.get(&row).copied();
      let h = self.book.row_height(sheet, row);
      let new = match a {
        Action::RowTaller => Some((h + 1).min(crate::workbook::MAX_ROW_HEIGHT)),
        Action::RowShorter => Some(h.saturating_sub(1).max(1)),
        _ => None,
      };
      if new != old {
        let op = Op::SetRowHeight {
          sheet: loc.sheet,
          row,
          old,
          new,
        };
        op.apply(&mut self.book);
        ops.push(op);
      }
    }
    if ops.is_empty() {
      self.message = Some("Nothing to change".into());
    }
    self.history.record(ops, loc);
  }

  /// Borders on the selection (cell level, one undo step): sides are added to what the
  /// cells show (outline / one edge of the selection / all sides of every cell), or all
  /// removed.
  fn borders(&mut self, a: Action) {
    use crate::format::border::*;
    let loc = self.location();
    let sheet = self.active_sheet;
    let (lo, hi) = self.selection();
    let mut ops = Vec::new();
    for addr in self.selected_cells() {
      let edge = |side: u8| match side {
        TOP if addr.row == lo.row => TOP,
        BOTTOM if addr.row == hi.row => BOTTOM,
        LEFT if addr.col == lo.col => LEFT,
        RIGHT if addr.col == hi.col => RIGHT,
        _ => 0,
      };
      let shown = self.book.effective_format(sheet, addr).border.unwrap_or(0);
      let mask = match a {
        Action::BorderAll => shown | ALL,
        Action::BorderNone => 0,
        Action::BorderOutline => shown | edge(TOP) | edge(BOTTOM) | edge(LEFT) | edge(RIGHT),
        Action::BorderBottom => shown | edge(BOTTOM),
        Action::BorderTop => shown | edge(TOP),
        Action::BorderLeft => shown | edge(LEFT),
        _ => shown | edge(RIGHT),
      };
      let old = self.book.format(sheet, addr);
      let inherited = self.book.inherited_format(sheet, addr);
      let new = Format {
        border: Some(mask),
        ..old
      }
      .without_inherited(&inherited);
      if new != old {
        self.book.set_format(sheet, addr, new);
        ops.push(Op::SetFormat {
          sheet: loc.sheet,
          addr,
          old,
          new,
        });
      }
    }
    self.history.record(ops, loc);
  }

  /// Change the cell-level format of all selected cells as one undo step. `change` gets the
  /// cursor cell's effective format and the cell's own format. Values equal to what the cell
  /// inherits are dropped, so toggling back leaves no explicit value.
  fn change_format(&mut self, change: impl Fn(Format, Format) -> Format) {
    let loc = self.location();
    let sheet = self.active_sheet;
    let cur = self.book.effective_format(sheet, self.cursor);
    let mut ops = Vec::new();
    for addr in self.selected_cells() {
      let old = self.book.format(sheet, addr);
      let inherited = self.book.inherited_format(sheet, addr);
      let new = change(cur, old).without_inherited(&inherited);
      if new != old {
        self.book.set_format(self.active_sheet, addr, new);
        ops.push(Op::SetFormat {
          sheet: loc.sheet,
          addr,
          old,
          new,
        });
      }
    }
    self.history.record(ops, loc);
  }

  fn undo(&mut self) {
    match self.history.undo(&mut self.book) {
      Some(loc) => self.go_to(loc),
      None => self.message = Some("Nothing to undo".into()),
    }
  }

  fn redo(&mut self) {
    match self.history.redo(&mut self.book) {
      Some(loc) => self.go_to(loc),
      None => self.message = Some("Nothing to redo".into()),
    }
  }

  /// Move to an undo/redo location. If its sheet no longer exists, stay on a valid sheet.
  fn go_to(&mut self, loc: Location) {
    match self.book.index_of(loc.sheet) {
      Some(i) => {
        self.switch_sheet(i);
        self.cursor = loc.cursor;
        self.anchor = loc.anchor;
      }
      None => self.switch_sheet(self.active_sheet.min(self.book.sheets.len() - 1)),
    }
  }

  fn add_sheet(&mut self) {
    let name = self.book.unique_sheet_name();
    let index = self.book.add_sheet(&name);
    let id = self.book.sheets[index].id;
    self.switch_sheet(index);
    let op = Op::AddSheet { id, index, name };
    self.history.record(vec![op], self.location());
  }

  // ---- sorting

  /// The block of filled cells around `start` (like the usual current region): grows while a
  /// neighbouring row or column (diagonals included) has content.
  fn current_region(&self, start: CellAddr) -> (CellAddr, CellAddr) {
    let sheet = self.active_sheet;
    let filled = |c0: u32, c1: u32, r0: u32, r1: u32| {
      (r0..=r1).any(|r| (c0..=c1).any(|c| !self.book.raw(sheet, CellAddr::new(c, r)).is_empty()))
    };
    let (mut lo, mut hi) = (start, start);
    loop {
      let (c0, c1) = (lo.col.saturating_sub(1), hi.col + 1);
      let (r0, r1) = (lo.row.saturating_sub(1), hi.row + 1);
      let mut grown = false;
      if lo.row > 0 && filled(c0, c1, r0, r0) {
        lo.row -= 1;
        grown = true;
      }
      if filled(c0, c1, r1, r1) {
        hi.row += 1;
        grown = true;
      }
      if lo.col > 0 && filled(c0, c0, r0, r1) {
        lo.col -= 1;
        grown = true;
      }
      if filled(c1, c1, r0, r1) {
        hi.col += 1;
        grown = true;
      }
      if !grown {
        return (lo, hi);
      }
    }
  }

  /// What to sort: the selection (no header), or the current region around the cursor with a
  /// guess whether its first row is a header. Returns (top-left, bottom-right, header).
  fn sort_target(&self) -> (CellAddr, CellAddr, bool) {
    let sheet = self.active_sheet;
    if self.has_range() {
      let (lo, hi) = self.selection();
      return (lo, hi, false);
    }
    let (lo, hi) = self.current_region(self.cursor);
    let header = hi.row > lo.row && {
      // Some column has text in the first row and only non-text (numbers, ...) below it.
      let text = |c, r| matches!(self.book.value(sheet, CellAddr::new(c, r)), Value::Text(_));
      let filled = |c, r| !self.book.raw(sheet, CellAddr::new(c, r)).is_empty();
      let text_head = (lo.col..=hi.col).any(|c| {
        text(c, lo.row)
          && (lo.row + 1..=hi.row).any(|r| filled(c, r))
          && (lo.row + 1..=hi.row).all(|r| !text(c, r))
      });
      let bold = |r| {
        self
          .book
          .effective_format(sheet, CellAddr::new(self.cursor.col, r))
          .bold
          == Some(true)
      };
      text_head || (bold(lo.row) && !bold(lo.row + 1))
    };
    (lo, hi, header)
  }

  /// Quick sort by the cursor's column (see `sort_rows`).
  fn sort(&mut self, descending: bool) {
    let (lo, hi, header) = self.sort_target();
    if self.book.merges_in(self.active_sheet, lo, hi) {
      self.message = Some("Cannot sort a range with merged cells (unmerge them first)".into());
      return;
    }
    let key = SortKey {
      col: self.cursor.col,
      descending,
    };
    self.sort_rows(lo, hi, header, &[key]);
  }

  /// Sort the rows `lo..=hi` (first row kept if `header`) by `keys` (later keys break ties),
  /// as one undo step. Whole rows move (content and cell formats); formulas are shifted like
  /// copies.
  fn sort_rows(&mut self, lo: CellAddr, hi: CellAddr, header: bool, keys: &[SortKey]) {
    let sheet = self.active_sheet;
    let top = lo.row + header as u32;
    if top >= hi.row {
      self.message = Some("Nothing to sort".into());
      return;
    }
    // Rows with their content and cell formats, read before anything changes.
    let rows: Vec<SortRow> = (top..=hi.row)
      .map(|r| {
        let cells = (lo.col..=hi.col)
          .map(|c| {
            let a = CellAddr::new(c, r);
            (
              self.book.raw(sheet, a).to_string(),
              self.book.format(sheet, a),
            )
          })
          .collect();
        let values = keys
          .iter()
          .map(|k| self.book.value(sheet, CellAddr::new(k.col, r)).clone())
          .collect();
        (r, values, cells)
      })
      .collect();
    let mut order: Vec<usize> = (0..rows.len()).collect();
    order.sort_by(|&a, &b| {
      keys
        .iter()
        .enumerate()
        .map(|(k, key)| sort_order(&rows[a].1[k], &rows[b].1[k], key.descending))
        .find(|o| o.is_ne())
        .unwrap_or(std::cmp::Ordering::Equal)
    });

    let loc = self.location();
    let mut ops = Vec::new();
    for (i, &from) in order.iter().enumerate() {
      let row = top + i as u32;
      let (src_row, _, cells) = &rows[from];
      let dr = row as i64 - *src_row as i64;
      for (k, (raw, format)) in cells.iter().enumerate() {
        let addr = CellAddr::new(lo.col + k as u32, row);
        let new = match raw.strip_prefix('=') {
          Some(f) if dr != 0 => format!("={}", shift_references(f, 0, dr)),
          _ => raw.clone(),
        };
        self.set_cell_op(&mut ops, sheet, addr, &new);
        self.set_format_op(&mut ops, sheet, addr, *format);
      }
    }
    self.history.record(ops, loc);
    let range = format!("{}:{}", CellAddr::new(lo.col, top), hi);
    let by: Vec<String> = keys.iter().map(|k| col_to_letters(k.col)).collect();
    let mut msg = format!("Sorted {range} by column {}", by.join(", "));
    if header {
      msg.push_str(&format!(" (row {} kept as header)", lo.row + 1));
    }
    self.message = Some(msg);
  }

  /// Freeze the rows above and the columns left of `at` (`A1` unfreezes), as one undo step.
  fn set_freeze(&mut self, at: CellAddr) {
    let loc = self.location();
    let sheet = &mut self.book.sheets[self.active_sheet];
    let old = std::mem::replace(&mut sheet.freeze, at);
    if old != at {
      self.history.record(
        vec![Op::SetFreeze {
          sheet: loc.sheet,
          old,
          new: at,
        }],
        loc,
      );
    }
    let mut parts = Vec::new();
    match at.row {
      0 => {}
      1 => parts.push("row 1".to_string()),
      n => parts.push(format!("rows 1-{n}")),
    }
    match at.col {
      0 => {}
      1 => parts.push("column A".to_string()),
      n => parts.push(format!("columns A-{}", col_to_letters(n - 1))),
    }
    self.message = Some(if parts.is_empty() {
      "Panes unfrozen".into()
    } else {
      format!("Frozen {}", parts.join(" and "))
    });
  }

  /// Run a command line: `name [argument]`. The name is a navigate action (`-` for `_`, any
  /// case, a unique prefix is enough). Actions that ask for input take it as argument
  /// (`go_to B7`, `find x`, `save_as f`, `open f`, `rename_sheet n`). A trailing `!` on the
  /// name skips the unsaved-changes confirmation (`quit!`, `open! f`).
  fn run_command(&mut self, line: &str) {
    let (word, arg) = match line.split_once(char::is_whitespace) {
      Some((w, a)) => (w, a.trim()),
      None => (line, ""),
    };
    let (word, force) = match word.strip_suffix('!') {
      Some(w) => (w, true),
      None => (word, false),
    };
    let a = match command_matches(word).as_slice() {
      [] => return self.message = Some(format!("Unknown command: {word}")),
      [(_, a)] => *a,
      many => {
        let names: Vec<&str> = many.iter().map(|(n, _)| *n).collect();
        return self.message = Some(format!("Ambiguous: {}", names.join(" ")));
      }
    };
    // Export and import with a file name run directly (format by the extension).
    if matches!(a, Action::ExportData | Action::ImportData) && !arg.is_empty() {
      let export = a == Action::ExportData;
      let mut d = if export {
        let (lo, hi) = self.selection();
        TransferDialog::export(
          arg.to_string(),
          self.has_range().then(|| format!("{lo}:{hi}")),
        )
      } else {
        TransferDialog::import(arg.to_string(), self.cursor.to_string())
      };
      if DataFormat::of_path(arg).is_none() {
        self.message = Some(format!(
          "{}: the file name must end in .csv, .yaml or .json",
          a.name()
        ));
        return;
      }
      if export {
        let path = expand_path(arg);
        if path.exists() && !force {
          self.message = Some(format!("{arg} exists: use export! to overwrite it"));
          return;
        }
        d.confirmed = Some(path.display().to_string());
        self.export_data(&mut d);
      } else {
        self.import_data(&d);
      }
      return;
    }
    if a == Action::Help {
      return self.open_help(arg);
    }
    let discards = matches!(a, Action::Quit | Action::NewFile | Action::Open);
    if discards && self.is_modified() && !force {
      self.message = Some(format!(
        "Unsaved changes: use {}! to discard them",
        a.name()
      ));
      return;
    }
    let prompt = match a {
      Action::GoTo => Some(PromptKind::GoTo),
      Action::Find => Some(PromptKind::Find),
      Action::SaveAs => {
        // `save_as! file` does not ask.
        self.overwrite_ok = (force && !arg.is_empty()).then(|| expand_path(arg));
        Some(PromptKind::SaveAs { overwrite: force })
      }
      Action::Open => Some(PromptKind::Open),
      Action::RenameSheet => Some(PromptKind::RenameSheet),
      Action::EditNote => Some(PromptKind::Note),
      Action::ExportCsv => Some(PromptKind::ExportCsv { overwrite: force }),
      Action::PrintPdf => Some(PromptKind::PrintPdf { overwrite: force }),
      Action::ExportChart if !arg.is_empty() => match self.pick_chart() {
        Some(item) => Some(PromptKind::ExportChart {
          item,
          overwrite: force,
        }),
        None => return,
      },
      _ => None,
    };
    match (prompt, arg.is_empty()) {
      (Some(kind), false) => {
        self.prompt.start(arg);
        self.accept_prompt(kind);
      }
      (None, false) => self.message = Some(format!("{} takes no argument", a.name())),
      (_, true) => {
        // Confirmation was handled above.
        let confirm = match a {
          Action::Quit => Some(Confirm::Quit),
          Action::NewFile => Some(Confirm::New),
          Action::Open => Some(Confirm::Open),
          _ => None,
        };
        self.run_navigate(a, confirm);
      }
    }
  }

  // ---- notes

  /// Set (empty: remove) the note of the cursor cell; one undo step.
  fn set_note(&mut self, text: &str) {
    let sheet = self.active_sheet;
    let new = (!text.is_empty()).then(|| text.to_string());
    let old = self.book.sheets[sheet].notes.get(&self.cursor).cloned();
    if old == new {
      if old.is_none() {
        self.message = Some(format!("{} has no note", self.cursor));
      }
      return;
    }
    let loc = self.location();
    let op = Op::SetNote {
      sheet: loc.sheet,
      addr: self.cursor,
      old,
      new: new.clone(),
    };
    op.apply(&mut self.book);
    self.history.record(vec![op], loc);
    if new.is_none() {
      self.message = Some(format!("Note of {} deleted", self.cursor));
    }
  }

  // ---- data validation

  /// Keys of the validation dialog: OK stores the rule (replacing the edited one; type
  /// `none` removes it) as one undo step.
  fn run_validation(&mut self, a: Action) {
    let Some(d) = self.validation_dialog.as_mut() else {
      self.mode = Mode::Navigate;
      return;
    };
    match a {
      Action::DialogNext => d.move_field(1),
      Action::DialogPrev => d.move_field(-1),
      Action::DialogLeft => d.change(-1),
      Action::DialogRight => d.change(1),
      Action::DialogDelete => d.delete(),
      Action::DialogCancel => {
        self.validation_dialog = None;
        self.mode = Mode::Navigate;
      }
      Action::DialogOk => {
        let d = d.clone();
        let rule = match d.result() {
          Ok(r) => r,
          Err(e) => {
            self.message = Some(e);
            return;
          }
        };
        let sheet = self.active_sheet;
        let mut rules = self.book.sheets[sheet].validation.clone();
        match (d.index, rule) {
          (Some(i), Some(r)) if i < rules.len() => rules[i] = r,
          (Some(i), None) if i < rules.len() => {
            rules.remove(i);
          }
          (_, Some(r)) => rules.insert(0, r),
          (_, None) => {}
        }
        let loc = self.location();
        let old = std::mem::replace(&mut self.book.sheets[sheet].validation, rules.clone());
        if old != rules {
          self.history.record(
            vec![Op::SetValidation {
              sheet: loc.sheet,
              old,
              new: rules,
            }],
            loc,
          );
        }
        self.validation_dialog = None;
        self.mode = Mode::Navigate;
      }
      _ => {}
    }
  }

  // ---- help

  /// The help window with the topics matching `query` (all for an empty one).
  fn open_help(&mut self, query: &str) {
    self.help_view = Some(HelpView::new(query));
    self.mode = Mode::Help;
  }

  /// Keys of the help window: the list of matches with a preview, or (after `enter`) the
  /// text on its own.
  fn run_help(&mut self, a: Action) {
    let Some(v) = self.help_view.as_mut() else {
      self.mode = Mode::Navigate;
      return;
    };
    match a {
      Action::DialogNext if v.reading => v.scroll_by(1),
      Action::DialogPrev if v.reading => v.scroll_by(-1),
      Action::DialogNext => v.select(1),
      Action::DialogPrev => v.select(-1),
      Action::DialogPageDown => v.scroll_page(1),
      Action::DialogPageUp => v.scroll_page(-1),
      Action::DialogDelete => v.delete(),
      Action::DialogOk => v.reading = !v.reading && v.topic().is_some(),
      Action::DialogCancel if v.reading => v.reading = false,
      Action::DialogCancel => {
        self.help_view = None;
        self.mode = Mode::Navigate;
      }
      _ => {}
    }
  }

  /// Keys of the list picker: OK stores the chosen value in the cursor cell.
  fn run_pick(&mut self, a: Action, item: usize) {
    let n = self.pick_items.len();
    match a {
      Action::DialogNext => {
        self.mode = Mode::Pick {
          item: (item + 1) % n.max(1),
        }
      }
      Action::DialogPrev => {
        self.mode = Mode::Pick {
          item: (item + n.max(1) - 1) % n.max(1),
        }
      }
      Action::DialogCancel => self.mode = Mode::Navigate,
      Action::DialogOk => {
        self.mode = Mode::Navigate;
        if let Some(v) = self.pick_items.get(item).cloned() {
          let loc = self.location();
          let mut ops = Vec::new();
          self.store_typed(&mut ops, self.active_sheet, self.cursor, &v);
          self.history.record(ops, loc);
        }
      }
      _ => {}
    }
  }

  // ---- AutoFilter

  /// Replace the active sheet's AutoFilter as one undo step; the cursor leaves hidden rows.
  fn change_filter(&mut self, f: Option<crate::filter::AutoFilter>) {
    let loc = self.location();
    let sheet = self.active_sheet;
    let old = std::mem::replace(&mut self.book.sheets[sheet].filter, f.clone());
    if old != f {
      self.history.record(
        vec![Op::SetFilter {
          sheet: loc.sheet,
          old,
          new: f.clone(),
        }],
        loc,
      );
    }
    if self.book.row_hidden(sheet, self.cursor.row)
      && let Some(f) = f
    {
      self.anchor = None;
      self.cursor.row = f.lo.row;
    }
  }

  /// AutoFilter on (for the selection, or the region around the cursor) or off.
  fn toggle_autofilter(&mut self) {
    let sheet = self.active_sheet;
    if self.book.sheets[sheet].filter.is_some() {
      self.change_filter(None);
      self.message = Some("AutoFilter off".into());
      return;
    }
    let (lo, hi) = if self.has_range() {
      self.selection()
    } else {
      self.current_region(self.cursor)
    };
    if lo.row == hi.row {
      self.message = Some("Select a table with a header row and data below it".into());
      return;
    }
    self.change_filter(Some(crate::filter::AutoFilter::new(lo, hi)));
    let key = self.hint(Action::FilterColumn).unwrap_or_default();
    self.message = Some(format!(
      "AutoFilter on {lo}:{hi}: {key} on a column filters it"
    ));
  }

  /// Keys of the AutoFilter dialog.
  fn run_filter(&mut self, a: Action) {
    let Some(d) = self.filter_dialog.as_mut() else {
      self.mode = Mode::Navigate;
      return;
    };
    match a {
      Action::DialogNext => d.move_cursor(1),
      Action::DialogPrev => d.move_cursor(-1),
      Action::DialogLeft | Action::DialogRight => d.toggle(),
      Action::DialogDelete => d.delete(),
      Action::DialogCancel => {
        self.filter_dialog = None;
        self.mode = Mode::Navigate;
      }
      Action::DialogOk => {
        let d = d.clone();
        self.filter_dialog = None;
        self.mode = Mode::Navigate;
        let Some(mut f) = self.book.sheets[self.active_sheet].filter.clone() else {
          return;
        };
        let cf = d.result();
        if cf.is_empty() {
          f.columns.remove(&d.col);
        } else {
          f.columns.insert(d.col, cf);
        }
        self.change_filter(Some(f.clone()));
        let sheet = self.active_sheet;
        let shown = (f.lo.row + 1..=f.hi.row)
          .filter(|r| !self.book.row_hidden(sheet, *r))
          .count();
        self.message = Some(format!("{shown} of {} rows shown", f.hi.row - f.lo.row));
      }
      _ => {}
    }
  }

  // ---- hidden rows and columns

  /// Hide the selected rows or columns, unhide those in the selection, or all of them; one
  /// undo step. The cursor moves off hidden cells.
  fn hide(&mut self, a: Action) {
    let sheet = self.active_sheet;
    let (lo, hi) = self.selection();
    let s = &self.book.sheets[sheet];
    let old = (s.hidden_rows.clone(), s.hidden_cols.clone());
    let (mut rows, mut cols) = old.clone();
    match a {
      Action::HideRows => rows.extend(lo.row..=hi.row),
      Action::HideCols => cols.extend(lo.col..=hi.col),
      Action::Unhide => {
        rows.retain(|r| !(lo.row..=hi.row).contains(r));
        cols.retain(|c| !(lo.col..=hi.col).contains(c));
      }
      _ => {
        rows.clear();
        cols.clear();
      }
    }
    if (rows.clone(), cols.clone()) == old {
      self.message = Some(match a {
        Action::Unhide => {
          "Nothing hidden in the selection (select around hidden rows/columns)".into()
        }
        _ => "Nothing to change".into(),
      });
      return;
    }
    let loc = self.location();
    let s = &mut self.book.sheets[sheet];
    s.hidden_rows = rows.clone();
    s.hidden_cols = cols.clone();
    self.history.record(
      vec![Op::SetHidden {
        sheet: loc.sheet,
        old,
        new: (rows, cols),
      }],
      loc,
    );
    // Off hidden cells: the next visible row/column after (or before) the selection.
    self.anchor = None;
    let sheet = self.active_sheet;
    if self.book.row_hidden(sheet, self.cursor.row) {
      self.cursor.row = hi.row;
      self.move_cursor(0, 1);
    }
    if self.book.col_hidden(sheet, self.cursor.col) {
      self.cursor.col = hi.col;
      self.move_cursor(1, 0);
    }
  }

  // ---- find & replace

  /// Cells Find & Replace looks at, in order: (sheet index, address) row by row, sheet by
  /// sheet (the workbook from the active sheet on).
  fn replace_cells(&self, d: &ReplaceDialog) -> Vec<(usize, CellAddr)> {
    let n = self.book.sheets.len();
    let sheets: Vec<usize> = match d.scope {
      ReplaceScope::Workbook => (0..n).map(|k| (self.active_sheet + k) % n).collect(),
      _ => vec![self.active_sheet],
    };
    let mut out = Vec::new();
    for s in sheets {
      let mut cells: Vec<CellAddr> = self.book.sheets[s].cells.keys().copied().collect();
      if let (ReplaceScope::Selection, Some((lo, hi))) = (d.scope, d.selection) {
        cells.retain(|a| a.col >= lo.col && a.col <= hi.col && a.row >= lo.row && a.row <= hi.row);
      }
      cells.sort_by_key(|a| (a.row, a.col));
      out.extend(cells.into_iter().map(|a| (s, a)));
    }
    out
  }

  /// Keys of the Find & Replace dialog: OK replaces all, or one by one (find the next
  /// match; at a match replace it and find the next).
  fn run_replace(&mut self, a: Action) {
    let Some(d) = self.replace_dialog.as_mut() else {
      self.mode = Mode::Navigate;
      return;
    };
    match a {
      Action::DialogNext => d.move_field(1),
      Action::DialogPrev => d.move_field(-1),
      Action::DialogLeft => d.change(-1),
      Action::DialogRight => d.change(1),
      Action::DialogDelete => d.delete(),
      Action::DialogCancel => {
        self.replace_dialog = None;
        self.mode = Mode::Navigate;
      }
      Action::DialogOk => {
        let d = d.clone();
        if d.find.is_empty() {
          self.message = Some("Type the text to find".into());
          return;
        }
        self.find_query = d.find.clone();
        if d.one_by_one {
          self.replace_next(d);
        } else {
          self.replace_all(&d);
        }
      }
      _ => {}
    }
  }

  fn replace_all(&mut self, d: &ReplaceDialog) {
    let loc = self.location();
    let mut ops = Vec::new();
    let mut cells = 0;
    for (s, a) in self.replace_cells(d) {
      let raw = self.book.raw(s, a).to_string();
      if let Some(new) = d.apply(&raw) {
        self.set_cell_op(&mut ops, s, a, &new);
        cells += 1;
      }
    }
    if cells == 0 {
      self.message = Some(format!("\"{}\" not found", d.find));
      return;
    }
    self.history.record(ops, loc);
    self.replace_dialog = None;
    self.mode = Mode::Navigate;
    let undo = self.hint(Action::Undo).unwrap_or_default();
    self.message = Some(format!("Replaced in {cells} cell(s) ({undo} undoes)"));
  }

  /// One by one: at a match (the cursor cell) replace it, then move to the next match after
  /// the cursor (wrapping); the dialog stays open.
  fn replace_next(&mut self, mut d: ReplaceDialog) {
    if d.at_match {
      let (s, a) = (self.active_sheet, self.cursor);
      let raw = self.book.raw(s, a).to_string();
      if let Some(new) = d.apply(&raw) {
        let loc = self.location();
        let mut ops = Vec::new();
        self.set_cell_op(&mut ops, s, a, &new);
        self.history.record(ops, loc);
      }
    }
    let cells = self.replace_cells(&d);
    let here = (self.active_sheet, self.cursor);
    // The next match after the cursor in this order, wrapping around.
    let start = cells
      .iter()
      .position(|c| c.0 == here.0 && (c.1.row, c.1.col) > (here.1.row, here.1.col))
      .unwrap_or(0);
    let hit = cells[start..]
      .iter()
      .chain(&cells[..start])
      .find(|(s, a)| d.apply(self.book.raw(*s, *a)).is_some())
      .copied();
    match hit {
      Some((s, a)) => {
        if s != self.active_sheet {
          self.switch_sheet(s);
        }
        self.anchor = None;
        self.cursor = a;
        d.at_match = true;
        let ok = self
          .keymap
          .key_for(KeyMode::Dialog, Action::DialogOk)
          .unwrap_or_default();
        self.message = Some(format!("Match in {a}: {ok} replaces it and finds the next"));
      }
      None => {
        d.at_match = false;
        self.message = Some(format!("\"{}\": no (more) matches", d.find));
      }
    }
    self.replace_dialog = Some(d);
  }

  // ---- named ranges

  /// Open the name dialog: for name `index`, or a new name for the selection.
  fn open_name_dialog(&mut self, index: Option<usize>, from_manager: bool) {
    let (name, refers) = match index.and_then(|i| self.book.names.get(i)) {
      Some(n) => (n.name.clone(), n.refers_to()),
      None => {
        let (lo, hi) = self.selection();
        let n = crate::workbook::NamedRange {
          name: String::new(),
          sheet: self.book.sheets[self.active_sheet].name.clone(),
          lo,
          hi,
        };
        (String::new(), n.refers_to())
      }
    };
    self.name_dialog = Some(NameDialog {
      name,
      refers,
      field: 0,
      index,
      from_manager,
    });
    self.mode = Mode::NameEdit;
  }

  /// Replace the named ranges as one undo step.
  fn change_names(&mut self, names: Vec<crate::workbook::NamedRange>) {
    let loc = self.location();
    let old = self.book.set_names(names.clone());
    if old != names {
      self
        .history
        .record(vec![Op::SetNames { old, new: names }], loc);
    }
  }

  /// Change named ranges inside a larger change: `f` gives a replacement for a name (or
  /// `None` to keep it). Adds a `SetNames` op when anything changed.
  fn rewrite_names(
    &mut self,
    ops: &mut Vec<Op>,
    f: impl Fn(&crate::workbook::NamedRange) -> Option<crate::workbook::NamedRange>,
  ) {
    let old = self.book.names.clone();
    let new: Vec<_> = old
      .iter()
      .map(|n| f(n).unwrap_or_else(|| n.clone()))
      .collect();
    if new != old {
      self.book.set_names(new.clone());
      ops.push(Op::SetNames { old, new });
    }
  }

  /// Keys of the name list.
  fn run_names(&mut self, a: Action, item: usize) {
    let names = self.book.names.clone();
    let n = names.len();
    let item = item.min(n.saturating_sub(1));
    match a {
      Action::DialogNext | Action::DialogRight => {
        self.mode = Mode::Names {
          item: (item + 1).min(n.saturating_sub(1)),
        }
      }
      Action::DialogPrev | Action::DialogLeft => {
        self.mode = Mode::Names {
          item: item.saturating_sub(1),
        }
      }
      Action::DialogCancel => self.mode = Mode::Navigate,
      Action::DialogNew => self.open_name_dialog(None, true),
      Action::DialogOk if n > 0 => self.open_name_dialog(Some(item), true),
      Action::DialogDelete if n > 0 => {
        let mut new = names;
        new.remove(item);
        self.change_names(new);
        self.mode = Mode::Names {
          item: item.min(n.saturating_sub(2)),
        };
      }
      _ => {}
    }
  }

  /// Keys of the name dialog: OK checks the name (valid, unique) and the range (a sheet
  /// that exists; without one the active sheet).
  fn run_name_dialog(&mut self, a: Action) {
    let Some(d) = self.name_dialog.as_mut() else {
      self.mode = Mode::Navigate;
      return;
    };
    match a {
      Action::DialogNext | Action::DialogPrev => d.field = 1 - d.field,
      Action::DialogDelete => d.delete(),
      Action::DialogCancel => {
        let back = d.from_manager;
        self.name_dialog = None;
        self.mode = if back {
          Mode::Names { item: 0 }
        } else {
          Mode::Navigate
        };
      }
      Action::DialogOk => {
        let d = d.clone();
        let name = d.name.trim().to_string();
        if !crate::workbook::NamedRange::valid_name(&name) {
          self.message = Some(format!(
            "'{name}' is not a valid name (letters, digits, _ and ., not a cell address)"
          ));
          return;
        }
        let taken = self
          .book
          .names
          .iter()
          .enumerate()
          .any(|(i, n)| Some(i) != d.index && n.name.eq_ignore_ascii_case(&name));
        if taken {
          self.message = Some(format!("The name '{name}' already exists"));
          return;
        }
        let Some((sheet, lo, hi)) = chart::parse_data_range(&d.refers) else {
          self.message = Some(format!("Not a cell or range: {}", d.refers));
          return;
        };
        let sheet = match sheet {
          None => self.book.sheets[self.active_sheet].name.clone(),
          Some(s) => match self
            .book
            .sheets
            .iter()
            .find(|x| x.name.eq_ignore_ascii_case(&s))
          {
            Some(x) => x.name.clone(),
            None => {
              self.message = Some(format!("No sheet named '{s}'"));
              return;
            }
          },
        };
        let named = crate::workbook::NamedRange {
          name,
          sheet,
          lo,
          hi,
        };
        let mut names = self.book.names.clone();
        let item = match d.index {
          Some(i) if i < names.len() => {
            names[i] = named;
            i
          }
          _ => {
            names.push(named);
            names.len() - 1
          }
        };
        self.change_names(names);
        self.name_dialog = None;
        self.mode = if d.from_manager {
          Mode::Names { item }
        } else {
          Mode::Navigate
        };
      }
      _ => {}
    }
  }

  /// Keys of the Import/Export dialog.
  fn run_transfer(&mut self, a: Action) {
    let Some(d) = self.transfer_dialog.as_mut() else {
      self.mode = Mode::Navigate;
      return;
    };
    match a {
      Action::DialogNext => d.move_field(1),
      Action::DialogPrev => d.move_field(-1),
      Action::DialogLeft => d.change(-1),
      Action::DialogRight => d.change(1),
      Action::DialogDelete => d.delete(),
      Action::DialogOk => {
        let mut d = d.clone();
        let done = if d.export {
          self.export_data(&mut d)
        } else {
          self.import_data(&d)
        };
        if done {
          self.transfer_dialog = None;
          if matches!(self.mode, Mode::Transfer { .. }) {
            self.mode = Mode::Navigate;
          }
        } else {
          self.transfer_dialog = Some(d);
        }
      }
      Action::DialogCancel => {
        self.transfer_dialog = None;
        self.mode = Mode::Navigate;
      }
      _ => {}
    }
  }

  /// The cells of a range as export items: computed values (date/time cells as ISO text,
  /// errors as text), or the content as typed (`formulas`).
  fn export_items(&self, lo: CellAddr, hi: CellAddr, formulas: bool) -> Vec<Vec<Item>> {
    let sheet = self.active_sheet;
    let plain = NumberSettings::default();
    (lo.row..=hi.row)
      .map(|row| {
        (lo.col..=hi.col)
          .map(|col| {
            let a = CellAddr::new(col, row);
            if formulas {
              let raw = self.book.raw(sheet, a);
              return match raw {
                "" => Item::Empty,
                r if r.starts_with('=') => Item::Text(r.to_string()),
                r if r.eq_ignore_ascii_case("true") => Item::Bool(true),
                r if r.eq_ignore_ascii_case("false") => Item::Bool(false),
                r => r
                  .parse::<f64>()
                  .ok()
                  .filter(|n| n.is_finite())
                  .map_or_else(|| Item::Text(r.to_string()), Item::Number),
              };
            }
            let v = self.book.value(sheet, a);
            match v {
              Value::Empty => Item::Empty,
              Value::Bool(b) => Item::Bool(*b),
              Value::Number(n) => match self.book.display_format(sheet, a).number {
                Some(k @ (NumberKind::Date | NumberKind::Time | NumberKind::DateTime)) => {
                  let f = Format {
                    number: Some(k),
                    ..Default::default()
                  };
                  Item::Text(display_value(v, &f, &plain))
                }
                _ => Item::Number(*n),
              },
              other => Item::Text(other.display()),
            }
          })
          .collect()
      })
      .collect()
  }

  /// The used part of the active sheet: A1 to the last filled row and column (`None` when
  /// the sheet is empty).
  fn used_range(&self) -> Option<(CellAddr, CellAddr)> {
    let cells = &self.book.sheets[self.active_sheet].cells;
    let (mut rows, mut cols) = (0, 0);
    for a in cells.keys() {
      rows = rows.max(a.row + 1);
      cols = cols.max(a.col + 1);
    }
    (rows > 0).then(|| (CellAddr::default(), CellAddr::new(cols - 1, rows - 1)))
  }

  /// Write the export. `false` while waiting for the overwrite confirmation (or on an
  /// error, with a message).
  fn export_data(&mut self, d: &mut TransferDialog) -> bool {
    let format = d.format.unwrap_or(DataFormat::Csv);
    let path = expand_path_ext(&d.path, format.ext());
    let shown = path.display().to_string();
    if path.exists() && d.confirmed.as_deref() != Some(shown.as_str()) {
      d.confirmed = Some(shown);
      self.message = Some("File exists: Enter again overwrites it".into());
      return false;
    }
    let range = if d.scope_selection {
      Some(self.selection())
    } else {
      self.used_range()
    };
    let grid = match range {
      Some((lo, hi)) => self.export_items(lo, hi, d.formulas),
      None => Vec::new(),
    };
    let layout = if d.records && format != DataFormat::Csv {
      Layout::Records
    } else {
      Layout::Rows
    };
    let text = transfer::export(&grid, format, layout);
    let what = match range {
      Some((lo, hi)) => format!("{lo}:{hi}"),
      None => "nothing".into(),
    };
    match file::write_bytes_atomic(&path, text.as_bytes()) {
      Ok(()) => {
        self.message = Some(format!(
          "Exported {what} of '{}' to {} ({})",
          self.book.sheets[self.active_sheet].name,
          path.display(),
          format.name()
        ));
        true
      }
      Err(e) => {
        self.message = Some(format!("{e:#}"));
        false
      }
    }
  }

  /// Read a file into the sheet at the cursor or into a new sheet, as one undo step; the
  /// imported area is selected. Fields are read like typed input; plain numbers with `.`
  /// always count as numbers. `false` on an error (with a message).
  fn import_data(&mut self, d: &TransferDialog) -> bool {
    let path = expand_path(d.path.trim());
    let Some(format) = d.effective_format() else {
      self.message = Some("Choose a format, or use a file ending in .csv, .yaml or .json".into());
      return false;
    };
    let text = match std::fs::read_to_string(&path) {
      Ok(t) => t,
      Err(e) => {
        self.message = Some(format!("{}: {e}", path.display()));
        return false;
      }
    };
    let grid = match transfer::import(&text, format, d.delimiter) {
      Ok(g) => g,
      Err(e) => {
        self.message = Some(format!("{}: {e:#}", path.display()));
        return false;
      }
    };
    let width = grid.iter().map(Vec::len).max().unwrap_or(0) as u32;
    if grid.is_empty() || width == 0 {
      self.message = Some("Nothing to import".into());
      return false;
    }
    let from = if d.new_sheet {
      CellAddr::default()
    } else {
      self.cursor
    };
    if !self.check_room(from, width, grid.len() as u32) {
      return false;
    }
    let mut ops = Vec::new();
    let (sheet, at) = if d.new_sheet {
      // A new sheet named after the file.
      let stem = path.file_stem().map_or("Import".into(), |s| {
        s.to_string_lossy().replace(['!', '\'', '[', ']'], "")
      });
      let stem = if stem.trim().is_empty() {
        "Import".to_string()
      } else {
        stem
      };
      let mut name = stem.clone();
      let mut k = 2;
      while !self.book.sheet_name_free(&name, None) {
        name = format!("{stem} {k}");
        k += 1;
      }
      let index = self.book.add_sheet(&name);
      let id = self.book.sheets[index].id;
      ops.push(Op::AddSheet { id, index, name });
      self.switch_sheet(index);
      (index, CellAddr::default())
    } else {
      (self.active_sheet, self.cursor)
    };
    let loc = self.location();
    for (r, row) in grid.iter().enumerate() {
      for c in 0..width as usize {
        let addr = CellAddr::new(at.col + c as u32, at.row + r as u32);
        match row.get(c).unwrap_or(&Item::Empty) {
          Item::Empty => self.set_cell_op(&mut ops, sheet, addr, ""),
          Item::Number(n) => self.set_cell_op(&mut ops, sheet, addr, &transfer_number(*n)),
          Item::Bool(b) => {
            self.set_cell_op(&mut ops, sheet, addr, if *b { "TRUE" } else { "FALSE" })
          }
          Item::Text(t) => {
            // A plain number with `.` stays a number whatever the decimal separator.
            match t.trim().parse::<f64>() {
              Ok(n) if n.is_finite() && !t.trim().is_empty() => {
                self.set_cell_op(&mut ops, sheet, addr, &transfer_number(n))
              }
              _ => self.store_typed(&mut ops, sheet, addr, t),
            }
          }
        }
      }
    }
    self.history.record(ops, loc);
    self.select_pasted(at, width, grid.len() as u32);
    let undo = self.hint(Action::Undo).unwrap_or_default();
    self.message = Some(format!(
      "Imported {} x {} cells from {} ({undo} undoes)",
      width,
      grid.len(),
      path.display()
    ));
    true
  }

  /// Suggested CSV file: `<file stem>-<sheet>.csv` next to the workbook, or `<sheet>.csv`.
  fn csv_suggestion(&self) -> String {
    self.export_suggestion(".csv")
  }

  /// `<workbook stem>-<sheet><suffix>` next to the workbook, or `<sheet><suffix>`.
  fn export_suggestion(&self, suffix: &str) -> String {
    let sheet = self.book.sheets[self.active_sheet]
      .name
      .replace(['/', '\\'], "_");
    match &self.path {
      Some(p) => {
        let name = p.file_name().unwrap_or_default().to_string_lossy();
        let stem = name
          .strip_suffix(FILE_EXT)
          .or_else(|| name.rsplit_once('.').map(|(s, _)| s))
          .unwrap_or(&name);
        p.with_file_name(format!("{stem}-{sheet}{suffix}"))
          .display()
          .to_string()
      }
      None => format!("{sheet}{suffix}"),
    }
  }

  /// Export the active sheet's data as CSV. An existing file is only overwritten after the
  /// prompt asked again (`overwrite`).
  /// Print the selection, or the sheet's used area (with its charts), to a PDF file.
  /// Print (command line): the selection, else the sheet's print area, else its used area,
  /// with the sheet's page setup.
  fn print_pdf(&mut self, name: &str, overwrite: bool) {
    let path = expand_path_ext(name, ".pdf");
    if path.exists() && !overwrite {
      self.start_prompt(PromptKind::PrintPdf { overwrite: true }, name);
      return;
    }
    let sheet = self.active_sheet;
    let range = if self.has_range() {
      Some(self.selection())
    } else {
      self.book.sheets[sheet]
        .print
        .area
        .or_else(|| pdf::used_range(&self.book, sheet))
    };
    self.write_pdf(&path, range);
  }

  /// Open the Print dialog: the selection (or the sheet's print area) and its page setup.
  fn open_print_dialog(&mut self) {
    let sheet = self.active_sheet;
    let settings = self.book.sheets[sheet].print;
    let area = if self.has_range() {
      let (lo, hi) = self.selection();
      format!("{lo}:{hi}")
    } else {
      settings
        .area
        .map_or(String::new(), |(lo, hi)| format!("{lo}:{hi}"))
    };
    let file = self.export_suggestion(".pdf");
    self.print_dialog = Some(PrintDialog::new(area, settings, file));
    self.mode = Mode::Print;
  }

  /// Keys of the Print dialog: OK stores the page setup with the sheet (one undo step when
  /// it changed) and prints.
  fn run_print(&mut self, a: Action) {
    let Some(d) = self.print_dialog.as_mut() else {
      self.mode = Mode::Navigate;
      return;
    };
    match a {
      Action::DialogNext => d.move_field(1),
      Action::DialogPrev => d.move_field(-1),
      Action::DialogLeft => d.change(-1),
      Action::DialogRight => d.change(1),
      Action::DialogDelete => d.delete(),
      Action::DialogCancel => {
        self.print_dialog = None;
        self.mode = Mode::Navigate;
      }
      Action::DialogOk => {
        let settings = match d.result() {
          Ok(s) => s,
          Err(e) => {
            self.message = Some(e);
            return;
          }
        };
        let path = expand_path_ext(d.file.trim(), ".pdf");
        if path.exists() && !d.overwrite {
          d.overwrite = true;
          let key = self
            .keymap
            .key_for(KeyMode::Dialog, Action::DialogOk)
            .unwrap_or_default();
          self.message = Some(format!(
            "{} exists: {key} again overwrites it",
            path.display()
          ));
          return;
        }
        self.print_dialog = None;
        self.mode = Mode::Navigate;
        let sheet = self.active_sheet;
        let old = self.book.sheets[sheet].print;
        if old != settings {
          let loc = self.location();
          self.book.sheets[sheet].print = settings;
          self.history.record(
            vec![Op::SetPrint {
              sheet: loc.sheet,
              old,
              new: settings,
            }],
            loc,
          );
        }
        let range = settings.area.or_else(|| pdf::used_range(&self.book, sheet));
        self.write_pdf(&path, range);
      }
      _ => {}
    }
  }

  /// Print a range of the active sheet with its page setup (and its charts) to a PDF.
  fn write_pdf(&mut self, path: &std::path::Path, range: Option<(CellAddr, CellAddr)>) {
    let sheet = self.active_sheet;
    self.book.refit(sheet);
    let Some((lo, hi)) = range else {
      self.message = Some("Nothing to print on this sheet".into());
      return;
    };
    // Charts anchored in the range, rendered at 2 x 18 x 36 pixels per cell.
    let charts = self.book.sheets[sheet]
      .charts
      .clone()
      .into_iter()
      .filter(|c| {
        (lo.col..=hi.col).contains(&c.anchor.col) && (lo.row..=hi.row).contains(&c.anchor.row)
      })
      .filter_map(|c| {
        let mut job = self.chart_job(&c, (18, 36));
        job.colors = chart::ChartColors::default();
        let rgb = job.rgb().ok()?;
        Some(pdf::ChartImage {
          anchor: c.anchor,
          cols: c.width,
          rows: c.height,
          image: pdf::Image {
            px_w: job.px_w,
            px_h: job.px_h,
            rgb,
          },
        })
      })
      .collect();
    let title = self.book.sheets[sheet].name.clone();
    let settings = self.book.sheets[sheet].print;
    let (bytes, pages) = pdf::print(pdf::PrintJob {
      settings: &settings,
      book: &self.book,
      sheet,
      lo,
      hi,
      numbers: &self.numbers,
      title,
      charts,
    });
    self.message = Some(match file::write_bytes_atomic(path, &bytes) {
      Ok(()) => format!(
        "Printed {lo}:{hi} to {} ({pages} page{})",
        path.display(),
        if pages == 1 { "" } else { "s" }
      ),
      Err(e) => format!("{e:#}"),
    });
  }

  fn export_csv(&mut self, name: &str, overwrite: bool) {
    let path = expand_path_ext(name, ".csv");
    if path.exists() && !overwrite {
      self.start_prompt(PromptKind::ExportCsv { overwrite: true }, name);
      return;
    }
    self.message = Some(
      match file::export_csv(&self.book, self.active_sheet, &path) {
        Ok(()) => format!(
          "Exported sheet '{}' to {}",
          self.book.sheets[self.active_sheet].name,
          path.display()
        ),
        Err(e) => format!("{e:#}"),
      },
    );
  }

  /// Tab in the command line: complete the command name to the longest common prefix of the
  /// matching names (with a space after a unique one).
  fn complete_command(&mut self) {
    let text = self.prompt.as_string();
    if text.contains(char::is_whitespace) {
      return;
    }
    let names: Vec<&str> = command_matches(&text).iter().map(|(n, _)| *n).collect();
    let Some(first) = names.first() else { return };
    let common = names.iter().fold(first.to_string(), |acc, n| {
      acc
        .chars()
        .zip(n.chars())
        .take_while(|(a, b)| a == b)
        .map(|(a, _)| a)
        .collect()
    });
    let done = if names.len() == 1 {
      format!("{common} ")
    } else {
      common
    };
    if done.len() >= text.len() {
      self.prompt.start(&done);
    }
  }

  /// Go to a cell or select a range, also on another sheet: `B7`, `A1:C5`, `Data!B2`,
  /// `'My Sheet'!A1:B3` (`$` allowed).
  fn go_to_target(&mut self, target: &str) {
    let (sheet, start, end) = match formula::parse(target) {
      Ok(Expr::Ref { sheet, cell }) => (sheet, cell.addr, None),
      Ok(Expr::Range { sheet, start, end }) => (sheet, start.addr, Some(end.addr)),
      // A named range: its sheet and rectangle.
      Ok(Expr::Name(n)) => match self
        .book
        .names
        .iter()
        .find(|x| x.name.eq_ignore_ascii_case(&n))
      {
        Some(x) if !x.sheet.is_empty() => (Some(x.sheet.clone()), x.lo, Some(x.hi)),
        _ => {
          self.message = Some(format!("Not a cell, range or name: {n}"));
          return;
        }
      },
      _ => {
        self.message = Some(format!("Not a cell, range or name: {target}"));
        return;
      }
    };
    if let Some(name) = sheet {
      let Some(index) = self
        .book
        .sheets
        .iter()
        .position(|s| s.name.eq_ignore_ascii_case(&name))
      else {
        self.message = Some(format!("No sheet named '{name}'"));
        return;
      };
      if index != self.active_sheet {
        self.switch_sheet(index);
      }
    }
    match end {
      None => {
        self.anchor = None;
        self.cursor = start;
      }
      Some(end) => {
        let lo = CellAddr::new(start.col.min(end.col), start.row.min(end.row));
        let hi = CellAddr::new(start.col.max(end.col), start.row.max(end.row));
        self.cursor = lo;
        self.anchor = (lo != hi).then_some(hi);
      }
    }
  }

  /// Move to the next (or previous) cell of the workbook whose content or displayed value
  /// contains the search text (case-insensitive): row by row, then the next sheet (in tab
  /// order), wrapping around. Spilled values count. `include` also accepts the cursor cell
  /// itself (a new search starts there).
  fn find(&mut self, forward: bool, include: bool) {
    let q = self.find_query.to_lowercase();
    if q.is_empty() {
      self.message = Some("Nothing to find (Find… sets the search text)".into());
      return;
    }
    let mut hits: Vec<(usize, CellAddr)> = Vec::new();
    for sheet in 0..self.book.sheets.len() {
      let s = &self.book.sheets[sheet];
      let shown = |a: CellAddr, v: &Value| {
        let f = self.book.display_format(sheet, a);
        display_value(v, &f, &self.numbers)
          .to_lowercase()
          .contains(&q)
      };
      for (a, c) in &s.cells {
        if c.raw.to_lowercase().contains(&q) || shown(*a, &c.value) {
          hits.push((sheet, *a));
        }
      }
      for (a, (_, v)) in &s.spills {
        if shown(*a, v) {
          hits.push((sheet, *a));
        }
      }
    }
    if hits.is_empty() {
      self.message = Some(format!("\"{}\" not found", self.find_query));
      return;
    }
    let key = |h: &(usize, CellAddr)| (h.0, h.1.row, h.1.col);
    hits.sort_by_key(key);
    hits.dedup();
    let cur = (self.active_sheet, self.cursor.row, self.cursor.col);
    let i = if forward {
      hits
        .iter()
        .position(|a| if include { key(a) >= cur } else { key(a) > cur })
        .unwrap_or(0)
    } else {
      hits
        .iter()
        .rposition(|a| if include { key(a) <= cur } else { key(a) < cur })
        .unwrap_or(hits.len() - 1)
    };
    let (sheet, addr) = hits[i];
    if sheet != self.active_sheet {
      self.switch_sheet(sheet);
    }
    self.anchor = None;
    self.cursor = addr;
    let on = if self.book.sheets.len() > 1 {
      format!(" ({})", self.book.sheets[sheet].name)
    } else {
      String::new()
    };
    self.message = Some(format!(
      "\"{}\": {} of {}{on}",
      self.find_query,
      i + 1,
      hits.len()
    ));
  }

  /// Fill down (`Axis::Row`) or right (`Axis::Col`) like common spreadsheets, as one undo step: the first
  /// row (column) of the selection is copied into the rest of it, with content (formulas
  /// shifted like copies) and cell format. With a single row (column) selected, the row
  /// (column) before it is the source.
  fn fill(&mut self, axis: Axis) {
    let sheet = self.active_sheet;
    let (lo, hi) = self.selection();
    let (src, first) = if axis.get(lo) == axis.get(hi) {
      if axis.get(lo) == 0 {
        self.message = Some("Nothing to fill from".into());
        return;
      }
      (axis.get(lo) - 1, axis.get(lo))
    } else {
      (axis.get(lo), axis.get(lo) + 1)
    };
    // Positions across the fill direction.
    let across = match axis {
      Axis::Row => lo.col..=hi.col,
      Axis::Col => lo.row..=hi.row,
    };
    let at = |along: u32, x: u32| match axis {
      Axis::Row => CellAddr::new(x, along),
      Axis::Col => CellAddr::new(along, x),
    };
    let loc = self.location();
    let mut ops = Vec::new();
    for x in across {
      let from = at(src, x);
      let raw = self.book.raw(sheet, from).to_string();
      let format = self.book.format(sheet, from);
      for along in first..=axis.get(hi) {
        let to = at(along, x);
        let d = along as i64 - src as i64;
        let (dc, dr) = match axis {
          Axis::Row => (0, d),
          Axis::Col => (d, 0),
        };
        let new = match raw.strip_prefix('=') {
          Some(f) => format!("={}", shift_references(f, dc, dr)),
          None => raw.clone(),
        };
        self.set_cell_op(&mut ops, sheet, to, &new);
        self.set_format_op(&mut ops, sheet, to, format);
      }
    }
    self.history.record(ops, loc);
  }

  /// Fill series down (`Axis::Row`) or right: in each column (row) of the selection, the
  /// filled cells at its start are the start values, the rest of the selection continues
  /// them (`series::extend`); formulas and values without a pattern repeat (formulas shifted
  /// like copies). Formats repeat with the values. One undo step.
  fn fill_series(&mut self, axis: Axis) {
    let sheet = self.active_sheet;
    let (lo, hi) = self.selection();
    let across = match axis {
      Axis::Row => lo.col..=hi.col,
      Axis::Col => lo.row..=hi.row,
    };
    let at = |along: u32, x: u32| match axis {
      Axis::Row => CellAddr::new(x, along),
      Axis::Col => CellAddr::new(along, x),
    };
    let (start, end) = (axis.get(lo), axis.get(hi));
    let loc = self.location();
    let mut ops = Vec::new();
    for x in across {
      let seeds: Vec<CellAddr> = (start..=end)
        .map(|along| at(along, x))
        .take_while(|a| !self.book.raw(sheet, *a).is_empty())
        .collect();
      let targets: Vec<CellAddr> = (start + seeds.len() as u32..=end)
        .map(|along| at(along, x))
        .collect();
      self.fill_cells(&mut ops, sheet, &seeds, &targets);
    }
    if ops.is_empty() {
      self.message = Some("Select the start values and the cells to fill".into());
      return;
    }
    self.history.record(ops, loc);
  }

  /// Continue the values of `seeds` (cells in order along a row or column) into `targets`
  /// (in the same direction): `series::extend` when the seeds form a series, otherwise the
  /// seeds repeat, formulas shifted like copies (by the distance from their seed). Formats
  /// repeat with the values.
  fn fill_cells(
    &mut self,
    ops: &mut Vec<Op>,
    sheet: usize,
    seeds: &[CellAddr],
    targets: &[CellAddr],
  ) {
    let n = seeds.len();
    if n == 0 || targets.is_empty() {
      return;
    }
    let data: Vec<(String, Format)> = seeds
      .iter()
      .map(|a| {
        (
          self.book.raw(sheet, *a).to_string(),
          self.book.format(sheet, *a),
        )
      })
      .collect();
    let raws: Vec<&str> = data.iter().map(|(r, _)| r.as_str()).collect();
    let series = if raws.iter().any(|r| r.starts_with('=') || r.is_empty()) {
      None
    } else {
      series::extend(&raws, targets.len())
    };
    for (k, &t) in targets.iter().enumerate() {
      let (raw, format) = &data[k % n];
      let seed = seeds[k % n];
      let new = match &series {
        Some(values) => values[k].clone(),
        None => match raw.strip_prefix('=') {
          Some(f) => {
            let dc = t.col as i64 - seed.col as i64;
            let dr = t.row as i64 - seed.row as i64;
            format!("={}", shift_references(f, dc, dr))
          }
          None => raw.clone(),
        },
      };
      self.set_cell_op(ops, sheet, t, &new);
      self.set_format_op(ops, sheet, t, *format);
    }
  }

  /// The block `lo`..`hi` extended by dragging its fill handle to `target`: down, up, right
  /// or left, whichever way the target is furthest outside; `None` inside the block.
  fn fill_extent(lo: CellAddr, hi: CellAddr, t: CellAddr) -> Option<(CellAddr, CellAddr)> {
    let down = t.row.saturating_sub(hi.row);
    let up = lo.row.saturating_sub(t.row);
    let right = t.col.saturating_sub(hi.col);
    let left = lo.col.saturating_sub(t.col);
    let most = down.max(up).max(right).max(left);
    if most == 0 {
      None
    } else if most == down {
      Some((lo, CellAddr::new(hi.col, t.row)))
    } else if most == up {
      Some((CellAddr::new(lo.col, t.row), hi))
    } else if most == right {
      Some((lo, CellAddr::new(t.col, hi.row)))
    } else {
      Some((CellAddr::new(t.col, lo.row), hi))
    }
  }

  /// Fill the extension of `lo`..`hi` to `to` by series (the fill handle): down/right the
  /// block's cells are the start values in order, up/left in reverse order (the series
  /// continues backwards). One undo step; the whole area is selected.
  fn fill_handle_drop(&mut self, lo: CellAddr, hi: CellAddr, to: (CellAddr, CellAddr)) {
    let sheet = self.active_sheet;
    let loc = self.location();
    let mut ops = Vec::new();
    let (tlo, thi) = to;
    if thi.row > hi.row || tlo.row < lo.row {
      for c in lo.col..=hi.col {
        let (seeds, targets): (Vec<CellAddr>, Vec<CellAddr>) = if thi.row > hi.row {
          (
            (lo.row..=hi.row).map(|r| CellAddr::new(c, r)).collect(),
            (hi.row + 1..=thi.row)
              .map(|r| CellAddr::new(c, r))
              .collect(),
          )
        } else {
          (
            (lo.row..=hi.row)
              .rev()
              .map(|r| CellAddr::new(c, r))
              .collect(),
            (tlo.row..lo.row)
              .rev()
              .map(|r| CellAddr::new(c, r))
              .collect(),
          )
        };
        self.fill_cells(&mut ops, sheet, &seeds, &targets);
      }
    } else {
      for r in lo.row..=hi.row {
        let (seeds, targets): (Vec<CellAddr>, Vec<CellAddr>) = if thi.col > hi.col {
          (
            (lo.col..=hi.col).map(|c| CellAddr::new(c, r)).collect(),
            (hi.col + 1..=thi.col)
              .map(|c| CellAddr::new(c, r))
              .collect(),
          )
        } else {
          (
            (lo.col..=hi.col)
              .rev()
              .map(|c| CellAddr::new(c, r))
              .collect(),
            (tlo.col..lo.col)
              .rev()
              .map(|c| CellAddr::new(c, r))
              .collect(),
          )
        };
        self.fill_cells(&mut ops, sheet, &seeds, &targets);
      }
    }
    if !ops.is_empty() {
      self.history.record(ops, loc);
    }
    self.cursor = tlo;
    self.anchor = (tlo != thi).then_some(thi);
  }

  /// Open the setup dialog with the settings of `config.yaml`.
  fn open_settings(&mut self) {
    let Some(dir) = self.config_dir.clone() else {
      self.message = Some("No config directory: settings cannot be saved".into());
      return;
    };
    let themes = config::theme_names(Some(&dir));
    self.settings_dialog = Some(SettingsDialog::new(config::read_config(&dir), themes));
    self.styles_before = Some(self.styles.clone());
    self.mode = Mode::Settings;
  }

  /// Show the dialog's theme right away when it differs from `before`.
  fn preview_theme(&mut self, before: Option<String>) {
    let Some(d) = &self.settings_dialog else {
      return;
    };
    if before.as_ref() == Some(&d.config.theme) {
      return;
    }
    let truecolor = self.styles.truecolor;
    match config::theme_styles(self.config_dir.as_deref(), &d.config.theme, truecolor) {
      Ok(styles) => self.styles = styles,
      Err(e) => self.message = Some(e),
    }
  }

  fn run_settings_dialog(&mut self, a: Action) {
    let Some(d) = self.settings_dialog.as_mut() else {
      self.mode = Mode::Navigate;
      return;
    };
    let theme = Some(d.config.theme.clone());
    match a {
      Action::DialogNext => d.move_field(1),
      Action::DialogPrev => d.move_field(-1),
      Action::DialogLeft => d.change(-1),
      Action::DialogRight => d.change(1),
      Action::DialogDelete => d.delete(),
      Action::DialogOk => {
        let config = match d.result() {
          Ok(c) => c,
          Err(e) => {
            self.message = Some(e);
            return;
          }
        };
        let dir = self.config_dir.clone().expect("dialog needs a config dir");
        if let Err(e) = config::save_settings(&dir, &config) {
          self.message = Some(e);
          return;
        }
        let settings = Settings::load_from(Some(&dir), self.styles.truecolor);
        self.apply_settings(settings);
        self.settings_dialog = None;
        self.styles_before = None;
        self.mode = Mode::Navigate;
        if self.message.is_none() {
          self.message = Some(format!(
            "Settings saved in {}",
            dir.join("config.yaml").display()
          ));
        }
        return;
      }
      Action::DialogCancel => {
        if let Some(styles) = self.styles_before.take() {
          self.styles = styles;
        }
        self.settings_dialog = None;
        self.mode = Mode::Navigate;
        return;
      }
      _ => {}
    }
    self.preview_theme(theme);
  }

  /// Use newly loaded settings (after the setup dialog); load problems go to the status line.
  fn apply_settings(&mut self, s: Settings) {
    self.keymap = s.keymap;
    self.styles = s.styles;
    self.numbers = s.numbers;
    self.undo_limit = s.undo_limit;
    self.history.set_limit(s.undo_limit);
    self.key_timeout = s.key_timeout;
    self.system_clipboard = s.system_clipboard;
    self.autosave_every = s.autosave;
    self.autosave_due = None;
    self.backup_on_save = s.backup_on_save;
    self.autocomplete = s.autocomplete;
    if s.mouse != self.mouse {
      self.mouse = s.mouse;
      self.outbox.push(mouse_sequence(s.mouse));
    }
    self.message = (!s.messages.is_empty()).then(|| s.messages.join(" | "));
  }

  // ---- mouse

  /// The cell at a screen position and the screen x within the sheet (from column A).
  fn hit(&self, x: u16, y: u16) -> Option<(CellAddr, u64)> {
    let l = &self.table_layout;
    let &(row, _) = l.rows.iter().find(|(_, ry)| *ry == y)?;
    let &(col, cx, _) = l.cols.iter().find(|(_, cx, w)| x >= *cx && x < cx + w)?;
    let vx = self.book.col_x(self.active_sheet, col) + (x - cx) as u64;
    Some((CellAddr::new(col, row), vx))
  }

  /// Screen rectangle of a chart in sheet coordinates: (x0, width, row0, height).
  fn chart_rect(&self, item: usize) -> Option<(u64, u64, u32, u32)> {
    let c = self.book.sheets[self.active_sheet].charts.get(item)?;
    let x0 = self.book.col_x(self.active_sheet, c.anchor.col);
    Some((x0, c.width as u64, c.anchor.row, c.height as u32))
  }

  /// Mouse input: in navigate mode a click moves the cursor, dragging selects, the wheel
  /// scrolls; dragging a chart moves it, its bottom-right corner (or the frame's corner of
  /// the selected chart) resizes it. Ignored in other modes.
  pub fn handle_mouse(&mut self, kind: MouseEventKind, x: u16, y: u16) {
    // The wheel scrolls the text of the help window.
    if let (Mode::Help, Some(v)) = (self.mode, self.help_view.as_mut()) {
      match kind {
        MouseEventKind::ScrollUp => v.scroll_by(-3),
        MouseEventKind::ScrollDown => v.scroll_by(3),
        _ => {}
      }
      return;
    }
    // The menu bar: a click on a title opens that menu (closes it when it is open), a click
    // beside the titles closes an open menu.
    let menus_allowed = matches!(
      self.mode,
      Mode::Navigate | Mode::Chart { .. } | Mode::Menu { .. } | Mode::Context { .. }
    );
    let bar_y = self.menu_titles.borrow().0;
    if menus_allowed && kind == MouseEventKind::Down(MouseButton::Left) && y == bar_y {
      let title = self
        .menu_titles
        .borrow()
        .1
        .iter()
        .position(|(x0, x1)| (*x0..*x1).contains(&x));
      if let Mode::Chart { .. } = self.mode {
        self.finish_chart_session();
      }
      match (title, self.mode) {
        (Some(i), Mode::Menu { menu, .. }) if menu == i => self.mode = Mode::Navigate,
        (Some(i), _) => self.open_menu(i),
        (None, _) => self.mode = Mode::Navigate,
      }
      return;
    }
    // An open drop-down: a click on an item runs it, elsewhere closes the menu.
    if let Mode::Menu { menu, .. } = self.mode {
      if let MouseEventKind::Down(_) = kind {
        if kind == MouseEventKind::Down(MouseButton::Left)
          && let Some((bx, by, bw, bh, offset)) = self.menu_box.get()
          && x > bx
          && x + 1 < bx + bw
          && y > by
          && y + 1 < by + bh
        {
          let item = offset + (y - by - 1) as usize;
          if MENUS[menu]
            .items
            .get(item)
            .is_some_and(|i| i.is_selectable())
          {
            self.mode = Mode::Menu { menu, item };
            self.select_menu_item();
          }
          return;
        }
        self.mode = Mode::Navigate;
      }
      return;
    }
    // An open context menu: a click on an item runs it, a click elsewhere closes the menu
    // (a right click opens it again there).
    if let Mode::Context { .. } = self.mode {
      match kind {
        MouseEventKind::Down(MouseButton::Left) => {
          if let Some((bx, by, bw, bh, offset)) = self.context_box.get()
            && x > bx
            && x + 1 < bx + bw
            && y > by
            && y + 1 < by + bh
          {
            let item = offset + (y - by - 1) as usize;
            if CONTEXT.items.get(item).is_some_and(|i| i.is_selectable()) {
              if let Mode::Context { x: cx, y: cy, .. } = self.mode {
                self.mode = Mode::Context { item, x: cx, y: cy };
              }
              self.select_context_item();
            }
            return;
          }
          self.mode = Mode::Navigate;
          return;
        }
        MouseEventKind::Down(MouseButton::Right) => self.mode = Mode::Navigate,
        _ => return,
      }
    }
    if self.mode == Mode::Edit {
      self.edit_mouse(kind, x, y);
      return;
    }
    let chart_mode = matches!(self.mode, Mode::Chart { .. });
    if self.mode != Mode::Navigate && !chart_mode {
      return;
    }
    // The sheet tabs: a click switches to the sheet; `‹` / `›` go to the previous / next.
    let tabs_y = self.sheet_tabs.borrow().0;
    if y == tabs_y && tabs_y > 0 {
      if kind == MouseEventKind::Down(MouseButton::Left) {
        let hit = self
          .sheet_tabs
          .borrow()
          .1
          .iter()
          .find(|(_, x0, x1)| (*x0..*x1).contains(&x))
          .map(|t| t.0);
        if let Some(i) = hit {
          if chart_mode {
            self.finish_chart_session();
            self.mode = Mode::Navigate;
          }
          let n = self.book.sheets.len();
          let target = match i {
            usize::MAX => self.active_sheet.saturating_sub(1),
            i if i == usize::MAX - 1 => (self.active_sheet + 1).min(n - 1),
            i => i,
          };
          self.message = None;
          if target != self.active_sheet {
            self.switch_sheet(target);
          }
        }
      }
      return;
    }
    self.pending.clear();
    self.pending_since = None;
    match kind {
      MouseEventKind::Down(MouseButton::Left) => {
        self.message = None;
        self.drag = None;
        // A `+` marker of a collapsed group in the row or column header expands it.
        let l = &self.table_layout;
        if let Some(&(_, x0, _)) = l.cols.first()
          && x < x0
          && let Some(&(row, _)) = l.rows.iter().find(|(_, ry)| *ry == y)
        {
          self.expand_before(true, row);
          return;
        }
        if let Some(&(_, y0)) = l.rows.first()
          && y + 1 == y0
          && let Some(&(col, _, _)) = l.cols.iter().find(|(_, cx, w)| x >= *cx && x < cx + w)
        {
          self.expand_before(false, col);
          return;
        }
        // The fill handle at the selection's bottom-right corner.
        if self.mode == Mode::Navigate && self.fill_handle.get() == Some((x, y)) {
          let (lo, hi) = self.selection();
          self.drag = Some(Drag::Fill { lo, hi, to: None });
          return;
        }
        // A click into another pane makes it the active one.
        if let Some(&(pane, _)) = self
          .pane_rects
          .iter()
          .find(|(_, r)| x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height)
          && self.split.is_some_and(|s| s.active != pane)
        {
          self.activate_pane(pane);
        }
        let Some((addr, vx)) = self.hit(x, y) else {
          return;
        };
        if let Some((item, d)) = self.grab_chart(addr.row, vx, !chart_mode) {
          self.select_chart_by_mouse(item);
          self.drag = Some(d);
          return;
        }
        if chart_mode {
          // A click beside the chart ends chart mode.
          self.finish_chart_session();
          self.mode = Mode::Navigate;
        }
        self.cursor = addr;
        self.anchor = None;
        self.drag = Some(Drag::Select { start: addr });
        // A merged cell: its top-left.
        self.snap_cursor();
      }
      MouseEventKind::Drag(MouseButton::Left) => {
        let (Some(drag), Some((addr, vx))) = (self.drag, self.hit(x, y)) else {
          return;
        };
        let sheet = self.active_sheet;
        match drag {
          Drag::Select { start } => {
            self.anchor = (addr != start).then_some(start);
            self.cursor = addr;
          }
          // Only in edit mode (`edit_mouse`).
          Drag::Point { .. } => {}
          // The fill handle: the selection shows the extended block.
          Drag::Fill { lo, hi, .. } => {
            let to = Self::fill_extent(lo, hi, addr);
            self.drag = Some(Drag::Fill { lo, hi, to });
            let (a, b) = to.unwrap_or((lo, hi));
            self.cursor = a;
            self.anchor = (a != b).then_some(b);
          }
          Drag::Move { item, dx, dy, .. } => {
            let col = self.book.col_at_x(sheet, vx.saturating_sub(dx));
            if let Some(c) = self.book.sheets[sheet].charts.get_mut(item) {
              c.anchor = CellAddr::new(col, addr.row.saturating_sub(dy));
            }
          }
          Drag::Resize { item, .. } => {
            let Some((x0, _, row0, _)) = self.chart_rect(item) else {
              return;
            };
            let clamp = |v: i64, min: u16| v.clamp(min as i64, chart::MAX_SIZE as i64) as u16;
            if let Some(c) = self.book.sheets[sheet].charts.get_mut(item) {
              c.width = clamp(vx as i64 - x0 as i64 + 1, chart::MIN_WIDTH);
              c.height = clamp(addr.row as i64 - row0 as i64 + 1, chart::MIN_HEIGHT);
            }
          }
        }
      }
      MouseEventKind::Up(MouseButton::Left) => {
        // The fill handle: fill the extension by series.
        if let Some(Drag::Fill { lo, hi, to }) = self.drag {
          self.drag = None;
          match to {
            Some(to) => self.fill_handle_drop(lo, hi, to),
            None => {
              self.cursor = lo;
              self.anchor = (lo != hi).then_some(hi);
            }
          }
          return;
        }
        // The format painter applies to the clicked or dragged cells.
        if matches!(self.drag, Some(Drag::Select { .. })) && self.painter.is_some() {
          self.drag = None;
          self.apply_painter();
          return;
        }
        // A drag that started chart mode is one undo step and ends it again.
        if let Some(
          Drag::Move {
            from_navigate: true,
            ..
          }
          | Drag::Resize {
            from_navigate: true,
            ..
          },
        ) = self.drag.take()
        {
          self.finish_chart_session();
          self.mode = Mode::Navigate;
        }
      }
      // Right click: the context menu for the selection when clicked inside it, otherwise
      // for the clicked cell (the cursor moves there).
      MouseEventKind::Down(MouseButton::Right) => {
        let Some((addr, _)) = self.hit(x, y) else {
          return;
        };
        if chart_mode {
          self.finish_chart_session();
          self.mode = Mode::Navigate;
        }
        self.drag = None;
        let (lo, hi) = self.selection();
        let inside = (lo.col..=hi.col).contains(&addr.col) && (lo.row..=hi.row).contains(&addr.row);
        if !inside {
          self.cursor = addr;
          self.anchor = None;
          self.snap_cursor();
        }
        self.message = None;
        self.open_context(x, y);
      }
      MouseEventKind::ScrollDown if !chart_mode => self.move_cursor(0, 3),
      MouseEventKind::ScrollUp if !chart_mode => self.move_cursor(0, -3),
      _ => {}
    }
  }

  /// The drag that starts at a sheet position on a chart (topmost first), if any.
  fn grab_chart(&self, row: u32, vx: u64, from_navigate: bool) -> Option<(usize, Drag)> {
    // The frame's bottom-right corner of the selected chart.
    if let Mode::Chart { item } = self.mode
      && let Some((x0, w, row0, h)) = self.chart_rect(item)
      && vx == x0 + w
      && row == row0 + h
    {
      return Some((
        item,
        Drag::Resize {
          item,
          from_navigate,
        },
      ));
    }
    let n = self.book.sheets[self.active_sheet].charts.len();
    (0..n).rev().find_map(|item| {
      let (x0, w, row0, h) = self.chart_rect(item)?;
      if vx < x0 || vx >= x0 + w || row < row0 || row >= row0 + h {
        return None;
      }
      let drag = if vx == x0 + w - 1 && row == row0 + h - 1 {
        Drag::Resize {
          item,
          from_navigate,
        }
      } else {
        Drag::Move {
          item,
          dx: vx - x0,
          dy: row - row0,
          from_navigate,
        }
      };
      Some((item, drag))
    })
  }

  /// Select a chart without moving the view (the mouse is on it).
  fn select_chart_by_mouse(&mut self, item: usize) {
    if self.chart_session.is_none() {
      self.chart_session = Some(ChartSession {
        before: self.book.sheets[self.active_sheet].charts.clone(),
        cursor: self.cursor,
      });
    }
    self.anchor = None;
    self.mode = Mode::Chart { item };
  }

  // ---- charts

  /// What a cell of the active sheet holds, for guessing a chart's layout.
  fn cell_kind(&self, addr: CellAddr) -> CellKind {
    self.cell_kind_in(self.active_sheet, addr)
  }

  /// The sheet a chart of the active sheet reads its data from (`None`: deleted or unknown).
  fn data_sheet_index(&self, c: &Chart) -> Option<usize> {
    match c.data_sheet.as_deref() {
      None => Some(self.active_sheet),
      Some(name) => self
        .book
        .sheets
        .iter()
        .position(|s| !name.is_empty() && s.name.eq_ignore_ascii_case(name)),
    }
  }

  /// What a cell holds, for guessing a chart's layout (dates and times count as labels).
  fn cell_kind_in(&self, sheet: usize, addr: CellAddr) -> CellKind {
    match self.book.value(sheet, addr) {
      Value::Empty => CellKind::Empty,
      Value::Number(_) => {
        let kind = self.book.display_format(sheet, addr).number;
        match kind {
          Some(NumberKind::Date | NumberKind::Time | NumberKind::DateTime) => CellKind::Text,
          _ => CellKind::Number,
        }
      }
      _ => CellKind::Text,
    }
  }

  /// New chart for the selection, or the region around the cursor: opens the Chart dialog.
  fn new_chart(&mut self) {
    let (lo, hi) = if self.has_range() {
      self.selection()
    } else {
      self.current_region(self.cursor)
    };
    if lo == hi && self.book.raw(self.active_sheet, lo).is_empty() {
      self.message = Some("Select the data for the chart first".into());
      return;
    }
    let c = Chart::new(lo, hi, |a| self.cell_kind(a));
    self.chart_dialog = Some(ChartDialog::new(c, None));
    self.mode = Mode::ChartDialog;
    self.refresh_dialog_series();
  }

  /// The chart at the cursor, otherwise the first one of the sheet; a message if there is
  /// none.
  fn pick_chart(&mut self) -> Option<usize> {
    let sheet = self.active_sheet;
    let found = self
      .book
      .chart_at(sheet, self.cursor)
      .or((!self.book.sheets[sheet].charts.is_empty()).then_some(0));
    if found.is_none() {
      self.message = Some("No chart on this sheet".into());
    }
    found
  }

  /// Enter chart mode for chart `item` (a new session if none is running).
  fn select_chart(&mut self, item: usize) {
    if self.chart_session.is_none() {
      self.chart_session = Some(ChartSession {
        before: self.book.sheets[self.active_sheet].charts.clone(),
        cursor: self.cursor,
      });
    }
    self.anchor = None;
    self.mode = Mode::Chart { item };
    self.follow_chart(item);
  }

  /// Keep the selected chart in view: the cursor (hidden in chart mode) goes to its anchor.
  fn follow_chart(&mut self, item: usize) {
    if let Some(c) = self.book.sheets[self.active_sheet].charts.get(item) {
      self.cursor = c.anchor;
    }
  }

  /// End the chart session: its moves and resizes become one undo step, the cursor returns.
  fn finish_chart_session(&mut self) {
    let Some(session) = self.chart_session.take() else {
      return;
    };
    self.cursor = session.cursor;
    let now = self.book.sheets[self.active_sheet].charts.clone();
    if now != session.before {
      let loc = self.location();
      self.history.record(
        vec![Op::SetCharts {
          sheet: loc.sheet,
          old: session.before,
          new: now,
        }],
        loc,
      );
    }
  }

  /// Change charts on all sheets: `f` gives `None` to keep a chart, `Some(new)` to replace
  /// (`Some(None)` removes it). Adds a `SetCharts` op per changed sheet.
  /// Change pivot tables of every sheet: `f` returns `Some(new)` for a changed one.
  fn rewrite_pivots(&mut self, ops: &mut Vec<Op>, f: impl Fn(&Sheet, &Pivot) -> Option<Pivot>) {
    for i in 0..self.book.sheets.len() {
      let sheet = &self.book.sheets[i];
      let new: Vec<Pivot> = sheet
        .pivots
        .iter()
        .map(|p| f(sheet, p).unwrap_or_else(|| p.clone()))
        .collect();
      self.set_pivots(ops, i, new);
    }
  }

  fn rewrite_charts(
    &mut self,
    ops: &mut Vec<Op>,
    f: impl Fn(&Sheet, &Chart) -> Option<Option<Chart>>,
  ) {
    for i in 0..self.book.sheets.len() {
      let sheet = &self.book.sheets[i];
      let mut changed = false;
      let new: Vec<Chart> = sheet
        .charts
        .iter()
        .filter_map(|c| match f(sheet, c) {
          None => Some(c.clone()),
          Some(n) => {
            changed = true;
            n
          }
        })
        .collect();
      if changed {
        let id = sheet.id;
        let old = std::mem::replace(&mut self.book.sheets[i].charts, new.clone());
        ops.push(Op::SetCharts {
          sheet: id,
          old,
          new,
        });
      }
    }
  }

  /// Replace the active sheet's charts as one undo step.
  fn change_charts(&mut self, charts: Vec<Chart>) {
    let loc = self.location();
    let sheet = &mut self.book.sheets[self.active_sheet];
    let old = std::mem::replace(&mut sheet.charts, charts.clone());
    if old != charts {
      self.history.record(
        vec![Op::SetCharts {
          sheet: loc.sheet,
          old,
          new: charts,
        }],
        loc,
      );
    }
  }

  fn delete_chart(&mut self, item: usize) {
    let mut charts = self.book.sheets[self.active_sheet].charts.clone();
    if item < charts.len() {
      charts.remove(item);
      self.change_charts(charts);
      let undo = self.hint(Action::Undo).unwrap_or_default();
      self.message = Some(format!("Chart deleted ({undo} undoes)"));
    }
  }

  fn copy_chart(&mut self, item: usize) {
    let sheet = &self.book.sheets[self.active_sheet];
    if let Some(c) = sheet.charts.get(item) {
      self.chart_clip = Some((sheet.id, c.clone()));
      let paste = self.hint(Action::PasteChart).unwrap_or_default();
      self.message = Some(format!("Chart copied ({paste} pastes it at the cursor)"));
    }
  }

  /// Paste the copied chart with its top-left at the cursor, as one undo step, and select
  /// it. On another sheet it shows that sheet's cells of the same data range.
  fn paste_chart(&mut self) {
    let Some((from, c)) = self.chart_clip.clone() else {
      self.message = Some("No chart copied".into());
      return;
    };
    let mut charts = self.book.sheets[self.active_sheet].charts.clone();
    let range = format!("{}:{}", c.lo, c.hi);
    charts.push(Chart {
      anchor: self.cursor,
      ..c
    });
    let item = charts.len() - 1;
    self.change_charts(charts);
    self.select_chart(item);
    if from != self.active_id() {
      self.message = Some(format!("Chart pasted: it shows {range} of this sheet"));
    }
  }

  /// A copy of a chart, slightly offset and on top, as one undo step; it gets selected.
  fn duplicate_chart(&mut self, item: usize) {
    let mut charts = self.book.sheets[self.active_sheet].charts.clone();
    let Some(c) = charts.get(item).cloned() else {
      return;
    };
    let anchor = CellAddr::new(c.anchor.col + 1, c.anchor.row + 2).on_sheet();
    charts.push(Chart { anchor, ..c });
    let item = charts.len() - 1;
    self.change_charts(charts);
    self.mode = Mode::Navigate;
    self.select_chart(item);
  }

  fn start_export_chart(&mut self, item: usize) {
    let name = self.export_suggestion(&format!("-chart{}.png", item + 1));
    self.start_prompt(
      PromptKind::ExportChart {
        item,
        overwrite: false,
      },
      &name,
    );
  }

  /// Write chart `item` as a PNG file, rendered at twice the terminal's cell size (or of
  /// 9 x 18 pixels without graphics), with the theme's chart colors.
  fn export_chart(&mut self, item: usize, name: &str, overwrite: bool) {
    let path = expand_path_ext(name, ".png");
    if path.exists() && !overwrite {
      self.start_prompt(
        PromptKind::ExportChart {
          item,
          overwrite: true,
        },
        name,
      );
      return;
    }
    let Some(c) = self.book.sheets[self.active_sheet]
      .charts
      .get(item)
      .cloned()
    else {
      self.message = Some("The chart no longer exists".into());
      return;
    };
    let (cw, ch) = if self.graphics.enabled() {
      self.graphics.cell_px()
    } else {
      (9, 18)
    };
    let job = self.chart_job(&c, (cw * 2, ch * 2));
    let result = job
      .png()
      .map_err(anyhow::Error::msg)
      .and_then(|png| file::write_bytes_atomic(&path, &png));
    self.message = Some(match result {
      Ok(()) => format!(
        "Exported chart to {} ({} x {} pixels)",
        path.display(),
        job.px_w,
        job.px_h
      ),
      Err(e) => format!("{e:#}"),
    });
  }

  /// Keys in chart mode: move, resize, switch, edit, delete, done.
  fn run_chart(&mut self, a: Action, item: usize) {
    let sheet = self.active_sheet;
    let n = self.book.sheets[sheet].charts.len();
    if item >= n {
      self.finish_chart_session();
      self.mode = Mode::Navigate;
      return;
    }
    let c = &mut self.book.sheets[sheet].charts[item];
    let step = |v: u32, d: i64, size: u32| (v as i64 + d).clamp(0, i64::from(size) - 1) as u32;
    let size =
      |v: u16, d: i32, min: u16| (v as i32 + d).clamp(min as i32, chart::MAX_SIZE as i32) as u16;
    match a {
      Action::ChartLeft => c.anchor.col = step(c.anchor.col, -1, MAX_COLS),
      Action::ChartRight => c.anchor.col = step(c.anchor.col, 1, MAX_COLS),
      Action::ChartUp => c.anchor.row = step(c.anchor.row, -1, MAX_ROWS),
      Action::ChartDown => c.anchor.row = step(c.anchor.row, 1, MAX_ROWS),
      Action::ChartWider => c.width = size(c.width, 2, chart::MIN_WIDTH),
      Action::ChartNarrower => c.width = size(c.width, -2, chart::MIN_WIDTH),
      Action::ChartTaller => c.height = size(c.height, 1, chart::MIN_HEIGHT),
      Action::ChartShorter => c.height = size(c.height, -1, chart::MIN_HEIGHT),
      Action::ChartNext => return self.select_chart((item + 1) % n),
      Action::ChartPrev => return self.select_chart((item + n - 1) % n),
      Action::ChartEdit => {
        let c = c.clone();
        self.finish_chart_session();
        self.chart_dialog = Some(ChartDialog::new(c, Some(item)));
        self.mode = Mode::ChartDialog;
        self.refresh_dialog_series();
        return;
      }
      Action::ChartDelete => {
        self.finish_chart_session();
        self.mode = Mode::Navigate;
        self.delete_chart(item);
        return;
      }
      Action::ChartCopy => return self.copy_chart(item),
      Action::ChartDuplicate => {
        self.finish_chart_session();
        return self.duplicate_chart(item);
      }
      Action::ChartExport => {
        self.finish_chart_session();
        return self.start_export_chart(item);
      }
      Action::ChartDone => {
        self.finish_chart_session();
        self.mode = Mode::Navigate;
        return;
      }
      _ => return,
    }
    self.follow_chart(item);
  }

  /// Give the Chart dialog the series names of its current data range and layout.
  fn refresh_dialog_series(&mut self) {
    let Some(d) = &self.chart_dialog else {
      return;
    };
    let mut c = d.chart.clone();
    if let Some((sheet, lo, hi)) = d.data_range() {
      c.lo = lo;
      c.hi = hi;
      c.data_sheet = sheet;
    }
    let Some(sheet) = self.data_sheet_index(&c) else {
      if let Some(d) = self.chart_dialog.as_mut() {
        d.set_series(Vec::new());
      }
      return;
    };
    let names = c.series_names(|a| {
      let v = self.book.value(sheet, a);
      display_value(v, &self.book.display_format(sheet, a), &self.numbers)
    });
    if let Some(d) = self.chart_dialog.as_mut() {
      d.set_series(names);
    }
  }

  /// Keys of the Chart dialog.
  fn run_chart_dialog(&mut self, a: Action) {
    let Some(d) = self.chart_dialog.as_mut() else {
      self.mode = Mode::Navigate;
      return;
    };
    match a {
      Action::DialogNext | Action::DialogPrev => {
        let left_data = d.field == ChartDialog::DATA;
        d.move_field(if a == Action::DialogNext { 1 } else { -1 });
        // A changed data range: guess its layout again.
        if left_data
          && d.range != d.guessed_for
          && let Some((data_sheet, lo, hi)) = d.data_range()
        {
          let mut c = d.chart.clone();
          c.lo = lo;
          c.hi = hi;
          c.data_sheet = data_sheet;
          let sheet = self.data_sheet_index(&c).unwrap_or(self.active_sheet);
          c.guess(|addr| self.cell_kind_in(sheet, addr));
          // Only the layout is guessed; everything else stays as chosen.
          let d = self.chart_dialog.as_mut().expect("open");
          d.guessed_for = d.range.clone();
          d.chart.lo = c.lo;
          d.chart.hi = c.hi;
          d.chart.by_rows = c.by_rows;
          d.chart.header = c.header;
          d.chart.labels = c.labels;
          d.chart.data_sheet = c.data_sheet;
        }
      }
      Action::DialogLeft => d.change(-1),
      Action::DialogRight => d.change(1),
      Action::DialogDelete => d.delete(),
      Action::DialogOk => {
        let mut c = match d.result() {
          Ok(c) => c,
          Err(e) => {
            self.message = Some(e);
            return;
          }
        };
        // The data sheet: the own one is not named; another must exist.
        if let Some(name) = c.data_sheet.clone() {
          match self
            .book
            .sheets
            .iter()
            .position(|s| s.name.eq_ignore_ascii_case(&name))
          {
            Some(i) if i == self.active_sheet => c.data_sheet = None,
            Some(i) => c.data_sheet = Some(self.book.sheets[i].name.clone()),
            None if name.is_empty() => {}
            None => {
              self.message = Some(format!("No sheet named '{name}'"));
              return;
            }
          }
        }
        let index = d.index;
        self.chart_dialog = None;
        let mut charts = self.book.sheets[self.active_sheet].charts.clone();
        let item = match index {
          Some(i) if i < charts.len() => {
            charts[i] = c;
            i
          }
          _ => {
            // A new chart goes right of its data.
            c.anchor = CellAddr::new(c.hi.col + 2, c.lo.row).on_sheet();
            charts.push(c);
            charts.len() - 1
          }
        };
        self.change_charts(charts);
        self.select_chart(item);
      }
      Action::DialogCancel => {
        let index = d.index;
        self.chart_dialog = None;
        match index {
          Some(i) => self.select_chart(i),
          None => self.mode = Mode::Navigate,
        }
      }
      _ => {}
    }
  }

  /// Render (if needed) the images of the active sheet's charts and queue their
  /// transmission; call before drawing a frame.
  pub fn prepare_charts(&mut self) {
    let sheet = self.active_sheet;
    let charts = &self.book.sheets[sheet].charts;
    if !self.graphics.enabled() {
      self.chart_images = vec![None; charts.len()];
      return;
    }
    let cell = self.graphics.cell_px();
    let mut ids = Vec::with_capacity(charts.len());
    for c in charts {
      let job = self.chart_job(c, cell);
      ids.push(self.graphics.image(&job, c.width, c.height));
    }
    self.chart_images = ids;
  }

  /// What to render for a chart of the active sheet at a cell size in pixels: its data and
  /// the number formats of its cells (each series: its first number; the x labels).
  fn chart_job(&self, c: &Chart, (cw, ch): (u16, u16)) -> chart::RenderJob {
    // Data of a deleted sheet: nothing to show.
    let Some(sheet) = self.data_sheet_index(c) else {
      let empty = chart::ChartData {
        categories: Vec::new(),
        xs: Vec::new(),
        series: Vec::new(),
      };
      return c.job(
        empty,
        (c.width as u32 * cw as u32, c.height as u32 * ch as u32),
        (ch as u32 * 3 / 4).max(8),
        self.styles.chart_colors,
      );
    };
    let data = c.data(
      |a| match self.book.value(sheet, a) {
        Value::Number(n) => Some(*n),
        _ => None,
      },
      |a| {
        let v = self.book.value(sheet, a);
        display_value(v, &self.book.display_format(sheet, a), &self.numbers)
      },
    );
    let first_format = |cells: &[CellAddr]| {
      cells
        .iter()
        .find(|a| matches!(self.book.value(sheet, **a), Value::Number(_)))
        .map(|a| self.book.display_format(sheet, *a))
        .unwrap_or_default()
    };
    let mut job = c.job(
      data,
      (c.width as u32 * cw as u32, c.height as u32 * ch as u32),
      (ch as u32 * 3 / 4).max(8),
      self.styles.chart_colors,
    );
    job.formats = chart::NumFormats {
      series: c.series_cells().iter().map(|s| first_format(s)).collect(),
      x: first_format(&c.label_cells()),
      numbers: self.numbers.clone(),
    };
    job
  }

  fn open_sort_dialog(&mut self) {
    let (lo, hi, header) = self.sort_target();
    self.sort_dialog = Some(SortDialog::new(lo, hi, header, self.cursor.col));
    self.mode = Mode::Sort;
  }

  fn run_sort_dialog(&mut self, a: Action) {
    let Some(d) = self.sort_dialog.as_mut() else {
      self.mode = Mode::Navigate;
      return;
    };
    match a {
      Action::DialogNext => d.move_field(1),
      Action::DialogPrev => d.move_field(-1),
      Action::DialogLeft => d.change(-1),
      Action::DialogRight => d.change(1),
      Action::DialogDelete => d.delete(),
      Action::DialogOk => {
        let d = self.sort_dialog.take().expect("open");
        self.mode = Mode::Navigate;
        self.sort_rows(d.lo, d.hi, d.header, &d.keys());
      }
      Action::DialogCancel => {
        self.sort_dialog = None;
        self.mode = Mode::Navigate;
      }
      _ => {}
    }
  }

  /// Insert rows/columns before the selection (as many as are selected) or delete the
  /// selected ones, as one undo step. Formulas in all sheets are adjusted.
  fn insert_delete(&mut self, axis: Axis, insert: bool) {
    let (lo, hi) = self.selection();
    let count = (axis.get(hi) - axis.get(lo) + 1) as i64;
    let shift = Shift {
      axis,
      at: axis.get(lo),
      n: if insert { count } else { -count },
    };
    let loc = self.location();
    let index = self.active_sheet;
    if insert && !self.book.room_to_insert(index, shift) {
      self.message = Some(format!(
        "Not inserted: cells at the end of the sheet (XFD{MAX_ROWS}) would be lost"
      ));
      return;
    }
    let old = self.book.sheet_data(index);
    let mut ops = Vec::new();
    self.apply_shift(index, shift, &mut ops);
    let new = self.book.sheet_data(index);
    ops.insert(
      0,
      Op::SetSheetContent {
        sheet: loc.sheet,
        old: Box::new(old),
        new: Box::new(new),
      },
    );
    self.history.record(ops, loc);
    self.drop_cut();
  }

  /// A pending cut would paste the wrong cells after rows/columns moved: drop it.
  fn drop_cut(&mut self) {
    if self.clipboard.as_ref().is_some_and(|c| c.cut.is_some()) {
      self.clipboard = None;
    }
  }

  /// Insert/delete rows or columns of sheet `index` (everything on it moves), and adjust
  /// what refers to it from elsewhere (formulas on other sheets, names, pivot sources and
  /// chart data there), with ops for the latter; the caller records the sheet's own change
  /// (`Op::SetSheetContent`, snapshots before and after).
  fn apply_shift(&mut self, index: usize, shift: Shift, ops: &mut Vec<Op>) {
    let new = self.book.sheet_data(index).shifted(shift);
    self.book.replace_sheet_content(index, &new);
    // Formulas on other sheets that refer to this one.
    let name = self.book.sheets[index].name.clone();
    let own_id = self.book.sheets[index].id;
    let refers = |s: Option<&str>| s.is_some_and(|n| n.eq_ignore_ascii_case(&name));
    ops.extend(self.rewrite_formulas(|sheet, _, src| {
      if sheet.id == own_id {
        src.to_string()
      } else {
        adjust_references(src, refers, shift)
      }
    }));
    // Named ranges on this sheet move (`#REF!` when all of it is deleted).
    self.rewrite_names(ops, |n| {
      n.sheet
        .eq_ignore_ascii_case(&name)
        .then(|| match shift.rect(n.lo, n.hi) {
          Some((lo, hi)) => crate::workbook::NamedRange {
            lo,
            hi,
            ..n.clone()
          },
          None => crate::workbook::NamedRange {
            sheet: String::new(),
            ..n.clone()
          },
        })
    });
    // Pivot tables on other sheets with their source on this one: it moves too (when it is
    // deleted completely, the source counts as deleted).
    self.rewrite_pivots(ops, |sheet, p| {
      (p.src_sheet.eq_ignore_ascii_case(&name) && !sheet.name.eq_ignore_ascii_case(&name)).then(
        || {
          p.shift_source(shift).unwrap_or_else(|| Pivot {
            src_sheet: String::new(),
            ..p.clone()
          })
        },
      )
    });
    // Charts on other sheets with data on this one: their range moves (removed when all of
    // it is deleted).
    self.rewrite_charts(ops, |_, c| {
      let on_it = c
        .data_sheet
        .as_deref()
        .is_some_and(|s| s.eq_ignore_ascii_case(&name));
      on_it.then(|| {
        let (lo, hi) = shift.rect(c.lo, c.hi)?;
        Some(Chart {
          lo,
          hi,
          ..c.clone()
        })
      })
    });
  }

  // ---- subtotals

  fn open_subtotals(&mut self) {
    let (lo, hi, _) = self.sort_target();
    if lo.row == hi.row {
      self.message = Some("Select a list with a header row (or put the cursor in one)".into());
      return;
    }
    let sheet = self.active_sheet;
    let width = (hi.col - lo.col + 1) as usize;
    let at = if (lo.col..=hi.col).contains(&self.cursor.col) {
      (self.cursor.col - lo.col) as usize
    } else {
      0
    };
    let first = |c: usize| {
      self
        .book
        .value(sheet, CellAddr::new(lo.col + c as u32, lo.row + 1))
    };
    let mut cols: Vec<(String, bool)> = (0..width)
      .map(|c| {
        let header = self
          .book
          .value(sheet, CellAddr::new(lo.col + c as u32, lo.row))
          .display();
        (header, c != at && matches!(first(c), Value::Number(_)))
      })
      .collect();
    if !cols.iter().any(|c| c.1) && width > 1 {
      let last = if at == width - 1 {
        width - 2
      } else {
        width - 1
      };
      cols[last].1 = true;
    }
    self.subtotal_dialog = Some(SubtotalDialog {
      lo,
      hi,
      at,
      func: 0,
      cols,
      replace: true,
      cursor: 0,
    });
    self.mode = Mode::Subtotal;
  }

  fn run_subtotals(&mut self, a: Action) {
    let Some(d) = self.subtotal_dialog.as_mut() else {
      self.mode = Mode::Navigate;
      return;
    };
    match a {
      Action::DialogNext => d.move_cursor(1),
      Action::DialogPrev => d.move_cursor(-1),
      Action::DialogLeft => d.change(-1),
      Action::DialogRight => d.change(1),
      Action::DialogCancel => {
        self.subtotal_dialog = None;
        self.mode = Mode::Navigate;
      }
      Action::DialogOk => {
        let d = d.clone();
        match self.apply_subtotals(&d) {
          Ok(msg) => {
            self.subtotal_dialog = None;
            self.mode = Mode::Navigate;
            self.message = Some(msg);
          }
          Err(e) => self.message = Some(e),
        }
      }
      _ => {}
    }
  }

  /// Delete the rows of a list (below its header) that hold a `SUBTOTAL` formula, and the
  /// outline groups inside it; returns the number of rows removed and the new bottom-right.
  fn strip_subtotals(
    &mut self,
    index: usize,
    lo: CellAddr,
    hi: CellAddr,
    ops: &mut Vec<Op>,
  ) -> (u32, CellAddr) {
    let rows: Vec<u32> = (lo.row + 1..=hi.row)
      .filter(|r| {
        (lo.col..=hi.col).any(|c| {
          let raw = self.book.raw(index, CellAddr::new(c, *r));
          raw.starts_with('=')
            && raw[1..]
              .trim_start()
              .to_ascii_uppercase()
              .starts_with("SUBTOTAL(")
        })
      })
      .collect();
    for r in rows.iter().rev() {
      self.apply_shift(
        index,
        Shift {
          axis: Axis::Row,
          at: *r,
          n: -1,
        },
        ops,
      );
    }
    let new_hi = CellAddr::new(hi.col, hi.row - rows.len() as u32);
    if !rows.is_empty() {
      self.book.sheets[index]
        .row_groups
        .retain(|g| g.lo < lo.row || g.hi > new_hi.row);
    }
    (rows.len() as u32, new_hi)
  }

  /// Data › Subtotals like common spreadsheets: below every group of rows with the same value in the
  /// chosen column a row `<value> Total` with `=SUBTOTAL(code, …)` in each chosen column,
  /// and a `Grand Total` row at the end (`SUBTOTAL` skips the nested ones); the rows are
  /// inserted (everything below moves), outline groups added (all details, each group).
  /// One undo step.
  fn apply_subtotals(&mut self, d: &SubtotalDialog) -> Result<String, String> {
    let targets: Vec<u32> = (0..d.cols.len())
      .filter(|c| d.cols[*c].1 && *c != d.at)
      .map(|c| d.lo.col + c as u32)
      .collect();
    if targets.is_empty() {
      return Err("Choose at least one column for subtotals (not the grouping column)".into());
    }
    let index = self.active_sheet;
    let loc = self.location();
    let before = self.book.sheet_data(index);
    let mut ops = Vec::new();
    let lo = d.lo;
    let mut hi = d.hi;
    if d.replace {
      hi = self.strip_subtotals(index, lo, hi, &mut ops).1;
    }
    let key_col = lo.col + d.at as u32;
    let label = |app: &App, row: u32| app.book.value(index, CellAddr::new(key_col, row)).display();
    let mut groups: Vec<(u32, u32, String)> = Vec::new();
    for row in lo.row + 1..=hi.row {
      let text = label(self, row);
      match groups.last_mut() {
        Some(g) if g.2.to_lowercase() == text.to_lowercase() => g.1 = row,
        _ => groups.push((row, row, text)),
      }
    }
    if groups.is_empty() {
      self.book.replace_sheet_content(index, &before);
      return Err("No data rows below the header".into());
    }
    let all = Shift {
      axis: Axis::Row,
      at: lo.row + 1,
      n: groups.len() as i64 + 1,
    };
    if !self.book.room_to_insert(index, all) {
      self.book.replace_sheet_content(index, &before);
      return Err("No room for the subtotal rows: the sheet would end".into());
    }
    // Insert from the bottom, so the rows above keep their numbers.
    for g in groups.iter().rev() {
      self.apply_shift(
        index,
        Shift {
          axis: Axis::Row,
          at: g.1 + 1,
          n: 1,
        },
        &mut ops,
      );
    }
    let n = groups.len() as u32;
    let last_sub = groups[groups.len() - 1].1 + n;
    self.apply_shift(
      index,
      Shift {
        axis: Axis::Row,
        at: last_sub + 1,
        n: 1,
      },
      &mut ops,
    );
    let grand = last_sub + 1;
    let (_, code, word) = SUBTOTAL_FUNCS[d.func];
    let bold = |app: &mut App, a: CellAddr| {
      let f = Format {
        bold: Some(true),
        ..app.book.format(index, a)
      };
      app.book.set_format(index, a, f);
    };
    let write = |app: &mut App, row: u32, text: String, from: u32, to: u32| {
      let a = CellAddr::new(key_col, row);
      let text = if text.starts_with(['=', '\'']) {
        format!("'{text}")
      } else {
        text
      };
      app.book.set_cell(index, a, &text);
      bold(app, a);
      for &c in &targets {
        let col = col_to_letters(c);
        let a = CellAddr::new(c, row);
        app.book.set_cell(
          index,
          a,
          &format!("=SUBTOTAL({code},{col}{}:{col}{})", from + 1, to + 1),
        );
        bold(app, a);
      }
    };
    let mut details = Vec::new();
    for (k, g) in groups.iter().enumerate() {
      let (a, b) = (g.0 + k as u32, g.1 + k as u32);
      write(self, b + 1, format!("{} {word}", g.2), a, b);
      details.push((a, b));
    }
    write(self, grand, format!("Grand {word}"), lo.row + 1, grand - 1);
    // Outline: everything above the grand total, and each group's detail rows.
    let groups_list = &mut self.book.sheets[index].row_groups;
    groups_list.retain(|g| g.hi < lo.row || g.lo > grand);
    groups_list.push(crate::workbook::Group {
      lo: lo.row + 1,
      hi: grand - 1,
      collapsed: false,
    });
    for (a, b) in details {
      groups_list.push(crate::workbook::Group {
        lo: a,
        hi: b,
        collapsed: false,
      });
    }
    let after = self.book.sheet_data(index);
    self.book.replace_sheet_content(index, &after);
    ops.insert(
      0,
      Op::SetSheetContent {
        sheet: loc.sheet,
        old: Box::new(before),
        new: Box::new(after),
      },
    );
    self.history.record(ops, loc);
    self.drop_cut();
    self.cursor = lo;
    self.anchor = Some(CellAddr::new(hi.col, grand));
    Ok(format!(
      "Added {n} subtotal row(s) and a grand total; {} collapses a group",
      self.hint(Action::CollapseGroup).unwrap_or_default()
    ))
  }

  fn col_width(&self, col: u32) -> u16 {
    self.book.col_width(self.active_sheet, col)
  }

  /// Width that fits the widest displayed value of a column (plus the gap); `None` (default
  /// width) for an empty column.
  fn fitting_width(&self, col: u32) -> Option<u16> {
    let sheet = self.active_sheet;
    self.book.sheets[sheet]
      .cells
      .iter()
      .filter(|(a, _)| a.col == col)
      .map(|(a, c)| {
        let f = self.book.display_format(sheet, *a);
        display_value(&c.value, &f, &self.numbers).chars().count() as u16 + 1
      })
      .max()
      .map(|w| w.clamp(MIN_COL_WIDTH, MAX_COL_WIDTH))
  }

  /// Set the width of every selected column as one undo step.
  fn change_col_widths(&mut self, width: impl Fn(&App, u32) -> Option<u16>) {
    let loc = self.location();
    let (lo, hi) = self.selection();
    let mut ops = Vec::new();
    for col in lo.col..=hi.col {
      let new = width(self, col).map(|w| w.clamp(MIN_COL_WIDTH, MAX_COL_WIDTH));
      let old = self.book.set_col_width(self.active_sheet, col, new);
      let new = self.book.sheets[self.active_sheet]
        .col_widths
        .get(&col)
        .copied();
      if old != new {
        ops.push(Op::SetColWidth {
          sheet: loc.sheet,
          col,
          old,
          new,
        });
      }
    }
    self.history.record(ops, loc);
  }

  /// Rewrite every formula of the workbook with `f` (formula source without `=`); returns the
  /// ops of the changed cells, already applied.
  fn rewrite_formulas(&mut self, f: impl Fn(&Sheet, CellAddr, &str) -> String) -> Vec<Op> {
    let mut changes = Vec::new();
    for (i, s) in self.book.sheets.iter().enumerate() {
      let mut cells: Vec<_> = s
        .cells
        .iter()
        .filter_map(|(a, c)| Some((*a, c.raw.strip_prefix('=')?)))
        .filter_map(|(a, src)| {
          let new = format!("={}", f(s, a, src));
          (new[1..] != *src).then_some((a, new))
        })
        .collect();
      cells.sort_by_key(|(a, _)| (a.row, a.col));
      changes.extend(cells.into_iter().map(|(a, new)| (i, s.id, a, new)));
    }
    let mut ops: Vec<Op> = changes
      .into_iter()
      .map(|(i, id, addr, new)| {
        let old = self.book.set_cell(i, addr, &new);
        Op::SetCell {
          sheet: id,
          addr,
          old,
          new,
        }
      })
      .collect();
    // Formulas in conditional rules (written for the top-left cell of their range).
    for i in 0..self.book.sheets.len() {
      let s = &self.book.sheets[i];
      let new: Vec<CondFormat> = s
        .conditional
        .iter()
        .map(|c| {
          let values = c.values.clone().map(|v| match v.strip_prefix('=') {
            Some(src) => format!("={}", f(s, c.lo, src)),
            None if c.kind == RuleKind::Formula => f(s, c.lo, &v),
            None => v,
          });
          c.with_values(values)
        })
        .collect();
      if new != s.conditional {
        let old = self.book.set_conditional(i, new.clone());
        ops.push(Op::SetConditional {
          sheet: self.book.sheets[i].id,
          old,
          new,
        });
      }
    }
    ops
  }

  /// Rename the active sheet and update all formulas that refer to it, as one undo step.
  fn rename_sheet(&mut self, name: &str) {
    let index = self.active_sheet;
    let old = self.book.sheets[index].name.clone();
    if name == old {
      return;
    }
    if !self.book.sheet_name_free(name, Some(index)) {
      self.message = Some(format!("A sheet named '{name}' already exists"));
      return;
    }
    let loc = self.location();
    self.book.rename_sheet(index, name);
    let mut ops = vec![Op::RenameSheet {
      id: loc.sheet,
      old: old.clone(),
      new: name.to_string(),
    }];
    ops.extend(self.rewrite_formulas(|_, _, src| rename_sheet_references(src, &old, name)));
    // Named ranges on this sheet follow the new name.
    self.rewrite_names(&mut ops, |n| {
      n.sheet
        .eq_ignore_ascii_case(&old)
        .then(|| crate::workbook::NamedRange {
          sheet: name.to_string(),
          ..n.clone()
        })
    });
    // Pivot tables with their source on this sheet follow the new name.
    self.rewrite_pivots(&mut ops, |_, p| {
      p.src_sheet.eq_ignore_ascii_case(&old).then(|| Pivot {
        src_sheet: name.to_string(),
        ..p.clone()
      })
    });
    // Charts with data on this sheet follow the new name.
    self.rewrite_charts(&mut ops, |_, c| {
      let on_it = c
        .data_sheet
        .as_deref()
        .is_some_and(|s| s.eq_ignore_ascii_case(&old));
      on_it.then(|| {
        Some(Chart {
          data_sheet: Some(name.to_string()),
          ..c.clone()
        })
      })
    });
    self.history.record(ops, loc);
  }

  /// Delete the active sheet; references to it become `#REF!`. One undo step.
  fn delete_sheet(&mut self) {
    if self.book.sheets.len() <= 1 {
      self.message = Some("The last sheet cannot be deleted".into());
      return;
    }
    let loc = self.location();
    let index = self.active_sheet;
    let name = self.book.sheets[index].name.clone();
    let mut ops = self.rewrite_formulas(|_, _, src| remove_sheet_references(src, &name));
    // Named ranges on it become `#REF!` (not revived by a new sheet of that name).
    self.rewrite_names(&mut ops, |n| {
      n.sheet
        .eq_ignore_ascii_case(&name)
        .then(|| crate::workbook::NamedRange {
          sheet: String::new(),
          ..n.clone()
        })
    });
    // Pivot tables with their source on it lose it (refreshing them reports it).
    self.rewrite_pivots(&mut ops, |_, p| {
      p.src_sheet.eq_ignore_ascii_case(&name).then(|| Pivot {
        src_sheet: String::new(),
        ..p.clone()
      })
    });
    // Charts with data on it lose their data (like `#REF!`; a new sheet of the same name
    // does not revive them).
    self.rewrite_charts(&mut ops, |_, c| {
      let on_it = c
        .data_sheet
        .as_deref()
        .is_some_and(|s| s.eq_ignore_ascii_case(&name));
      on_it.then(|| {
        Some(Chart {
          data_sheet: Some(String::new()),
          ..c.clone()
        })
      })
    });
    let data = Box::new(self.book.sheet_data(index));
    self.book.remove_sheet(loc.sheet);
    ops.push(Op::RemoveSheet {
      id: loc.sheet,
      index,
      data,
    });
    self.history.record(ops, loc);
    self.views.remove(&loc.sheet);
    self.enter_sheet(index.min(self.book.sheets.len() - 1));
    let undo = self.hint(Action::Undo).unwrap_or_else(|| "undo".into());
    self.message = Some(format!("Deleted sheet '{name}' ({undo} restores it)"));
  }

  /// Move the active sheet `delta` positions (not past the ends).
  fn move_sheet(&mut self, delta: isize) {
    let from = self.active_sheet;
    let to = from as isize + delta;
    if to < 0 || to as usize >= self.book.sheets.len() {
      return;
    }
    let to = to as usize;
    let loc = self.location();
    self.book.move_sheet(from, to);
    self.active_sheet = to;
    self.history.record(
      vec![Op::MoveSheet {
        id: loc.sheet,
        from,
        to,
      }],
      loc,
    );
  }

  /// Switch to sheet `index` (ignored if out of range), remembering the view per sheet.
  fn switch_sheet(&mut self, index: usize) {
    if index >= self.book.sheets.len() {
      return;
    }
    // The active sheet may just have been removed by undo, so look it up defensively.
    if let Some(s) = self.book.sheets.get(self.active_sheet) {
      self.views.insert(s.id, (self.cursor, self.scroll));
      match self.split.take() {
        Some(sp) => self.splits.insert(s.id, sp),
        None => self.splits.remove(&s.id),
      };
    }
    self.enter_sheet(index);
  }

  /// Make sheet `index` active with its remembered view (without saving the current one).
  fn enter_sheet(&mut self, index: usize) {
    self.active_sheet = index;
    self.anchor = None;
    let (cursor, scroll) = self
      .views
      .get(&self.active_id())
      .copied()
      .unwrap_or_default();
    self.cursor = cursor;
    self.scroll = scroll;
    self.split = self.splits.get(&self.active_id()).copied();
  }

  /// Fit the active sheet's automatic row heights (wrapped text) after every change: they
  /// are derived from contents, formats and column widths, so a change of the undo history
  /// or of the sheet is when they can change.
  pub fn refresh_heights(&mut self) {
    let key = (self.history.version(), self.active_id());
    if self.heights_key != Some(key) {
      self.book.refit(self.active_sheet);
      self.heights_key = Some(key);
    }
  }

  /// Open a workbook file.
  fn load_document(&mut self, path: &Path) -> anyhow::Result<()> {
    self.set_document(file::load(path)?, Some(path.to_path_buf()));
    self.message = Some(format!("Opened {}", path.display()));
    self.check_recovery();
    Ok(())
  }

  fn save(&mut self) {
    let Some(path) = self.path.clone() else {
      self.start_prompt(PromptKind::SaveAs { overwrite: false }, "");
      return;
    };
    // The previous version as `<file>.bak` (setting `backup_on_save`).
    let mut backup_failed = None;
    if self.backup_on_save && path.is_file() {
      let mut bak = path.clone().into_os_string();
      bak.push(".bak");
      if let Err(e) = std::fs::copy(&path, &bak) {
        backup_failed = Some(format!(" (backup failed: {e})"));
      }
    }
    match file::save(&self.book, &path) {
      Ok(()) => {
        self.history.mark_saved();
        self.drop_recovery();
        self.message = Some(format!(
          "Saved {}{}",
          path.display(),
          backup_failed.unwrap_or_default()
        ));
        // Saved to another folder: linked workbooks are looked up from there now.
        let dir = path.parent().map(Path::to_path_buf);
        if self.book.base_dir != dir {
          self.book.base_dir = dir;
          self.book.refresh_links();
        }
      }
      Err(e) => self.message = Some(format!("{e:#}")),
    }
  }

  /// Move the cursor; `extend` grows the selection, otherwise it is cleared.
  fn move_to(&mut self, dc: i64, dr: i64, extend: bool) {
    if !extend {
      self.anchor = None;
    } else if self.anchor.is_none() {
      self.anchor = Some(self.cursor);
    }
    self.move_cursor(dc, dr);
  }

  /// Move by `dc` columns and `dr` rows, counting only visible ones (hidden rows and
  /// columns are skipped); stops at row/column 1 (or the last visible one before it).
  fn move_cursor(&mut self, dc: i64, dr: i64) {
    let sheet = self.active_sheet;
    let step = |mut pos: u32, d: i64, size: u32, hidden: &dyn Fn(u32) -> bool| -> u32 {
      let mut left = d.unsigned_abs();
      let mut last_visible = pos;
      while left > 0 {
        if d < 0 && pos == 0 {
          break;
        }
        // The end of the sheet: stay at the last visible one.
        if d > 0 && pos + 1 >= size {
          return last_visible;
        }
        pos = if d < 0 { pos - 1 } else { pos + 1 };
        if !hidden(pos) {
          left -= 1;
          last_visible = pos;
        }
        // Beyond everything hidden at the top: stay at the last visible one.
        if d < 0 && pos == 0 && hidden(0) {
          return last_visible;
        }
      }
      pos
    };
    let from = self.cursor;
    self.cursor.col = step(self.cursor.col, dc, MAX_COLS, &|c| {
      self.book.col_hidden(sheet, c)
    });
    self.cursor.row = step(self.cursor.row, dr, MAX_ROWS, &|r| {
      self.book.row_hidden(sheet, r)
    });
    // Moving from a merged cell in a direction leaves the whole area.
    if let Some((lo, hi)) = self.book.merge_at(sheet, from)
      && self.book.merge_at(sheet, self.cursor) == Some((lo, hi))
    {
      if dc > 0 {
        self.cursor.col = (hi.col + 1).min(MAX_COLS - 1);
      } else if dc < 0 && lo.col > 0 {
        self.cursor.col = lo.col - 1;
      }
      if dr > 0 {
        self.cursor.row = (hi.row + 1).min(MAX_ROWS - 1);
      } else if dr < 0 && lo.row > 0 {
        self.cursor.row = lo.row - 1;
      }
    }
    self.snap_cursor();
  }
}

/// Expand a leading `~/` and add the default extension if the name has none.
/// Terminal sequence that switches mouse reporting on or off: presses/releases (1000) and
/// motion while a button is held (1002) in SGR encoding (1006). Not plain motion (1003, which
/// crossterm's `EnableMouseCapture` includes): it would redraw on every mouse move.
pub fn mouse_sequence(on: bool) -> String {
  if on {
    "\x1b[?1000h\x1b[?1002h\x1b[?1006h".into()
  } else {
    "\x1b[?1006l\x1b[?1002l\x1b[?1000l".into()
  }
}

/// A number as cell content: shortest exact form.
fn transfer_number(n: f64) -> String {
  if n.fract() == 0.0 && n.abs() < 1e15 {
    format!("{}", n as i64)
  } else {
    format!("{n}")
  }
}

fn expand_path(s: &str) -> PathBuf {
  expand_path_ext(s, FILE_EXT)
}

/// `~/` expanded; `ext` appended when the name has no extension.
fn expand_path_ext(s: &str, ext: &str) -> PathBuf {
  let mut p = match s.strip_prefix("~/") {
    Some(rest) => dirs::home_dir().unwrap_or_default().join(rest),
    None => PathBuf::from(s),
  };
  if p.extension().is_none() {
    let name = p
      .file_name()
      .unwrap_or_default()
      .to_string_lossy()
      .to_string();
    p.set_file_name(format!("{name}{ext}"));
  }
  p
}

/// Why a block of cells cannot be written.
fn no_room(at: CellAddr, w: u32, h: u32) -> String {
  format!("{w} x {h} cells do not fit at {at}: the sheet ends at XFD{MAX_ROWS}")
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::keymap::KeymapConfig;
  use std::collections::BTreeMap;

  fn app() -> App {
    App::new(Settings::default())
  }

  fn press(app: &mut App, key: &str) {
    for k in crate::keymap::parse_sequence(key).unwrap() {
      app.handle_key(k);
    }
  }

  fn type_str(app: &mut App, s: &str) {
    for c in s.chars() {
      app.handle_key(Chord::parse(&c.to_string()).unwrap());
    }
    press(app, "enter");
  }

  /// Type characters without committing (dialog accelerators, hex digits).
  fn chars(app: &mut App, s: &str) {
    for c in s.chars() {
      app.handle_key(Chord::parse(&c.to_string()).unwrap());
    }
  }

  fn addr(s: &str) -> CellAddr {
    CellAddr::parse(s).unwrap()
  }

  #[test]
  fn the_sheet_ends_at_xfd1048576() {
    let last = CellAddr::new(MAX_COLS - 1, MAX_ROWS - 1);
    let mut app = app();
    app.go_to_target("XFD1048576");
    assert_eq!(app.cursor, last);
    // The cursor stays on the sheet.
    for k in ["right", "down", "pagedown", "tab"] {
      press(&mut app, k);
      assert_eq!(app.cursor, last, "{k}");
    }
    type_str(&mut app, "7");
    assert_eq!(app.cursor, last);
    assert_eq!(app.book.raw(0, last), "7");
    // Inserting would push that cell off the sheet.
    app.cursor = CellAddr::new(0, 0);
    for a in [Axis::Row, Axis::Col] {
      app.insert_delete(a, true);
      assert_eq!(app.book.raw(0, last), "7");
      assert!(app.message.take().unwrap().starts_with("Not inserted"));
    }
    // A block that does not fit is refused as a whole; a cut stays pending.
    app.book.set_cell(0, CellAddr::new(0, 0), "a");
    app.book.set_cell(0, CellAddr::new(1, 1), "b");
    for key in ["ctrl+c", "ctrl+x"] {
      app.cursor = CellAddr::new(0, 0);
      app.anchor = Some(CellAddr::new(1, 1));
      press(&mut app, key);
      app.anchor = None;
      app.cursor = last;
      press(&mut app, "ctrl+v");
      assert!(app.message.take().unwrap().contains("do not fit"));
      assert_eq!(app.book.raw(0, last), "7");
      assert_eq!(app.book.raw(0, CellAddr::new(1, 1)), "b");
      assert!(app.clipboard.is_some());
    }
    app.paste_text("1\t2");
    assert!(app.message.take().unwrap().contains("do not fit"));
    assert_eq!(app.book.raw(0, last), "7");
  }

  #[test]
  fn format_dialog_on_cells() {
    let mut app = app();
    press(&mut app, "ctrl+b"); // A1 bold, must survive the dialog
    press(&mut app, "shift+right shift+down ctrl+space f");
    assert_eq!(app.mode, Mode::Dialog);
    chars(&mut app, "d"); // decimals
    press(&mut app, "right right right");
    chars(&mut app, "i ");
    press(&mut app, "enter");
    assert_eq!(app.mode, Mode::Navigate);
    for a in ["A1", "B1", "A2", "B2"] {
      let f = app.book.format(0, addr(a));
      assert_eq!((f.decimals, f.italic), (Some(2), Some(true)), "{a}");
    }
    assert_eq!(
      app.book.format(0, addr("A1")).bold,
      Some(true),
      "untouched attribute kept"
    );
    assert_eq!(app.book.format(0, addr("B2")).bold, None);
    press(&mut app, "ctrl+z");
    assert!(app.book.format(0, addr("B2")).is_empty(), "one undo step");
    assert_eq!(app.book.format(0, addr("A1")).bold, Some(true));
  }

  /// `doc/functions.md`: every function has an entry with its signature, all its arguments
  /// described and an example, is linked in the list at the top, and every example gives the
  /// documented result with the example data. `CALCRS_DOC_DUMP=1` prints each example with
  /// its result.
  #[test]
  fn function_reference() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("doc/functions.md");
    let doc = std::fs::read_to_string(path).unwrap();
    let mut app = app();
    let mut ops = Vec::new();
    let data = doc.split("\n## Example data\n").nth(1).unwrap();
    let mut cols: Vec<&str> = Vec::new();
    for line in data.split("\n## ").next().unwrap().lines() {
      let Some(row) = line.strip_prefix('|').and_then(|l| l.strip_suffix('|')) else {
        continue;
      };
      let cells: Vec<&str> = row.split('|').map(str::trim).collect();
      if cells[0].is_empty() {
        cols = cells;
      } else if cells[0].parse::<u32>().is_ok() {
        for (col, text) in cols
          .iter()
          .zip(&cells)
          .skip(1)
          .filter(|(_, t)| !t.is_empty())
        {
          let at = addr(&format!("{col}{}", cells[0]));
          app.store_typed(&mut ops, 0, at, text);
        }
      }
    }
    assert!(ops.len() > 40, "the example data");

    let show = |v: &Value| match v {
      Value::Text(t) => format!("\"{t}\""),
      v => v.display(),
    };
    let dump = std::env::var_os("CALCRS_DOC_DUMP").is_some();
    let at = addr("L1");
    let mut calculate = |formula: &str| -> String {
      app.book.set_cell(0, at, formula);
      let shown = match app.book.sheets[0].spill_areas.get(&at) {
        Some(&(rows, cols, blocked)) => {
          assert!(!blocked, "{formula}");
          let row = |r: u32| {
            let cells: Vec<String> = (0..cols)
              .map(|c| show(app.book.value(0, CellAddr::new(at.col + c, at.row + r))))
              .collect();
            cells.join(", ")
          };
          format!("{{{}}}", (0..rows).map(row).collect::<Vec<_>>().join("; "))
        }
        None => {
          let format = app.book.effective_format(0, at);
          crate::format::display_value(app.book.value(0, at), &format, &app.numbers)
        }
      };
      app.book.set_cell(0, at, "");
      shown
    };

    let list = doc.split("\n## All functions\n").nth(1).unwrap();
    let list = list.split("\n## ").next().unwrap();
    let mut wrong: Vec<String> = Vec::new();
    let mut covered: Vec<&str> = Vec::new();
    for entry in doc.split("\n### ").skip(1) {
      let entry = entry.split("\n## ").next().unwrap();
      let (title, body) = entry.split_once('\n').unwrap();
      let mut parts = body.splitn(3, "```");
      assert_eq!(parts.next().unwrap().trim(), "", "{title}");
      let signatures: Vec<&str> = parts.next().unwrap().trim().lines().collect();
      let text = parts.next().unwrap();
      assert_eq!(signatures.len(), title.split(", ").count(), "{title}");
      let (description, rest) = text.split_once("**Arguments").expect(title);
      assert!(!description.trim().is_empty(), "{title}: no description");
      let (arguments, examples) = rest.split_once("**Example**").expect(title);
      for (name, signature) in title.split(", ").zip(signatures) {
        let args = crate::formula::signature(name).expect(name);
        if signature != format!("{name}({args})") {
          wrong.push(format!("{name}: the signature is {name}({args})"));
        }
        for arg in args.split(|c: char| !(c.is_alphanumeric() || c == '_')) {
          if !arg.is_empty() && !arguments.contains(&format!("`{arg}`")) {
            wrong.push(format!("{name}: the argument {arg} is not described"));
          }
        }
        if !list.contains(&format!("[{name}](#")) {
          wrong.push(format!("{name} is missing in the list of all functions"));
        }
        covered.push(name);
      }
      let mut count = 0;
      for line in examples.lines().filter(|l| l.starts_with("- `")) {
        count += 1;
        let (formula, result) = line[2..].split_once(" → ").expect(line);
        let formula = formula.trim_matches('`').trim();
        let shown = calculate(formula);
        if dump {
          eprintln!("{formula}\t{shown}");
        }
        // The results of TODAY and NOW are only examples.
        if let Some(r) = result.strip_prefix('`') {
          let expected = r.split('`').next().unwrap();
          if shown != expected {
            wrong.push(format!("{formula} gives {shown}, not {expected}"));
          }
        } else {
          assert!(result.starts_with("for example "), "{line}");
        }
      }
      assert!(count > 0, "{title}: no example");
    }
    for f in crate::formula::function_names() {
      if covered.iter().filter(|c| **c == f).count() != 1 {
        wrong.push(format!("{f} needs one entry"));
      }
    }
    assert!(wrong.is_empty(), "doc/functions.md:\n{}", wrong.join("\n"));
  }

  /// `doc/commands.md`: every command has an entry with its keys and menu item, is linked in
  /// the list at the top, takes an argument only when documented, and its example runs with
  /// `examples/commands.sheet.yaml`. What the text below an example says in one of the forms
  /// "the status line shows `…`", "mode `…`", "cursor (is) on `B7`", "`A1:B2` is selected" and
  /// "`B7` shows `…`" is checked. `CALCRS_DOC_DUMP=1` prints what each example did.
  #[test]
  fn command_reference() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let doc = std::fs::read_to_string(root.join("doc/commands.md")).unwrap();
    let dir = std::env::temp_dir().join(format!("calcrs-commands-{}", std::process::id()));
    let dump = std::env::var_os("CALCRS_DOC_DUMP").is_some();
    // A fresh folder and the example workbook, drawn once (panes and pages need the layout).
    let start = || {
      let _ = std::fs::remove_dir_all(&dir);
      std::fs::create_dir_all(&dir).unwrap();
      let book = dir.join("commands.sheet.yaml");
      std::fs::copy(root.join("examples/commands.sheet.yaml"), &book).unwrap();
      std::fs::copy(&book, dir.join("budget.sheet.yaml")).unwrap();
      std::fs::write(dir.join("prices.csv"), "Item,Price\nTea,2.5\n").unwrap();
      let mut app = app();
      app.open(&book).unwrap();
      app.message = None;
      crate::ui::tests_screen(&mut app, 100, 30);
      app
    };
    // Files of the examples are in that folder.
    let run = |app: &mut App, line: &str| {
      let (name, arg) = line.split_once(' ').unwrap_or((line, ""));
      let files = [
        "open",
        "save_as",
        "export",
        "import",
        "export_csv",
        "print_pdf",
        "export_chart",
      ];
      let line = if files.contains(&name.trim_end_matches('!')) && !arg.is_empty() {
        format!("{name} {}", dir.join(arg).display())
      } else {
        line.to_string()
      };
      app.message = None;
      app.run_command(&line);
      crate::ui::tests_screen(app, 100, 30);
    };
    let code = |s: &str| s.split('`').next().unwrap().to_string();

    let keys = |name: &str| {
      let show = |key: &str| {
        let one = |k: &str| match k {
          "<leader>" => k.to_string(),
          "backtab" => "Shift+Tab".to_string(),
          _ => Chord::parse(k).unwrap().to_string(),
        };
        let keys: Vec<String> = key.split(' ').map(one).collect();
        format!("`{}`", keys.join(" "))
      };
      let keys: Vec<String> = KeyMode::Navigate
        .defaults()
        .iter()
        .filter(|(_, a)| *a == name)
        .map(|(k, _)| show(k))
        .collect();
      let item = crate::menu::MENUS.iter().find_map(|m| {
        let item = m
          .items
          .iter()
          .find(|i| i.action.is_some_and(|a| a.name() == name))?;
        let label = crate::menu::plain_label;
        Some(format!(
          "**Menu:** {} › {}",
          label(m.title),
          label(item.label)
        ))
      });
      let keys = (!keys.is_empty()).then(|| format!("**Key:** {}", keys.join(", ")));
      let parts: Vec<String> = keys.into_iter().chain(item).collect();
      parts.join(" · ")
    };

    let list = doc.split("\n## All commands\n").nth(1).unwrap();
    let list = list.split("\n## ").next().unwrap();
    let mut wrong: Vec<String> = Vec::new();
    let mut covered: Vec<&str> = Vec::new();
    for entry in doc.split("\n### ").skip(1) {
      let entry = entry.split("\n## ").next().unwrap();
      let (title, body) = entry.split_once('\n').unwrap();
      let mut parts = body.splitn(3, "```");
      assert_eq!(parts.next().unwrap().trim(), "", "{title}");
      let signatures: Vec<&str> = parts.next().unwrap().trim().lines().collect();
      let (description, rest) = parts
        .next()
        .unwrap()
        .split_once("**Arguments")
        .expect(title);
      let (arguments, example) = rest.split_once("**Example**").expect(title);
      let names: Vec<&str> = title.split(", ").collect();
      assert_eq!(signatures.len(), names.len(), "{title}");
      let about = description.trim().lines().next().unwrap_or("");
      assert!(!about.is_empty() && !about.contains("**Key"), "{title}");
      for (name, signature) in names.iter().zip(signatures) {
        covered.push(name);
        let (keys, flat) = (keys(name), description.replace('\n', " "));
        if !flat.contains(&keys) {
          wrong.push(format!("{name}: keys and menu are {keys}"));
        }
        if !list.contains(&format!("[`{name}`](#")) {
          wrong.push(format!("{name} is missing in the list of all commands"));
        }
        // Does it take an argument? (`!`: past the question about unsaved changes.)
        let mut app = start();
        run(&mut app, &format!("{name}! zz"));
        let refused = app.message == Some(format!("{name} takes no argument"));
        let argument = signature.split(" [").nth(1);
        if argument.is_none() != refused {
          wrong.push(format!("{name}: the signature {signature}"));
        }
        for a in signature.split('[').skip(1) {
          let a = a.split(']').next().unwrap();
          if !arguments.contains(&format!("- `{a}`")) {
            wrong.push(format!("{name}: {a} is not described"));
          }
        }
      }

      let mut parts = example.splitn(3, "```");
      assert_eq!(parts.next().unwrap().trim(), "", "{title}");
      let lines: Vec<&str> = parts.next().unwrap().trim().lines().collect();
      let text = parts.next().expect(title).trim().replace('\n', " ");
      assert!(!text.is_empty(), "{title}: what does the example do?");
      let mut app = start();
      let mut used = Vec::new();
      for line in &lines {
        let line = line.strip_prefix(':').expect(title);
        let word = line.split(' ').next().unwrap().trim_end_matches('!');
        used.push(word);
        assert_eq!(command_matches(word).len(), 1, "{title}: {line}");
        run(&mut app, line);
        let said = app.message.clone().unwrap_or_default();
        if word == "go_to" && !said.is_empty() {
          wrong.push(format!("{title}: {line}: {said}"));
        }
      }
      if !names.iter().any(|n| used.contains(n)) {
        wrong.push(format!("{title}: the example does not use it"));
      }
      let said = app.message.clone().unwrap_or_default();
      let said = said.replace(&format!("{}/", dir.display()), "");
      let (lo, hi) = app.selection();
      if dump {
        let sheet = &app.book.sheets[app.active_sheet];
        eprintln!(
          "{}\n    {} {}!{lo}:{hi} at {} | {said}\n    {text}",
          lines.join(" "),
          app.mode.label(),
          sheet.name,
          app.cursor
        );
      }
      let mut check = |what: &str, expected: String, is: String| {
        if expected != is {
          wrong.push(format!("{title}: {what} {is}, not {expected}"));
        }
      };
      if let Some((_, m)) = text.split_once("status line shows `") {
        check("the status line shows", code(m), said);
      }
      if let Some((_, m)) = text.split_once("mode `") {
        check("the mode is", code(m), app.mode.label().into());
      }
      if let Some((_, m)) = text
        .split_once("cursor on `")
        .or(text.split_once("cursor is on `"))
      {
        check("the cursor is on", code(m), app.cursor.to_string());
      }
      if let Some((range, _)) = text.split_once("` is selected") {
        let range = range.rsplit('`').next().unwrap();
        check("selected is", range.into(), format!("{lo}:{hi}"));
      }
      let words: Vec<&str> = text.split('`').collect();
      for w in words.windows(3) {
        if let (Some(a), " shows ") = (CellAddr::parse(w[0]), w[1]) {
          let sheet = app.active_sheet;
          let format = app.book.display_format(sheet, a);
          let is = crate::format::display_value(app.book.value(sheet, a), &format, &app.numbers);
          check(&format!("{a} shows"), w[2].into(), is);
        }
      }
    }
    let _ = std::fs::remove_dir_all(&dir);
    for (name, _) in Action::commands() {
      if covered.iter().filter(|c| **c == name).count() != 1 {
        wrong.push(format!("{name} needs one entry"));
      }
    }
    assert!(wrong.is_empty(), "doc/commands.md:\n{}", wrong.join("\n"));
  }

  /// The files in `examples/` load; the chart example has one sheet per chart type, and
  /// every chart finds numbers in its data and renders. With `CALCRS_EXAMPLE_PNGS=<dir>`
  /// the charts are written there as PNG files (to look at them).
  #[test]
  fn example_files() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
      .unwrap()
      .map(|e| e.unwrap().path())
      .filter(|p| p.to_string_lossy().ends_with(".sheet.yaml"))
      .collect();
    files.sort();
    assert!(!files.is_empty());
    let mut covered: Vec<String> = Vec::new();
    let dump = std::env::var_os("CALCRS_EXAMPLE_DUMP").is_some();
    for f in &files {
      let book = file::load(f).unwrap_or_else(|e| panic!("{}: {e:#}", f.display()));
      let name = f.file_name().unwrap().to_string_lossy().to_string();
      if !name.starts_with("functions-") {
        assert!(
          book.sheets.iter().all(|s| s
            .cells
            .values()
            .all(|c| !matches!(c.value, Value::Error(_)))),
          "{name}: no error values"
        );
        continue;
      }
      // Function examples: A1 names the functions; from row 6 column A shows the formula
      // of column C, column B explains it (and names an error that is shown on purpose).
      for (i, s) in book.sheets.iter().enumerate().skip(1) {
        let title = book.value(i, CellAddr::new(0, 0)).display();
        covered.extend(title.split(" / ").map(str::to_string));
        let last = s.cells.keys().map(|a| a.row).max().unwrap_or(0);
        for row in 5..=last {
          let shown = book.raw(i, CellAddr::new(0, row)).to_string();
          if !shown.starts_with("'=") {
            continue;
          }
          assert_eq!(
            &shown[1..],
            book.raw(i, CellAddr::new(2, row)),
            "{name} {}",
            s.name
          );
          let note = book.value(i, CellAddr::new(1, row)).display();
          let result = book.value(i, CellAddr::new(2, row));
          if dump {
            eprintln!(
              "{name} | {} | {} | {} | {note}",
              s.name,
              &shown[1..],
              result.display()
            );
          }
          if let Value::Error(e) = result {
            assert!(
              note.contains(&Value::Error(*e).display()),
              "{name} {} row {}: {} gives {}",
              s.name,
              row + 1,
              &shown[1..],
              result.display()
            );
          }
        }
      }
    }
    if let Some(spec) = std::env::var_os("CALCRS_EXAMPLE_SCREEN") {
      for one in spec.to_str().unwrap().split(',') {
        let (file, sheet) = one.split_once(':').unwrap();
        let mut app = self::app();
        app.open(&dir.join(file)).unwrap();
        let i = app
          .book
          .sheets
          .iter()
          .position(|s| s.name == sheet)
          .unwrap();
        app.switch_sheet(i);
        for l in crate::ui::tests_screen(&mut app, 120, 16)
          .iter()
          .skip(2)
          .take(10)
        {
          eprintln!("{l}");
        }
      }
    }
    // No example shows `###` (a number that does not fit): render every function sheet.
    for f in files
      .iter()
      .filter(|f| f.to_string_lossy().contains("functions-"))
    {
      let mut app = self::app();
      app.open(f).unwrap();
      for i in 0..app.book.sheets.len() {
        app.switch_sheet(i);
        let lines = crate::ui::tests_screen(&mut app, 160, 40);
        assert!(
          !lines.iter().any(|l| l.contains("###")),
          "{} {}: {lines:#?}",
          f.display(),
          app.book.sheets[i].name
        );
      }
    }
    for f in crate::formula::function_names() {
      assert!(covered.iter().any(|c| c == f), "{f} has no example sheet");
    }
    let mut app = app();
    app.open(&dir.join("charts.sheet.yaml")).unwrap();
    let mut kinds: Vec<chart::ChartKind> = Vec::new();
    let out = std::env::var_os("CALCRS_EXAMPLE_PNGS").map(PathBuf::from);
    let charts: Vec<(usize, String, Chart)> = app
      .book
      .sheets
      .iter()
      .enumerate()
      .flat_map(|(i, s)| {
        assert!(s.charts.len() <= 1, "one chart per sheet");
        s.charts.iter().map(move |c| (i, s.name.clone(), c.clone()))
      })
      .collect();
    for (index, name, c) in charts {
      kinds.push(c.kind);
      assert!(!c.title.is_empty());
      app.active_sheet = index;
      let job = app.chart_job(&c, (9, 18));
      assert!(
        job
          .data
          .series
          .iter()
          .any(|se| se.values.iter().any(Option::is_some)),
        "{name}: numbers to chart"
      );
      let png = job.png().unwrap();
      if let Some(out) = &out {
        std::fs::create_dir_all(out).unwrap();
        std::fs::write(out.join(format!("{name}.png")), png).unwrap();
      }
    }
    for k in chart::ChartKind::ALL {
      assert_eq!(kinds.iter().filter(|x| **x == k).count(), 1, "{k:?} once");
    }
  }

  #[test]
  fn fill_handle() {
    use ratatui::crossterm::event::{MouseButton as B, MouseEventKind as K};
    let mut app = app();
    fill(&mut app, "A", &["1", "3", "x"]);
    let cell = |app: &App, a: &str| {
      let a = addr(a);
      let l = &app.table_layout;
      let &(_, x, _) = l.cols.iter().find(|c| c.0 == a.col).unwrap();
      let &(_, y) = l.rows.iter().find(|r| r.0 == a.row).unwrap();
      (x + 1, y)
    };
    let drag = |app: &mut App, to: &str| {
      crate::ui::tests_screen(app, 80, 24);
      let (hx, hy) = app.fill_handle.get().expect("handle drawn");
      app.handle_mouse(K::Down(B::Left), hx, hy);
      let (x, y) = cell(app, to);
      app.handle_mouse(K::Drag(B::Left), x, y);
      app.handle_mouse(K::Up(B::Left), x, y);
    };
    // No handle without a selection of several cells.
    app.cursor = addr("A1");
    crate::ui::tests_screen(&mut app, 80, 24);
    assert_eq!(app.fill_handle.get(), None, "hidden on a single cell");
    // Down: 1, 3 continue; A3's "x" is overwritten, not a start value.
    press(&mut app, "shift+down");
    let lines = crate::ui::tests_screen(&mut app, 80, 24);
    assert!(
      lines[4].contains('▗'),
      "the handle at A2's corner: {:?}",
      lines[4]
    );
    drag(&mut app, "A5");
    let raw = |app: &App, a: &str| app.book.raw(0, addr(a)).to_string();
    assert_eq!(
      [raw(&app, "A3"), raw(&app, "A4"), raw(&app, "A5")],
      ["5", "7", "9"]
    );
    assert_eq!(
      (app.cursor, app.anchor),
      (addr("A1"), Some(addr("A5"))),
      "all selected"
    );
    press(&mut app, "ctrl+z");
    assert_eq!(
      [raw(&app, "A3"), raw(&app, "A4")],
      ["x", ""],
      "one undo step"
    );
    // Up: the series continues backwards.
    app.book.set_cell(0, addr("C10"), "10");
    app.book.set_cell(0, addr("C11"), "20");
    app.anchor = Some(addr("C11"));
    app.cursor = addr("C10");
    drag(&mut app, "C8");
    assert_eq!([raw(&app, "C9"), raw(&app, "C8")], ["0", "-10"]);
    // Right from one cell: numbered text counts on; formulas are shifted.
    app.book.set_cell(0, addr("E1"), "Item 1");
    app.book.set_cell(0, addr("E2"), "=A2*2");
    app.anchor = Some(addr("E2"));
    app.cursor = addr("E1");
    drag(&mut app, "G2");
    assert_eq!([raw(&app, "F1"), raw(&app, "G1")], ["Item 2", "Item 3"]);
    assert_eq!([raw(&app, "F2"), raw(&app, "G2")], ["=B2*2", "=C2*2"]);
    // Released inside the block: nothing happens.
    app.anchor = Some(addr("A2"));
    app.cursor = addr("A1");
    drag(&mut app, "A1");
    assert_eq!(raw(&app, "A2"), "3");
  }

  #[test]
  fn pointing_at_cells_while_editing_a_formula() {
    use ratatui::crossterm::event::{MouseButton as B, MouseEventKind as K};
    let mut app = app();
    fill(&mut app, "B", &["1", "2", "3", "4"]);
    crate::ui::tests_screen(&mut app, 80, 20);
    let at = |app: &App, a: &str| {
      let a = addr(a);
      let l = &app.table_layout;
      let &(_, x, _) = l.cols.iter().find(|c| c.0 == a.col).unwrap();
      let &(_, y) = l.rows.iter().find(|r| r.0 == a.row).unwrap();
      (x + 1, y)
    };
    app.cursor = addr("A6");
    chars(&mut app, "=SUM(");
    // A click puts the cell in, dragging makes it a range.
    let (x, y) = at(&app, "B1");
    app.handle_mouse(K::Down(B::Left), x, y);
    assert_eq!(app.edit.as_string(), "=SUM(B1");
    let (x, y) = at(&app, "B3");
    app.handle_mouse(K::Drag(B::Left), x, y);
    app.handle_mouse(K::Up(B::Left), x, y);
    assert_eq!(app.edit.as_string(), "=SUM(B1:B3");
    assert_eq!(app.mode, Mode::Edit, "still editing");
    assert_eq!(
      app.cursor,
      addr("A6"),
      "the cursor stays on the edited cell"
    );
    assert!(app.is_pointed(addr("B2")) && !app.is_pointed(addr("B4")));
    // Another click before typing replaces the reference.
    let (x, y) = at(&app, "B4");
    app.handle_mouse(K::Down(B::Left), x, y);
    app.handle_mouse(K::Up(B::Left), x, y);
    assert_eq!(app.edit.as_string(), "=SUM(B4");
    // After an operator a further reference goes in.
    chars(&mut app, "+");
    assert!(!app.is_pointed(addr("B4")), "typing ends the pointing");
    let (x, y) = at(&app, "B2");
    app.handle_mouse(K::Down(B::Left), x, y);
    app.handle_mouse(K::Up(B::Left), x, y);
    chars(&mut app, ")");
    assert_eq!(app.edit.as_string(), "=SUM(B4+B2)");
    // Where no reference can go, a click confirms the entry and moves there.
    let (x, y) = at(&app, "D2");
    app.handle_mouse(K::Down(B::Left), x, y);
    assert_eq!(app.mode, Mode::Navigate);
    assert_eq!(app.book.raw(0, addr("A6")), "=SUM(B4+B2)");
    assert_eq!(app.book.value(0, addr("A6")).display(), "6");
    assert_eq!(app.cursor, addr("D2"));
    // The same for plain text.
    app.handle_mouse(K::Up(B::Left), x, y);
    chars(&mut app, "abc");
    let (x, y) = at(&app, "A1");
    app.handle_mouse(K::Down(B::Left), x, y);
    assert_eq!(
      (app.book.raw(0, addr("D2")), app.cursor),
      ("abc", addr("A1"))
    );
    // A merged area is referenced as a whole.
    app.handle_mouse(K::Up(B::Left), x, y);
    app.book.sheets[0].merges.push((addr("D4"), addr("E5")));
    app.cursor = addr("A8");
    chars(&mut app, "=");
    crate::ui::tests_screen(&mut app, 80, 20);
    let (x, y) = at(&app, "D4");
    app.handle_mouse(K::Down(B::Left), x, y);
    assert_eq!(app.edit.as_string(), "=D4:E5");
  }

  #[test]
  fn pointing_at_cells_of_another_sheet() {
    use ratatui::crossterm::event::{MouseButton as B, MouseEventKind as K};
    let mut app = app();
    press(&mut app, "shift+f11");
    for (r, v) in ["10", "20", "30"].iter().enumerate() {
      app.book.set_cell(1, CellAddr::new(1, r as u32), v);
    }
    press(&mut app, "ctrl+pageup");
    crate::ui::tests_screen(&mut app, 80, 20);
    let tab = |app: &App, i: usize| {
      let (y, tabs) = app.sheet_tabs.borrow().clone();
      let &(_, x0, _) = tabs.iter().find(|t| t.0 == i).unwrap();
      (x0 + 1, y)
    };
    let cell = |app: &App, a: &str| {
      let a = addr(a);
      let l = &app.table_layout;
      let &(_, x, _) = l.cols.iter().find(|c| c.0 == a.col).unwrap();
      let &(_, y) = l.rows.iter().find(|r| r.0 == a.row).unwrap();
      (x + 1, y)
    };
    let click = |app: &mut App, (x, y): (u16, u16)| {
      app.handle_mouse(K::Down(B::Left), x, y);
      app.handle_mouse(K::Up(B::Left), x, y);
      crate::ui::tests_screen(app, 80, 20);
    };
    app.cursor = addr("A1");
    chars(&mut app, "=SUM(");
    let at = tab(&app, 1);
    click(&mut app, at);
    assert_eq!(
      (app.active_sheet, app.mode),
      (1, Mode::Edit),
      "Sheet2 shown, still editing"
    );
    assert_eq!(app.edit.as_string(), "=SUM(");
    let lines = crate::ui::tests_screen(&mut app, 80, 20);
    assert!(
      lines[1].starts_with(" Sheet1!A1"),
      "the edited cell: {:?}",
      lines[1]
    );
    let (x, y) = cell(&app, "B1");
    app.handle_mouse(K::Down(B::Left), x, y);
    let (x, y) = cell(&app, "B3");
    app.handle_mouse(K::Drag(B::Left), x, y);
    app.handle_mouse(K::Up(B::Left), x, y);
    assert_eq!(app.edit.as_string(), "=SUM(Sheet2!B1:B3");
    assert!(app.is_pointed(addr("B2")));
    chars(&mut app, ")");
    press(&mut app, "enter");
    assert_eq!(app.active_sheet, 0, "back on the edited cell's sheet");
    assert_eq!(app.book.raw(0, addr("A1")), "=SUM(Sheet2!B1:B3)");
    assert_eq!(app.book.value(0, addr("A1")).display(), "60");
    assert_eq!(app.cursor, addr("A2"));
    // Sheet names that need quotes; going back to the own tab drops the prefix.
    app.book.sheets[1].name = "My Data".into();
    crate::ui::tests_screen(&mut app, 80, 20);
    chars(&mut app, "=");
    let at = tab(&app, 1);
    click(&mut app, at);
    let at = cell(&app, "B2");
    click(&mut app, at);
    chars(&mut app, "+");
    let at = tab(&app, 0);
    click(&mut app, at);
    assert_eq!(app.active_sheet, 0);
    let at = cell(&app, "A1");
    click(&mut app, at);
    assert_eq!(app.edit.as_string(), "='My Data'!B2+A1");
    press(&mut app, "enter");
    assert_eq!(app.book.raw(0, addr("A2")), "='My Data'!B2+A1");
    // Esc on the other sheet returns without a change.
    chars(&mut app, "=");
    let at = tab(&app, 1);
    click(&mut app, at);
    press(&mut app, "esc");
    assert_eq!(
      (app.active_sheet, app.cursor, app.mode),
      (0, addr("A3"), Mode::Navigate)
    );
    assert_eq!(app.book.raw(0, addr("A3")), "");
    // Plain text: the tab click confirms it and switches.
    chars(&mut app, "note");
    let at = tab(&app, 1);
    click(&mut app, at);
    assert_eq!((app.book.raw(0, addr("A3")), app.active_sheet), ("note", 1));
    assert_eq!(app.mode, Mode::Navigate);
  }

  #[test]
  fn sheet_tabs_with_the_mouse() {
    use ratatui::crossterm::event::{MouseButton as B, MouseEventKind as K};
    let mut app = app();
    press(&mut app, "shift+f11 shift+f11");
    press(&mut app, "ctrl+pageup ctrl+pageup");
    assert_eq!(app.active_sheet, 0);
    let lines = crate::ui::tests_screen(&mut app, 60, 10);
    assert!(
      lines[8].starts_with(" Sheet1  Sheet2  Sheet3 "),
      "{lines:#?}"
    );
    let click = |app: &mut App, sheet: usize| {
      let (y, tabs) = app.sheet_tabs.borrow().clone();
      let &(_, x0, _) = tabs.iter().find(|t| t.0 == sheet).expect("tab shown");
      app.handle_mouse(K::Down(B::Left), x0 + 1, y);
      app.handle_mouse(K::Up(B::Left), x0 + 1, y);
    };
    click(&mut app, 2);
    assert_eq!(app.active_sheet, 2);
    crate::ui::tests_screen(&mut app, 60, 10);
    click(&mut app, 0);
    assert_eq!(app.active_sheet, 0);
    // Many sheets on a narrow screen: the active tab stays visible, `‹` / `›` scroll.
    for _ in 0..10 {
      press(&mut app, "shift+f11");
    }
    press(&mut app, "ctrl+pagedown");
    assert_eq!(
      app.active_sheet, 0,
      "wraps from the last sheet to the first"
    );
    let lines = crate::ui::tests_screen(&mut app, 40, 10);
    assert!(
      lines[8].starts_with(" Sheet1 ") && lines[8].ends_with(" ›"),
      "{:?}",
      lines[8]
    );
    click(&mut app, usize::MAX - 1);
    assert_eq!(app.active_sheet, 1);
    press(&mut app, "ctrl+pageup ctrl+pageup");
    assert_eq!(app.active_sheet, 12);
    let lines = crate::ui::tests_screen(&mut app, 40, 10);
    assert!(
      lines[8].starts_with("‹ ") && lines[8].contains("Sheet13"),
      "{:?}",
      lines[8]
    );
    assert!(!lines[8].contains("Sheet1 "));
    click(&mut app, usize::MAX);
    assert_eq!(app.active_sheet, 11);
    // In chart mode a click on a tab ends it and switches.
    app.mode = Mode::Chart { item: 0 };
    crate::ui::tests_screen(&mut app, 40, 10);
    click(&mut app, 11);
    assert_eq!(app.mode, Mode::Navigate);
  }

  #[test]
  fn subtotals() {
    let mut app = app();
    fill(
      &mut app,
      "A",
      &["Region", "East", "East", "West", "West", "West"],
    );
    fill(&mut app, "B", &["Amount", "10", "20", "5", "5", "5"]);
    fill(&mut app, "C", &["Note", "a", "b", "c", "d", "e"]);
    app.book.set_cell(0, addr("A10"), "=COUNTA(C2:C6)");
    app.cursor = addr("A1");
    press(&mut app, "ctrl+space d +");
    assert_eq!(app.mode, Mode::Subtotal);
    let d = app.subtotal_dialog.as_ref().unwrap();
    assert_eq!((d.at, d.func), (0, 0));
    assert_eq!(
      d.cols.iter().map(|c| c.1).collect::<Vec<_>>(),
      [false, true, false],
      "numbers"
    );
    press(&mut app, "enter");
    assert_eq!(app.mode, Mode::Navigate, "{:?}", app.message);
    let raw = |app: &App, a: &str| app.book.raw(0, addr(a)).to_string();
    let v = |app: &App, a: &str| app.book.value(0, addr(a)).display();
    assert_eq!(raw(&app, "A4"), "East Total");
    assert_eq!(raw(&app, "B4"), "=SUBTOTAL(9,B2:B3)");
    assert_eq!(raw(&app, "A8"), "West Total");
    assert_eq!(raw(&app, "B8"), "=SUBTOTAL(9,B5:B7)");
    assert_eq!(raw(&app, "A9"), "Grand Total");
    assert_eq!(
      (v(&app, "B4"), v(&app, "B8"), v(&app, "B9")),
      ("30".into(), "15".into(), "45".into())
    );
    assert_eq!(app.book.format(0, addr("A4")).bold, Some(true));
    // Below the list everything moved; the range grew by the row inserted inside it (rows
    // inserted right after a range do not widen it, like common spreadsheets).
    assert_eq!(raw(&app, "A13"), "=COUNTA(C2:C7)");
    let groups: Vec<(u32, u32)> = app.book.sheets[0]
      .row_groups
      .iter()
      .map(|g| (g.lo, g.hi))
      .collect();
    assert_eq!(groups, [(1, 7), (1, 2), (4, 6)]);
    // Collapsing a group leaves its subtotal; the grand total ignores the nested subtotals.
    app.anchor = None;
    app.cursor = addr("A2");
    press(&mut app, "ctrl+space z -");
    assert!(app.book.row_hidden(0, 1) && !app.book.row_hidden(0, 3));
    assert_eq!(v(&app, "B9"), "45");
    press(&mut app, "ctrl+z");
    // One undo step for the subtotals.
    press(&mut app, "ctrl+z");
    assert_eq!(raw(&app, "A4"), "West");
    assert_eq!(raw(&app, "A10"), "=COUNTA(C2:C6)");
    assert!(app.book.sheets[0].row_groups.is_empty());
    press(&mut app, "ctrl+y");
    // Again with Count, replacing the old ones.
    app.cursor = addr("A1");
    press(&mut app, "ctrl+space d + down right enter");
    assert_eq!(raw(&app, "A4"), "East Count");
    assert_eq!(raw(&app, "B4"), "=SUBTOTAL(3,B2:B3)");
    assert_eq!((v(&app, "B8"), v(&app, "B9")), ("3".into(), "5".into()));
    assert_eq!(raw(&app, "A10"), "", "no extra rows");
    assert_eq!(app.book.sheets[0].row_groups.len(), 3);
    // Remove them: the list as before.
    press(&mut app, "ctrl+space d -");
    assert_eq!(app.message.as_deref(), Some("Removed 3 subtotal row(s)"));
    assert_eq!(
      (raw(&app, "A4"), raw(&app, "A7")),
      ("West".into(), "".into())
    );
    assert_eq!(raw(&app, "A10"), "=COUNTA(C2:C6)");
    assert!(app.book.sheets[0].row_groups.is_empty());
    press(&mut app, "ctrl+space d -");
    assert_eq!(app.message.as_deref(), Some("No subtotals here"));
    // Only the grouping column chosen: refused.
    press(&mut app, "ctrl+space d +");
    app.subtotal_dialog.as_mut().unwrap().cols = vec![
      ("Region".into(), true),
      ("Amount".into(), false),
      ("Note".into(), false),
    ];
    press(&mut app, "enter");
    assert_eq!(app.mode, Mode::Subtotal);
    assert!(
      app
        .message
        .as_deref()
        .unwrap()
        .starts_with("Choose at least one column")
    );
  }

  #[test]
  fn autosave_and_recovery() {
    let dir = std::env::temp_dir().join(format!("calcrs-autosave-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let book = dir.join("budget.sheet.yaml");
    let mut app = app();
    app.config_dir = Some(dir.join("config"));
    app.autosave_every = Some(Duration::from_secs(300));
    app.backup_on_save = true;
    app.open(&book).unwrap();
    app.book.set_cell(0, addr("A1"), "1");
    press(&mut app, "ctrl+s");
    // A change schedules an autosave; nothing is written before it is due.
    app.cursor = addr("A2");
    chars(&mut app, "42");
    press(&mut app, "enter");
    app.tick();
    let due = app.autosave_due.expect("scheduled");
    assert!(app.timeout().is_some_and(|t| t <= Duration::from_secs(300)));
    assert!(app.recovery_file.is_none());
    app.autosave_due = Some(Instant::now() - Duration::from_secs(1));
    app.tick();
    let rec = app.recovery_file.clone().expect("written");
    assert!(rec.starts_with(dir.join("config/autosave")), "{rec:?}");
    let text = std::fs::read_to_string(&rec).unwrap();
    assert!(text.starts_with(&format!("# calcrs autosave of {}", book.display())));
    assert!(
      !std::fs::read_to_string(&book).unwrap().contains("'42'"),
      "not over the file"
    );
    app.tick();
    assert_eq!(app.autosave_due, None, "nothing new to save");
    let _ = due;
    // A session that ended without saving (the app is dropped): the next one offers it.
    std::thread::sleep(Duration::from_millis(20));
    drop(app);
    let mut app = self::app();
    app.config_dir = Some(dir.join("config"));
    app.open(&book).unwrap();
    assert!(
      app.message.as_deref().unwrap().contains("Recover autosave"),
      "{:?}",
      app.message
    );
    press(&mut app, "ctrl+space e r");
    assert_eq!(app.book.raw(0, addr("A2")), "42");
    assert!(app.is_modified(), "recovered changes still need saving");
    // Saving removes the recovery file and keeps the previous version as .bak.
    app.backup_on_save = true;
    press(&mut app, "ctrl+s");
    assert!(!rec.exists());
    let bak = dir.join("budget.sheet.yaml.bak");
    assert!(!std::fs::read_to_string(&bak).unwrap().contains("'42'"));
    assert!(std::fs::read_to_string(&book).unwrap().contains("'42'"));
    // Quitting with changes (discarded) removes the recovery file too.
    app.autosave_every = Some(Duration::from_secs(300));
    app.book.set_cell(0, addr("A3"), "x");
    press(&mut app, "ctrl+space w");
    app.cursor = addr("A4");
    chars(&mut app, "7");
    press(&mut app, "enter");
    app.autosave_now();
    let rec = app.recovery_file.clone().unwrap();
    press(&mut app, "ctrl+q ctrl+q");
    assert!(app.quit && !rec.exists());
    // Untitled: another (ended) session's file is found and taken over.
    let orphan = dir.join("config/autosave/untitled-4000000000.sheet.yaml");
    let mut other = Workbook::new();
    other.set_cell(0, addr("B2"), "lost");
    std::fs::write(&orphan, file::to_yaml(&other).unwrap()).unwrap();
    let mut app = self::app();
    app.config_dir = Some(dir.join("config"));
    app.check_recovery();
    assert!(app.message.as_deref().unwrap().contains("Recover autosave"));
    press(&mut app, "ctrl+space e r");
    assert_eq!(app.book.raw(0, addr("B2")), "lost");
    assert!(!orphan.exists() && app.is_modified() && app.path.is_none());
    press(&mut app, "ctrl+space e r");
    assert_eq!(
      app.message.as_deref(),
      Some("Save or discard the current changes first")
    );
    std::fs::remove_dir_all(&dir).unwrap();
  }

  #[test]
  fn format_painter() {
    let mut app = app();
    let red_bold = Format {
      bold: Some(true),
      fg: Some(crate::format::Color::Ansi(1)),
      ..Default::default()
    };
    let italic = Format {
      italic: Some(true),
      ..Default::default()
    };
    app.book.set_format(0, addr("A1"), red_bold);
    app.book.set_format(0, addr("A2"), italic);
    app.book.set_cell(0, addr("D1"), "x");
    // Take A1:A2, apply at C1 with Enter: the block's size.
    app.anchor = Some(addr("A2"));
    app.cursor = addr("A1");
    press(&mut app, "ctrl+space v p");
    assert!(
      app
        .message
        .as_deref()
        .unwrap()
        .starts_with("Format painter")
    );
    assert!(crate::ui::tests_screen(&mut app, 60, 8)[7].starts_with(" PAINTER │"));
    app.cursor = addr("C1");
    press(&mut app, "enter");
    assert_eq!(app.mode, Mode::Navigate, "enter paints instead of editing");
    assert_eq!(app.book.format(0, addr("C1")), red_bold);
    assert_eq!(app.book.format(0, addr("C2")), italic);
    assert_eq!(
      (app.cursor, app.anchor),
      (addr("C1"), Some(addr("C2"))),
      "painted area selected"
    );
    // Used once: enter edits again.
    press(&mut app, "esc");
    press(&mut app, "enter");
    assert_eq!(app.mode, Mode::Edit);
    press(&mut app, "esc");
    // A larger selection repeats the block; contents stay; one undo step.
    app.anchor = Some(addr("A2"));
    app.cursor = addr("A1");
    press(&mut app, "ctrl+space v p");
    app.anchor = Some(addr("E4"));
    app.cursor = addr("D1");
    press(&mut app, "enter");
    assert_eq!(app.book.format(0, addr("E3")), red_bold);
    assert_eq!(app.book.format(0, addr("E4")), italic);
    assert_eq!(app.book.raw(0, addr("D1")), "x");
    press(&mut app, "ctrl+z");
    assert_eq!(app.book.format(0, addr("E3")), Format::default());
    // Esc cancels.
    app.anchor = None;
    app.cursor = addr("A1");
    press(&mut app, "ctrl+space v p esc");
    app.cursor = addr("F1");
    press(&mut app, "enter");
    assert_eq!(app.mode, Mode::Edit);
    press(&mut app, "esc");
    // With the mouse: the click (press and release) paints.
    app.cursor = addr("A1");
    press(&mut app, "ctrl+space v p");
    crate::ui::tests_screen(&mut app, 60, 12);
    let (x, y) = {
      let l = &app.table_layout;
      let &(_, x, _) = l.cols.iter().find(|c| c.0 == 1).unwrap();
      let &(_, y) = l.rows.iter().find(|r| r.0 == 5).unwrap();
      (x, y)
    };
    use ratatui::crossterm::event::{MouseButton as B, MouseEventKind as K};
    app.handle_mouse(K::Down(B::Left), x, y);
    app.handle_mouse(K::Up(B::Left), x, y);
    assert_eq!(app.book.format(0, addr("B6")), red_bold);
  }

  #[test]
  fn find_searches_all_sheets() {
    let mut app = app();
    app.book.set_cell(0, addr("B2"), "apple pie");
    press(&mut app, "shift+f11");
    app.book.set_cell(1, addr("A1"), "Apple");
    app.book.set_cell(1, addr("C3"), "=SEQUENCE(2)");
    app.book.set_cell(1, addr("A9"), "pineapple");
    app.switch_sheet(0);
    app.cursor = addr("A1");
    press(&mut app, "ctrl+f");
    chars(&mut app, "apple");
    press(&mut app, "enter");
    assert_eq!((app.active_sheet, app.cursor), (0, addr("B2")));
    assert_eq!(app.message.as_deref(), Some("\"apple\": 1 of 3 (Sheet1)"));
    press(&mut app, "f3");
    assert_eq!(
      (app.active_sheet, app.cursor),
      (1, addr("A1")),
      "next sheet"
    );
    assert_eq!(app.message.as_deref(), Some("\"apple\": 2 of 3 (Sheet2)"));
    press(&mut app, "f3 f3");
    assert_eq!(
      (app.active_sheet, app.cursor),
      (0, addr("B2")),
      "wraps to the first sheet"
    );
    press(&mut app, "shift+f3");
    assert_eq!((app.active_sheet, app.cursor), (1, addr("A9")));
    // The formula text matches in C3, the spilled value 2 in C4.
    app.find_query = "2".into();
    app.cursor = addr("A1");
    press(&mut app, "f3");
    assert_eq!((app.active_sheet, app.cursor), (1, addr("C3")));
    press(&mut app, "f3");
    assert_eq!(
      (app.active_sheet, app.cursor),
      (1, addr("C4")),
      "spilled values count"
    );
  }

  #[test]
  fn split_panes() {
    let mut app = app();
    for r in 0..60 {
      app
        .book
        .set_cell(0, CellAddr::new(0, r), &(r + 1).to_string());
    }
    crate::ui::tests_screen(&mut app, 60, 20);
    // Split at C6: top panes show rows 1-5, left panes columns A-B.
    app.cursor = addr("C6");
    press(&mut app, "ctrl+space s s");
    let sp = app.split.unwrap();
    assert_eq!(
      (sp.active, sp.rows, sp.cols),
      ((1, 1), [0, 5], [0, 2]),
      "{sp:?}"
    );
    let lines = crate::ui::tests_screen(&mut app, 60, 20);
    // The top panes end after row 5, the bottom ones start with their own header.
    assert!(lines[7].starts_with("   5 "), "{lines:#?}");
    assert!(
      lines[8].contains("A") && lines[8].contains("C"),
      "{lines:#?}"
    );
    assert_eq!(app.pane_rects.len(), 4);
    // Moving down far scrolls only the bottom panes; the top still starts at row 1.
    for _ in 0..30 {
      press(&mut app, "down");
    }
    let lines = crate::ui::tests_screen(&mut app, 60, 20);
    assert!(lines[3].starts_with("   1 "), "{lines:#?}");
    assert!(app.split.unwrap().rows[1] > 5);
    // F6 cycles: bottom-right -> top-left, keeping each pane's cursor.
    let bottom_cursor = app.cursor;
    press(&mut app, "f6");
    assert_eq!(app.split.unwrap().active, (0, 0));
    assert_eq!(app.cursor, addr("A1"), "a pane starts at its top-left");
    press(&mut app, "shift+f6");
    assert_eq!(app.cursor, bottom_cursor);
    // A click into the top-left pane activates it and moves there.
    crate::ui::tests_screen(&mut app, 60, 20);
    let (_, r) = app
      .pane_rects
      .iter()
      .find(|(p, _)| *p == (0, 0))
      .copied()
      .unwrap();
    use ratatui::crossterm::event::{MouseButton as B, MouseEventKind as K};
    app.handle_mouse(K::Down(B::Left), r.x + 7, r.y + 2);
    app.handle_mouse(K::Up(B::Left), r.x + 7, r.y + 2);
    assert_eq!(app.split.unwrap().active, (0, 0));
    assert_eq!(app.cursor, addr("A2"));
    // Freezing is refused while split; the split stays with its sheet.
    press(&mut app, "ctrl+space s f");
    assert!(app.message.as_deref().unwrap().contains("Remove the split"));
    press(&mut app, "shift+f11");
    assert!(app.split.is_none(), "the new sheet is not split");
    press(&mut app, "ctrl+pageup");
    assert!(app.split.is_some());
    // Unsplit; splitting a frozen sheet is refused.
    press(&mut app, "ctrl+space s s");
    assert!(app.split.is_none());
    app.cursor = addr("B2");
    press(&mut app, "ctrl+space s f ctrl+space s s");
    assert!(app.split.is_none() && app.message.as_deref().unwrap().contains("Unfreeze"));
  }

  #[test]
  fn autocomplete_from_the_column() {
    let mut app = app();
    fill(
      &mut app,
      "A",
      &["Apple", "Banana", "Apricot", "Banana split", "", "Avocado"],
    );
    // Below the list: "ba" matches Banana and Banana split -> ambiguous; "ap" too.
    app.cursor = addr("A5");
    chars(&mut app, "ap");
    assert_eq!(app.suggestion, None, "Apple and Apricot");
    chars(&mut app, "r");
    assert_eq!(app.suggestion.as_deref(), Some("Apricot"));
    press(&mut app, "enter");
    assert_eq!(
      app.book.raw(0, addr("A5")),
      "Apricot",
      "the stored spelling"
    );
    // "Av" is below the empty row: not part of the list. (A5 is now filled, so A7 sees
    // A1..A6 only through filled neighbours: A6 Avocado.)
    app.cursor = addr("A7");
    chars(&mut app, "b");
    assert_eq!(
      app.suggestion, None,
      "A1..A6 now connected: Banana, Banana split"
    );
    press(&mut app, "esc");
    app.cursor = addr("A7");
    chars(&mut app, "AVO");
    assert_eq!(app.suggestion.as_deref(), Some("Avocado"));
    assert!(crate::ui::tests_screen(&mut app, 40, 6)[1].contains("AVOcado"));
    // Backspace drops the suggestion and keeps the text.
    press(&mut app, "backspace");
    assert_eq!(
      (app.edit.as_string().as_str(), app.suggestion.as_deref()),
      ("AVO", None)
    );
    press(&mut app, "enter");
    assert_eq!(app.book.raw(0, addr("A7")), "AVO");
    // Formulas and numbers get no suggestion; nor with the setting off.
    app.cursor = addr("A8");
    chars(&mut app, "=A");
    assert_eq!(app.suggestion, None);
    press(&mut app, "esc");
    app.autocomplete = false;
    chars(&mut app, "Avo");
    assert_eq!(app.suggestion, None);
  }

  #[test]
  fn outline_groups() {
    let mut app = app();
    fill(&mut app, "A", &["1", "2", "3", "4", "5", "6"]);
    // Group rows 2-4, and row 3 inside it; a partly overlapping group is refused.
    app.anchor = Some(addr("A2"));
    app.cursor = addr("A4");
    press(&mut app, "ctrl+space z g");
    app.anchor = None;
    app.cursor = addr("A3");
    press(&mut app, "ctrl+space z g");
    assert_eq!(app.book.sheets[0].row_groups.len(), 2);
    app.anchor = Some(addr("A4"));
    app.cursor = addr("A6");
    press(&mut app, "ctrl+space z g");
    assert!(
      app
        .message
        .as_deref()
        .unwrap()
        .contains("inside another group")
    );
    // Collapse the innermost (row 3) at the cursor, then the outer one from row 2.
    app.anchor = None;
    app.cursor = addr("A3");
    press(&mut app, "ctrl+space z -");
    assert!(app.book.row_hidden(0, 2));
    assert_eq!(app.cursor, addr("A4"), "after the group");
    app.cursor = addr("A2");
    press(&mut app, "ctrl+space z -");
    assert!((1..=3).all(|r| app.book.row_hidden(0, r)));
    assert_eq!(app.cursor, addr("A5"));
    assert!(app.book.after_collapsed(0, 4, true));
    // On screen: `+` in the row header of row 5, rows 2-4 gone.
    let lines = crate::ui::tests_screen(&mut app, 40, 10);
    assert!(lines[4].starts_with("+  5 "), "{lines:#?}");
    assert!(lines[3].starts_with("   1 "), "{lines:#?}");
    // Expand the outer group; the inner one stays collapsed.
    press(&mut app, "ctrl+space z +");
    assert!(!app.book.row_hidden(0, 1) && app.book.row_hidden(0, 2));
    // Columns: group B:C and collapse it.
    app.anchor = Some(addr("B1"));
    app.cursor = addr("C1");
    press(&mut app, "ctrl+space z G");
    app.anchor = None;
    app.cursor = addr("B1");
    press(&mut app, "ctrl+space z -");
    assert!(app.book.col_hidden(0, 1) && app.book.col_hidden(0, 2));
    assert_eq!(app.book.col_x(0, 3), 10, "B and C take no room");
    assert_eq!(app.cursor, addr("D1"));
    // The file keeps them; undo; ungroup.
    let yaml = file::to_yaml(&app.book).unwrap();
    assert!(
      yaml.contains("  row_groups:\n  - 2:4\n  - 3:3-\n  column_groups:\n  - B:C-\n"),
      "{yaml}"
    );
    let back = file::from_yaml(&yaml).unwrap();
    assert_eq!(back.sheets[0].row_groups, app.book.sheets[0].row_groups);
    press(&mut app, "ctrl+z");
    assert!(!app.book.col_hidden(0, 1));
    app.cursor = addr("A3");
    press(&mut app, "ctrl+space z x");
    assert_eq!(
      app.book.sheets[0].row_groups.len(),
      1,
      "the innermost one went"
    );
  }

  #[test]
  fn goal_seek_and_solver() {
    let mut app = app();
    app.book.set_cell(0, addr("A1"), "10");
    app.book.set_cell(0, addr("B1"), "=A1*A1+3");
    app.cursor = addr("B1");
    press(&mut app, "ctrl+space d g");
    assert_eq!(app.mode, Mode::GoalSeek);
    assert_eq!(app.goal_dialog.as_ref().unwrap().target, "B1", "preset");
    chars(&mut app, "52");
    press(&mut app, "down");
    chars(&mut app, "A1");
    press(&mut app, "enter");
    assert_eq!(app.mode, Mode::Navigate, "{:?}", app.message);
    assert_eq!(app.book.raw(0, addr("A1")), "7");
    assert_eq!(app.book.value(0, addr("B1")).display(), "52");
    press(&mut app, "ctrl+z");
    assert_eq!(app.book.raw(0, addr("A1")), "10", "one undo step");
    // No solution: nothing changes.
    press(&mut app, "ctrl+space d g");
    let d = app.goal_dialog.as_mut().unwrap();
    d.value = "1".into();
    d.changing = "A1".into();
    press(&mut app, "enter");
    assert!(
      app
        .message
        .as_deref()
        .unwrap()
        .starts_with("Goal seek found no value")
    );
    assert_eq!(app.book.raw(0, addr("A1")), "10");
    press(&mut app, "esc");
    // Solver: maximize 3x + 2y with x + y <= 4, x + 3y <= 6, x, y >= 0 (optimum 12 at 4, 0).
    app.book.set_cell(0, addr("D1"), "0");
    app.book.set_cell(0, addr("D2"), "0");
    app.book.set_cell(0, addr("D3"), "=3*D1+2*D2");
    app.book.set_cell(0, addr("D4"), "=D1+D2");
    app.book.set_cell(0, addr("D5"), "=D1+3*D2");
    press(&mut app, "ctrl+space d o");
    assert_eq!(app.mode, Mode::Solver);
    let d = app.solver_dialog.as_mut().unwrap();
    d.objective = "D3".into();
    d.variables = "D1:D2".into();
    d.constraints = [
      "D1:D2 >= 0".into(),
      "D4 <= 4".into(),
      "D5 <= 6".into(),
      String::new(),
    ];
    press(&mut app, "enter");
    assert_eq!(app.mode, Mode::Navigate, "{:?}", app.message);
    let n = |app: &App, a: &str| app.book.value(0, addr(a)).as_number().unwrap();
    assert!((n(&app, "D3") - 12.0).abs() < 1e-3, "{}", n(&app, "D3"));
    assert!((n(&app, "D1") - 4.0).abs() < 1e-3 && n(&app, "D2").abs() < 1e-3);
    assert!(n(&app, "D4") <= 4.0 + 1e-6);
    // A value goal: x such that 3x + 2y = 6 with y fixed at 0 (only D1 changes).
    press(&mut app, "ctrl+z ctrl+space d o");
    let d = app.solver_dialog.as_mut().unwrap();
    d.goal = SolveGoal::Value;
    d.value = "6".into();
    d.variables = "D1".into();
    d.constraints = Default::default();
    press(&mut app, "enter");
    assert!((n(&app, "D3") - 6.0).abs() < 1e-6, "{}", n(&app, "D3"));
    // Impossible constraints: nothing changes.
    press(&mut app, "ctrl+z ctrl+space d o");
    let d = app.solver_dialog.as_mut().unwrap();
    d.goal = SolveGoal::Max;
    d.constraints = [
      "D1 >= 5".into(),
      "D1 <= 1".into(),
      String::new(),
      String::new(),
    ];
    press(&mut app, "enter");
    assert!(
      app
        .message
        .as_deref()
        .unwrap()
        .contains("no values that meet")
    );
    assert_eq!(app.book.raw(0, addr("D1")), "0");
  }

  #[test]
  fn tables_and_structured_references() {
    let mut app = app();
    fill(&mut app, "A", &["Item", "pen", "ink", "pad"]);
    fill(&mut app, "B", &["Price", "2", "5", "3"]);
    app.cursor = addr("A2");
    press(&mut app, "ctrl+space d b");
    assert_eq!(app.mode, Mode::TableEdit);
    assert_eq!(app.table_dialog.as_ref().unwrap().name, "Table1");
    // Name it Shop, with a totals row.
    let d = app.table_dialog.as_mut().unwrap();
    d.name = "Shop".into();
    d.totals = true;
    press(&mut app, "enter");
    assert_eq!(app.mode, Mode::Navigate, "{:?}", app.message);
    let t = app.book.sheets[0].tables[0].clone();
    assert_eq!((t.lo, t.hi), (addr("A1"), addr("B5")), "a totals row below");
    assert_eq!(app.book.raw(0, addr("A5")), "Total");
    assert_eq!(app.book.raw(0, addr("B5")), "=SUBTOTAL(109,Shop[Price])");
    let v = |app: &App, a: &str| app.book.value(0, addr(a)).display();
    assert_eq!(v(&app, "B5"), "10");
    // Structured references.
    let set = |app: &mut App, a: &str, f: &str| {
      app.book.set_cell(0, addr(a), f);
      app.book.value(0, addr(a)).display()
    };
    assert_eq!(set(&mut app, "D1", "=SUM(Shop[Price])"), "10");
    assert_eq!(set(&mut app, "D2", "=COUNTA(Shop)"), "6", "the data part");
    assert_eq!(set(&mut app, "D3", "=Shop[[#Totals],[Price]]"), "10");
    assert_eq!(set(&mut app, "D4", "=ROWS(Shop[#All])"), "5");
    assert_eq!(set(&mut app, "D5", "=Shop[Cost]"), "#REF!");
    assert_eq!(set(&mut app, "D6", "=Nope[Price]"), "#NAME?");
    assert_eq!(set(&mut app, "C3", "=Shop[@Price]*10"), "50", "this row");
    // Header and banding look.
    assert_eq!(app.book.display_format(0, addr("A1")).bold, Some(true));
    assert!(app.book.table_band(0, addr("A3")) && !app.book.table_band(0, addr("A2")));
    // The AutoFilter hides a row: SUBTOTAL leaves it out.
    app.book.sheets[0].filter = Some(crate::filter::AutoFilter::new(addr("A1"), addr("B4")));
    app.book.sheets[0].filter.as_mut().unwrap().columns.insert(
      0,
      crate::filter::ColumnFilter {
        values: None,
        condition: "<>ink".into(),
      },
    );
    app.book.rebuild();
    assert_eq!(v(&app, "B5"), "5");
    app.book.sheets[0].filter = None;
    app.book.rebuild();
    // Typing right below a table without totals extends it: switch totals off first.
    app.cursor = addr("A2");
    press(&mut app, "ctrl+space d b");
    app.table_dialog.as_mut().unwrap().totals = false;
    press(&mut app, "enter");
    assert_eq!(app.book.sheets[0].tables[0].hi, addr("B4"));
    assert_eq!(app.book.raw(0, addr("A5")), "", "the totals row is gone");
    app.cursor = addr("B5");
    type_str(&mut app, "4");
    assert_eq!(app.book.sheets[0].tables[0].hi, addr("B5"));
    assert_eq!(v(&app, "D1"), "14");
    press(&mut app, "ctrl+z");
    assert_eq!(app.book.sheets[0].tables[0].hi, addr("B4"), "one undo step");
    // Renaming: formulas follow.
    app.cursor = addr("A2");
    press(&mut app, "ctrl+space d b");
    app.table_dialog.as_mut().unwrap().name = "Store".into();
    press(&mut app, "enter");
    assert_eq!(app.book.raw(0, addr("D1")), "=SUM(Store[Price])");
    assert_eq!(app.book.raw(0, addr("D2")), "=COUNTA(Store)");
    assert_eq!(v(&app, "D1"), "10");
    // Rows inserted inside the table make it bigger; the file keeps it.
    app.cursor = addr("A3");
    press(&mut app, "ctrl+space + r");
    assert_eq!(app.book.sheets[0].tables[0].hi, addr("B5"));
    press(&mut app, "ctrl+z");
    let yaml = file::to_yaml(&app.book).unwrap();
    assert!(
      yaml.contains("  tables:\n  - name: Store\n    range: A1:B4\n"),
      "{yaml}"
    );
    assert_eq!(
      file::from_yaml(&yaml).unwrap().sheets[0].tables,
      app.book.sheets[0].tables
    );
    // Names are unique; convert to range removes the table (formulas break).
    press(&mut app, "ctrl+space d n");
    assert!(app.book.sheets[0].tables.is_empty());
    assert_eq!(v(&app, "D1"), "#NAME?");
    press(&mut app, "ctrl+z");
    assert_eq!(v(&app, "D1"), "10");
  }

  #[test]
  fn linked_workbooks() {
    let dir = std::env::temp_dir().join(format!("calcrs-links-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut other = Workbook::new();
    other.set_cell(0, addr("A1"), "5");
    other.set_cell(0, addr("A2"), "7");
    other.add_sheet("My Data");
    other.set_cell(1, addr("B1"), "hi");
    file::save(&other, &dir.join("other.sheet.yaml")).unwrap();
    let mut app = app();
    app.book.base_dir = Some(dir.clone());
    let set = |app: &mut App, a: &str, f: &str| {
      app.book.set_cell(0, addr(a), f);
      app.book.value(0, addr(a)).display()
    };
    assert_eq!(set(&mut app, "C1", "=[other.sheet.yaml]Sheet1!A1*2"), "10");
    assert_eq!(
      set(&mut app, "C2", "=SUM([other.sheet.yaml]Sheet1!A1:A2)"),
      "12"
    );
    assert_eq!(set(&mut app, "C3", "='[other.sheet.yaml]My Data'!B1"), "hi");
    assert_eq!(
      set(&mut app, "C4", "=[missing.sheet.yaml]Sheet1!A1"),
      "#REF!"
    );
    // The other file changes: Refresh links reloads it.
    other.set_cell(0, addr("A1"), "50");
    file::save(&other, &dir.join("other.sheet.yaml")).unwrap();
    assert_eq!(app.book.value(0, addr("C1")).display(), "10", "cached");
    press(&mut app, "ctrl+space d x");
    assert_eq!(app.book.value(0, addr("C1")).display(), "100");
    assert!(app.message.as_deref().unwrap().starts_with("Reloaded"));
    // Renaming the local Sheet1 leaves the link alone.
    command(&mut app, "rename_sheet Local");
    assert_eq!(
      app.book.raw(0, addr("C1")),
      "=[other.sheet.yaml]Sheet1!A1*2"
    );
    assert_eq!(app.book.value(0, addr("C1")).display(), "100");
    // Copying shifts the cell part only.
    assert_eq!(
      crate::formula::shift_references("[other.sheet.yaml]Sheet1!A1*2", 1, 1),
      "[other.sheet.yaml]Sheet1!B2*2"
    );
    // Saved and opened again, from the file's folder.
    let path = dir.join("main.sheet.yaml");
    file::save(&app.book, &path).unwrap();
    let back = file::load(&path).unwrap();
    assert_eq!(back.value(0, addr("C2")).display(), "57");
    std::fs::remove_dir_all(&dir).ok();
  }

  #[test]
  fn iterative_calculation() {
    let mut app = app();
    // A1 = B1 / 2 + 10 and B1 = A1: a cycle that converges to 20.
    app.book.set_cell(0, addr("A1"), "=B1/2+10");
    app.book.set_cell(0, addr("B1"), "=A1");
    assert_eq!(app.book.value(0, addr("A1")).display(), "#CIRC!");
    press(&mut app, "ctrl+space d c");
    assert_eq!(app.mode, Mode::Calc);
    press(&mut app, "right enter");
    assert!(app.book.calc.iterative);
    let a1 = app.book.value(0, addr("A1")).as_number().unwrap();
    assert!((a1 - 20.0).abs() < 0.01, "{a1}");
    // A change recalculates the cycle.
    app.book.set_cell(0, addr("A1"), "=B1/2+20");
    let a1 = app.book.value(0, addr("A1")).as_number().unwrap();
    assert!((a1 - 40.0).abs() < 0.01, "{a1}");
    // Few iterations stop early (no convergence yet).
    press(&mut app, "ctrl+space d c down");
    let d = app.calc_dialog.as_mut().unwrap();
    d.iterations = "1".into();
    press(&mut app, "enter");
    assert_eq!(app.book.calc.max_iterations, 1);
    // Bad values are refused; the file keeps the settings; undo switches back.
    press(&mut app, "ctrl+space d c");
    app.calc_dialog.as_mut().unwrap().change = "0".into();
    press(&mut app, "enter");
    assert!(
      app
        .message
        .as_deref()
        .unwrap()
        .starts_with("Maximum change")
    );
    press(&mut app, "esc");
    let yaml = file::to_yaml(&app.book).unwrap();
    assert!(
      yaml.contains("calculation:\n  iterative: true\n  max_iterations: 1\n"),
      "{yaml}"
    );
    assert_eq!(file::from_yaml(&yaml).unwrap().calc, app.book.calc);
    press(&mut app, "ctrl+z ctrl+z");
    assert!(!app.book.calc.iterative);
    assert_eq!(app.book.value(0, addr("A1")).display(), "#CIRC!");
  }

  #[test]
  fn merged_cells() {
    let mut app = app();
    fill(&mut app, "A", &["Title", "x"]);
    app.book.set_cell(0, addr("B1"), "lost");
    // Merge and center A1:C1: B1's value goes, A1 is centered; one undo step.
    app.anchor = Some(addr("A1"));
    app.cursor = addr("C1");
    press(&mut app, "ctrl+space l c");
    assert_eq!(app.book.sheets[0].merges, [(addr("A1"), addr("C1"))]);
    assert_eq!(app.book.raw(0, addr("B1")), "");
    assert_eq!(
      app.book.format(0, addr("A1")).align,
      Some(crate::format::Align::Center)
    );
    assert!(
      app
        .message
        .as_deref()
        .unwrap()
        .contains("1 other value(s) removed")
    );
    // The cursor: right from A1 leaves the area to D1, left from D1 lands on A1.
    app.cursor = addr("A1");
    press(&mut app, "right");
    assert_eq!(app.cursor, addr("D1"));
    press(&mut app, "left");
    assert_eq!(app.cursor, addr("A1"));
    // A cursor put inside (Go to B1) snaps to A1 before the next key.
    command(&mut app, "go_to B1");
    press(&mut app, "down");
    assert_eq!(app.cursor, addr("A2"));
    // Overlapping merges are refused; sorting a range with merges too.
    app.anchor = Some(addr("B1"));
    app.cursor = addr("D2");
    press(&mut app, "ctrl+space l m");
    assert!(
      app
        .message
        .as_deref()
        .unwrap()
        .contains("overlaps the merged cells A1:C1")
    );
    app.anchor = Some(addr("A1"));
    app.cursor = addr("C2");
    press(&mut app, "ctrl+space d a");
    assert!(app.message.as_deref().unwrap().starts_with("Cannot sort"));
    // Inserting a column inside it widens it; the file keeps it.
    app.anchor = None;
    app.cursor = addr("B5");
    press(&mut app, "ctrl+space + c");
    assert_eq!(app.book.sheets[0].merges, [(addr("A1"), addr("D1"))]);
    let yaml = file::to_yaml(&app.book).unwrap();
    assert!(yaml.contains("  merges:\n  - A1:D1\n"), "{yaml}");
    assert_eq!(
      file::from_yaml(&yaml).unwrap().sheets[0].merges,
      app.book.sheets[0].merges
    );
    assert!(
      file::from_yaml(&yaml.replace("- A1:D1", "- A1:D1\n  - B1:B2")).is_err(),
      "overlap"
    );
    // Unmerge; undo.
    app.cursor = addr("A1");
    press(&mut app, "ctrl+space l u");
    assert!(app.book.sheets[0].merges.is_empty());
    press(&mut app, "ctrl+z");
    assert_eq!(app.book.sheets[0].merges.len(), 1);
  }

  #[test]
  fn remove_duplicates() {
    let mut app = app();
    fill(&mut app, "A", &["Name", "ann", "bob", "Ann", "cid", "bob"]);
    fill(
      &mut app,
      "B",
      &["City", "Oslo", "Rome", "Oslo", "Rome", "Paris"],
    );
    fill(&mut app, "C", &["Ref", "=ROW()", "", "", "", ""]);
    app.cursor = addr("A2");
    press(&mut app, "ctrl+space d u");
    assert_eq!(app.mode, Mode::Dedup);
    let d = app.dedup_dialog.as_ref().unwrap();
    assert!(d.header, "guessed");
    assert_eq!(d.name(1), "City");
    // Compare Name only: "Ann" (case) and the second "bob" go.
    press(&mut app, "down space down space enter");
    assert_eq!(app.mode, Mode::Navigate, "{:?}", app.message);
    let col = |app: &App, c: &str| -> Vec<String> {
      (1..=6)
        .map(|r| app.book.raw(0, addr(&format!("{c}{r}"))).to_string())
        .collect()
    };
    assert_eq!(col(&app, "A"), ["Name", "ann", "bob", "cid", "", ""]);
    assert_eq!(col(&app, "B"), ["City", "Oslo", "Rome", "Rome", "", ""]);
    assert_eq!(
      app.message.as_deref(),
      Some("Removed 2 duplicate row(s); 3 unique row(s) remain")
    );
    press(&mut app, "ctrl+z");
    assert_eq!(col(&app, "A"), ["Name", "ann", "bob", "Ann", "cid", "bob"]);
    // All columns of the table: column C differs (=ROW() in C2), so nothing goes.
    app.anchor = None;
    app.cursor = addr("A2");
    press(&mut app, "ctrl+space d u enter");
    assert_eq!(app.message.as_deref(), Some("No duplicate rows found"));
    // A selection of A:B (no header guess for a selection): Ann/Oslo repeats ann/Oslo.
    app.anchor = Some(addr("A1"));
    app.cursor = addr("B6");
    press(&mut app, "ctrl+space d u");
    assert!(!app.dedup_dialog.as_ref().unwrap().header);
    press(&mut app, "enter");
    assert_eq!(col(&app, "A"), ["Name", "ann", "bob", "cid", "bob", ""]);
    assert_eq!(
      col(&app, "C")[1],
      "=ROW()",
      "outside the selection: unchanged"
    );
  }

  #[test]
  fn text_to_columns() {
    let mut app = app();
    fill(
      &mut app,
      "A",
      &["ann;12;2026-01-05", "bob;\"x;y\";3", "cid"],
    );
    app.book.set_cell(0, addr("C1"), "keep");
    app.anchor = Some(addr("A1"));
    app.cursor = addr("A3");
    press(&mut app, "ctrl+space d t");
    assert_eq!(app.mode, Mode::Split);
    // Auto finds ";"; C1 has content: a second Enter replaces it.
    press(&mut app, "enter");
    assert_eq!(app.mode, Mode::Split);
    assert!(app.message.as_deref().unwrap().contains("replaces 1 cell"));
    press(&mut app, "enter");
    assert_eq!(app.mode, Mode::Navigate, "{:?}", app.message);
    let row = |app: &App, r: u32| -> Vec<String> {
      ["A", "B", "C"]
        .iter()
        .map(|c| app.book.raw(0, addr(&format!("{c}{r}"))).to_string())
        .collect()
    };
    assert_eq!(row(&app, 1), ["ann", "12", "2026-01-05"]);
    assert_eq!(row(&app, 2), ["bob", "x;y", "3"], "quotes respected");
    assert_eq!(row(&app, 3), ["cid", "", ""]);
    assert_eq!(app.book.value(0, addr("B1")).display(), "12", "a number");
    assert_eq!(
      app.book.format(0, addr("C1")).number,
      Some(crate::format::NumberKind::Date),
      "typed like input"
    );
    press(&mut app, "ctrl+z");
    assert_eq!(app.book.raw(0, addr("C1")), "keep");
    // Space, several as one, another destination.
    fill(&mut app, "E", &["a  b c"]);
    app.anchor = None;
    app.cursor = addr("E1");
    press(&mut app, "ctrl+space d t");
    let d = app.split_dialog.as_mut().unwrap();
    d.split = crate::dialog::Split::Space;
    d.dest = "F3".into();
    press(&mut app, "enter");
    assert_eq!(
      ["F3", "G3", "H3"].map(|a| app.book.raw(0, addr(a)).to_string()),
      ["a", "b", "c"]
    );
    // More than one column is refused.
    app.anchor = Some(addr("A1"));
    app.cursor = addr("B1");
    press(&mut app, "ctrl+space d t");
    assert_eq!(
      app.message.as_deref(),
      Some("Select cells of one column to split")
    );
  }

  #[test]
  fn pivot_tables() {
    let mut app = app();
    fill(&mut app, "A", &["Fruit", "apple", "pear", "apple", "fig"]);
    fill(
      &mut app,
      "B",
      &["Region", "north", "south", "south", "north"],
    );
    fill(&mut app, "C", &["Sales", "10", "20", "5", "7"]);
    app.cursor = addr("B3");
    press(&mut app, "ctrl+space j n");
    assert_eq!(app.mode, Mode::Pivot);
    let d = app.pivot_dialog.as_ref().unwrap();
    assert_eq!(d.names, ["Fruit", "Region", "Sales"]);
    assert_eq!(
      (d.rows, d.values[0]),
      (0, Some((2, crate::pivot::Agg::Sum))),
      "guessed"
    );
    press(&mut app, "enter");
    assert_eq!(app.mode, Mode::Navigate, "{:?}", app.message);
    assert_eq!(app.book.sheets[1].name, "Pivot");
    assert_eq!(app.active_sheet, 1);
    let show = |app: &App, s: usize, a: &str| app.book.value(s, addr(a)).display();
    let col = |app: &App, s: usize, c: &str, n: u32| -> Vec<String> {
      (1..=n).map(|r| show(app, s, &format!("{c}{r}"))).collect()
    };
    assert_eq!(
      col(&app, 1, "A", 5),
      ["Fruit", "apple", "fig", "pear", "Total"]
    );
    assert_eq!(
      col(&app, 1, "B", 5),
      ["Sum of Sales", "15", "7", "20", "42"]
    );
    assert_eq!(app.book.format(1, addr("A1")).bold, Some(true));
    // Live: the source changes, the pivot follows.
    app.book.set_cell(0, addr("C2"), "100");
    assert_eq!(show(&app, 1, "B2"), "105");
    // Edit: columns by region (the cursor is in the output).
    app.cursor = addr("A2");
    press(&mut app, "ctrl+space j e");
    assert_eq!(app.mode, Mode::Pivot);
    press(&mut app, "down right right enter");
    assert_eq!(app.mode, Mode::Navigate, "{:?}", app.message);
    assert_eq!(col(&app, 1, "B", 5), ["north", "100", "7", "0", "107"]);
    assert_eq!(show(&app, 1, "D5"), "132");
    // Refresh picks up a new category; one undo step.
    app.switch_sheet(0);
    fill(
      &mut app,
      "A",
      &["Fruit", "apple", "pear", "apple", "fig", "kiwi"],
    );
    app.book.set_cell(0, addr("C6"), "3");
    app.book.set_cell(0, addr("B6"), "north");
    // The source range must include the new row: edit it.
    let p = app.book.sheets[1].pivots[0].clone();
    assert_eq!(p.src_hi, addr("C5"));
    app.book.sheets[1].pivots[0].src_hi = addr("C6");
    press(&mut app, "ctrl+space j r");
    assert_eq!(app.message.as_deref(), Some("1 pivot table(s) refreshed"));
    assert_eq!(
      col(&app, 1, "A", 6),
      ["Sum of Sales", "apple", "fig", "kiwi", "pear", "Total"]
    );
    press(&mut app, "ctrl+z");
    assert_eq!(show(&app, 1, "A4"), "pear");
    // A place with content is refused.
    app.switch_sheet(0);
    app.cursor = addr("B3");
    press(&mut app, "ctrl+space j n");
    app.pivot_dialog.as_mut().unwrap().place = "A1".into();
    press(&mut app, "enter");
    assert!(
      app
        .message
        .as_deref()
        .unwrap()
        .contains("would overwrite A1")
    );
    press(&mut app, "esc");
    // Renaming the source sheet, inserting rows above the source: the pivot follows.
    command(&mut app, "rename_sheet Data");
    assert_eq!(app.book.sheets[1].pivots[0].src_sheet, "Data");
    app.cursor = addr("A1");
    press(&mut app, "ctrl+space + r");
    let p = &app.book.sheets[1].pivots[0];
    assert_eq!((p.src_lo, p.src_hi), (addr("A2"), addr("C7")));
    // The file keeps it.
    let yaml = file::to_yaml(&app.book).unwrap();
    assert!(yaml.contains("  pivots:\n  - source: Data!A2:C7\n    rows: A\n    columns: B\n    values:\n    - field: C\n      function: sum\n    anchor: A1\n"), "{yaml}");
    let back = file::from_yaml(&yaml).unwrap();
    assert_eq!(back.sheets[1].pivots, app.book.sheets[1].pivots);
    // Delete: the output goes, undo brings it back.
    app.switch_sheet(1);
    app.cursor = addr("B2");
    press(&mut app, "ctrl+space j d");
    assert!(app.book.sheets[1].pivots.is_empty());
    assert_eq!(show(&app, 1, "A2"), "");
    press(&mut app, "ctrl+z");
    assert_eq!(app.book.sheets[1].pivots.len(), 1);
    assert_eq!(show(&app, 1, "A2"), "apple");
  }

  #[test]
  fn wrap_text_and_row_heights() {
    let mut app = app();
    fill(&mut app, "A", &["a long text in a narrow column", "short"]);
    app.cursor = addr("A1");
    press(&mut app, "ctrl+space c w");
    app.refresh_heights();
    assert_eq!(app.book.format(0, addr("A1")).wrap, Some(true));
    assert_eq!(
      app.book.row_height(0, 0),
      4,
      "a long | text in a | narrow | column"
    );
    assert_eq!(app.book.row_height(0, 1), 1);
    // A wider column needs fewer lines (the heights follow at once).
    for _ in 0..10 {
      press(&mut app, "ctrl+space c l");
    }
    app.refresh_heights();
    assert_eq!(app.book.row_height(0, 0), 2);
    // By hand: taller, shorter, back to automatic; each one undo step.
    app.cursor = addr("A2");
    press(&mut app, "ctrl+space c t ctrl+space c t");
    assert_eq!(app.book.row_height(0, 1), 3);
    press(&mut app, "ctrl+space c s");
    assert_eq!(app.book.row_height(0, 1), 2);
    press(&mut app, "ctrl+z");
    assert_eq!(app.book.row_height(0, 1), 3);
    // Rows inserted above move the heights.
    app.cursor = addr("A1");
    press(&mut app, "ctrl+space + r");
    assert_eq!(app.book.sheets[0].row_heights.get(&2), Some(&3));
    press(&mut app, "ctrl+z");
    // The file keeps wrap and the heights set by hand, not the automatic ones.
    let yaml = file::to_yaml(&app.book).unwrap();
    assert!(yaml.contains("  row_heights:\n    2: 3\n"), "{yaml}");
    assert!(yaml.contains("    wrap: true\n"), "{yaml}");
    let mut back = file::from_yaml(&yaml).unwrap();
    back.refit(0);
    assert_eq!(back.row_height(0, 0), 2);
    assert_eq!(back.row_height(0, 1), 3);
    // Back to automatic: the row fits its (unwrapped) text again.
    app.cursor = addr("A2");
    press(&mut app, "ctrl+space c a");
    assert_eq!(app.book.row_height(0, 1), 1);
    // Unwrapping makes row 1 one line again.
    app.cursor = addr("A1");
    press(&mut app, "ctrl+space c w");
    app.refresh_heights();
    assert_eq!(app.book.row_height(0, 0), 1);
  }

  #[test]
  fn format_codes_and_borders() {
    use crate::format::border::*;
    let mut app = app();
    fill(&mut app, "A", &["-1234.5", "0", "x"]);
    // A format code typed in the dialog (accelerator letters go into the code field).
    app.anchor = Some(addr("A1"));
    app.cursor = addr("A3");
    press(&mut app, "ctrl+space f");
    chars(&mut app, "c");
    assert_eq!(
      app.dialog.as_ref().unwrap().focused(),
      crate::dialog::Field::Code
    );
    chars(&mut app, "#,##0.0;[Red](#,##0.0);\"zero\";\"<\"@\">\"");
    press(&mut app, "enter");
    assert_eq!(app.mode, Mode::Navigate, "{:?}", app.message);
    let show = |app: &App, a: &str| {
      let f = app.book.display_format(0, addr(a));
      (
        crate::format::display_value(app.book.value(0, addr(a)), &f, &app.numbers),
        f.fg,
      )
    };
    assert_eq!(
      show(&app, "A1"),
      ("(1,234.5)".into(), Some(crate::format::Color::Ansi(1)))
    );
    assert_eq!(show(&app, "A2").0, "zero");
    assert_eq!(show(&app, "A3").0, "<x>");
    // A bad code is refused.
    press(&mut app, "ctrl+space f");
    chars(&mut app, "c");
    chars(&mut app, "\"open");
    press(&mut app, "enter");
    assert!(app.message.as_deref().unwrap().starts_with("Format code:"));
    press(&mut app, "esc");
    // Borders: outline of B2:C3, then all on B2, bottom on C3, none on C2.
    app.anchor = Some(addr("B2"));
    app.cursor = addr("C3");
    press(&mut app, "ctrl+space t o");
    let b = |app: &App, a: &str| app.book.format(0, addr(a)).border;
    assert_eq!(b(&app, "B2"), Some(TOP | LEFT));
    assert_eq!(b(&app, "C2"), Some(TOP | RIGHT));
    assert_eq!(b(&app, "B3"), Some(BOTTOM | LEFT));
    assert_eq!(b(&app, "C3"), Some(BOTTOM | RIGHT));
    app.anchor = None;
    app.cursor = addr("B2");
    press(&mut app, "ctrl+space t a");
    assert_eq!(b(&app, "B2"), Some(ALL));
    app.cursor = addr("C2");
    press(&mut app, "ctrl+space t n");
    assert_eq!(b(&app, "C2"), None, "none where nothing is inherited");
    press(&mut app, "ctrl+z");
    assert_eq!(b(&app, "C2"), Some(TOP | RIGHT));
    // The file keeps both.
    let yaml = file::to_yaml(&app.book).unwrap();
    assert!(yaml.contains("    border: top+right\n"), "{yaml}");
    assert!(
      yaml.contains("    format: '#,##0.0;[Red](#,##0.0);\"zero\";\"<\"@\">\"'\n"),
      "{yaml}"
    );
    let back = file::from_yaml(&yaml).unwrap();
    for a in ["A1", "B2", "C2", "C3"] {
      assert_eq!(back.format(0, addr(a)), app.book.format(0, addr(a)), "{a}");
    }
    assert!(file::from_yaml(&yaml.replace("border: top+right", "border: diagonal")).is_err());
  }

  #[test]
  fn format_dialog_cancel_and_incomplete_color() {
    let numbers = NumberSettings::default();
    let mut app = App::new(Settings {
      numbers,
      ..Settings::default()
    });
    app.styles.truecolor = true;
    press(&mut app, "ctrl+space f");
    chars(&mut app, "t");
    press(&mut app, "left"); // inherit -> custom (wraps)
    chars(&mut app, "abc");
    press(&mut app, "enter");
    assert_eq!(app.mode, Mode::Dialog, "incomplete custom color is refused");
    assert!(app.message.as_deref().unwrap().contains("6 hex digits"));
    press(&mut app, "esc");
    assert_eq!(app.mode, Mode::Navigate);
    assert!(app.book.format(0, addr("A1")).is_empty());
    assert!(!app.is_modified());
  }

  #[test]
  fn format_dialog_on_range_and_sheet() {
    use crate::format::Color;
    let mut app = app();
    press(&mut app, "shift+right shift+right ctrl+space f");
    press(&mut app, "right"); // apply to: range
    chars(&mut app, "b ");
    press(&mut app, "enter");
    let ranges = &app.book.sheets[0].ranges;
    assert_eq!(ranges.len(), 1);
    assert_eq!((ranges[0].lo, ranges[0].hi), (addr("A1"), addr("C1")));
    assert_eq!(app.book.effective_format(0, addr("B1")).bold, Some(true));
    assert!(
      app.book.format(0, addr("B1")).is_empty(),
      "not on cell level"
    );

    // Same selection again: the existing range is edited, not duplicated.
    press(&mut app, "ctrl+space f right");
    assert_eq!(
      app.dialog.as_ref().unwrap().format.bold,
      Some(true),
      "loaded"
    );
    chars(&mut app, "u ");
    press(&mut app, "enter");
    let ranges = &app.book.sheets[0].ranges;
    assert_eq!(ranges.len(), 1);
    assert_eq!(ranges[0].format.underline, Some(true));

    // Everything back to inherit removes the range.
    press(&mut app, "ctrl+space f right");
    chars(&mut app, "b");
    press(&mut app, "delete");
    chars(&mut app, "u");
    press(&mut app, "delete enter");
    assert!(app.book.sheets[0].ranges.is_empty());
    press(&mut app, "ctrl+z");
    assert_eq!(app.book.sheets[0].ranges.len(), 1, "undo");

    // Sheet level.
    press(&mut app, "esc ctrl+space f left"); // cells -> sheet (wraps)
    chars(&mut app, "t");
    press(&mut app, "right right right enter"); // red
    assert_eq!(app.book.sheets[0].format.fg, Some(Color::Ansi(1)));
    assert_eq!(
      app.book.effective_format(0, addr("Z99")).fg,
      Some(Color::Ansi(1))
    );
    press(&mut app, "ctrl+z");
    assert!(app.book.sheets[0].format.is_empty());
  }

  #[test]
  fn copy_paste_shifts_formulas_and_formats() {
    let mut app = app();
    type_str(&mut app, "1"); // A1
    type_str(&mut app, "2"); // A2
    type_str(&mut app, "=A1+A2*$A$1"); // A3
    press(&mut app, "up ctrl+b ctrl+c right ctrl+v");
    assert_eq!(app.book.raw(0, addr("B3")), "=B1+B2*$A$1");
    assert_eq!(app.book.format(0, addr("B3")).bold, Some(true));
    assert_eq!(app.book.value(0, addr("B3")).display(), "0");
    // Off the sheet: #REF!.
    press(&mut app, "up up ctrl+v");
    assert_eq!(app.book.raw(0, addr("B1")), "=#REF!+#REF!*$A$1");
    assert_eq!(app.book.value(0, addr("B1")).display(), "#REF!");
    press(&mut app, "ctrl+z ctrl+z");
    assert_eq!(
      app.book.raw(0, addr("B3")),
      "",
      "each paste is one undo step"
    );
    assert!(app.book.format(0, addr("B3")).is_empty());
  }

  #[test]
  fn paste_variants() {
    let mut app = app();
    type_str(&mut app, "x"); // A1
    press(&mut app, "up ctrl+b ctrl+c down");
    type_str(&mut app, "y"); // A2, keeps its content on format-only paste
    press(&mut app, "up ctrl+space v f");
    assert_eq!(app.book.raw(0, addr("A2")), "y");
    assert_eq!(app.book.format(0, addr("A2")).bold, Some(true));
    press(&mut app, "down");
    press(&mut app, "ctrl+u ctrl+space v c");
    assert_eq!(app.book.raw(0, addr("A3")), "x");
    let f = app.book.format(0, addr("A3"));
    assert_eq!(
      (f.bold, f.underline),
      (None, Some(true)),
      "content only keeps the format"
    );
  }

  #[test]
  fn single_cell_fills_selection_and_block_pastes_at_corner() {
    let mut app = app();
    type_str(&mut app, "=ROW_X"); // not a ref
    press(&mut app, "up");
    type_str(&mut app, "=B1*2"); // A1
    press(&mut app, "up ctrl+c down shift+down shift+right ctrl+v");
    assert_eq!(app.book.raw(0, addr("A2")), "=B2*2");
    assert_eq!(app.book.raw(0, addr("B3")), "=C3*2");
    assert_eq!(
      app.selection(),
      (addr("A2"), addr("B3")),
      "pasted area selected"
    );
    // Block copy, pasted at the top-left of a larger selection.
    press(&mut app, "ctrl+c esc down down down ctrl+v");
    assert_eq!(app.book.raw(0, addr("A5")), "=B5*2");
    assert_eq!(app.book.raw(0, addr("B6")), "=C6*2");
    assert_eq!(app.book.raw(0, addr("A7")), "");
  }

  #[test]
  fn cut_moves_without_shifting() {
    let mut app = app();
    type_str(&mut app, "5");
    type_str(&mut app, "=A1*2"); // A2
    press(&mut app, "up ctrl+b ctrl+x right right ctrl+v");
    assert_eq!(app.book.raw(0, addr("C2")), "=A1*2", "not shifted");
    assert_eq!(app.book.format(0, addr("C2")).bold, Some(true));
    assert_eq!(app.book.raw(0, addr("A2")), "");
    assert!(app.book.format(0, addr("A2")).is_empty());
    press(&mut app, "ctrl+v");
    assert_eq!(
      app.message.as_deref(),
      Some("Clipboard is empty"),
      "cut pastes once"
    );
    press(&mut app, "ctrl+z");
    assert_eq!(
      app.book.raw(0, addr("A2")),
      "=A1*2",
      "one undo step restores both"
    );
    assert_eq!(app.book.raw(0, addr("C2")), "");
    assert_eq!(app.book.format(0, addr("A2")).bold, Some(true));
  }

  #[test]
  fn move_updates_references_like_spreadsheets() {
    use crate::format::RangeFormat;
    let mut app = app();
    type_str(&mut app, "1"); // A1
    type_str(&mut app, "=A1+1"); // A2
    press(&mut app, "up up right");
    type_str(&mut app, "=SUM(A1:A2)*10"); // B1
    type_str(&mut app, "=A1"); // B2
    let bold = Format {
      bold: Some(true),
      ..Default::default()
    };
    app.book.sheets[0]
      .ranges
      .push(RangeFormat::new(addr("A1"), addr("A2"), bold));
    app.book.sheets[0]
      .ranges
      .push(RangeFormat::new(addr("A1"), addr("B9"), bold));
    // Move A1:A2 to C5:C6.
    press(&mut app, "ctrl+home shift+down ctrl+x esc ctrl+home");
    for _ in 0..4 {
      press(&mut app, "down");
    }
    press(&mut app, "right right ctrl+v");
    assert_eq!(
      app.book.raw(0, addr("C6")),
      "=C5+1",
      "reference inside the block moves"
    );
    assert_eq!(
      app.book.raw(0, addr("B1")),
      "=SUM(C5:C6)*10",
      "references to it follow"
    );
    assert_eq!(app.book.raw(0, addr("B2")), "=C5");
    assert_eq!(app.book.value(0, addr("B1")).display(), "30");
    let rects: Vec<String> = app.book.sheets[0]
      .ranges
      .iter()
      .map(|r| format!("{}:{}", r.lo, r.hi))
      .collect();
    assert_eq!(
      rects,
      ["A3:B9", "B1:B2", "C5:C6", "C5:C6"],
      "the inner range moves, the partly covered one is split"
    );
    assert_eq!(app.selection(), (addr("C5"), addr("C6")));
    press(&mut app, "ctrl+z");
    assert_eq!(app.book.raw(0, addr("A2")), "=A1+1", "one undo step");
    assert_eq!(app.book.raw(0, addr("B1")), "=SUM(A1:A2)*10");
    assert_eq!(app.book.sheets[0].ranges[0].hi, addr("A2"));
  }

  #[test]
  fn move_over_referenced_cells_and_to_other_sheet() {
    let mut app = app();
    type_str(&mut app, "1"); // A1
    press(&mut app, "up right");
    type_str(&mut app, "2"); // B1
    press(&mut app, "up right");
    type_str(&mut app, "=B1+A1"); // C1
    // Move A1 onto B1: B1's old value is gone.
    press(&mut app, "ctrl+home ctrl+x right ctrl+v");
    assert_eq!(app.book.raw(0, addr("C1")), "=#REF!+B1");
    press(&mut app, "ctrl+z");
    // Move A1 to another sheet.
    press(
      &mut app,
      "shift+f11 ctrl+pageup ctrl+home ctrl+x ctrl+pagedown down ctrl+v",
    );
    assert_eq!(app.book.raw(1, addr("A2")), "1");
    assert_eq!(app.book.raw(0, addr("C1")), "=B1+Sheet2!A2");
    assert_eq!(app.book.value(0, addr("C1")).display(), "3");
  }

  fn column(app: &App, col: &str, rows: std::ops::RangeInclusive<u32>) -> Vec<String> {
    rows
      .map(|r| app.book.raw(0, addr(&format!("{col}{r}"))).to_string())
      .collect()
  }

  /// Fill a column from row 1 ("" leaves a cell empty).
  fn fill(app: &mut App, col: &str, values: &[&str]) {
    for (i, v) in values.iter().enumerate() {
      app.book.set_cell(0, addr(&format!("{col}{}", i + 1)), v);
    }
  }

  #[test]
  fn sort_region_with_header() {
    let mut app = app();
    fill(
      &mut app,
      "A",
      &["Item", "pear", "Apple", "fig", "", "banana"],
    );
    fill(&mut app, "B", &["Price", "3", "1", "=2", "", "5"]);
    fill(
      &mut app,
      "C",
      &["Total", "=B2*2", "=B3*2", "=B4*2", "", "=B6*2"],
    );
    // Rows 1..4 form the region (row 5 is empty); the cursor is in column B.
    press(&mut app, "ctrl+home right down ctrl+space d a");
    assert_eq!(column(&app, "A", 1..=4), ["Item", "Apple", "fig", "pear"]);
    assert_eq!(
      column(&app, "C", 2..=4),
      ["=B2*2", "=B3*2", "=B4*2"],
      "formulas follow rows"
    );
    assert_eq!(app.book.value(0, addr("C4")).display(), "6");
    assert_eq!(app.book.raw(0, addr("A6")), "banana", "outside the region");
    assert!(
      app
        .message
        .as_deref()
        .unwrap()
        .contains("row 1 kept as header")
    );
    press(&mut app, "ctrl+space d d");
    assert_eq!(column(&app, "A", 2..=4), ["pear", "fig", "Apple"]);
    press(&mut app, "ctrl+z ctrl+z");
    assert_eq!(
      column(&app, "A", 1..=4),
      ["Item", "pear", "Apple", "fig"],
      "undo"
    );
  }

  #[test]
  fn header_detected_from_another_column() {
    let mut app = app();
    fill(&mut app, "A", &["Name", "cherry", "apple"]);
    fill(&mut app, "B", &["Qty", "3", "10"]);
    press(&mut app, "ctrl+space d a");
    assert_eq!(column(&app, "A", 1..=3), ["Name", "apple", "cherry"]);
  }

  fn command(app: &mut App, line: &str) {
    press(app, "ctrl+space :");
    assert_eq!(app.mode, Mode::Prompt(PromptKind::Command));
    chars(app, line);
    press(app, "enter");
  }

  #[test]
  fn command_line_runs_actions() {
    let mut app = app();
    command(&mut app, "go_to C3");
    assert_eq!(app.cursor, addr("C3"));
    command(&mut app, "Freeze-Top");
    assert_eq!(
      app.book.sheets[0].freeze,
      addr("A2"),
      "unique prefix, '-' and case"
    );
    command(&mut app, "freeze");
    assert!(
      app
        .message
        .as_deref()
        .unwrap()
        .starts_with("Ambiguous: freeze_panes")
    );
    command(&mut app, "nonsense");
    assert_eq!(app.message.as_deref(), Some("Unknown command: nonsense"));
    command(&mut app, "undo now");
    assert_eq!(app.message.as_deref(), Some("undo takes no argument"));
    command(&mut app, "rename_sheet Data");
    assert_eq!(app.book.sheets[0].name, "Data");
    command(&mut app, "find nothing-here");
    assert_eq!(app.message.as_deref(), Some("\"nothing-here\" not found"));
    // Unsaved changes need `!`.
    command(&mut app, "quit");
    assert!(!app.quit);
    assert_eq!(
      app.message.as_deref(),
      Some("Unsaved changes: use quit! to discard them")
    );
    command(&mut app, "quit!");
    assert!(app.quit);
  }

  #[test]
  fn command_line_tab_completion() {
    let mut app = app();
    press(&mut app, "ctrl+space :");
    chars(&mut app, "freeze_f");
    press(&mut app, "tab");
    assert_eq!(app.prompt.as_string(), "freeze_first_column ");
    press(&mut app, "esc ctrl+space :");
    chars(&mut app, "fi");
    press(&mut app, "tab");
    assert_eq!(
      app.prompt.as_string(),
      "fi",
      "fill_*, find*, fit_column: no longer prefix"
    );
    press(&mut app, "esc ctrl+space :");
    chars(&mut app, "paste_");
    press(&mut app, "tab");
    assert_eq!(
      app.prompt.as_string(),
      "paste_",
      "paste_content / paste_format / paste_chart"
    );
    chars(&mut app, "c");
    press(&mut app, "tab");
    assert_eq!(app.prompt.as_string(), "paste_c", "content or chart");
    chars(&mut app, "o");
    press(&mut app, "tab");
    assert_eq!(app.prompt.as_string(), "paste_content ");
    press(&mut app, "enter");
    assert_eq!(app.mode, Mode::Navigate);
  }

  /// A sheet with dates in A, amounts in B (A1:B4 with header), a scatter chart on it.
  fn chart_app() -> App {
    let mut app = app();
    fill(
      &mut app,
      "A",
      &["Day", "2026-12-01", "2026-12-08", "2026-12-15"],
    );
    fill(&mut app, "B", &["Amount", "1200", "950.5", "1810"]);
    let money = Format {
      number: Some(NumberKind::Currency),
      ..Default::default()
    };
    let date = Format {
      number: Some(NumberKind::Date),
      ..Default::default()
    };
    for r in 2..=4 {
      app.book.set_format(0, addr(&format!("B{r}")), money);
      // The format typing a date gives it.
      app.book.set_format(0, addr(&format!("A{r}")), date);
    }
    let mut c = Chart::new(addr("A1"), addr("B4"), |a| app.cell_kind(a));
    c.kind = chart::ChartKind::Scatter;
    app.book.sheets[0].charts = vec![c];
    app
  }

  #[test]
  fn chart_uses_the_cells_number_formats() {
    let app = chart_app();
    let c = app.book.sheets[0].charts[0].clone();
    assert!(c.labels && c.header, "dates are labels: {c:?}");
    let job = app.chart_job(&c, (9, 18));
    assert_eq!(job.formats.series[0].number, Some(NumberKind::Currency));
    assert_eq!(
      job.formats.x.number,
      Some(NumberKind::Date),
      "typed dates get a format"
    );
    assert_eq!(job.data.xs[0], Some(46357.0));
    assert!(job.png().is_ok());
  }

  #[test]
  fn charts_copy_paste_duplicate_and_export() {
    let dir = std::env::temp_dir().join(format!("calcrs-png-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut app = chart_app();
    app.path = Some(dir.join("book.sheet.yaml"));
    let anchor = app.book.sheets[0].charts[0].anchor;
    // Duplicate: offset copy on top, selected; one undo step.
    app.cursor = anchor;
    press(&mut app, "ctrl+space p u");
    assert_eq!(app.book.sheets[0].charts.len(), 2);
    assert_eq!(app.mode, Mode::Chart { item: 1 });
    let dup = app.book.sheets[0].charts[1].anchor;
    assert_eq!((dup.col, dup.row), (anchor.col + 1, anchor.row + 2));
    press(&mut app, "esc ctrl+z");
    assert_eq!(app.book.sheets[0].charts.len(), 1);
    // Copy in chart mode, paste on another sheet at the cursor (with a note).
    press(&mut app, "ctrl+space p s ctrl+c esc");
    press(&mut app, "shift+f11");
    app.cursor = addr("C3");
    press(&mut app, "ctrl+space p v");
    assert_eq!(app.book.sheets[1].charts[0].anchor, addr("C3"));
    assert!(
      app
        .message
        .as_deref()
        .unwrap()
        .contains("A1:B4 of this sheet")
    );
    press(&mut app, "esc ctrl+pageup");
    // Export: suggested name next to the workbook; asks before overwriting.
    app.cursor = anchor;
    press(&mut app, "ctrl+space p p");
    let png = dir.join("book-Sheet1-chart1.png");
    assert_eq!(app.prompt.as_string(), png.display().to_string());
    press(&mut app, "enter");
    let bytes = std::fs::read(&png).unwrap();
    assert!(bytes.starts_with(b"\x89PNG"));
    assert!(
      app
        .message
        .as_deref()
        .unwrap()
        .contains("(1080 x 648 pixels)")
    );
    press(&mut app, "ctrl+space p p enter");
    assert_eq!(
      app.mode,
      Mode::Prompt(PromptKind::ExportChart {
        item: 0,
        overwrite: true
      })
    );
    press(&mut app, "esc");
    // Command line: extension added, `!` overwrites.
    let other = dir.join("out");
    command(&mut app, &format!("export_chart {}", other.display()));
    assert!(dir.join("out.png").exists());
    command(&mut app, &format!("export_chart! {}", other.display()));
    assert_eq!(app.mode, Mode::Navigate);
    // No chart: a message instead of a prompt.
    app.book.sheets[0].charts.clear();
    command(&mut app, &format!("export_chart {}", other.display()));
    assert_eq!(app.message.as_deref(), Some("No chart on this sheet"));
    std::fs::remove_dir_all(&dir).unwrap();
  }

  #[test]
  fn chart_data_on_another_sheet_follows_it() {
    let mut app = app();
    fill(&mut app, "A", &["Month", "Jan", "Feb"]);
    fill(&mut app, "B", &["Sales", "5", "7"]);
    press(&mut app, "shift+f11");
    // On Sheet2, a chart of Sheet1's data typed into the dialog.
    app.cursor = addr("A1");
    app.book.set_cell(1, addr("A1"), "x");
    press(&mut app, "ctrl+space p n");
    let d = app.chart_dialog.as_mut().unwrap();
    d.range = "Sheet1!A1:B3".into();
    d.field = ChartDialog::DATA;
    press(&mut app, "down");
    assert!(
      app.chart_dialog.as_ref().unwrap().chart.header,
      "guessed from Sheet1"
    );
    assert_eq!(app.chart_dialog.as_ref().unwrap().series_names, ["Sales"]);
    press(&mut app, "enter esc");
    let c = &app.book.sheets[1].charts[0];
    assert_eq!(c.data_sheet.as_deref(), Some("Sheet1"));
    let job = app.chart_job(c, (9, 18));
    assert_eq!(job.data.series[0].values, [Some(5.0), Some(7.0)]);
    // A missing sheet is refused.
    press(&mut app, "ctrl+space p e");
    app.chart_dialog.as_mut().unwrap().range = "Nope!A1:B3".into();
    press(&mut app, "enter");
    assert_eq!(app.message.as_deref(), Some("No sheet named 'Nope'"));
    press(&mut app, "esc esc");
    // Renaming the data sheet renames the reference.
    press(&mut app, "ctrl+pageup");
    press(&mut app, "ctrl+space s r");
    for _ in 0..6 {
      press(&mut app, "backspace");
    }
    type_str(&mut app, "Data");
    assert_eq!(
      app.book.sheets[1].charts[0].data_sheet.as_deref(),
      Some("Data")
    );
    // Rows inserted on it move the range.
    app.cursor = addr("A1");
    press(&mut app, "ctrl+space + r");
    let c = &app.book.sheets[1].charts[0];
    assert_eq!((c.lo, c.hi), (addr("A2"), addr("B4")));
    press(&mut app, "ctrl+z");
    // Cut and paste of the whole data block moves the range (here to Sheet2).
    app.anchor = Some(addr("B3"));
    app.cursor = addr("A1");
    press(&mut app, "ctrl+x ctrl+pagedown");
    app.cursor = addr("D5");
    press(&mut app, "ctrl+v");
    let c = &app.book.sheets[1].charts[0];
    assert_eq!(
      (c.lo, c.hi, c.data_sheet.clone()),
      (addr("D5"), addr("E7"), None)
    );
    press(&mut app, "ctrl+z");
    assert_eq!(
      app.book.sheets[1].charts[0].data_sheet.as_deref(),
      Some("Data")
    );
    // Deleting the data sheet leaves the chart without data (#REF!), undo restores it.
    press(&mut app, "ctrl+pageup ctrl+space s d");
    let c = &app.book.sheets[0].charts[0];
    assert_eq!(c.data_range_text(), "#REF!A1:B3");
    assert!(app.chart_job(c, (9, 18)).data.series.is_empty());
    press(&mut app, "ctrl+z");
    assert_eq!(
      app.book.sheets[1].charts[0].data_sheet.as_deref(),
      Some("Data")
    );
  }

  #[test]
  fn export_and_import_ranges_and_sheets() {
    let dir = std::env::temp_dir().join(format!("calcrs-xfer-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut app = app();
    app.path = Some(dir.join("book.sheet.yaml"));
    fill(&mut app, "A", &["Item", "Rent", "Food"]);
    fill(&mut app, "B", &["Cost", "1200", "=B2/4"]);
    // Export dialog for the selection: YAML records.
    app.anchor = Some(addr("B3"));
    app.cursor = addr("A1");
    press(&mut app, "ctrl+space e e");
    assert_eq!(app.mode, Mode::Transfer { export: true });
    let d = app.transfer_dialog.as_ref().unwrap();
    assert_eq!(d.selection.as_deref(), Some("A1:B3"));
    assert_eq!(d.path, dir.join("book-Sheet1.csv").display().to_string());
    press(&mut app, "right"); // yaml (the file name follows)
    press(&mut app, "down down down right"); // layout: records
    press(&mut app, "enter");
    let yaml = std::fs::read_to_string(dir.join("book-Sheet1.yaml")).unwrap();
    assert_eq!(
      yaml,
      "- Item: Rent\n  Cost: 1200\n- Item: Food\n  Cost: 300\n"
    );
    assert_eq!(app.mode, Mode::Navigate);
    // Again: the file exists, Enter twice overwrites; formulas this time.
    press(&mut app, "ctrl+space e e right down down right enter");
    assert_eq!(app.mode, Mode::Transfer { export: true });
    assert!(app.message.as_deref().unwrap().contains("Enter again"));
    press(&mut app, "enter");
    let yaml = std::fs::read_to_string(dir.join("book-Sheet1.yaml")).unwrap();
    assert!(yaml.contains("- - Food\n  - =B2/4\n"), "{yaml}");
    // Import a CSV with `;` at the cursor: numbers with `.`, a typed date, a formula.
    let csv = dir.join("in.csv");
    std::fs::write(&csv, "Day;Value\n2026-12-15;1.5\nsum;=SUM(E2:E2)\n").unwrap();
    app.numbers = NumberSettings::new(",", ".").unwrap();
    app.anchor = None;
    app.cursor = addr("D1");
    press(&mut app, "ctrl+space e i");
    assert_eq!(app.mode, Mode::Transfer { export: false });
    app.transfer_dialog.as_mut().unwrap().path = csv.display().to_string();
    press(&mut app, "enter");
    assert_eq!(app.mode, Mode::Navigate, "{:?}", app.message);
    assert_eq!(
      app.book.raw(0, addr("E2")),
      "1.5",
      "a plain number with '.'"
    );
    assert_eq!(app.book.raw(0, addr("D2")), "2026-12-15");
    assert_eq!(
      app.book.format(0, addr("D2")).number,
      Some(NumberKind::Date)
    );
    assert_eq!(*app.book.value(0, addr("E3")), Value::Number(1.5));
    assert_eq!(app.selection(), (addr("D1"), addr("E3")));
    press(&mut app, "ctrl+z");
    assert_eq!(app.book.raw(0, addr("D1")), "", "one undo step");
    // JSON records into a new sheet named after the file.
    let json = dir.join("people.json");
    std::fs::write(
      &json,
      r#"[{"name": "Ann", "age": 31}, {"name": "Bo", "ok": true}]"#,
    )
    .unwrap();
    press(&mut app, "ctrl+space e i");
    let d = app.transfer_dialog.as_mut().unwrap();
    d.path = json.display().to_string();
    d.new_sheet = true;
    press(&mut app, "enter");
    assert_eq!(app.book.sheets.len(), 2);
    assert_eq!(app.book.sheets[1].name, "people");
    assert_eq!(app.active_sheet, 1);
    assert_eq!(app.book.raw(1, addr("C1")), "ok");
    assert_eq!(app.book.raw(1, addr("B2")), "31");
    assert_eq!(app.book.raw(1, addr("C3")), "TRUE");
    press(&mut app, "ctrl+z");
    assert_eq!(app.book.sheets.len(), 1, "the new sheet goes too");
    // Command line: by extension; no overwrite without `!`; unknown extensions refused.
    app.anchor = None;
    let out = dir.join("all.json");
    command(&mut app, &format!("export {}", out.display()));
    let all = std::fs::read_to_string(&out).unwrap();
    assert!(
      all.starts_with("[\n  [\n    \"Item\",\n    \"Cost\"\n  ],"),
      "{all}"
    );
    command(&mut app, &format!("export {}", out.display()));
    assert!(app.message.as_deref().unwrap().contains("export!"));
    command(&mut app, &format!("export! {}", out.display()));
    assert!(
      app
        .message
        .as_deref()
        .unwrap()
        .starts_with("Exported A1:B3")
    );
    command(&mut app, &format!("export {}", dir.join("x.txt").display()));
    assert!(
      app
        .message
        .as_deref()
        .unwrap()
        .contains(".csv, .yaml or .json")
    );
    app.cursor = addr("H1");
    command(&mut app, &format!("import {}", out.display()));
    assert_eq!(app.book.raw(0, addr("I3")), "300", "values were exported");
    // Errors keep the dialog open with a message.
    press(&mut app, "ctrl+space e i");
    app.transfer_dialog.as_mut().unwrap().path = dir.join("missing.csv").display().to_string();
    press(&mut app, "enter");
    assert_eq!(app.mode, Mode::Transfer { export: false });
    assert!(app.message.as_deref().unwrap().contains("missing.csv"));
    press(&mut app, "esc");
    std::fs::remove_dir_all(&dir).unwrap();
  }

  #[test]
  fn print_to_pdf() {
    let mut app = app();
    let dir = std::env::temp_dir().join(format!("calcrs-pdf-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    app.path = Some(dir.join("book.sheet.yaml"));
    press(&mut app, "ctrl+space e p");
    assert_eq!(app.mode, Mode::Print);
    assert_eq!(
      app.print_dialog.as_ref().unwrap().file,
      dir.join("book-Sheet1.pdf").display().to_string()
    );
    press(&mut app, "enter");
    assert_eq!(
      app.message.as_deref(),
      Some("Nothing to print on this sheet")
    );
    // The dialog: Letter, repeat row 1, area A1:A2; kept with the sheet (one undo step).
    fill(&mut app, "A", &["x", "1"]);
    press(&mut app, "ctrl+space e p");
    let d = app.print_dialog.as_mut().unwrap();
    d.field = crate::dialog::PrintDialog::AREA;
    chars(&mut app, "a1:a2");
    press(&mut app, "down right down down down");
    chars(&mut app, "1");
    press(&mut app, "enter");
    assert_eq!(app.mode, Mode::Navigate, "{:?}", app.message);
    let p = app.book.sheets[0].print;
    assert_eq!(p.paper, crate::pdf::Paper::Letter);
    assert_eq!(p.repeat_rows, Some((0, 0)));
    assert_eq!(p.area, Some((addr("A1"), addr("A2"))));
    assert!(
      app
        .message
        .as_deref()
        .unwrap()
        .starts_with("Printed A1:A2 to")
    );
    // Again: the file exists, a second Enter overwrites.
    press(&mut app, "ctrl+space e p enter");
    assert_eq!(app.mode, Mode::Print);
    assert!(app.message.as_deref().unwrap().contains("exists"));
    press(&mut app, "enter");
    assert_eq!(app.mode, Mode::Navigate);
    // A bad value is refused.
    press(&mut app, "ctrl+space e p");
    app.print_dialog.as_mut().unwrap().repeat = "x".into();
    press(&mut app, "enter");
    assert!(
      app
        .message
        .as_deref()
        .unwrap()
        .starts_with("Rows to repeat")
    );
    press(&mut app, "esc");
    // File round trip; undo.
    let yaml = file::to_yaml(&app.book).unwrap();
    assert!(
      yaml.contains("  print:\n    paper: letter\n    repeat_rows: '1'\n    area: A1:A2\n"),
      "{yaml}"
    );
    assert_eq!(file::from_yaml(&yaml).unwrap().sheets[0].print, p);
    press(&mut app, "ctrl+z");
    assert_eq!(
      app.book.sheets[0].print,
      crate::pdf::PrintSettings::default()
    );
    command(
      &mut app,
      &format!("print_pdf {}", dir.join("out").display()),
    );
    let pdf = dir.join("out.pdf");
    assert!(
      app
        .message
        .as_deref()
        .unwrap()
        .starts_with("Printed A1:A2 to"),
      "{:?}",
      app.message
    );
    assert!(std::fs::read(&pdf).unwrap().starts_with(b"%PDF"));
    // An existing file needs a second Enter (or `!`).
    command(&mut app, &format!("print_pdf {}", pdf.display()));
    assert_eq!(
      app.mode,
      Mode::Prompt(PromptKind::PrintPdf { overwrite: true })
    );
    press(&mut app, "esc");
    command(&mut app, &format!("print_pdf! {}", pdf.display()));
    assert_eq!(app.mode, Mode::Navigate);
    std::fs::remove_dir_all(&dir).ok();
  }

  #[test]
  fn cell_notes() {
    let mut app = app();
    app.cursor = addr("B2");
    press(&mut app, "ctrl+space k e");
    assert_eq!(app.mode, Mode::Prompt(PromptKind::Note));
    chars(&mut app, "check this");
    press(&mut app, "enter");
    assert_eq!(
      app.book.sheets[0].notes.get(&addr("B2")).unwrap(),
      "check this"
    );
    // Edit prefills; rows inserted above move it; undo.
    press(&mut app, "ctrl+space k e");
    assert_eq!(app.prompt.as_string(), "check this");
    press(&mut app, "esc");
    app.cursor = addr("A1");
    press(&mut app, "ctrl+space + r");
    assert!(app.book.sheets[0].notes.contains_key(&addr("B3")));
    press(&mut app, "ctrl+z");
    // File round trip: a note-only cell.
    let yaml = file::to_yaml(&app.book).unwrap();
    assert!(yaml.contains("    B2:\n      note: check this\n"), "{yaml}");
    let back = file::from_yaml(&yaml).unwrap();
    assert_eq!(back.sheets[0].notes, app.book.sheets[0].notes);
    assert_eq!(back.raw(0, addr("B2")), "");
    // Delete, undo, delete through an empty prompt.
    app.cursor = addr("B2");
    press(&mut app, "ctrl+space k d");
    assert!(app.book.sheets[0].notes.is_empty());
    press(&mut app, "ctrl+z");
    assert!(!app.book.sheets[0].notes.is_empty());
    press(&mut app, "ctrl+space k e");
    app.prompt.start("");
    press(&mut app, "enter");
    assert!(app.book.sheets[0].notes.is_empty());
  }

  #[test]
  fn data_validation() {
    use crate::validation::{Validation, ValidationKind};
    let mut app = app();
    fill(&mut app, "E", &["red", "green", "blue"]);
    // A list from a range on B2:B9, through the dialog.
    app.anchor = Some(addr("B2"));
    app.cursor = addr("B9");
    press(&mut app, "ctrl+space d v");
    assert_eq!(app.mode, Mode::Validation);
    press(&mut app, "down");
    chars(&mut app, "=$E$1:$E$3");
    press(&mut app, "enter");
    assert_eq!(app.book.sheets[0].validation.len(), 1);
    // Typing a value not in the list is refused; editing goes on.
    app.anchor = None;
    app.cursor = addr("B3");
    type_str(&mut app, "pink");
    assert_eq!(app.mode, Mode::Edit, "refused");
    assert!(
      app
        .message
        .as_deref()
        .unwrap()
        .starts_with("Not allowed here: one of")
    );
    assert_eq!(app.book.raw(0, addr("B3")), "", "taken back");
    press(&mut app, "esc");
    type_str(&mut app, "GREEN");
    assert_eq!(app.mode, Mode::Navigate);
    assert_eq!(app.cursor, addr("B4"));
    // The picker.
    app.cursor = addr("B3");
    press(&mut app, "ctrl+space d l");
    assert_eq!(
      app.mode,
      Mode::Pick { item: 1 },
      "starts at the current value"
    );
    press(&mut app, "down enter");
    assert_eq!(app.book.raw(0, addr("B3")), "blue");
    // Whole numbers 1..10 as a warning rule: kept with a message.
    app.book.sheets[0].validation.insert(
      0,
      Validation {
        lo: addr("C1"),
        hi: addr("C9"),
        kind: ValidationKind::Whole,
        values: ["1".into(), "10".into()],
        stop: false,
      },
    );
    app.cursor = addr("C1");
    type_str(&mut app, "2.5");
    assert_eq!(app.book.raw(0, addr("C1")), "2.5");
    assert!(app.message.as_deref().unwrap().starts_with("Warning:"));
    type_str(&mut app, "7");
    assert!(app.message.is_none());
    // A custom formula for the first cell: D must be greater than C of its row.
    app.book.sheets[0].validation.insert(
      0,
      Validation {
        lo: addr("D1"),
        hi: addr("D9"),
        kind: ValidationKind::Custom,
        values: ["=D1>C1".into(), String::new()],
        stop: true,
      },
    );
    app.cursor = addr("D2");
    type_str(&mut app, "3");
    assert_eq!(app.mode, Mode::Edit, "3 > 7 is false");
    press(&mut app, "esc");
    type_str(&mut app, "9");
    assert_eq!(app.book.raw(0, addr("D2")), "9");
    // Invalid rules are refused in the dialog; type none removes; undo.
    app.cursor = addr("C1");
    press(&mut app, "ctrl+space d v down");
    let d = app.validation_dialog.as_mut().unwrap();
    d.values = ["9".into(), "1".into()];
    press(&mut app, "enter");
    assert!(
      app
        .message
        .as_deref()
        .unwrap()
        .contains("above the maximum")
    );
    app.validation_dialog.as_mut().unwrap().kind = None;
    press(&mut app, "enter");
    assert_eq!(app.book.sheets[0].validation.len(), 2);
    press(&mut app, "ctrl+z");
    assert_eq!(app.book.sheets[0].validation.len(), 3);
    // File round trip.
    let yaml = file::to_yaml(&app.book).unwrap();
    assert!(
      yaml.contains("    type: whole\n    value: '1'\n    value2: '10'\n    error: warning\n"),
      "{yaml}"
    );
    let back = file::from_yaml(&yaml).unwrap();
    assert_eq!(back.sheets[0].validation, app.book.sheets[0].validation);
    assert!(file::from_yaml(&yaml.replace("type: whole", "type: odd")).is_err());
  }

  #[test]
  fn autofilter() {
    let mut app = app();
    fill(
      &mut app,
      "A",
      &["Fruit", "apple", "pear", "apple", "fig", ""],
    );
    fill(&mut app, "B", &["Qty", "5", "12", "3", "20", "7"]);
    app.cursor = addr("A1");
    press(&mut app, "ctrl+space a a");
    let f = app.book.sheets[0].filter.clone().unwrap();
    assert_eq!((f.lo, f.hi), (addr("A1"), addr("B6")));
    // Filter column A: only "apple" (select all off, then apple on).
    press(&mut app, "ctrl+space a f");
    assert_eq!(app.mode, Mode::Filter);
    let d = app.filter_dialog.as_ref().unwrap();
    let values: Vec<&str> = d.items.iter().map(|i| i.0.as_str()).collect();
    assert_eq!(values, ["apple", "fig", "pear", ""], "sorted, empty last");
    press(&mut app, "space down space enter");
    assert_eq!(app.message.as_deref(), Some("2 of 5 rows shown"));
    let hidden: Vec<u32> = (0..7).filter(|r| app.book.row_hidden(0, *r)).collect();
    assert_eq!(hidden, [2, 4, 5], "pear, fig and the empty one");
    // Moving down skips the hidden rows.
    app.cursor = addr("A2");
    press(&mut app, "down");
    assert_eq!(app.cursor, addr("A4"));
    // A condition on column B as well: > 4.
    app.cursor = addr("B1");
    press(&mut app, "ctrl+space a f up");
    chars(&mut app, ">4");
    press(&mut app, "enter");
    let hidden: Vec<u32> = (0..7).filter(|r| app.book.row_hidden(0, *r)).collect();
    assert_eq!(hidden, [2, 3, 4, 5], "only apple with 5 is left");
    // The header shows the markers.
    let yaml = file::to_yaml(&app.book).unwrap();
    assert!(
      yaml.contains("  filter:\n    range: A1:B6\n    columns:\n      A:\n        values:\n        - apple\n      B:\n        condition: '>4'\n"),
      "{yaml}"
    );
    let back = file::from_yaml(&yaml).unwrap();
    assert_eq!(back.sheets[0].filter, app.book.sheets[0].filter);
    // Clear filters, undo, filter off.
    press(&mut app, "ctrl+space a x");
    assert!((0..7).all(|r| !app.book.row_hidden(0, r)));
    press(&mut app, "ctrl+z");
    assert!(app.book.row_hidden(0, 2));
    press(&mut app, "ctrl+space a a");
    assert!(app.book.sheets[0].filter.is_none());
    assert!(!app.book.row_hidden(0, 2));
    // Not in a filter column / no filter: a message.
    press(&mut app, "ctrl+space a f");
    assert!(app.message.as_deref().unwrap().contains("No AutoFilter"));
  }

  #[test]
  fn hide_rows_and_columns() {
    let mut app = app();
    fill(&mut app, "A", &["1", "2", "3", "4"]);
    // Hide rows 2-3: moving down from row 1 lands on row 4 and back.
    app.anchor = Some(addr("A2"));
    app.cursor = addr("A3");
    press(&mut app, "ctrl+space z r");
    assert_eq!(app.cursor, addr("A4"), "off the hidden rows");
    press(&mut app, "up");
    assert_eq!(app.cursor, addr("A1"));
    press(&mut app, "down");
    assert_eq!(app.cursor, addr("A4"));
    // Formulas still see hidden cells.
    app.book.set_cell(0, addr("B1"), "=SUM(A1:A4)");
    assert_eq!(app.book.value(0, addr("B1")).display(), "10");
    // Hide column B: moving right from A lands on C.
    app.cursor = addr("B1");
    press(&mut app, "ctrl+space z c");
    assert_eq!(app.cursor, addr("C1"));
    press(&mut app, "left");
    assert_eq!(app.cursor, addr("A1"));
    // Rows inserted above move the hidden rows.
    press(&mut app, "ctrl+space + r");
    assert_eq!(
      app.book.sheets[0]
        .hidden_rows
        .iter()
        .copied()
        .collect::<Vec<_>>(),
      [2, 3]
    );
    press(&mut app, "ctrl+z");
    // Unhide what the selection covers; then everything; undo.
    app.anchor = Some(addr("A1"));
    app.cursor = addr("A4");
    press(&mut app, "ctrl+space z u");
    assert!(app.book.sheets[0].hidden_rows.is_empty());
    assert!(
      app.book.sheets[0].hidden_cols.contains(&1),
      "B not in A1:A4"
    );
    press(&mut app, "ctrl+space z a");
    assert!(app.book.sheets[0].hidden_cols.is_empty());
    press(&mut app, "ctrl+z ctrl+z");
    assert_eq!(app.book.sheets[0].hidden_rows.len(), 2);
    // A round trip through the file.
    let yaml = file::to_yaml(&app.book).unwrap();
    assert!(
      yaml.contains("  hidden_rows:\n  - 2\n  - 3\n  hidden_columns:\n  - B\n"),
      "{yaml}"
    );
    let back = file::from_yaml(&yaml).unwrap();
    assert_eq!(back.sheets[0].hidden_rows, app.book.sheets[0].hidden_rows);
    assert_eq!(back.sheets[0].hidden_cols, app.book.sheets[0].hidden_cols);
  }

  #[test]
  fn find_and_replace() {
    let mut app = app();
    fill(
      &mut app,
      "A",
      &["Apple pie", "apple", "pear", "=UPPER(\"apple\")"],
    );
    press(&mut app, "shift+f11");
    app.book.set_cell(1, addr("B2"), "apple");
    press(&mut app, "ctrl+pageup");
    // All at once on the sheet, case-insensitive, also inside formulas.
    press(&mut app, "ctrl+space /");
    assert_eq!(app.mode, Mode::Replace);
    chars(&mut app, "apple");
    press(&mut app, "down");
    chars(&mut app, "plum");
    press(&mut app, "enter");
    assert_eq!(app.mode, Mode::Navigate);
    assert_eq!(
      column(&app, "A", 1..=4),
      ["plum pie", "plum", "pear", "=UPPER(\"plum\")"]
    );
    assert_eq!(app.book.value(0, addr("A4")).display(), "PLUM");
    assert_eq!(
      app.book.raw(1, addr("B2")),
      "apple",
      "other sheet untouched"
    );
    assert!(
      app
        .message
        .as_deref()
        .unwrap()
        .starts_with("Replaced in 3 cell(s)")
    );
    press(&mut app, "ctrl+z");
    assert_eq!(app.book.raw(0, addr("A1")), "Apple pie", "one undo step");
    // Whole cell + match case, all sheets.
    let mut d = ReplaceDialog::new("apple".into(), None);
    d.with = "X".into();
    d.whole_cell = true;
    d.match_case = true;
    d.scope = ReplaceScope::Workbook;
    app.replace_dialog = Some(d);
    app.mode = Mode::Replace;
    press(&mut app, "enter");
    assert_eq!(app.book.raw(0, addr("A2")), "X");
    assert_eq!(
      app.book.raw(0, addr("A1")),
      "Apple pie",
      "not the whole cell"
    );
    assert_eq!(app.book.raw(1, addr("B2")), "X");
    press(&mut app, "ctrl+z");
    // One by one: find, replace and go on, then no more.
    let mut d = ReplaceDialog::new("pie".into(), None);
    d.with = "tart".into();
    d.one_by_one = true;
    app.cursor = addr("A1");
    app.replace_dialog = Some(d);
    app.mode = Mode::Replace;
    press(&mut app, "enter");
    assert_eq!(app.cursor, addr("A1"), "wraps around to the first match");
    assert_eq!(
      app.book.raw(0, addr("A1")),
      "Apple pie",
      "found, not yet replaced"
    );
    press(&mut app, "enter");
    assert_eq!(app.book.raw(0, addr("A1")), "Apple tart");
    assert!(
      app
        .message
        .as_deref()
        .unwrap()
        .contains("no (more) matches")
    );
    press(&mut app, "esc");
    // Nothing found keeps the dialog open.
    press(&mut app, "ctrl+space /");
    app.replace_dialog.as_mut().unwrap().find = "zzz".into();
    press(&mut app, "enter");
    assert_eq!(app.mode, Mode::Replace);
    assert!(app.message.as_deref().unwrap().contains("not found"));
  }

  #[test]
  fn named_ranges() {
    let mut app = app();
    fill(&mut app, "B", &["Sales", "10", "20", "30"]);
    app.book.set_cell(0, addr("D1"), "=SUM(Sales)");
    app.book.set_cell(0, addr("D2"), "=Sales*2");
    assert_eq!(app.book.value(0, addr("D1")).display(), "#NAME?");
    // Define a name for the selection through the dialog.
    app.anchor = Some(addr("B2"));
    app.cursor = addr("B4");
    press(&mut app, "ctrl+space y n");
    assert_eq!(app.name_dialog.as_ref().unwrap().refers, "Sheet1!$B$2:$B$4");
    chars(&mut app, "Sales");
    press(&mut app, "enter");
    assert_eq!(app.mode, Mode::Navigate);
    assert_eq!(app.book.value(0, addr("D1")).display(), "60");
    assert_eq!(
      app.book.value(0, addr("D2")).display(),
      "20",
      "a range as the result spills"
    );
    // Dependencies: changing a cell in the range recalculates.
    app.book.set_cell(0, addr("B3"), "25");
    assert_eq!(app.book.value(0, addr("D1")).display(), "65");
    // Invalid and duplicate names are refused.
    press(&mut app, "ctrl+space y n");
    chars(&mut app, "A1");
    press(&mut app, "enter");
    assert!(app.message.as_deref().unwrap().contains("not a valid name"));
    for _ in 0..2 {
      press(&mut app, "backspace");
    }
    chars(&mut app, "sales");
    press(&mut app, "enter");
    assert!(app.message.as_deref().unwrap().contains("already exists"));
    press(&mut app, "esc");
    // Rows inserted above move it; renaming the sheet renames it; go to selects it.
    app.anchor = None;
    app.cursor = addr("A1");
    press(&mut app, "ctrl+space + r");
    assert_eq!(app.book.names[0].refers_to(), "Sheet1!$B$3:$B$5");
    assert_eq!(app.book.value(0, addr("D2")).display(), "65");
    rename_to(&mut app, "Data");
    assert_eq!(app.book.names[0].refers_to(), "Data!$B$3:$B$5");
    press(&mut app, "ctrl+g");
    type_str(&mut app, "sales");
    assert_eq!(app.selection(), (addr("B3"), addr("B5")));
    // Undo restores the old range.
    press(&mut app, "ctrl+z ctrl+z");
    assert_eq!(app.book.names[0].refers_to(), "Sheet1!$B$2:$B$4");
    // A formula on another sheet; deleting the data sheet makes it #REF!.
    press(&mut app, "shift+f11");
    app.book.set_cell(1, addr("A1"), "=SUM(Sales)");
    assert_eq!(app.book.value(1, addr("A1")).display(), "65");
    press(&mut app, "ctrl+pageup ctrl+space s d");
    assert_eq!(app.book.value(0, addr("A1")).display(), "#REF!");
    assert!(app.book.names[0].refers_to().starts_with("#REF!"));
    press(&mut app, "ctrl+z");
    assert_eq!(app.book.value(1, addr("A1")).display(), "65");
    // The name list: delete it.
    press(&mut app, "ctrl+space y y");
    assert_eq!(app.mode, Mode::Names { item: 0 });
    press(&mut app, "delete esc");
    assert!(app.book.names.is_empty());
    assert_eq!(app.book.value(1, addr("A1")).display(), "#NAME?");
  }

  #[test]
  fn export_csv_asks_before_overwriting() {
    let dir = std::env::temp_dir().join(format!("calcrs-csv-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut app = app();
    fill(&mut app, "A", &["a", "1"]);
    app.path = Some(dir.join("book.sheet.yaml"));
    press(&mut app, "ctrl+space e c");
    assert_eq!(
      app.mode,
      Mode::Prompt(PromptKind::ExportCsv { overwrite: false })
    );
    let csv = dir.join("book-Sheet1.csv");
    assert_eq!(app.prompt.as_string(), csv.display().to_string());
    press(&mut app, "enter");
    assert_eq!(std::fs::read_to_string(&csv).unwrap(), "a\n1\n");
    assert!(
      app
        .message
        .as_deref()
        .unwrap()
        .starts_with("Exported sheet 'Sheet1' to")
    );
    // Exists: asks again, Enter overwrites, Esc keeps the file.
    fill(&mut app, "A", &["b"]);
    press(&mut app, "ctrl+space e c enter");
    assert_eq!(
      app.mode,
      Mode::Prompt(PromptKind::ExportCsv { overwrite: true })
    );
    press(&mut app, "esc");
    assert_eq!(std::fs::read_to_string(&csv).unwrap(), "a\n1\n");
    press(&mut app, "ctrl+space e c enter enter");
    assert_eq!(std::fs::read_to_string(&csv).unwrap(), "b\n1\n");
    // Command line: a name without extension gets .csv; `!` overwrites without asking.
    let other = dir.join("out");
    command(&mut app, &format!("export_csv {}", other.display()));
    assert!(dir.join("out.csv").exists());
    command(&mut app, &format!("export_csv {}", other.display()));
    assert_eq!(
      app.mode,
      Mode::Prompt(PromptKind::ExportCsv { overwrite: true })
    );
    press(&mut app, "esc");
    command(&mut app, &format!("export_csv! {}", other.display()));
    assert_eq!(app.mode, Mode::Navigate);
    std::fs::remove_dir_all(&dir).unwrap();
  }

  #[test]
  fn visual_rules_need_no_format() {
    let mut app = app();
    fill(&mut app, "A", &["1", "2"]);
    app.cursor = addr("A1");
    press(&mut app, "shift+down ctrl+space h n");
    let d = app.rule_dialog.as_mut().unwrap();
    while d.kind != RuleKind::DataBar {
      d.change(1);
    }
    assert_eq!(d.values[0], "blue", "default value");
    press(&mut app, "enter");
    assert_eq!(app.mode, Mode::Navigate, "stored without the Format dialog");
    let rules = &app.book.sheets[0].conditional;
    assert_eq!(
      (rules[0].kind, rules[0].values[0].as_str()),
      (RuleKind::DataBar, "blue")
    );
  }

  #[test]
  fn conditional_rule_dialog_flow() {
    let mut app = app();
    fill(&mut app, "A", &["1", "2", "3", "4"]);
    app.cursor = addr("A1");
    press(&mut app, "shift+down shift+down shift+down ctrl+space h n");
    assert_eq!(app.mode, Mode::Rule);
    assert_eq!(app.rule_dialog.as_ref().unwrap().range, "A1:A4");
    // Rule kind: from "cell value >" back to "even rows" (past the 11 statistical kinds,
    // formula, even cols, odd cols).
    for _ in 0..15 {
      press(&mut app, "left");
    }
    assert_eq!(app.rule_dialog.as_ref().unwrap().kind, RuleKind::EvenRows);
    press(&mut app, "enter");
    assert_eq!(app.mode, Mode::Dialog, "Format dialog for the rule");
    press(&mut app, "enter");
    assert_eq!(app.message.as_deref(), Some("Choose a format for the rule"));
    press(&mut app, "down down right enter"); // Bold: on
    assert_eq!(app.mode, Mode::Navigate);
    let bold = |app: &App, c| app.book.display_format(0, addr(c)).bold == Some(true);
    assert!(!bold(&app, "A1") && bold(&app, "A2") && !bold(&app, "A3") && bold(&app, "A4"));
    // A value rule with a typed value; Esc in the Format dialog goes back to the rule.
    press(&mut app, "esc ctrl+space h h");
    assert_eq!(app.mode, Mode::Conditional { item: 0 });
    press(&mut app, "insert"); // new rule for the cursor cell
    press(&mut app, "tab"); // value field
    chars(&mut app, "x");
    press(&mut app, "backspace");
    chars(&mut app, "2");
    press(&mut app, "enter esc");
    assert_eq!(app.mode, Mode::Rule);
    press(&mut app, "enter down down down right enter");
    assert_eq!(
      app.mode,
      Mode::Conditional { item: 0 },
      "back in the manager"
    );
    assert_eq!(app.book.sheets[0].conditional.len(), 2);
    assert_eq!(
      app.book.sheets[0].conditional[0].describe(),
      "cell value > 2"
    );
    // Priority, delete, undo.
    press(&mut app, "shift+down");
    assert_eq!(app.book.sheets[0].conditional[1].kind, RuleKind::Greater);
    press(&mut app, "delete esc");
    assert_eq!(app.book.sheets[0].conditional.len(), 1);
    press(&mut app, "ctrl+z");
    assert_eq!(app.book.sheets[0].conditional.len(), 2);
    // Errors are reported in the rule dialog.
    press(&mut app, "ctrl+space h n");
    chars(&mut app, "");
    press(&mut app, "enter");
    assert_eq!(app.message.as_deref(), Some("Enter a value"));
    press(&mut app, "esc");
    assert_eq!(app.mode, Mode::Navigate);
  }

  #[test]
  fn renaming_a_sheet_updates_rule_formulas() {
    let mut app = app();
    press(&mut app, "shift+f11"); // Sheet2
    press(&mut app, "ctrl+pageup");
    let r = CondFormat::new(
      addr("A1"),
      addr("A3"),
      RuleKind::Formula,
      ["=Sheet2!A1>0".into(), String::new()],
      Format {
        bold: Some(true),
        ..Default::default()
      },
    );
    app.book.sheets[0].conditional = vec![r];
    app.active_sheet = 1;
    command(&mut app, "rename_sheet Data");
    assert_eq!(app.book.sheets[0].conditional[0].values[0], "=Data!A1>0");
    press(&mut app, "ctrl+z");
    assert_eq!(app.book.sheets[0].conditional[0].values[0], "=Sheet2!A1>0");
  }

  #[test]
  fn go_to_cells_ranges_and_sheets() {
    let mut app = app();
    press(&mut app, "ctrl+g");
    chars(&mut app, "c7");
    press(&mut app, "enter");
    assert_eq!((app.cursor, app.anchor), (addr("C7"), None));
    press(&mut app, "ctrl+g");
    chars(&mut app, "D5:B2");
    press(&mut app, "enter");
    assert_eq!((app.cursor, app.anchor), (addr("B2"), Some(addr("D5"))));
    press(&mut app, "shift+f11"); // Sheet2, active
    press(&mut app, "ctrl+g");
    chars(&mut app, "sheet1!$B$9");
    press(&mut app, "enter");
    assert_eq!((app.active_sheet, app.cursor), (0, addr("B9")));
    press(&mut app, "ctrl+g");
    chars(&mut app, "Nope!A1");
    press(&mut app, "enter");
    assert_eq!(app.message.as_deref(), Some("No sheet named 'Nope'"));
    press(&mut app, "ctrl+g");
    chars(&mut app, "hello");
    press(&mut app, "enter");
    assert_eq!(
      app.message.as_deref(),
      Some("Not a cell, range or name: hello")
    );
    assert_eq!(app.cursor, addr("B9"));
  }

  #[test]
  fn find_next_and_previous() {
    let mut app = app();
    fill(
      &mut app,
      "A",
      &["Apple", "pear", "=\"pine\"&\"apple\"", "plum"],
    );
    fill(&mut app, "C", &["", "APPLES"]);
    app.cursor = addr("A2");
    press(&mut app, "ctrl+f");
    chars(&mut app, "apple");
    press(&mut app, "enter");
    // Row by row from the cursor: C2, then A3 (displayed value), then A1 (wrapped).
    assert_eq!(app.cursor, addr("C2"));
    assert_eq!(app.message.as_deref(), Some("\"apple\": 2 of 3"));
    press(&mut app, "f3");
    assert_eq!(app.cursor, addr("A3"));
    press(&mut app, "f3");
    assert_eq!(app.cursor, addr("A1"));
    press(&mut app, "shift+f3");
    assert_eq!(app.cursor, addr("A3"));
    // The prompt starts with the last search text.
    press(&mut app, "ctrl+f");
    assert_eq!(app.prompt.as_string(), "apple");
    press(&mut app, "esc");
    app.find_query = "kiwi".into();
    press(&mut app, "f3");
    assert_eq!(app.message.as_deref(), Some("\"kiwi\" not found"));
  }

  #[test]
  fn fill_down_and_right() {
    let mut app = app();
    fill(&mut app, "A", &["1", "=A1*2"]);
    let bold = Format {
      bold: Some(true),
      ..Default::default()
    };
    app.book.set_format(0, addr("A2"), bold);
    // Select A2:A4 and fill down.
    app.cursor = addr("A2");
    press(&mut app, "shift+down shift+down ctrl+d");
    assert_eq!(app.book.raw(0, addr("A3")), "=A2*2");
    assert_eq!(app.book.raw(0, addr("A4")), "=A3*2");
    assert_eq!(app.book.value(0, addr("A4")).display(), "8");
    assert_eq!(app.book.format(0, addr("A4")), bold);
    // Single cell: copy from the cell above / to the left.
    press(&mut app, "esc");
    app.cursor = addr("A5");
    press(&mut app, "ctrl+d");
    assert_eq!(app.book.raw(0, addr("A5")), "=A4*2");
    app.cursor = addr("B5");
    press(&mut app, "ctrl+r");
    assert_eq!(app.book.raw(0, addr("B5")), "=B4*2");
    // One undo step each.
    press(&mut app, "ctrl+z ctrl+z");
    assert_eq!(app.book.raw(0, addr("A5")), "");
    press(&mut app, "ctrl+z");
    assert_eq!(app.book.raw(0, addr("A3")), "");
    // Nothing above row 1.
    app.cursor = addr("D1");
    app.anchor = None;
    press(&mut app, "ctrl+d");
    assert_eq!(app.message.as_deref(), Some("Nothing to fill from"));
  }

  #[test]
  fn settings_dialog_previews_saves_and_applies() {
    let dir = std::env::temp_dir().join(format!("calcrs-settings-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    config::ensure_default_files(&dir).unwrap();
    let mut app = app();
    app.config_dir = Some(dir.clone());
    let before = app.styles.cell;
    press(&mut app, "ctrl+space o");
    assert_eq!(app.mode, Mode::Settings);
    // Theme: default -> dark (sorted: default, dark, light, tokyo-night): previewed at once.
    press(&mut app, "right");
    assert_eq!(app.settings_dialog.as_ref().unwrap().config.theme, "dark");
    assert_ne!(app.styles.cell, before, "preview");
    press(&mut app, "esc");
    assert_eq!(app.styles.cell, before, "cancel restores the theme");
    assert_eq!(config::read_config(&dir).theme, "default", "nothing saved");
    // Again: theme dark, decimal ",", thousands ".", undo steps 7.
    press(
      &mut app,
      "ctrl+space o right down down right down right down down down down",
    );
    for _ in 0..4 {
      press(&mut app, "backspace");
    }
    chars(&mut app, "7");
    press(&mut app, "enter");
    assert_eq!(app.mode, Mode::Navigate, "{:?}", app.message);
    assert!(
      app
        .message
        .as_deref()
        .unwrap()
        .starts_with("Settings saved")
    );
    let c = config::read_config(&dir);
    assert_eq!(
      (
        c.theme.as_str(),
        c.undo_limit,
        c.number.decimal_separator.as_str()
      ),
      ("dark", 7, ",")
    );
    assert_eq!(
      (app.numbers.decimal, app.numbers.thousands),
      (',', Some('.'))
    );
    assert_ne!(app.styles.cell, before);
    // Invalid input is refused with a message and the dialog stays open.
    press(&mut app, "ctrl+space o up up up up up up up"); // undo steps
    for _ in 0..4 {
      press(&mut app, "backspace");
    }
    press(&mut app, "enter");
    assert_eq!(app.mode, Mode::Settings);
    assert!(app.message.as_deref().unwrap().contains("Undo steps"));
    std::fs::remove_dir_all(&dir).unwrap();
  }

  #[test]
  fn tab_completes_function_names() {
    let mut app = app();
    chars(&mut app, "=rou");
    press(&mut app, "tab");
    assert_eq!(app.edit.as_string(), "=ROUND(");
    assert_eq!(app.mode, Mode::Edit, "still editing");
    chars(&mut app, "2.5)");
    press(&mut app, "tab");
    assert_eq!(
      app.book.raw(0, addr("A1")),
      "=ROUND(2.5)",
      "no name: commits"
    );
    assert_eq!(app.cursor, addr("B1"));
  }

  #[test]
  fn fill_series_down_and_right() {
    let mut app = app();
    fill(&mut app, "A", &["1", "3"]);
    fill(&mut app, "B", &["Mon"]);
    fill(&mut app, "C", &["x", "=A1*2"]);
    fill(&mut app, "D", &["2026-01-31", "2026-02-28"]);
    // Select A1:D5 and fill down by series.
    app.cursor = addr("A1");
    press(&mut app, "shift+right shift+right shift+right");
    for _ in 0..4 {
      press(&mut app, "shift+down");
    }
    press(&mut app, "ctrl+space n d");
    let col = |app: &App, c: &str| -> Vec<String> {
      (1..=5)
        .map(|r| app.book.raw(0, addr(&format!("{c}{r}"))).to_string())
        .collect()
    };
    assert_eq!(col(&app, "A"), ["1", "3", "5", "7", "9"]);
    assert_eq!(col(&app, "B"), ["Mon", "Tue", "Wed", "Thu", "Fri"]);
    assert_eq!(col(&app, "C"), ["x", "=A1*2", "x", "=A3*2", "x"], "repeats");
    assert_eq!(
      col(&app, "D"),
      [
        "2026-01-31",
        "2026-02-28",
        "2026-03-31",
        "2026-04-30",
        "2026-05-31"
      ]
    );
    press(&mut app, "ctrl+z");
    assert_eq!(col(&app, "A"), ["1", "3", "", "", ""], "one undo step");
    // Right: row 7.
    app.anchor = None;
    app.cursor = addr("A7");
    type_str(&mut app, "Q1");
    app.cursor = addr("A7");
    press(&mut app, "shift+right shift+right ctrl+space n r");
    assert_eq!(app.book.raw(0, addr("C7")), "Q3");
    // Nothing to fill.
    app.anchor = None;
    press(&mut app, "ctrl+space n r");
    assert!(
      app
        .message
        .as_deref()
        .unwrap()
        .starts_with("Select the start")
    );
  }

  #[test]
  fn freeze_toggle_undo_and_insert() {
    let mut app = app();
    let freeze = |app: &App| app.book.sheets[0].freeze;
    press(&mut app, "ctrl+space s f");
    assert_eq!(freeze(&app), CellAddr::default(), "nothing to freeze at A1");
    press(&mut app, "down down right ctrl+space s f");
    assert_eq!(freeze(&app), addr("B3"));
    assert_eq!(app.message.as_deref(), Some("Frozen rows 1-2 and column A"));
    // Inserting a row above the freeze line grows the frozen rows.
    app.cursor = addr("A1");
    press(&mut app, "ctrl+space + r");
    assert_eq!(freeze(&app), addr("B4"));
    press(&mut app, "ctrl+z");
    assert_eq!(freeze(&app), addr("B3"));
    press(&mut app, "ctrl+space s f");
    assert_eq!(freeze(&app), CellAddr::default(), "toggle unfreezes");
    press(&mut app, "ctrl+z");
    assert_eq!(freeze(&app), addr("B3"));
    press(&mut app, "ctrl+space s t");
    assert_eq!(freeze(&app), addr("A2"));
    press(&mut app, "ctrl+space s c");
    assert_eq!(freeze(&app), addr("B1"));
  }

  #[test]
  fn chart_create_move_resize_undo() {
    let mut app = app();
    fill(&mut app, "A", &["Month", "Jan", "Feb", "Mar"]);
    fill(&mut app, "B", &["Sales", "1", "2", "3"]);
    app.cursor = addr("A1");
    press(&mut app, "ctrl+space p n");
    assert_eq!(app.mode, Mode::ChartDialog);
    let d = app.chart_dialog.as_ref().unwrap();
    assert_eq!(d.range, "A1:B4");
    assert!(d.chart.header && d.chart.labels && !d.chart.by_rows);
    press(&mut app, "down down down down down");
    chars(&mut app, "Sales");
    press(&mut app, "enter");
    assert_eq!(app.mode, Mode::Chart { item: 0 });
    let c = &app.book.sheets[0].charts[0];
    assert_eq!((c.anchor, c.title.as_str()), (addr("D1"), "Sales"));
    // Move and resize: one undo step when done.
    press(&mut app, "right right down shift+right shift+down");
    press(&mut app, "esc");
    assert_eq!(app.mode, Mode::Navigate);
    assert_eq!(app.cursor, addr("A1"), "cursor returns");
    let c = &app.book.sheets[0].charts[0];
    assert_eq!((c.anchor, c.width, c.height), (addr("F2"), 62, 19));
    press(&mut app, "ctrl+z");
    assert_eq!(app.book.sheets[0].charts[0].anchor, addr("D1"));
    press(&mut app, "ctrl+z");
    assert!(app.book.sheets[0].charts.is_empty());
    press(&mut app, "ctrl+y ctrl+y");
    assert_eq!(app.book.sheets[0].charts[0].anchor, addr("F2"));
    // Edit from the cell under the chart: change the type.
    app.cursor = addr("G3");
    press(&mut app, "ctrl+space p e");
    assert_eq!(app.chart_dialog.as_ref().unwrap().index, Some(0));
    press(&mut app, "right enter esc");
    assert_eq!(
      app.book.sheets[0].charts[0].kind,
      crate::chart::ChartKind::Column
    );
    // Rows inserted above move the data and the chart.
    app.cursor = addr("A1");
    press(&mut app, "ctrl+space + r");
    let c = &app.book.sheets[0].charts[0];
    assert_eq!((c.lo, c.hi, c.anchor), (addr("A2"), addr("B5"), addr("F3")));
    press(&mut app, "ctrl+z");
    // Delete via the cell under it.
    app.cursor = addr("G3");
    press(&mut app, "ctrl+space p d");
    assert!(app.book.sheets[0].charts.is_empty());
    press(&mut app, "ctrl+space p s");
    assert_eq!(app.mode, Mode::Navigate);
    assert_eq!(app.message.as_deref(), Some("No chart on this sheet"));
  }

  #[test]
  fn context_menu() {
    use ratatui::crossterm::event::{MouseButton as B, MouseEventKind as K};
    let mut app = app();
    app.table_layout = TableLayout {
      cols: (0..9).map(|c| (c, 5 + 10 * c as u16, 10)).collect(),
      rows: (0..20).map(|r| (r, 3 + r as u16)).collect(),
    };
    fill(&mut app, "A", &["1", "2", "3"]);
    // A right click outside the selection moves the cursor there and opens the menu.
    app.anchor = Some(addr("A1"));
    app.cursor = addr("A3");
    app.handle_mouse(K::Down(B::Right), 26, 4);
    assert_eq!((app.cursor, app.anchor), (addr("C2"), None));
    assert!(matches!(
      app.mode,
      Mode::Context {
        item: 0,
        x: 26,
        y: 4
      }
    ));
    // A letter runs its item: Bold on C2.
    chars(&mut app, "b");
    assert_eq!(app.mode, Mode::Navigate);
    assert_eq!(app.book.format(0, addr("C2")).bold, Some(true));
    // Inside the selection it stays; arrows and Enter run an item on all of it.
    app.anchor = Some(addr("A1"));
    app.cursor = addr("A3");
    app.handle_mouse(K::Down(B::Right), 6, 4);
    assert_eq!(app.selection(), (addr("A1"), addr("A3")));
    let italic = CONTEXT
      .items
      .iter()
      .position(|i| i.action == Some(Action::ToggleItalic))
      .unwrap();
    for _ in 0..italic - 1 {
      press(&mut app, "down");
    }
    press(&mut app, "enter");
    for a in ["A1", "A2", "A3"] {
      assert_eq!(app.book.format(0, addr(a)).italic, Some(true), "{a}");
    }
    // Esc closes; shift+f10 opens it at the cursor cell.
    press(&mut app, "shift+f10");
    assert!(
      matches!(app.mode, Mode::Context { x: 6, y: 5, .. }),
      "{:?}",
      app.mode
    );
    press(&mut app, "esc");
    assert_eq!(app.mode, Mode::Navigate);
    // Mouse on the drawn box: a click on an item runs it, a click elsewhere closes.
    press(&mut app, "ctrl+space .");
    app
      .context_box
      .set(Some((10, 6, 30, CONTEXT.items.len() as u16 + 2, 0)));
    let wrap = CONTEXT
      .items
      .iter()
      .position(|i| i.action == Some(Action::ToggleWrap))
      .unwrap();
    app.handle_mouse(K::Down(B::Left), 15, 7 + wrap as u16);
    assert_eq!(app.mode, Mode::Navigate);
    assert_eq!(app.book.format(0, addr("A1")).wrap, Some(true));
    press(&mut app, "ctrl+space .");
    app.handle_mouse(K::Down(B::Left), 2, 2);
    assert_eq!(app.mode, Mode::Navigate);
    // A click on a separator does nothing.
    press(&mut app, "ctrl+space .");
    let sep = CONTEXT
      .items
      .iter()
      .position(|i| !i.is_selectable())
      .unwrap();
    app.handle_mouse(K::Down(B::Left), 15, 7 + sep as u16);
    assert!(matches!(app.mode, Mode::Context { .. }));
  }

  #[test]
  fn mouse_clicks_selects_and_drags_charts() {
    use ratatui::crossterm::event::{MouseButton as B, MouseEventKind as K};
    let mut app = app();
    // Columns A.. of width 10 from screen x 5, rows from screen y 3 (like the UI).
    app.table_layout = TableLayout {
      cols: (0..9).map(|c| (c, 5 + 10 * c as u16, 10)).collect(),
      rows: (0..20).map(|r| (r, 3 + r as u16)).collect(),
    };
    assert_eq!(app.book.col_at_x(0, 35), 3);
    assert_eq!(app.book.col_at_x(0, 0), 0);
    app.book.set_col_width(0, 1, Some(4));
    assert_eq!((app.book.col_at_x(0, 13), app.book.col_at_x(0, 14)), (1, 2));
    app.book.set_col_width(0, 1, None);
    // Click and drag-select.
    app.handle_mouse(K::Down(B::Left), 16, 4);
    assert_eq!((app.cursor, app.anchor), (addr("B2"), None));
    app.handle_mouse(K::Down(B::Left), 6, 3);
    app.handle_mouse(K::Drag(B::Left), 16, 5);
    app.handle_mouse(K::Up(B::Left), 16, 5);
    assert_eq!(app.selection(), (addr("A1"), addr("B3")));
    app.handle_mouse(K::ScrollDown, 0, 0);
    assert_eq!(app.cursor, addr("B6"));
    // A chart at D1, 30 x 5.
    let mut c = Chart::new(addr("A1"), addr("A3"), |_| CellKind::Number);
    c.anchor = addr("D1");
    c.width = 30;
    c.height = 5;
    app.book.sheets[0].charts = vec![c];
    app.cursor = addr("A9");
    // Grab it 5 columns and 1 row in, drop at screen (60, 6): left edge at x 50 = column F.
    app.handle_mouse(K::Down(B::Left), 40, 4);
    assert_eq!(app.mode, Mode::Chart { item: 0 });
    app.handle_mouse(K::Drag(B::Left), 60, 6);
    assert_eq!(app.book.sheets[0].charts[0].anchor, addr("F3"));
    app.handle_mouse(K::Up(B::Left), 60, 6);
    assert_eq!(
      app.mode,
      Mode::Navigate,
      "a drag from navigate mode ends there"
    );
    assert_eq!(app.cursor, addr("A9"), "cursor unchanged");
    press(&mut app, "ctrl+z");
    assert_eq!(
      app.book.sheets[0].charts[0].anchor,
      addr("D1"),
      "one undo step"
    );
    // Its bottom-right cell (x 30 + 29, row 5) resizes.
    app.handle_mouse(K::Down(B::Left), 64, 7);
    app.handle_mouse(K::Drag(B::Left), 74, 9);
    app.handle_mouse(K::Up(B::Left), 74, 9);
    let c = &app.book.sheets[0].charts[0];
    assert_eq!((c.anchor, c.width, c.height), (addr("D1"), 40, 7));
    // In chart mode a click beside the chart ends it and moves the cursor.
    press(&mut app, "ctrl+space p s");
    app.handle_mouse(K::Down(B::Left), 6, 20);
    assert_eq!((app.mode, app.cursor), (Mode::Navigate, addr("A18")));
    // Dialogs ignore the mouse.
    press(&mut app, "ctrl+space d s");
    app.handle_mouse(K::Down(B::Left), 16, 4);
    assert_eq!((app.mode, app.cursor), (Mode::Sort, addr("A18")));
  }

  #[test]
  fn chart_dialog_regusses_and_checks_the_range() {
    let mut app = app();
    fill(&mut app, "A", &["1", "2"]);
    app.cursor = addr("A1");
    press(&mut app, "ctrl+space p n");
    assert!(!app.chart_dialog.as_ref().unwrap().chart.header);
    // Data field: a range with a text header.
    app.book.set_cell(0, addr("B1"), "Name");
    app.book.set_cell(0, addr("B2"), "5");
    press(&mut app, "down backspace backspace");
    chars(&mut app, "B2");
    press(&mut app, "down");
    let d = app.chart_dialog.as_ref().unwrap();
    assert_eq!(d.range, "A1:B2");
    assert!(d.chart.header, "guessed again for the new range");
    press(&mut app, "up backspace backspace backspace backspace");
    chars(&mut app, "x");
    press(&mut app, "enter");
    assert_eq!(app.mode, Mode::ChartDialog, "invalid range refused");
    assert!(
      app
        .message
        .as_deref()
        .unwrap()
        .starts_with("Invalid data range")
    );
    press(&mut app, "esc");
    assert_eq!(app.mode, Mode::Navigate);
    assert!(app.book.sheets[0].charts.is_empty());
    // Nothing to chart on an empty cell.
    app.cursor = addr("F9");
    press(&mut app, "ctrl+space p n");
    assert_eq!(app.mode, Mode::Navigate);
  }

  #[test]
  fn sort_dialog_with_two_keys() {
    let mut app = app();
    fill(&mut app, "A", &["Team", "red", "blue", "red", "blue"]);
    fill(&mut app, "B", &["Points", "3", "5", "9", "1"]);
    press(&mut app, "ctrl+space d s");
    assert_eq!(app.mode, Mode::Sort);
    assert!(app.sort_dialog.as_ref().unwrap().header, "header guessed");
    // Key 1: column A ascending; key 2: column B descending.
    press(&mut app, "down down right right down right");
    let keys = app.sort_dialog.as_ref().unwrap().keys();
    assert_eq!(keys.len(), 2, "{keys:?}");
    press(&mut app, "enter");
    assert_eq!(app.mode, Mode::Navigate);
    assert_eq!(
      column(&app, "A", 1..=5),
      ["Team", "blue", "blue", "red", "red"]
    );
    assert_eq!(column(&app, "B", 2..=5), ["5", "1", "9", "3"]);
    // Esc changes nothing.
    press(&mut app, "ctrl+space d s esc");
    assert_eq!(app.mode, Mode::Navigate);
    assert_eq!(column(&app, "B", 2..=5), ["5", "1", "9", "3"]);
  }

  #[test]
  fn sort_selection_by_type_and_empty_last() {
    let mut app = app();
    fill(&mut app, "A", &["b", "10", "", "TRUE", "=1/0", "A", "2"]);
    app.book.set_format(
      0,
      addr("A2"),
      Format {
        bold: Some(true),
        ..Default::default()
      },
    );
    press(&mut app, "ctrl+home");
    for _ in 0..6 {
      press(&mut app, "shift+down");
    }
    press(&mut app, "ctrl+space d a");
    assert_eq!(
      column(&app, "A", 1..=7),
      ["2", "10", "A", "b", "TRUE", "=1/0", ""]
    );
    assert_eq!(
      app.book.format(0, addr("A2")).bold,
      Some(true),
      "format moves with 10"
    );
    press(&mut app, "ctrl+space d d");
    assert_eq!(
      column(&app, "A", 1..=7),
      ["=1/0", "TRUE", "b", "A", "10", "2", ""]
    );
  }

  #[test]
  fn copy_writes_system_clipboard() {
    let mut app = app();
    type_str(&mut app, "1234.5");
    app.book.set_format(
      0,
      addr("A1"),
      Format {
        decimals: Some(2),
        thousands: Some(true),
        ..Default::default()
      },
    );
    type_str(&mut app, "=A1*2");
    press(&mut app, "up up shift+down ctrl+c");
    assert_eq!(
      app.outbox,
      [clipboard::osc52("1,234.50\n2469\n")],
      "displayed values"
    );
    let mut off = App::new(Settings {
      system_clipboard: false,
      ..Settings::default()
    });
    press(&mut off, "ctrl+c");
    assert!(off.outbox.is_empty());
  }

  #[test]
  fn terminal_paste() {
    let numbers = NumberSettings::new(",", ".").unwrap();
    let mut app = App::new(Settings {
      numbers,
      ..Settings::default()
    });
    press(&mut app, "right");
    app.paste_text("Name\tPrice\r\nTea\t1.234,5\n'7\t=B2*2\n");
    assert_eq!(app.book.raw(0, addr("B1")), "Name");
    assert_eq!(
      app.book.raw(0, addr("C2")),
      "1234.5",
      "number with configured separators"
    );
    assert_eq!(app.book.raw(0, addr("B3")), "'7");
    assert_eq!(app.book.raw(0, addr("C3")), "=B2*2");
    assert_eq!(app.selection(), (addr("B1"), addr("C3")));
    press(&mut app, "ctrl+z");
    assert_eq!(app.book.raw(0, addr("B1")), "", "one undo step");
    // While editing, the text is typed.
    press(&mut app, "f2");
    app.paste_text("a\tb\n");
    assert_eq!(app.edit.as_string(), "a b");
  }

  #[test]
  fn cut_onto_overlapping_target() {
    let mut app = app();
    type_str(&mut app, "a");
    type_str(&mut app, "b");
    press(&mut app, "up up shift+down ctrl+x esc ctrl+v"); // cursor is on A2
    assert_eq!(app.book.raw(0, addr("A1")), "");
    assert_eq!(app.book.raw(0, addr("A2")), "a");
    assert_eq!(app.book.raw(0, addr("A3")), "b");
  }

  #[test]
  fn cut_moves_parts_of_ranges_and_rules() {
    let mut app = app();
    let bold = Format {
      bold: Some(true),
      ..Default::default()
    };
    app
      .book
      .set_ranges(0, vec![RangeFormat::new(addr("A1"), addr("A6"), bold)]);
    let rule = |lo, hi, kind, v: &str| {
      CondFormat::new(addr(lo), addr(hi), kind, [v.into(), String::new()], bold)
    };
    app.book.set_conditional(
      0,
      vec![
        rule("A1", "A6", RuleKind::OddRows, ""),
        rule("A1", "A6", RuleKind::Formula, "A1>B1"),
        rule("C1", "C9", RuleKind::NotBlank, ""),
      ],
    );
    // Cut A4:A6 and paste it at C2.
    app.cursor = addr("A4");
    press(&mut app, "shift+down shift+down ctrl+x esc");
    app.cursor = addr("C2");
    press(&mut app, "ctrl+v");
    let s = &app.book.sheets[0];
    let rects: Vec<String> = s
      .ranges
      .iter()
      .map(|r| format!("{}:{}", r.lo, r.hi))
      .collect();
    assert_eq!(rects, ["A1:A3", "C2:C4"]);
    let rules: Vec<String> = s
      .conditional
      .iter()
      .map(|c| format!("{}:{} {} {}", c.lo, c.hi, c.kind.name(), c.values[0]))
      .collect();
    assert_eq!(
      rules,
      [
        "C2:C4 even_rows ",
        "C2:C4 formula C2>B4",
        "A1:A3 odd_rows ",
        "A1:A3 formula A1>B1",
        "C1:C1 not_blank ",
        "C5:C9 not_blank ",
      ],
      "moved parts first, the pasted-over area left out"
    );
    press(&mut app, "ctrl+z");
    assert_eq!(app.book.sheets[0].conditional.len(), 3, "one undo step");
    assert_eq!(app.book.sheets[0].ranges.len(), 1);
  }

  fn rename_to(app: &mut App, name: &str) {
    press(app, "ctrl+space s r");
    assert_eq!(app.mode, Mode::Prompt(PromptKind::RenameSheet));
    for _ in 0..20 {
      press(app, "backspace");
    }
    type_str(app, name);
  }

  #[test]
  fn rename_sheet_updates_references() {
    let mut app = app();
    press(&mut app, "shift+f11"); // Sheet2
    type_str(&mut app, "42");
    press(&mut app, "ctrl+pageup");
    type_str(&mut app, "=Sheet2!A1+sheet2!A1");
    press(&mut app, "ctrl+pagedown");
    rename_to(&mut app, "My Data");
    assert_eq!(app.book.sheets[1].name, "My Data");
    assert_eq!(app.book.raw(0, addr("A1")), "='My Data'!A1+'My Data'!A1");
    assert_eq!(app.book.value(0, addr("A1")).display(), "84");
    rename_to(&mut app, "sheet1");
    assert!(app.message.as_deref().unwrap().contains("already exists"));
    assert_eq!(app.book.sheets[1].name, "My Data");
    press(&mut app, "ctrl+z");
    assert_eq!(app.book.sheets[1].name, "Sheet2", "one undo step");
    assert_eq!(app.book.raw(0, addr("A1")), "=Sheet2!A1+sheet2!A1");
    assert_eq!(app.book.value(0, addr("A1")).display(), "84");
  }

  #[test]
  fn delete_and_move_sheets() {
    let mut app = app();
    press(&mut app, "ctrl+space s d");
    assert!(app.message.as_deref().unwrap().contains("last sheet"));
    press(&mut app, "shift+f11");
    type_str(&mut app, "7");
    press(&mut app, "ctrl+space s b ctrl+pageup"); // "s b" is not bound; then go to Sheet1
    type_str(&mut app, "=Sheet2!A1*2");
    press(&mut app, "ctrl+pagedown ctrl+space s d");
    assert_eq!(app.book.sheets.len(), 1);
    assert_eq!(app.active_sheet, 0);
    assert_eq!(app.book.raw(0, addr("A1")), "=#REF!*2");
    assert_eq!(app.book.value(0, addr("A1")).display(), "#REF!");
    press(&mut app, "ctrl+z");
    assert_eq!(app.book.sheets.len(), 2);
    assert_eq!(app.book.sheets[1].name, "Sheet2");
    assert_eq!(app.active_sheet, 1, "undo returns to the restored sheet");
    assert_eq!(app.book.raw(0, addr("A1")), "=Sheet2!A1*2");
    assert_eq!(app.book.value(0, addr("A1")).display(), "14");
    press(&mut app, "ctrl+y");
    assert_eq!(app.book.sheets.len(), 1, "redo");
    press(&mut app, "ctrl+z");

    // Move: Sheet2 to the front and back.
    press(&mut app, "ctrl+shift+pageup");
    assert_eq!(app.book.sheets[0].name, "Sheet2");
    assert_eq!(app.active_sheet, 0);
    press(&mut app, "ctrl+shift+pageup");
    assert_eq!(app.book.sheets[0].name, "Sheet2", "not past the start");
    assert_eq!(
      app.book.value(1, addr("A1")).display(),
      "14",
      "references by id/name"
    );
    press(&mut app, "ctrl+z");
    assert_eq!(app.book.sheets[1].name, "Sheet2");
    assert_eq!(app.active_sheet, 1);
  }

  #[test]
  fn column_widths() {
    let mut app = app();
    press(&mut app, "shift+right ctrl+space c l ctrl+space c l");
    assert_eq!(
      (app.col_width(0), app.col_width(1), app.col_width(2)),
      (12, 12, 10)
    );
    press(&mut app, "ctrl+z");
    assert_eq!(app.col_width(1), 11, "each command is one undo step");
    press(&mut app, "esc ctrl+home");
    type_str(&mut app, "A rather long text");
    type_str(&mut app, "=1/3");
    press(&mut app, "up up ctrl+space c f");
    assert_eq!(app.col_width(0), 19, "text length + gap");
    press(&mut app, "right ctrl+space c f");
    assert_eq!(app.col_width(1), 10, "empty column back to default");
    assert!(!app.book.sheets[0].col_widths.contains_key(&1));
    for _ in 0..20 {
      press(&mut app, "ctrl+space c h");
    }
    assert_eq!(app.col_width(1), MIN_COL_WIDTH);
  }

  #[test]
  fn insert_and_delete_rows() {
    use crate::format::RangeFormat;
    let mut app = app();
    for v in ["1", "2", "3", "=SUM(A1:A3)", "=A2*10"] {
      type_str(&mut app, v);
    }
    let bold = Format {
      bold: Some(true),
      ..Default::default()
    };
    app.book.set_format(0, addr("A3"), bold);
    app.book.sheets[0]
      .ranges
      .push(RangeFormat::new(addr("A1"), addr("B3"), bold));
    press(&mut app, "shift+f11");
    type_str(&mut app, "=Sheet1!A2+Sheet1!A5");
    press(
      &mut app,
      "ctrl+pageup ctrl+home down shift+down ctrl+space + r",
    ); // before row 2, 2 rows
    assert_eq!(app.book.raw(0, addr("A2")), "");
    assert_eq!(app.book.raw(0, addr("A4")), "2");
    assert_eq!(app.book.raw(0, addr("A6")), "=SUM(A1:A5)", "range grows");
    assert_eq!(app.book.raw(0, addr("A7")), "=A4*10");
    assert_eq!(app.book.value(0, addr("A6")).display(), "6");
    assert_eq!(
      app.book.format(0, addr("A5")).bold,
      Some(true),
      "format moves"
    );
    let r = &app.book.sheets[0].ranges[0];
    assert_eq!((r.lo, r.hi), (addr("A1"), addr("B5")));
    assert_eq!(
      app.book.raw(1, addr("A1")),
      "=Sheet1!A4+Sheet1!A7",
      "other sheets"
    );

    // Delete rows 3..4: the inserted empty row 3 and row 4 holding 2.
    press(
      &mut app,
      "esc ctrl+home down down shift+down ctrl+space - r",
    );
    assert_eq!(app.book.raw(0, addr("A3")), "3");
    assert_eq!(app.book.raw(0, addr("A4")), "=SUM(A1:A3)");
    assert_eq!(
      app.book.raw(0, addr("A5")),
      "=#REF!*10",
      "deleted reference"
    );
    assert_eq!(app.book.raw(1, addr("A1")), "=#REF!+Sheet1!A5");
    press(&mut app, "ctrl+z ctrl+z");
    assert_eq!(
      app.book.raw(0, addr("A4")),
      "=SUM(A1:A3)",
      "undo restores everything"
    );
    assert_eq!(app.book.raw(0, addr("A5")), "=A2*10");
    assert_eq!(app.book.raw(1, addr("A1")), "=Sheet1!A2+Sheet1!A5");
    assert_eq!(app.book.format(0, addr("A3")).bold, Some(true));
    let r = &app.book.sheets[0].ranges[0];
    assert_eq!((r.lo, r.hi), (addr("A1"), addr("B3")));
  }

  #[test]
  fn insert_and_delete_columns() {
    let mut app = app();
    type_str(&mut app, "5");
    press(&mut app, "up right");
    type_str(&mut app, "=A1+$A$1");
    app.book.set_col_width(0, 1, Some(20));
    press(&mut app, "ctrl+home ctrl+space + c");
    assert_eq!(app.book.raw(0, addr("B1")), "5");
    assert_eq!(
      app.book.raw(0, addr("C1")),
      "=B1+$B$1",
      "absolute references move too"
    );
    assert_eq!(app.book.col_width(0, 2), 20, "width moves with the column");
    press(&mut app, "ctrl+space - c");
    assert_eq!(app.book.raw(0, addr("B1")), "=A1+$A$1");
    assert_eq!(app.book.col_width(0, 1), 20);
    press(&mut app, "ctrl+space - c");
    assert_eq!(app.book.raw(0, addr("A1")), "=#REF!+#REF!");
  }

  #[test]
  fn range_manager() {
    let mut app = app();
    let f = |b| Format {
      bold: Some(b),
      ..Default::default()
    };
    let ranges = vec![
      RangeFormat::new(addr("A1"), addr("B2"), f(true)),
      RangeFormat::new(addr("A1"), addr("A1"), f(false)),
    ];
    app.book.sheets[0].ranges = ranges.clone();
    press(&mut app, "ctrl+space r");
    assert_eq!(app.mode, Mode::Ranges { item: 0 });
    assert_eq!(
      app.book.effective_format(0, addr("A1")).bold,
      Some(false),
      "later wins"
    );
    press(&mut app, "shift+down");
    assert_eq!(app.mode, Mode::Ranges { item: 1 });
    assert_eq!(
      app.book.effective_format(0, addr("A1")).bold,
      Some(true),
      "moved"
    );
    // Edit opens the dialog for this range and returns to the manager.
    press(&mut app, "enter");
    assert_eq!(app.mode, Mode::Dialog);
    chars(&mut app, "i ");
    press(&mut app, "enter");
    assert_eq!(app.mode, Mode::Ranges { item: 1 });
    assert_eq!(app.book.sheets[0].ranges[1].format.italic, Some(true));
    press(&mut app, "up delete");
    assert_eq!(app.book.sheets[0].ranges.len(), 1);
    press(&mut app, "esc ctrl+z ctrl+z ctrl+z");
    assert_eq!(app.book.sheets[0].ranges, ranges, "every change undoable");
  }

  #[test]
  fn undo_redo_via_keys_restores_cursor() {
    let mut app = app();
    type_str(&mut app, "1");
    type_str(&mut app, "=A1+1");
    assert_eq!(app.cursor, CellAddr::new(0, 2));
    press(&mut app, "ctrl+z");
    assert_eq!(app.cursor, CellAddr::new(0, 1));
    assert_eq!(app.current_raw(), "");
    press(&mut app, "ctrl+y");
    assert_eq!(app.current_raw(), "=A1+1");
  }

  #[test]
  fn editing_keys() {
    let mut app = app();
    type_str(&mut app, "hello");
    press(&mut app, "up f2 home delete ctrl+right backspace esc");
    assert_eq!(app.current_raw(), "hello", "esc cancels");
    press(&mut app, "f2 home delete end backspace enter");
    assert_eq!(app.book.raw(0, CellAddr::new(0, 0)), "ell");
  }

  #[test]
  fn quit_needs_confirmation_when_modified() {
    let mut app = app();
    press(&mut app, "ctrl+q");
    assert!(app.quit);

    let mut app = self::app();
    type_str(&mut app, "x");
    press(&mut app, "ctrl+q");
    assert!(!app.quit);
    assert!(app.message.as_deref().unwrap().contains("Ctrl+Q"));
    press(&mut app, "down ctrl+q");
    assert!(!app.quit, "confirmation must be the very next key");
    press(&mut app, "ctrl+q");
    assert!(app.quit);
  }

  #[test]
  fn sheets_keep_their_own_cursor() {
    let mut app = app();
    press(&mut app, "down shift+f11");
    assert_eq!((app.active_sheet, app.cursor), (1, CellAddr::new(0, 0)));
    assert_eq!(app.book.sheets[1].name, "Sheet2");
    press(&mut app, "ctrl+pageup");
    assert_eq!((app.active_sheet, app.cursor), (0, CellAddr::new(0, 1)));
    press(&mut app, "ctrl+pageup");
    assert_eq!(app.active_sheet, 1, "wraps around");
    // Undo removes the added sheet.
    press(&mut app, "ctrl+z");
    assert_eq!((app.active_sheet, app.book.sheets.len()), (0, 1));
  }

  #[test]
  fn key_sequences_and_timeout() {
    let nav: BTreeMap<_, _> = [
      ("ctrl+g g".to_string(), Some("goto_first_cell".to_string())),
      ("ctrl+g".to_string(), Some("goto_row_start".to_string())),
    ]
    .into();
    let cfg = KeymapConfig {
      navigate: nav,
      ..Default::default()
    };
    let (keymap, w) = Keymap::new(&cfg, crate::keymap::DEFAULT_LEADER);
    assert!(w.is_empty());
    let mut app = App::new(Settings {
      keymap,
      ..Settings::default()
    });

    press(&mut app, "down right ctrl+g");
    assert!(
      app
        .pending_help()
        .unwrap()
        .starts_with("Ctrl+G … g first cell")
    );
    assert!(app.timeout().is_some());
    press(&mut app, "g");
    assert_eq!(
      app.cursor,
      CellAddr::new(0, 0),
      "sequence ran, 'g' did not start editing"
    );
    assert_eq!(app.mode, Mode::Navigate);

    press(&mut app, "down right ctrl+g");
    app.on_timeout();
    assert_eq!(
      app.cursor,
      CellAddr::new(0, 1),
      "prefix's own binding runs on timeout"
    );

    press(&mut app, "ctrl+g x");
    assert!(app.message.as_deref().unwrap().contains("not bound"));
    assert_eq!(app.mode, Mode::Navigate);
  }

  #[test]
  fn help_window() {
    let mut app = app();
    chars(&mut app, ":");
    type_str(&mut app, "help vlokup");
    assert_eq!(app.mode, Mode::Help);
    let title = |app: &App| {
      let v = app.help_view.as_ref().unwrap();
      v.topic().map(|t| t.title.clone()).unwrap_or_default()
    };
    assert_eq!(title(&app), "VLOOKUP");
    for w in [40, 80, 140] {
      let lines = crate::ui::tests_screen(&mut app, w, 24).join("\n");
      assert!(
        lines.contains("vlokup") && lines.contains("VLOOKUP("),
        "{lines}"
      );
    }
    // Typing searches on; down selects the next match.
    for _ in 0..6 {
      press(&mut app, "backspace");
    }
    chars(&mut app, "sort");
    assert_eq!(title(&app), "SORT");
    press(&mut app, "down");
    assert_ne!(title(&app), "SORT");
    press(&mut app, "up up");
    assert_eq!(title(&app), "SORT");
    // Reading: the keys scroll, not beyond the end.
    press(&mut app, "enter");
    crate::ui::tests_screen(&mut app, 80, 12);
    press(&mut app, "down");
    assert_eq!(app.help_view.as_ref().unwrap().scroll, 1);
    for _ in 0..20 {
      press(&mut app, "pagedown");
    }
    let v = app.help_view.as_ref().unwrap();
    assert!(v.reading && v.scroll == v.lines - v.page);
    press(&mut app, "esc");
    assert_eq!(app.mode, Mode::Help);
    chars(&mut app, "xqzj");
    let lines = crate::ui::tests_screen(&mut app, 80, 24).join("\n");
    assert!(lines.contains("Nothing found"), "{lines}");
    press(&mut app, "enter esc");
    assert_eq!(app.mode, Mode::Navigate);
    press(&mut app, "f1");
    assert_eq!(app.mode, Mode::Help);
    // Tiny windows do not crash.
    for (w, h) in [(5, 5), (12, 6), (30, 8)] {
      crate::ui::tests_screen(&mut app, w, h);
    }
  }

  #[test]
  fn colon_opens_the_command_line() {
    let mut app = app();
    chars(&mut app, ":");
    assert_eq!(app.mode, Mode::Prompt(PromptKind::Command));
    // Ordinary text in the prompt, in edit mode and inside an entry.
    type_str(&mut app, "go_to B2:C3");
    assert_eq!(app.selection(), (addr("B2"), addr("C3")));
    press(&mut app, "esc enter");
    type_str(&mut app, ":a:b");
    assert_eq!(app.book.raw(0, addr("B2")), ":a:b");
    type_str(&mut app, "14:30");
    assert_eq!(app.book.raw(0, addr("B3")), "14:30");
    // Unbound it types text; other characters and sequences cannot be bound.
    let mut user = KeymapConfig::default();
    user.navigate.insert(":".into(), None);
    let (map, warnings) = crate::keymap::Keymap::new(&user, crate::keymap::DEFAULT_LEADER);
    assert!(warnings.is_empty(), "{warnings:?}");
    app.keymap = map;
    type_str(&mut app, ":x");
    assert_eq!(app.book.raw(0, addr("B4")), ":x");
    for (key, edit) in [("; ", false), (": q", false), (":", true)] {
      let mut user = KeymapConfig::default();
      let map = if edit {
        &mut user.edit
      } else {
        &mut user.navigate
      };
      let action = if edit { "cancel" } else { "quit" };
      map.insert(key.into(), Some(action.into()));
      let (_, warnings) = crate::keymap::Keymap::new(&user, crate::keymap::DEFAULT_LEADER);
      assert_eq!(warnings.len(), 1, "{key}");
    }
  }

  #[test]
  fn save_as_asks_before_replacing_a_file() {
    let dir = std::env::temp_dir().join(format!("calcrs-save-as-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = |n: &str| dir.join(format!("{n}.sheet.yaml"));
    let command = |app: &mut App, name: &str, n: &str| {
      app.run_command(&format!("{name} {}", file(n).display()));
    };
    let read = |n: &str| std::fs::read_to_string(file(n)).unwrap();
    for n in ["a", "b", "c"] {
      std::fs::write(file(n), "old").unwrap();
    }
    let asking = Mode::Prompt(PromptKind::SaveAs { overwrite: true });
    let mut app = app();
    type_str(&mut app, "1");
    // Refused with Esc: nothing changes, and the next time it asks again.
    for _ in 0..2 {
      command(&mut app, "save_as", "a");
      assert_eq!(app.mode, asking);
      press(&mut app, "esc");
      assert_eq!((read("a").as_str(), &app.path), ("old", &None));
    }
    // Another existing name typed at the question: asked about that one.
    command(&mut app, "save_as", "a");
    app.prompt.start(&file("b").display().to_string());
    press(&mut app, "enter");
    assert_eq!((app.mode, read("b").as_str()), (asking, "old"));
    press(&mut app, "enter");
    assert_eq!(app.mode, Mode::Navigate);
    assert!(read("b").contains("format_version"));
    assert_eq!((read("a").as_str(), &app.path), ("old", &Some(file("b"))));
    // Its own file, a new one and `save_as!`: no question.
    for (name, n) in [("save_as", "b"), ("save_as", "new"), ("save_as!", "c")] {
      command(&mut app, name, n);
      assert_eq!(app.mode, Mode::Navigate, "{name} {n}");
      assert!(read(n).contains("format_version"));
    }
    std::fs::remove_dir_all(&dir).unwrap();
  }

  #[test]
  fn prompt_save_as_and_open() {
    let dir = std::env::temp_dir().join(format!("calcrs-app-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let base = dir.join("book");
    let mut app = app();
    type_str(&mut app, "42");
    press(&mut app, "ctrl+s");
    assert_eq!(
      app.mode,
      Mode::Prompt(PromptKind::SaveAs { overwrite: false })
    );
    type_str(&mut app, &base.display().to_string());
    assert!(!app.is_modified(), "{:?}", app.message);
    assert!(dir.join("book.sheet.yaml").exists());

    let mut other = self::app();
    press(&mut other, "ctrl+o");
    type_str(
      &mut other,
      &dir.join("book.sheet.yaml").display().to_string(),
    );
    assert_eq!(other.book.raw(0, CellAddr::new(0, 0)), "42");
    std::fs::remove_dir_all(&dir).unwrap();
  }

  #[test]
  fn menu_navigation_and_selection() {
    let mut app = app();
    press(&mut app, "alt+e");
    assert_eq!(app.mode, Mode::Menu { menu: 1, item: 0 });
    press(&mut app, "left");
    assert_eq!(app.mode, Mode::Menu { menu: 0, item: 0 }, "File");
    press(&mut app, "left");
    assert_eq!(app.mode, Mode::Menu { menu: 4, item: 0 }, "wraps to Data");
    press(&mut app, "esc");
    assert_eq!(app.mode, Mode::Navigate);

    // Sheet menu, select "Next sheet"... first add one via accelerator.
    press(&mut app, "alt+s");
    app.handle_key(Chord::parse("n").unwrap());
    assert_eq!(
      (app.mode, app.book.sheets.len(), app.active_sheet),
      (Mode::Navigate, 2, 1)
    );
    press(&mut app, "f10 right right");
    app.handle_key(Chord::parse("x").unwrap());
    assert_eq!(app.active_sheet, 0, "Sheet > Next sheet wraps");
  }

  #[test]
  fn menu_typing_does_not_edit() {
    let mut app = app();
    press(&mut app, "f10");
    app.handle_key(Chord::parse("z").unwrap());
    assert!(matches!(app.mode, Mode::Menu { .. }));
    assert_eq!(app.current_raw(), "");
  }

  #[test]
  fn formatting_toggles_undo_and_survives_clear() {
    let mut app = app();
    type_str(&mut app, "x");
    press(&mut app, "up ctrl+b ctrl+space i");
    let f = app.book.format(0, app.cursor);
    assert_eq!(
      (f.bold, f.italic, f.underline),
      (Some(true), Some(true), None)
    );
    press(&mut app, "ctrl+b");
    assert_eq!(app.book.format(0, app.cursor).bold, None, "toggles off");
    press(&mut app, "ctrl+z");
    assert_eq!(app.book.format(0, app.cursor).bold, Some(true), "undo");
    press(&mut app, "delete");
    assert_eq!(app.current_raw(), "");
    assert_eq!(
      app.book.format(0, app.cursor).bold,
      Some(true),
      "clearing content keeps format"
    );
    // Format menu: Underline via accelerator, then Clear formatting.
    press(&mut app, "alt+o");
    app.handle_key(Chord::parse("u").unwrap());
    assert_eq!(app.book.format(0, app.cursor).underline, Some(true));
    press(&mut app, "alt+o");
    app.handle_key(Chord::parse("c").unwrap());
    assert!(app.book.format(0, app.cursor).is_empty());
  }

  #[test]
  fn leader_shows_help_and_runs_groups() {
    let mut app = app();
    press(&mut app, "ctrl+space");
    let help = app.pending_help().unwrap();
    assert!(help.starts_with("Ctrl+Space … "), "{help}");
    assert!(help.contains("b bold") && help.contains("s …"), "{help}");
    press(&mut app, "s");
    assert!(app.pending_help().unwrap().contains("n new sheet"));
    press(&mut app, "n");
    assert_eq!(app.book.sheets.len(), 2);
    assert!(app.pending_help().is_none());
    // A plain letter after the leader does not start editing.
    press(&mut app, "ctrl+space z");
    assert_eq!(app.mode, Mode::Navigate);
  }

  #[test]
  fn range_selection_format_and_clear() {
    let mut app = app();
    for s in ["1", "2", "3"] {
      type_str(&mut app, s);
    }
    press(&mut app, "ctrl+home shift+down shift+down shift+right");
    assert_eq!(app.selection(), (CellAddr::new(0, 0), CellAddr::new(1, 2)));
    assert!(app.has_range());
    press(&mut app, "ctrl+b");
    for r in 0..3 {
      for c in 0..2 {
        assert_eq!(
          app.book.format(0, CellAddr::new(c, r)).bold,
          Some(true),
          "{c},{r}"
        );
      }
    }
    press(&mut app, "ctrl+b");
    assert!(
      app.book.sheets[0].formats.is_empty(),
      "toggle follows the cursor cell"
    );
    press(&mut app, "ctrl+z");
    assert_eq!(
      app.book.sheets[0].formats.len(),
      6,
      "one undo step for the range"
    );

    press(&mut app, "delete");
    assert!(app.book.sheets[0].cells.is_empty());
    press(&mut app, "ctrl+z");
    assert_eq!(app.book.sheets[0].cells.len(), 3, "clear is one undo step");

    press(&mut app, "esc");
    assert!(!app.has_range());
    press(&mut app, "shift+right right");
    assert!(!app.has_range(), "plain move clears the selection");
  }

  #[test]
  fn toggle_overrides_inherited_format() {
    use crate::format::RangeFormat;
    let mut app = app();
    let bold = Format {
      bold: Some(true),
      ..Default::default()
    };
    let range = RangeFormat::new(CellAddr::new(0, 0), CellAddr::new(2, 2), bold);
    app.book.sheets[0].ranges.push(range);
    press(&mut app, "ctrl+b");
    assert_eq!(
      app.book.format(0, app.cursor).bold,
      Some(false),
      "switches inherited bold off"
    );
    press(&mut app, "ctrl+b");
    assert!(
      app.book.format(0, app.cursor).is_empty(),
      "back to inherited"
    );
  }

  #[test]
  fn typed_numbers_use_configured_separators() {
    let numbers = NumberSettings::new(",", ".").unwrap();
    let mut app = App::new(Settings {
      numbers,
      ..Settings::default()
    });
    type_str(&mut app, "1.234,5");
    assert_eq!(app.book.raw(0, CellAddr::new(0, 0)), "1234.5");
    press(&mut app, "up");
    assert_eq!(app.current_display_raw(), "1234,5");
    press(&mut app, "f2 enter");
    assert_eq!(
      app.book.raw(0, CellAddr::new(0, 0)),
      "1234.5",
      "edit round trip"
    );
    type_str(&mut app, "=A1*1.5");
    assert_eq!(app.book.value(0, CellAddr::new(0, 1)).display(), "1851.75");
  }

  #[test]
  fn typed_currency_and_local_dates() {
    let numbers = NumberSettings::new(",", ".")
      .unwrap()
      .with_currency_and_date(" kr", "after", "dd.mm.yyyy")
      .unwrap();
    let mut app = App::new(Settings {
      numbers,
      ..Settings::default()
    });
    let at = |r| CellAddr::new(0, r);
    type_str(&mut app, "1.234,5 kr");
    type_str(&mut app, "09.12.2026");
    type_str(&mut app, "=A1*2");
    assert_eq!(app.book.raw(0, at(0)), "1234.5");
    assert_eq!(app.book.raw(0, at(1)), "2026-12-09", "stored as ISO");
    let shown = |app: &App, r| {
      let f = app.book.effective_format(0, at(r));
      display_value(app.book.value(0, at(r)), &f, &app.numbers)
    };
    assert_eq!(shown(&app, 0), "1.234,50 kr");
    assert_eq!(shown(&app, 1), "09.12.2026");
    assert_eq!(shown(&app, 2), "2.469,00 kr", "money times a number");
    app.cursor = at(1);
    assert_eq!(app.current_display_raw(), "09.12.2026");
    press(&mut app, "f2 enter");
    assert_eq!(app.book.raw(0, at(1)), "2026-12-09", "edit round trip");
  }

  #[test]
  fn typed_dates_and_percents_get_a_number_format() {
    let mut app = app();
    let at = |r| CellAddr::new(0, r);
    type_str(&mut app, "2026-12-09");
    type_str(&mut app, "12.5%");
    type_str(&mut app, "6:30");
    type_str(&mut app, "=A1+1");
    let shown = |app: &App, r| {
      let f = app.book.effective_format(0, at(r));
      display_value(app.book.value(0, at(r)), &f, &app.numbers)
    };
    assert_eq!(shown(&app, 0), "2026-12-09");
    assert_eq!(app.book.col_width(0, 0), 11, "widened for the date");
    assert_eq!(shown(&app, 1), "12.5%");
    assert_eq!(shown(&app, 2), "06:30:00");
    assert_eq!(
      shown(&app, 3),
      "2026-12-10",
      "formula inherits the date format"
    );
    // One undo step removes content and format together.
    press(&mut app, "ctrl+z ctrl+z ctrl+z ctrl+z");
    assert_eq!(app.book.format(0, at(0)), Format::default());
    assert_eq!(app.book.col_width(0, 0), 10, "width undone too");
    // An explicit number format is kept.
    let general = Format {
      number: Some(NumberKind::General),
      ..Default::default()
    };
    app.book.set_format(0, at(5), general);
    app.cursor = at(5);
    type_str(&mut app, "2026-01-01");
    assert_eq!(app.book.format(0, at(5)), general);
  }

  #[test]
  fn new_file_confirms_unsaved_changes() {
    let mut app = app();
    type_str(&mut app, "x");
    press(&mut app, "ctrl+n");
    assert_eq!(app.book.raw(0, CellAddr::new(0, 0)), "x");
    press(&mut app, "ctrl+n");
    assert_eq!(app.book.raw(0, CellAddr::new(0, 0)), "");
    assert!(!app.is_modified());
  }

  #[test]
  fn path_expansion() {
    assert_eq!(
      expand_path("a/budget"),
      PathBuf::from("a/budget.sheet.yaml")
    );
    assert_eq!(expand_path("x.yaml"), PathBuf::from("x.yaml"));
  }
}
