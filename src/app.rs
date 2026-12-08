//! Application state and input handling.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::address::CellAddr;
use crate::file;
use crate::history::{History, Location, Op};
use crate::workbook::{SheetId, Workbook};

/// Default undo depth until it is read from config.yaml.
const UNDO_LIMIT: usize = 1000;
pub const FILE_EXT: &str = ".sheet.yaml";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
  Navigate,
  Edit,
  Prompt(PromptKind),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptKind {
  SaveAs,
  Open,
}

impl PromptKind {
  pub fn label(self) -> &'static str {
    match self {
      PromptKind::SaveAs => "Save as: ",
      PromptKind::Open => "Open: ",
    }
  }
}

impl Mode {
  pub fn label(self) -> &'static str {
    match self {
      Mode::Navigate => "NAVIGATE",
      Mode::Edit => "EDIT",
      Mode::Prompt(_) => "PROMPT",
    }
  }
}

/// Destructive actions that need the key pressed twice when there are unsaved changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Confirm {
  Quit,
  Open,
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

  fn handle(&mut self, key: KeyEvent) {
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    match key.code {
      KeyCode::Left if ctrl => self.cursor = self.word_left(),
      KeyCode::Right if ctrl => self.cursor = self.word_right(),
      KeyCode::Left => self.cursor = self.cursor.saturating_sub(1),
      KeyCode::Right => self.cursor = (self.cursor + 1).min(self.text.len()),
      KeyCode::Home => self.cursor = 0,
      KeyCode::End => self.cursor = self.text.len(),
      KeyCode::Backspace if self.cursor > 0 => {
        self.cursor -= 1;
        self.text.remove(self.cursor);
      }
      KeyCode::Delete if self.cursor < self.text.len() => {
        self.text.remove(self.cursor);
      }
      KeyCode::Char(c) if !ctrl => {
        self.text.insert(self.cursor, c);
        self.cursor += 1;
      }
      _ => {}
    }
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
  /// Top-left visible cell, adjusted by the UI to keep the cursor visible.
  pub scroll: CellAddr,
  /// Remembered cursor/scroll of sheets that are not active.
  views: HashMap<SheetId, (CellAddr, CellAddr)>,
  pub mode: Mode,
  pub edit: EditLine,
  pub prompt: EditLine,
  pub path: Option<PathBuf>,
  /// One-shot message for the status line, cleared on the next key.
  pub message: Option<String>,
  confirm: Option<Confirm>,
  pub quit: bool,
}

impl App {
  pub fn new() -> Self {
    Self::with_book(Workbook::new(), None)
  }

  /// Open `path`; a path that does not exist yet starts an empty workbook saved there.
  pub fn open(path: &Path) -> anyhow::Result<Self> {
    if path.exists() {
      Ok(Self::with_book(file::load(path)?, Some(path.to_path_buf())))
    } else {
      let mut app = Self::with_book(Workbook::new(), Some(path.to_path_buf()));
      app.message = Some(format!("New file {}", path.display()));
      Ok(app)
    }
  }

  fn with_book(book: Workbook, path: Option<PathBuf>) -> Self {
    Self {
      book,
      history: History::new(UNDO_LIMIT),
      active_sheet: 0,
      cursor: CellAddr::new(0, 0),
      scroll: CellAddr::new(0, 0),
      views: HashMap::new(),
      mode: Mode::Navigate,
      edit: EditLine::default(),
      prompt: EditLine::default(),
      path,
      message: None,
      confirm: None,
      quit: false,
    }
  }

  pub fn is_modified(&self) -> bool {
    self.history.is_modified()
  }

  pub fn current_raw(&self) -> &str {
    self.book.raw(self.active_sheet, self.cursor)
  }

  fn active_id(&self) -> SheetId {
    self.book.sheets[self.active_sheet].id
  }

  fn location(&self) -> Location {
    Location {
      sheet: self.active_id(),
      cursor: self.cursor,
    }
  }

  pub fn handle_key(&mut self, key: KeyEvent) {
    self.message = None;
    let confirm = self.confirm.take();
    match self.mode {
      Mode::Navigate => self.handle_navigate(key, confirm),
      Mode::Edit => self.handle_edit(key),
      Mode::Prompt(kind) => self.handle_prompt(kind, key),
    }
  }

