//! Configurable key bindings: per mode, a key or key sequence maps to a named action.

use std::collections::{BTreeMap, HashMap};
use std::fmt;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// One key press with modifiers, normalized (see `from_event`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Chord {
  pub code: KeyCode,
  pub mods: KeyModifiers,
}

impl Chord {
  pub fn new(code: KeyCode, mods: KeyModifiers) -> Self {
    Self { code, mods }.normalized()
  }

  pub fn from_event(k: KeyEvent) -> Self {
    Self::new(k.code, k.modifiers)
  }

  /// Shift is part of the character for `Char` keys (`A` vs `a`) and implied by `BackTab`.
  fn normalized(mut self) -> Self {
    self.mods &= KeyModifiers::CONTROL | KeyModifiers::ALT | KeyModifiers::SHIFT;
    match self.code {
      KeyCode::Char(c) if self.mods.contains(KeyModifiers::SHIFT) && c.is_ascii_lowercase() => {
        self.code = KeyCode::Char(c.to_ascii_uppercase());
        self.mods.remove(KeyModifiers::SHIFT);
      }
      KeyCode::Char(_) | KeyCode::BackTab => self.mods.remove(KeyModifiers::SHIFT),
      _ => {}
    }
    self
  }

  /// A key that types text (no Ctrl/Alt).
  pub fn is_printable(&self) -> bool {
    matches!(self.code, KeyCode::Char(_))
      && !self
        .mods
        .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
  }

  pub fn char(&self) -> Option<char> {
    match self.code {
      KeyCode::Char(c) if self.is_printable() => Some(c),
      _ => None,
    }
  }

  /// Parse `ctrl+z`, `shift+f11`, `pagedown`, `a`, `space`, `ctrl++`.
  pub fn parse(s: &str) -> Result<Self, String> {
    let (mods_part, key) = if s == "+" {
      ("", "+")
    } else if let Some(m) = s.strip_suffix("++") {
      (m, "+")
    } else {
      match s.rsplit_once('+') {
        Some((m, k)) => (m, k),
        None => ("", s),
      }
    };
    let mut mods = KeyModifiers::NONE;
    for m in mods_part.split('+').filter(|m| !m.is_empty()) {
      mods |= match m.to_ascii_lowercase().as_str() {
        "ctrl" | "control" => KeyModifiers::CONTROL,
        "alt" => KeyModifiers::ALT,
        "shift" => KeyModifiers::SHIFT,
        _ => return Err(format!("unknown modifier '{m}' in '{s}'")),
      };
    }
    let lower = key.to_ascii_lowercase();
    let code = match lower.as_str() {
      "enter" | "return" => KeyCode::Enter,
      "esc" | "escape" => KeyCode::Esc,
      "tab" => KeyCode::Tab,
      "backtab" => KeyCode::BackTab,
      "backspace" => KeyCode::Backspace,
      "delete" | "del" => KeyCode::Delete,
      "insert" | "ins" => KeyCode::Insert,
      "home" => KeyCode::Home,
      "end" => KeyCode::End,
      "pageup" => KeyCode::PageUp,
      "pagedown" => KeyCode::PageDown,
      "up" => KeyCode::Up,
      "down" => KeyCode::Down,
      "left" => KeyCode::Left,
      "right" => KeyCode::Right,
      "space" => KeyCode::Char(' '),
      f if f.len() > 1 && f.starts_with('f') && f[1..].parse::<u8>().is_ok() => {
        KeyCode::F(f[1..].parse().expect("checked"))
      }
      _ => {
        let mut chars = key.chars();
        match (chars.next(), chars.next()) {
          // Letters with Ctrl/Alt are case-insensitive in terminals; store lower case.
          (Some(c), None) if mods.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) => {
            KeyCode::Char(c.to_ascii_lowercase())
          }
          (Some(c), None) => KeyCode::Char(c),
          _ => return Err(format!("unknown key '{key}' in '{s}'")),
        }
      }
    };
    Ok(Self::new(code, mods))
  }
}

impl fmt::Display for Chord {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    for (m, name) in [
      (KeyModifiers::CONTROL, "Ctrl+"),
      (KeyModifiers::ALT, "Alt+"),
      (KeyModifiers::SHIFT, "Shift+"),
    ] {
      if self.mods.contains(m) {
        f.write_str(name)?;
      }
    }
    match self.code {
      KeyCode::Char(' ') => f.write_str("Space"),
      KeyCode::Char(c) if self.mods.is_empty() => write!(f, "{c}"),
      KeyCode::Char(c) => write!(f, "{}", c.to_ascii_uppercase()),
      KeyCode::F(n) => write!(f, "F{n}"),
      other => write!(f, "{other:?}"),
    }
  }
}

