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

pub fn parse_sequence(s: &str) -> Result<Vec<Chord>, String> {
  let seq = s
    .split_whitespace()
    .map(Chord::parse)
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
}

impl KeyMode {
  pub const ALL: [KeyMode; 3] = [KeyMode::Navigate, KeyMode::Edit, KeyMode::Menu];

  pub fn name(self) -> &'static str {
    match self {
      KeyMode::Navigate => "navigate",
      KeyMode::Edit => "edit",
      KeyMode::Menu => "menu",
    }
  }

  /// Default bindings: (key, action name).
  pub fn defaults(self) -> &'static [(&'static str, &'static str)] {
    match self {
      KeyMode::Navigate => DEFAULT_NAVIGATE,
      KeyMode::Edit => DEFAULT_EDIT,
      KeyMode::Menu => DEFAULT_MENU,
    }
  }
}

/// User key bindings from `config.yaml`, per mode: key or key sequence -> action name
/// (`null` or `none` removes a binding).
#[derive(Debug, Default, serde::Deserialize)]
#[serde(default)]
pub struct KeymapConfig {
  pub navigate: BTreeMap<String, Option<String>>,
  pub edit: BTreeMap<String, Option<String>>,
  pub menu: BTreeMap<String, Option<String>>,
}

impl KeymapConfig {
  fn get(&self, mode: KeyMode) -> &BTreeMap<String, Option<String>> {
    match mode {
      KeyMode::Navigate => &self.navigate,
      KeyMode::Edit => &self.edit,
      KeyMode::Menu => &self.menu,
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
    NextSheet = "next_sheet",
    PrevSheet = "prev_sheet",
    MoveLeft = "move_left",
    MoveRight = "move_right",
    MoveUp = "move_up",
    MoveDown = "move_down",
    PageUp = "page_up",
    PageDown = "page_down",
    RowStart = "goto_row_start",
    FirstCell = "goto_first_cell",
    EditCell = "edit_cell",
    ClearCell = "clear_cell",
    ToggleBold = "toggle_bold",
    ToggleItalic = "toggle_italic",
    ToggleUnderline = "toggle_underline",
    ClearFormat = "clear_format",
    OpenMenu = "menu",
    MenuFile = "menu_file",
    MenuEdit = "menu_edit",
    MenuSheet = "menu_sheet",
    MenuFormat = "menu_format",
    MenuData = "menu_data",
  }
  Menu {
    MenuLeft = "menu_left",
    MenuRight = "menu_right",
    MenuUp = "menu_up",
    MenuDown = "menu_down",
    MenuSelect = "menu_select",
    MenuClose = "menu_close",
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
  ("left", "move_left"),
  ("right", "move_right"),
  ("up", "move_up"),
  ("down", "move_down"),
  ("tab", "move_right"),
  ("backtab", "move_left"),
  ("pageup", "page_up"),
  ("pagedown", "page_down"),
  ("home", "goto_row_start"),
  ("ctrl+home", "goto_first_cell"),
  ("enter", "edit_cell"),
  ("f2", "edit_cell"),
  ("delete", "clear_cell"),
  ("ctrl+b", "toggle_bold"),
  ("alt+i", "toggle_italic"),
  ("ctrl+u", "toggle_underline"),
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

impl Default for Keymap {
  fn default() -> Self {
    Self::new(&KeymapConfig::default()).0
  }
}

impl Keymap {
  /// Defaults plus user overrides. Invalid entries are skipped and reported as warnings.
  pub fn new(user: &KeymapConfig) -> (Self, Vec<String>) {
    let mut warnings = Vec::new();
    let mut maps = HashMap::new();
    for mode in KeyMode::ALL {
      let mut map = HashMap::new();
      let defaults = mode
        .defaults()
        .iter()
        .map(|(k, a)| (k.to_string(), Some(a.to_string())));
      let user = user.get(mode).iter().map(|(k, a)| (k.clone(), a.clone()));
      for (key, action) in defaults.chain(user) {
        match bind(mode, &key, action.as_deref()) {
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
) -> Result<(Vec<Chord>, Option<Action>), String> {
  let seq = parse_sequence(key)?;
  // Plain characters type text; they cannot be bound or start a sequence.
  if seq[0].is_printable() {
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
    let (km, warnings) = Keymap::new(&KeymapConfig {
      navigate: user,
      ..Default::default()
    });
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
  fn invalid_bindings_are_warnings() {
    let user: BTreeMap<_, _> = [
      ("g g".to_string(), Some("goto_first_cell".to_string())),
      ("ctrl+x".to_string(), Some("explode".to_string())),
      ("ctrl+e".to_string(), Some("cursor_left".to_string())),
      ("ctrl+".to_string(), Some("save".to_string())),
    ]
    .into();
    let (km, warnings) = Keymap::new(&KeymapConfig {
      navigate: user,
      ..Default::default()
    });
    assert_eq!(warnings.len(), 4, "{warnings:?}");
    // Defaults still work.
    assert_eq!(
      km.lookup(KeyMode::Navigate, &[c("ctrl+s")]).exact,
      Some(Action::Save)
    );
  }
}