  /// Run `action` if there are no unsaved changes or the user pressed the key a second time.
  fn confirmed(&mut self, what: Confirm, previous: Option<Confirm>, key_name: &str) -> bool {
    if !self.is_modified() || previous == Some(what) {
      return true;
    }
    self.confirm = Some(what);
    self.message = Some(format!(
      "Unsaved changes! Press {key_name} again to discard them"
    ));
    false
  }

  // Hard-coded for now; will move to the configurable keymap (see CLAUDE.md).
  fn handle_navigate(&mut self, key: KeyEvent, confirm: Option<Confirm>) {
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    let shift = key.modifiers.contains(KeyModifiers::SHIFT);
    match key.code {
      KeyCode::Char('q') if ctrl => {
        if self.confirmed(Confirm::Quit, confirm, "Ctrl+Q") {
          self.quit = true;
        }
      }
      KeyCode::Char('s') if ctrl => self.save(),
      KeyCode::Char('o') if ctrl => {
        if self.confirmed(Confirm::Open, confirm, "Ctrl+O") {
          self.start_prompt(PromptKind::Open, "");
        }
      }
      KeyCode::Char('z') if ctrl => self.undo(),
      KeyCode::Char('y') if ctrl => self.redo(),
      KeyCode::PageDown if ctrl => self.switch_sheet(self.active_sheet + 1),
      KeyCode::PageUp if ctrl => self.switch_sheet(self.active_sheet.wrapping_sub(1)),
      KeyCode::F(11) if shift => self.add_sheet(),
      KeyCode::Left => self.move_cursor(-1, 0),
      KeyCode::Right | KeyCode::Tab => self.move_cursor(1, 0),
      KeyCode::BackTab => self.move_cursor(-1, 0),
      KeyCode::Up => self.move_cursor(0, -1),
      KeyCode::Down => self.move_cursor(0, 1),
      KeyCode::Enter | KeyCode::F(2) => {
        let raw = self.current_raw().to_string();
        self.edit.start(&raw);
        self.mode = Mode::Edit;
      }
      KeyCode::Delete => self.set_current(""),
      KeyCode::Char(c) if !ctrl => {
        // Typing starts editing and replaces the content (like common spreadsheets).
        self.edit.start(&c.to_string());
        self.mode = Mode::Edit;
      }
      _ => {}
    }
  }

  fn handle_edit(&mut self, key: KeyEvent) {
    match key.code {
      KeyCode::Esc => self.mode = Mode::Navigate,
      KeyCode::Enter => {
        self.commit_edit();
        self.move_cursor(0, 1);
      }
      KeyCode::Tab => {
        self.commit_edit();
        self.move_cursor(1, 0);
      }
      _ => self.edit.handle(key),
    }
  }

  fn handle_prompt(&mut self, kind: PromptKind, key: KeyEvent) {
    match key.code {
      KeyCode::Esc => self.mode = Mode::Navigate,
      KeyCode::Enter => {
        self.mode = Mode::Navigate;
        let text = self.prompt.as_string();
        if text.trim().is_empty() {
          return;
        }
        let path = expand_path(text.trim());
        match kind {
          PromptKind::SaveAs => {
            self.path = Some(path);
            self.save();
          }
          PromptKind::Open => match file::load(&path) {
            Ok(book) => {
              *self = Self::with_book(book, Some(path));
              self.message = Some("Opened".into());
            }
            Err(e) => self.message = Some(format!("{e:#}")),
          },
        }
      }
      _ => self.prompt.handle(key),
    }
  }

  fn start_prompt(&mut self, kind: PromptKind, initial: &str) {
    self.prompt.start(initial);
    self.mode = Mode::Prompt(kind);
  }

  fn commit_edit(&mut self) {
    let text = self.edit.as_string();
    self.set_current(&text);
    self.mode = Mode::Navigate;
  }