/// Default leader key. It must not be a plain character (those type text).
pub const DEFAULT_LEADER: &str = "ctrl+space";

/// Placeholder for the leader key in bindings, like vim's `<Leader>`.
pub const LEADER_TOKEN: &str = "<leader>";

/// Parse a key sequence like `ctrl+g g` (no `<leader>` allowed).
#[cfg(test)]
pub fn parse_sequence(s: &str) -> Result<Vec<Chord>, String> {
  parse_sequence_with(s, None)
}

/// Parse a key sequence; `<leader>` (case-insensitive) stands for `leader`.
pub fn parse_sequence_with(s: &str, leader: Option<Chord>) -> Result<Vec<Chord>, String> {
  let seq = s
    .split_whitespace()
    .map(|k| match leader {
      Some(l) if k.eq_ignore_ascii_case(LEADER_TOKEN) => Ok(l),
      None if k.eq_ignore_ascii_case(LEADER_TOKEN) => Err("<leader> is not available here".into()),
      _ => Chord::parse(k),
    })
    .collect::<Result<Vec<_>, _>>()?;
  if seq.is_empty() {
    return Err("empty key".into());
  }
  Ok(seq)
}

pub fn sequence_to_string(seq: &[Chord]) -> String {
  seq
    .iter()
    .map(|c| c.to_string())
    .collect::<Vec<_>>()
    .join(" ")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyMode {
  Navigate,
  /// Used for the edit line and for prompts.
  Edit,
  /// An open menu.
  Menu,
  /// Format dialog and range manager.
  Dialog,
  /// A selected chart (move, resize).
  Chart,
}

impl KeyMode {
  pub const ALL: [KeyMode; 5] = [
    KeyMode::Navigate,
    KeyMode::Edit,
    KeyMode::Menu,
    KeyMode::Dialog,
    KeyMode::Chart,
  ];

  pub fn name(self) -> &'static str {
    match self {
      KeyMode::Navigate => "navigate",
      KeyMode::Edit => "edit",
      KeyMode::Menu => "menu",
      KeyMode::Dialog => "dialog",
      KeyMode::Chart => "chart",
    }
  }

  /// Default bindings: (key, action name).
  pub fn defaults(self) -> &'static [(&'static str, &'static str)] {
    match self {
      KeyMode::Navigate => DEFAULT_NAVIGATE,
      KeyMode::Edit => DEFAULT_EDIT,
      KeyMode::Menu => DEFAULT_MENU,
      KeyMode::Dialog => DEFAULT_DIALOG,
      KeyMode::Chart => DEFAULT_CHART,
    }
  }
}

/// User key bindings from `config.yaml`, per mode: key or key sequence -> action name
/// (`null` or `none` removes a binding).
#[derive(Debug, Clone, Default, PartialEq, serde::Deserialize)]
#[serde(default)]
pub struct KeymapConfig {
  pub navigate: BTreeMap<String, Option<String>>,
  pub edit: BTreeMap<String, Option<String>>,
  pub menu: BTreeMap<String, Option<String>>,
  pub dialog: BTreeMap<String, Option<String>>,
  pub chart: BTreeMap<String, Option<String>>,
}

impl KeymapConfig {
  fn get(&self, mode: KeyMode) -> &BTreeMap<String, Option<String>> {
    match mode {
      KeyMode::Navigate => &self.navigate,
      KeyMode::Edit => &self.edit,
      KeyMode::Menu => &self.menu,
      KeyMode::Dialog => &self.dialog,
      KeyMode::Chart => &self.chart,
    }
  }
}

macro_rules! actions {
  ($( $mode:ident { $( $variant:ident = $name:literal ),* $(,)? } )*) => {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Action { $( $( $variant, )* )* }

    const ACTIONS: &[(&str, Action, KeyMode)] = &[
      $( $( ($name, Action::$variant, KeyMode::$mode), )* )*
    ];
  };
}

