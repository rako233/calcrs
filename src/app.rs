//! Application state and input handling.

use std::collections::HashMap;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::address::CellAddr;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
  Navigate,
  Edit,
}

impl Mode {
  pub fn label(self) -> &'static str {
    match self {
      Mode::Navigate => "NAVIGATE",
      Mode::Edit => "EDIT",
    }
  }
}

#[derive(Debug, Default)]
pub struct Sheet {
  pub name: String,
  /// Raw cell content exactly as typed by the user, sparse.
  pub cells: HashMap<CellAddr, String>,
}

/// Line editor state for the edit line. Cursor is a char index.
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
    match key.code {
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
      KeyCode::Char(c) => {
        self.text.insert(self.cursor, c);
        self.cursor += 1;
      }
      _ => {}
    }
  }
}

pub struct App {
  pub sheets: Vec<Sheet>,
  pub active_sheet: usize,
  pub cursor: CellAddr,
  /// Top-left visible cell, adjusted by the UI to keep the cursor visible.
  pub scroll: CellAddr,
  pub mode: Mode,
  pub edit: EditLine,
  pub quit: bool,
}

impl App {
  pub fn new() -> Self {
    Self {
      sheets: vec![Sheet {
        name: "Sheet1".into(),
        ..Default::default()
      }],
      active_sheet: 0,
      cursor: CellAddr::new(0, 0),
      scroll: CellAddr::new(0, 0),
      mode: Mode::Navigate,
      edit: EditLine::default(),
      quit: false,
    }
  }

  pub fn sheet(&self) -> &Sheet {
    &self.sheets[self.active_sheet]
  }

  fn sheet_mut(&mut self) -> &mut Sheet {
    &mut self.sheets[self.active_sheet]
  }

  pub fn current_raw(&self) -> &str {
    self
      .sheet()
      .cells
      .get(&self.cursor)
      .map(String::as_str)
      .unwrap_or("")
  }

  pub fn handle_key(&mut self, key: KeyEvent) {
    match self.mode {
      Mode::Navigate => self.handle_navigate(key),
      Mode::Edit => self.handle_edit(key),
    }
  }

  // Hard-coded for now; will move to the configurable keymap (see CLAUDE.md).
  fn handle_navigate(&mut self, key: KeyEvent) {
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    match key.code {
      KeyCode::Char('q') if ctrl => self.quit = true,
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
      KeyCode::Delete => {
        let addr = self.cursor;
        self.sheet_mut().cells.remove(&addr);
      }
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

  fn commit_edit(&mut self) {
    let text = self.edit.as_string();
    let addr = self.cursor;
    let cells = &mut self.sheet_mut().cells;
    if text.is_empty() {
      cells.remove(&addr);
    } else {
      cells.insert(addr, text);
    }
    self.mode = Mode::Navigate;
  }

  fn move_cursor(&mut self, dc: i64, dr: i64) {
    self.cursor.col = (self.cursor.col as i64 + dc).max(0) as u32;
    self.cursor.row = (self.cursor.row as i64 + dr).max(0) as u32;
  }
}