  /// Set the current cell and record the change for undo.
  fn set_current(&mut self, raw: &str) {
    let loc = self.location();
    let old = self.book.set_cell(self.active_sheet, self.cursor, raw);
    if old != raw {
      let op = Op::SetCell {
        sheet: loc.sheet,
        addr: loc.cursor,
        old,
        new: raw.to_string(),
      };
      self.history.record(vec![op], loc);
    }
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

  /// Switch to sheet `index` (ignored if out of range), remembering the view per sheet.
  fn switch_sheet(&mut self, index: usize) {
    if index >= self.book.sheets.len() {
      return;
    }
    // The active sheet may just have been removed by undo, so look it up defensively.
    if let Some(s) = self.book.sheets.get(self.active_sheet) {
      self.views.insert(s.id, (self.cursor, self.scroll));
    }
    self.active_sheet = index;
    let (cursor, scroll) = self
      .views
      .get(&self.active_id())
      .copied()
      .unwrap_or_default();
    self.cursor = cursor;
    self.scroll = scroll;
  }

  fn save(&mut self) {
    let Some(path) = self.path.clone() else {
      self.start_prompt(PromptKind::SaveAs, "");
      return;
    };
    match file::save(&self.book, &path) {
      Ok(()) => {
        self.history.mark_saved();
        self.message = Some(format!("Saved {}", path.display()));
      }
      Err(e) => self.message = Some(format!("{e:#}")),
    }
  }

  fn move_cursor(&mut self, dc: i64, dr: i64) {
    self.cursor.col = (self.cursor.col as i64 + dc).max(0) as u32;
    self.cursor.row = (self.cursor.row as i64 + dr).max(0) as u32;
  }
}

/// Expand a leading `~/` and add the default extension if the name has none.
fn expand_path(s: &str) -> PathBuf {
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
    p.set_file_name(format!("{name}{FILE_EXT}"));
  }
  p
}

#[cfg(test)]
mod tests {
  use super::*;
  use ratatui::crossterm::event::KeyEvent;

  fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
  }

  fn ctrl(c: char) -> KeyEvent {
    KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL)
  }

  fn type_str(app: &mut App, s: &str) {
    for c in s.chars() {
      app.handle_key(key(KeyCode::Char(c)));
    }
    app.handle_key(key(KeyCode::Enter));
  }

  #[test]
  fn undo_redo_via_keys_restores_cursor() {
    let mut app = App::new();
    type_str(&mut app, "1");
    type_str(&mut app, "=A1+1");
    assert_eq!(app.cursor, CellAddr::new(0, 2));
    app.handle_key(ctrl('z'));
    assert_eq!(app.cursor, CellAddr::new(0, 1));
    assert_eq!(app.current_raw(), "");
    app.handle_key(ctrl('y'));
    assert_eq!(app.current_raw(), "=A1+1");
  }

  #[test]
  fn quit_needs_confirmation_when_modified() {
    let mut app = App::new();
    app.handle_key(ctrl('q'));
    assert!(app.quit);

    let mut app = App::new();
    type_str(&mut app, "x");
    app.handle_key(ctrl('q'));
    assert!(!app.quit && app.message.is_some());
    app.handle_key(key(KeyCode::Down));
    app.handle_key(ctrl('q'));
    assert!(!app.quit, "confirmation must be the very next key");
    app.handle_key(ctrl('q'));
    assert!(app.quit);
  }

  #[test]
  fn sheets_keep_their_own_cursor() {
    let mut app = App::new();
    app.handle_key(key(KeyCode::Down));
    app.handle_key(KeyEvent::new(KeyCode::F(11), KeyModifiers::SHIFT));
    assert_eq!((app.active_sheet, app.cursor), (1, CellAddr::new(0, 0)));
    assert_eq!(app.book.sheets[1].name, "Sheet2");
    app.handle_key(KeyEvent::new(KeyCode::PageUp, KeyModifiers::CONTROL));
    assert_eq!((app.active_sheet, app.cursor), (0, CellAddr::new(0, 1)));
    // Undo removes the added sheet.
    app.handle_key(ctrl('z'));
    assert_eq!(app.book.sheets.len(), 1);
    assert_eq!(app.active_sheet, 0);
  }

  #[test]
  fn undo_while_on_removed_sheet() {
    let mut app = App::new();
    app.handle_key(KeyEvent::new(KeyCode::F(11), KeyModifiers::SHIFT));
    assert_eq!(app.active_sheet, 1);
    app.handle_key(ctrl('z'));
    assert_eq!((app.active_sheet, app.book.sheets.len()), (0, 1));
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