actions! {
  Navigate {
    Quit = "quit",
    NewFile = "new_file",
    Save = "save",
    SaveAs = "save_as",
    Open = "open",
    Undo = "undo",
    Redo = "redo",
    NewSheet = "new_sheet",
    RenameSheet = "rename_sheet",
    DeleteSheet = "delete_sheet",
    MoveSheetLeft = "move_sheet_left",
    MoveSheetRight = "move_sheet_right",
    Command = "command",
    ConditionalFormats = "conditional_formats",
    NewConditionalRule = "new_conditional_rule",
    ExportCsv = "export_csv",
    Settings = "settings",
    Help = "help",
    GoTo = "go_to",
    Find = "find",
    FindNext = "find_next",
    FindPrev = "find_previous",
    FillDown = "fill_down",
    FillRight = "fill_right",
    FillSeriesDown = "fill_series_down",
    FillSeriesRight = "fill_series_right",
    FreezePanes = "freeze_panes",
    FreezeTopRow = "freeze_top_row",
    FreezeFirstColumn = "freeze_first_column",
    NextSheet = "next_sheet",
    PrevSheet = "prev_sheet",
    MoveLeft = "move_left",
    MoveRight = "move_right",
    MoveUp = "move_up",
    MoveDown = "move_down",
    SelectLeft = "select_left",
    SelectRight = "select_right",
    SelectUp = "select_up",
    SelectDown = "select_down",
    ClearSelection = "clear_selection",
    PageUp = "page_up",
    PageDown = "page_down",
    RowStart = "goto_row_start",
    FirstCell = "goto_first_cell",
    EditCell = "edit_cell",
    ClearCell = "clear_cell",
    Copy = "copy",
    Cut = "cut",
    Paste = "paste",
    PasteContent = "paste_content",
    PasteFormat = "paste_format",
    ToggleBold = "toggle_bold",
    ToggleItalic = "toggle_italic",
    ToggleUnderline = "toggle_underline",
    ClearFormat = "clear_format",
    FormatDialog = "format_dialog",
    SortAscending = "sort_ascending",
    SortDescending = "sort_descending",
    SortDialog = "sort_dialog",
    InsertRows = "insert_rows",
    InsertCols = "insert_columns",
    DeleteRows = "delete_rows",
    DeleteCols = "delete_columns",
    WidenColumn = "widen_column",
    NarrowColumn = "narrow_column",
    FitColumn = "fit_column",
    RangeManager = "range_manager",
    OpenMenu = "menu",
    MenuFile = "menu_file",
    MenuEdit = "menu_edit",
    MenuSheet = "menu_sheet",
    MenuFormat = "menu_format",
    MenuData = "menu_data",
    NewChart = "new_chart",
    SelectChart = "select_chart",
    EditChart = "edit_chart",
    DeleteChart = "delete_chart",
    CopyChart = "copy_chart",
    PasteChart = "paste_chart",
    DuplicateChart = "duplicate_chart",
    ExportChart = "export_chart",
    ExportData = "export",
    ImportData = "import",
    Replace = "replace",
    PrintPdf = "print_pdf",
    ContextMenu = "context_menu",
    RemoveDuplicates = "remove_duplicates",
    CalcOptions = "calculation_options",
    FormatTable = "format_table",
    GoalSeek = "goal_seek",
    FormatPainter = "format_painter",
    Subtotals = "subtotals",
    RemoveSubtotals = "remove_subtotals",
    RecoverAutosave = "recover_autosave",
    SplitPanes = "split_panes",
    NextPane = "next_pane",
    PrevPane = "prev_pane",
    GroupRows = "group_rows",
    GroupCols = "group_columns",
    UngroupRows = "ungroup_rows",
    UngroupCols = "ungroup_columns",
    CollapseGroup = "collapse_group",
    ExpandGroup = "expand_group",
    Solver = "solver",
    RemoveTable = "convert_to_range",
    RefreshLinks = "refresh_links",
    MergeCells = "merge_cells",
    MergeCenter = "merge_center",
    Unmerge = "unmerge_cells",
    TextToColumns = "text_to_columns",
    NewPivot = "new_pivot",
    EditPivot = "edit_pivot",
    RefreshPivots = "refresh_pivots",
    DeletePivot = "delete_pivot",
    ToggleWrap = "toggle_wrap",
    RowTaller = "row_taller",
    RowShorter = "row_shorter",
    RowAuto = "row_auto",
    BorderOutline = "border_outline",
    BorderAll = "border_all",
    BorderBottom = "border_bottom",
    BorderTop = "border_top",
    BorderLeft = "border_left",
    BorderRight = "border_right",
    BorderNone = "border_none",
    EditNote = "edit_note",
    DeleteNote = "delete_note",
    Validation = "validation",
    PickFromList = "pick_from_list",
    AutoFilter = "autofilter",
    FilterColumn = "filter_column",
    ClearFilters = "clear_filters",
    HideRows = "hide_rows",
    HideCols = "hide_columns",
    Unhide = "unhide",
    UnhideAll = "unhide_all",
    DefineName = "define_name",
    NameManager = "names",
  }
  Chart {
    ChartLeft = "chart_left",
    ChartRight = "chart_right",
    ChartUp = "chart_up",
    ChartDown = "chart_down",
    ChartWider = "chart_wider",
    ChartNarrower = "chart_narrower",
    ChartTaller = "chart_taller",
    ChartShorter = "chart_shorter",
    ChartNext = "chart_next",
    ChartPrev = "chart_previous",
    ChartEdit = "chart_edit",
    ChartDelete = "chart_delete",
    ChartCopy = "chart_copy",
    ChartDuplicate = "chart_duplicate",
    ChartExport = "chart_export",
    ChartDone = "chart_done",
  }
  Menu {
    MenuLeft = "menu_left",
    MenuRight = "menu_right",
    MenuUp = "menu_up",
    MenuDown = "menu_down",
    MenuSelect = "menu_select",
    MenuClose = "menu_close",
  }
  Dialog {
    DialogNext = "dialog_next",
    DialogPrev = "dialog_prev",
    DialogLeft = "dialog_left",
    DialogRight = "dialog_right",
    DialogDelete = "dialog_delete",
    DialogMoveUp = "dialog_move_up",
    DialogMoveDown = "dialog_move_down",
    DialogNew = "dialog_new",
    DialogOk = "dialog_ok",
    DialogCancel = "dialog_cancel",
    DialogPageUp = "dialog_page_up",
    DialogPageDown = "dialog_page_down",
  }
  Edit {
    CommitDown = "commit_down",
    CommitRight = "commit_right",
    Cancel = "cancel",
    CursorLeft = "cursor_left",
    CursorRight = "cursor_right",
    WordLeft = "cursor_word_left",
    WordRight = "cursor_word_right",
    LineStart = "cursor_line_start",
    LineEnd = "cursor_line_end",
    DeleteBack = "delete_back",
    DeleteForward = "delete_forward",
  }
}

impl Action {
  /// Short human label for help texts: `toggle_bold` -> `bold`, `goto_first_cell` -> `first cell`.
  pub fn label(self) -> String {
    let n = self.name();
    let n = n
      .strip_prefix("toggle_")
      .or_else(|| n.strip_prefix("goto_"))
      .unwrap_or(n);
    n.replace('_', " ")
  }

  /// Navigate-mode actions by name, for the command line.
  pub fn commands() -> impl Iterator<Item = (&'static str, Action)> {
    ACTIONS
      .iter()
      .filter(|(_, _, m)| *m == KeyMode::Navigate)
      .map(|(n, a, _)| (*n, *a))
  }

  pub fn name(self) -> &'static str {
    ACTIONS
      .iter()
      .find(|(_, a, _)| *a == self)
      .expect("listed")
      .0
  }
}

const DEFAULT_NAVIGATE: &[(&str, &str)] = &[
  ("ctrl+q", "quit"),
  ("ctrl+n", "new_file"),
  ("ctrl+s", "save"),
  ("f12", "save_as"),
  ("ctrl+o", "open"),
  ("ctrl+z", "undo"),
  ("ctrl+y", "redo"),
  ("shift+f11", "new_sheet"),
  ("ctrl+pagedown", "next_sheet"),
  ("ctrl+pageup", "prev_sheet"),
  ("ctrl+shift+pageup", "move_sheet_left"),
  ("ctrl+shift+pagedown", "move_sheet_right"),
  ("left", "move_left"),
  ("right", "move_right"),
  ("up", "move_up"),
  ("down", "move_down"),
  ("shift+left", "select_left"),
  ("shift+right", "select_right"),
  ("shift+up", "select_up"),
  ("shift+down", "select_down"),
  ("esc", "clear_selection"),
  ("tab", "move_right"),
  ("backtab", "move_left"),
  ("pageup", "page_up"),
  ("pagedown", "page_down"),
  ("home", "goto_row_start"),
  ("ctrl+home", "goto_first_cell"),
  ("ctrl+g", "go_to"),
  ("ctrl+f", "find"),
  ("f3", "find_next"),
  ("shift+f3", "find_previous"),
  ("ctrl+d", "fill_down"),
  ("ctrl+r", "fill_right"),
  ("enter", "edit_cell"),
  ("f2", "edit_cell"),
  ("delete", "clear_cell"),
  ("ctrl+c", "copy"),
  ("ctrl+x", "cut"),
  ("ctrl+v", "paste"),
  ("ctrl+b", "toggle_bold"),
  ("ctrl+u", "toggle_underline"),
  // Leader bindings: app-specific commands, away from terminal/tmux/window manager keys.
  ("<leader> b", "toggle_bold"),
  ("<leader> i", "toggle_italic"),
  ("<leader> u", "toggle_underline"),
  ("<leader> x", "clear_format"),
  ("<leader> f", "format_dialog"),
  ("<leader> r", "range_manager"),
  ("<leader> h h", "conditional_formats"),
  ("<leader> h n", "new_conditional_rule"),
  ("<leader> c l", "widen_column"),
  ("<leader> c h", "narrow_column"),
  ("<leader> c f", "fit_column"),
  ("<leader> d a", "sort_ascending"),
  ("<leader> d d", "sort_descending"),
  ("<leader> d s", "sort_dialog"),
  ("<leader> n d", "fill_series_down"),
  ("<leader> n r", "fill_series_right"),
  ("<leader> + r", "insert_rows"),
  ("<leader> + c", "insert_columns"),
  ("<leader> - r", "delete_rows"),
  ("<leader> - c", "delete_columns"),
  ("<leader> v v", "paste"),
  ("<leader> v c", "paste_content"),
  ("<leader> v f", "paste_format"),
  ("<leader> w", "save"),
  ("<leader> e e", "export"),
  ("<leader> e i", "import"),
  ("<leader> e c", "export_csv"),
  ("<leader> /", "replace"),
  ("<leader> e p", "print_pdf"),
  ("shift+f10", "context_menu"),
  ("<leader> d u", "remove_duplicates"),
  ("<leader> d c", "calculation_options"),
  ("<leader> d b", "format_table"),
  ("<leader> d g", "goal_seek"),
  ("<leader> v p", "format_painter"),
  ("<leader> d +", "subtotals"),
  ("<leader> d -", "remove_subtotals"),
  ("<leader> e r", "recover_autosave"),
  ("<leader> s s", "split_panes"),
  ("f6", "next_pane"),
  ("shift+f6", "prev_pane"),
  ("<leader> z g", "group_rows"),
  ("<leader> z G", "group_columns"),
  ("<leader> z x", "ungroup_rows"),
  ("<leader> z X", "ungroup_columns"),
  ("<leader> z -", "collapse_group"),
  ("<leader> z +", "expand_group"),
  ("<leader> d o", "solver"),
  ("<leader> d n", "convert_to_range"),
  ("<leader> d x", "refresh_links"),
  ("<leader> l m", "merge_cells"),
  ("<leader> l c", "merge_center"),
  ("<leader> l u", "unmerge_cells"),
  ("<leader> d t", "text_to_columns"),
  ("<leader> .", "context_menu"),
  ("<leader> j n", "new_pivot"),
  ("<leader> j e", "edit_pivot"),
  ("<leader> j r", "refresh_pivots"),
  ("<leader> j d", "delete_pivot"),
  ("<leader> c w", "toggle_wrap"),
  ("<leader> c t", "row_taller"),
  ("<leader> c s", "row_shorter"),
  ("<leader> c a", "row_auto"),
  ("<leader> t o", "border_outline"),
  ("<leader> t a", "border_all"),
  ("<leader> t b", "border_bottom"),
  ("<leader> t t", "border_top"),
  ("<leader> t l", "border_left"),
  ("<leader> t r", "border_right"),
  ("<leader> t n", "border_none"),
  ("<leader> k e", "edit_note"),
  ("<leader> k d", "delete_note"),
  ("<leader> d v", "validation"),
  ("<leader> d l", "pick_from_list"),
  ("<leader> a a", "autofilter"),
  ("<leader> a f", "filter_column"),
  ("<leader> a x", "clear_filters"),
  ("<leader> z r", "hide_rows"),
  ("<leader> z c", "hide_columns"),
  ("<leader> z u", "unhide"),
  ("<leader> z a", "unhide_all"),
  ("<leader> y n", "define_name"),
  ("<leader> y y", "names"),
  ("<leader> o", "settings"),
  ("<leader> q", "quit"),
  ("<leader> g", "goto_first_cell"),
  ("<leader> m", "menu"),
  ("<leader> s n", "new_sheet"),
  ("<leader> s l", "next_sheet"),
  ("<leader> s h", "prev_sheet"),
  ("<leader> s r", "rename_sheet"),
  ("<leader> s d", "delete_sheet"),
  ("<leader> s shift+h", "move_sheet_left"),
  ("<leader> s shift+l", "move_sheet_right"),
  (":", "command"),
  ("<leader> :", "command"),
  ("f1", "help"),
  ("<leader> ?", "help"),
  ("<leader> s f", "freeze_panes"),
  ("<leader> s t", "freeze_top_row"),
  ("<leader> s c", "freeze_first_column"),
  ("<leader> p n", "new_chart"),
  ("<leader> p s", "select_chart"),
  ("<leader> p e", "edit_chart"),
  ("<leader> p d", "delete_chart"),
  ("<leader> p c", "copy_chart"),
  ("<leader> p v", "paste_chart"),
  ("<leader> p u", "duplicate_chart"),
  ("<leader> p p", "export_chart"),
  ("f10", "menu"),
  ("alt+f", "menu_file"),
  ("alt+e", "menu_edit"),
  ("alt+s", "menu_sheet"),
  ("alt+o", "menu_format"),
  ("alt+d", "menu_data"),
];

const DEFAULT_MENU: &[(&str, &str)] = &[
  ("left", "menu_left"),
  ("right", "menu_right"),
  ("up", "menu_up"),
  ("down", "menu_down"),
  ("enter", "menu_select"),
  ("esc", "menu_close"),
  ("f10", "menu_close"),
];

const DEFAULT_DIALOG: &[(&str, &str)] = &[
  ("tab", "dialog_next"),
  ("down", "dialog_next"),
  ("backtab", "dialog_prev"),
  ("up", "dialog_prev"),
  ("left", "dialog_left"),
  ("right", "dialog_right"),
  ("delete", "dialog_delete"),
  ("backspace", "dialog_delete"),
  ("shift+up", "dialog_move_up"),
  ("shift+down", "dialog_move_down"),
  ("insert", "dialog_new"),
  ("enter", "dialog_ok"),
  ("esc", "dialog_cancel"),
  ("pageup", "dialog_page_up"),
  ("pagedown", "dialog_page_down"),
];

const DEFAULT_CHART: &[(&str, &str)] = &[
  ("left", "chart_left"),
  ("right", "chart_right"),
  ("up", "chart_up"),
  ("down", "chart_down"),
  ("shift+right", "chart_wider"),
  ("shift+left", "chart_narrower"),
  ("shift+down", "chart_taller"),
  ("shift+up", "chart_shorter"),
  ("tab", "chart_next"),
  ("backtab", "chart_previous"),
  ("enter", "chart_edit"),
  ("delete", "chart_delete"),
  ("ctrl+c", "chart_copy"),
  ("ctrl+d", "chart_duplicate"),
  ("ctrl+e", "chart_export"),
  ("esc", "chart_done"),
];

const DEFAULT_EDIT: &[(&str, &str)] = &[
  ("enter", "commit_down"),
  ("tab", "commit_right"),
  ("esc", "cancel"),
  ("left", "cursor_left"),
  ("right", "cursor_right"),
  ("ctrl+left", "cursor_word_left"),
  ("ctrl+right", "cursor_word_right"),
  ("home", "cursor_line_start"),
  ("end", "cursor_line_end"),
  ("backspace", "delete_back"),
  ("delete", "delete_forward"),
];

/// Result of looking up the keys pressed so far.
#[derive(Debug, PartialEq)]
pub struct Match {
  /// Action bound to exactly this sequence.
  pub exact: Option<Action>,
  /// Some longer sequence starts with these keys, so more keys may follow.
  pub longer: bool,
}

#[derive(Debug, Clone)]
pub struct Keymap {
  maps: HashMap<KeyMode, HashMap<Vec<Chord>, Action>>,
}

/// A possible next key after a pending prefix (for the status line help).
#[derive(Debug, PartialEq)]
pub struct Continuation {
  pub key: Chord,
  /// Action bound to prefix + key, if any.
  pub action: Option<Action>,
  /// More keys can follow prefix + key.
  pub more: bool,
}

impl Default for Keymap {
  fn default() -> Self {
    Self::new(&KeymapConfig::default(), DEFAULT_LEADER).0
  }
}

/// Check a leader key for the settings: a valid key that is not a plain character and is not
/// bound on its own in navigate mode (it could never start a sequence then).
pub fn check_leader(leader: &str, user: &KeymapConfig) -> Result<(), String> {
  let chord = Chord::parse(leader.trim()).map_err(|e| format!("Leader key: {e}"))?;
  if chord.is_printable() {
    return Err(format!(
      "Leader key '{leader}' must not be a plain character"
    ));
  }
  let (map, _) = Keymap::new(user, leader.trim());
  let m = map.lookup(KeyMode::Navigate, &[chord]);
  if let Some(a) = m.exact {
    return Err(format!(
      "Leader key '{leader}' is already bound to {}",
      a.name()
    ));
  }
  Ok(())
}

impl Keymap {
  /// Defaults plus user overrides. Invalid entries are skipped and reported as warnings.
  /// `leader` replaces `<leader>` in all bindings; an invalid leader falls back to the default.
  pub fn new(user: &KeymapConfig, leader: &str) -> (Self, Vec<String>) {
    let mut warnings = Vec::new();
    let leader = match Chord::parse(leader) {
      Ok(c) if !c.is_printable() => c,
      Ok(_) => {
        warnings.push(format!(
          "leader '{leader}' is a plain character; using {DEFAULT_LEADER}"
        ));
        Chord::parse(DEFAULT_LEADER).expect("valid default")
      }
      Err(e) => {
        warnings.push(format!("leader: {e}; using {DEFAULT_LEADER}"));
        Chord::parse(DEFAULT_LEADER).expect("valid default")
      }
    };
    let mut maps = HashMap::new();
    for mode in KeyMode::ALL {
      let mut map = HashMap::new();
      let defaults = mode
        .defaults()
        .iter()
        .map(|(k, a)| (k.to_string(), Some(a.to_string())));
      let user = user.get(mode).iter().map(|(k, a)| (k.clone(), a.clone()));
      for (key, action) in defaults.chain(user) {
        match bind(mode, &key, action.as_deref(), leader) {
          Ok((seq, Some(a))) => {
            map.insert(seq, a);
          }
          Ok((seq, None)) => {
            map.remove(&seq);
          }
          Err(e) => warnings.push(format!("keymap.{}: {e}", mode.name())),
        }
      }
      maps.insert(mode, map);
    }
    (Self { maps }, warnings)
  }

  /// Keys that can follow `prefix`, sorted for display.
  pub fn continuations(&self, mode: KeyMode, prefix: &[Chord]) -> Vec<Continuation> {
    let map = self.map(mode);
    let mut next: Vec<Chord> = map
      .keys()
      .filter(|k| k.len() > prefix.len() && k.starts_with(prefix))
      .map(|k| k[prefix.len()])
      .collect();
    next.sort_by_key(|c| c.to_string());
    next.dedup();
    next
      .into_iter()
      .map(|key| {
        let mut seq = prefix.to_vec();
        seq.push(key);
        let m = self.lookup(mode, &seq);
        Continuation {
          key,
          action: m.exact,
          more: m.longer,
        }
      })
      .collect()
  }

  fn map(&self, mode: KeyMode) -> &HashMap<Vec<Chord>, Action> {
    &self.maps[&mode]
  }

  pub fn lookup(&self, mode: KeyMode, seq: &[Chord]) -> Match {
    let map = self.map(mode);
    Match {
      exact: map.get(seq).copied(),
      longer: map
        .keys()
        .any(|k| k.len() > seq.len() && k.starts_with(seq)),
    }
  }

  /// First key bound to an action (for hints in the UI).
  pub fn key_for(&self, mode: KeyMode, action: Action) -> Option<String> {
    let map = self.map(mode);
    let mut keys: Vec<String> = map
      .iter()
      .filter(|(_, a)| **a == action)
      .map(|(k, _)| sequence_to_string(k))
      .collect();
    keys.sort_by_key(|k| (k.len(), k.clone()));
    keys.into_iter().next()
  }
}

fn bind(
  mode: KeyMode,
  key: &str,
  action: Option<&str>,
  leader: Chord,
) -> Result<(Vec<Chord>, Option<Action>), String> {
  let seq = parse_sequence_with(key, Some(leader))?;
  // Plain characters type text; they cannot be bound or start a sequence. The only exception
  // is `:` on its own in navigate mode (the command line).
  let colon =
    mode == KeyMode::Navigate && seq == [Chord::new(KeyCode::Char(':'), KeyModifiers::NONE)];
  if seq[0].is_printable() && !colon {
    return Err(format!(
      "'{key}': a binding must start with a modifier (ctrl/alt) or a special key"
    ));
  }
  let action = match action {
    None | Some("none") => return Ok((seq, None)),
    Some(name) => name,
  };
  match ACTIONS.iter().find(|(n, _, _)| *n == action) {
    Some((_, a, m)) if *m == mode => Ok((seq, Some(*a))),
    Some(_) => Err(format!("'{action}' is not available in this mode")),
    None => Err(format!("unknown action '{action}'")),
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn c(s: &str) -> Chord {
    Chord::parse(s).unwrap()
  }

  #[test]
  fn parse_chords() {
    assert_eq!(
      c("ctrl+z"),
      Chord::new(KeyCode::Char('z'), KeyModifiers::CONTROL)
    );
    assert_eq!(c("Ctrl+Z"), c("ctrl+z"));
    assert_eq!(
      c("shift+f11"),
      Chord::new(KeyCode::F(11), KeyModifiers::SHIFT)
    );
    assert_eq!(
      c("shift+a"),
      Chord::new(KeyCode::Char('A'), KeyModifiers::NONE)
    );
    assert_eq!(
      c("ctrl++"),
      Chord::new(KeyCode::Char('+'), KeyModifiers::CONTROL)
    );
    assert_eq!(
      c("space"),
      Chord::new(KeyCode::Char(' '), KeyModifiers::NONE)
    );
    assert!(Chord::parse("hyper+x").is_err());
    assert!(Chord::parse("foo").is_err());
  }

  #[test]
  fn events_normalize_like_parsed_keys() {
    let ev = |code, mods| Chord::from_event(KeyEvent::new(code, mods));
    assert_eq!(ev(KeyCode::Char('A'), KeyModifiers::SHIFT), c("A"));
    assert_eq!(ev(KeyCode::BackTab, KeyModifiers::SHIFT), c("backtab"));
    assert_eq!(ev(KeyCode::Char('z'), KeyModifiers::CONTROL), c("ctrl+z"));
  }

  #[test]
  fn display() {
    assert_eq!(c("ctrl+q").to_string(), "Ctrl+Q");
    assert_eq!(c("shift+f11").to_string(), "Shift+F11");
    assert_eq!(c("pagedown").to_string(), "PageDown");
  }

  #[test]
  fn overrides_and_sequences() {
    let user: BTreeMap<_, _> = [
      ("ctrl+g g".to_string(), Some("goto_first_cell".to_string())),
      ("ctrl+g".to_string(), Some("save".to_string())),
      ("ctrl+y".to_string(), None),
      ("f5".to_string(), Some("none".to_string())),
    ]
    .into();
    let (km, warnings) = Keymap::new(
      &KeymapConfig {
        navigate: user,
        ..Default::default()
      },
      DEFAULT_LEADER,
    );
    assert!(warnings.is_empty(), "{warnings:?}");
    let nav = KeyMode::Navigate;
    assert_eq!(
      km.lookup(nav, &[c("ctrl+g")]),
      Match {
        exact: Some(Action::Save),
        longer: true
      }
    );
    assert_eq!(
      km.lookup(nav, &[c("ctrl+g"), c("g")]),
      Match {
        exact: Some(Action::FirstCell),
        longer: false
      }
    );
    assert_eq!(km.lookup(nav, &[c("ctrl+y")]).exact, None);
    assert_eq!(km.lookup(nav, &[c("ctrl+z")]).exact, Some(Action::Undo));
    assert_eq!(km.key_for(nav, Action::Undo).as_deref(), Some("Ctrl+Z"));
  }

  #[test]
  fn leader_bindings() {
    let user: BTreeMap<_, _> = [("<Leader> t".to_string(), Some("next_sheet".to_string()))].into();
    let cfg = KeymapConfig {
      navigate: user,
      ..Default::default()
    };
    let (km, w) = Keymap::new(&cfg, "f9");
    assert!(w.is_empty(), "{w:?}");
    let nav = KeyMode::Navigate;
    assert_eq!(
      km.lookup(nav, &[c("f9"), c("t")]).exact,
      Some(Action::NextSheet)
    );
    assert_eq!(
      km.lookup(nav, &[c("f9"), c("b")]).exact,
      Some(Action::ToggleBold),
      "defaults follow"
    );
    assert_eq!(km.lookup(nav, &[c("ctrl+space"), c("b")]).exact, None);
    let next = km.continuations(nav, &[c("f9")]);
    let s = next.iter().find(|n| n.key == c("s")).unwrap();
    assert!(s.more && s.action.is_none(), "s is a group");
    assert!(
      next
        .iter()
        .any(|n| n.key == c("b") && n.action == Some(Action::ToggleBold))
    );
    assert_eq!(Action::ToggleBold.label(), "bold");
    assert_eq!(Action::FirstCell.label(), "first cell");
  }

  #[test]
  fn invalid_leader_falls_back() {
    for bad in ["x", "hyper+x"] {
      let (km, w) = Keymap::new(&KeymapConfig::default(), bad);
      assert_eq!(w.len(), 1, "{bad}: {w:?}");
      let seq = [c("ctrl+space"), c("b")];
      assert_eq!(
        km.lookup(KeyMode::Navigate, &seq).exact,
        Some(Action::ToggleBold)
      );
    }
  }

  #[test]
  fn invalid_bindings_are_warnings() {
    let user: BTreeMap<_, _> = [
      ("g g".to_string(), Some("goto_first_cell".to_string())),
      ("ctrl+x".to_string(), Some("explode".to_string())),
      ("ctrl+e".to_string(), Some("cursor_left".to_string())),
      ("ctrl+".to_string(), Some("save".to_string())),
    ]
    .into();
    let (km, warnings) = Keymap::new(
      &KeymapConfig {
        navigate: user,
        ..Default::default()
      },
      DEFAULT_LEADER,
    );
    assert_eq!(warnings.len(), 4, "{warnings:?}");
    // Defaults still work.
    assert_eq!(
      km.lookup(KeyMode::Navigate, &[c("ctrl+s")]).exact,
      Some(Action::Save)
    );
  }
}
