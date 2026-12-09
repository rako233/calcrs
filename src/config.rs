//! `config.yaml` and theme loading. Loading never fails: problems become messages and defaults are
//! used, so a broken config cannot keep the app from starting.
//!
//! Config directory: `$SHEET_CONFIG_DIR` if set; otherwise `<project>/dev-config` in debug builds
//! (development) and `$XDG_CONFIG_HOME/sheet` in release builds. A standard config is generated
//! there if `config.yaml` does not exist.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;

use crate::format::NumberSettings;
use crate::keymap::{DEFAULT_LEADER, KeyMode, Keymap, KeymapConfig};
use crate::theme::{Styles, Theme, truecolor_supported};

/// Themes shipped with the app: written into `themes/` of the config dir when missing.
pub const BUNDLED_THEMES: [(&str, &str); 3] = [
  ("dark", include_str!("../assets/themes/dark.yaml")),
  ("light", include_str!("../assets/themes/light.yaml")),
  (
    "tokyo-night",
    include_str!("../assets/themes/tokyo-night.yaml"),
  ),
];

#[derive(Debug, PartialEq, Deserialize)]
#[serde(default)]
pub struct Config {
  /// Theme name: `themes/<name>.yaml` in the config dir, or `default` for the built-in theme.
  pub theme: String,
  pub undo_limit: usize,
  /// How long to wait for the next key of a key sequence.
  pub key_timeout_ms: u64,
  /// Key that `<leader>` stands for in key bindings.
  pub leader: String,
  pub number: NumberConfig,
  /// Copy to the system clipboard with the OSC 52 terminal sequence.
  pub system_clipboard: bool,
  pub keymap: KeymapConfig,
}

/// Separators, currency and date style for displaying and typing numbers.
#[derive(Debug, PartialEq, Deserialize)]
#[serde(default)]
pub struct NumberConfig {
  pub decimal_separator: String,
  pub thousands_separator: String,
  pub currency_symbol: String,
  pub currency_position: String,
  pub date_format: String,
}

impl Default for NumberConfig {
  fn default() -> Self {
    Self {
      decimal_separator: ".".into(),
      thousands_separator: ",".into(),
      currency_symbol: "$".into(),
      currency_position: "before".into(),
      date_format: "yyyy-mm-dd".into(),
    }
  }
}

impl Default for Config {
  fn default() -> Self {
    Self {
      theme: "default".into(),
      undo_limit: 1000,
      key_timeout_ms: 1000,
      leader: DEFAULT_LEADER.into(),
      number: NumberConfig::default(),
      system_clipboard: true,
      keymap: KeymapConfig::default(),
    }
  }
}

/// Everything the app needs from configuration, ready to use.
pub struct Settings {
  pub undo_limit: usize,
  pub key_timeout: Duration,
  pub keymap: Keymap,
  pub styles: Styles,
  pub numbers: NumberSettings,
  pub system_clipboard: bool,
  /// Notes and problems from loading, shown in the status line at startup.
  pub messages: Vec<String>,
}

impl Default for Settings {
  fn default() -> Self {
    Self::from_config(Config::default(), None, false)
  }
}

/// The config directory for this build (see module docs).
pub fn config_dir() -> Option<PathBuf> {
  if let Some(d) = std::env::var_os("SHEET_CONFIG_DIR") {
    return Some(PathBuf::from(d));
  }
  if cfg!(debug_assertions) {
    Some(PathBuf::from(concat!(
      env!("CARGO_MANIFEST_DIR"),
      "/dev-config"
    )))
  } else {
    dirs::config_dir().map(|d| d.join("sheet"))
  }
}

impl Settings {
  /// Load from the config directory, generating the standard config first if there is none.
  pub fn load() -> Self {
    let Some(dir) = config_dir() else {
      let mut s = Self::default();
      s.messages
        .push("no config directory found, using defaults".into());
      return s;
    };
    let mut messages = Vec::new();
    match ensure_default_files(&dir) {
      Ok(ConfigFile::Created) => {
        messages.push(format!("created default config in {}", dir.display()))
      }
      Ok(ConfigFile::Updated) => {
        messages.push(format!("updated default config in {}", dir.display()))
      }
      Ok(ConfigFile::Unchanged) => {}
      Err(e) => messages.push(format!("cannot create config in {}: {e}", dir.display())),
    }
    let mut s = Self::load_from(Some(&dir), truecolor_supported());
    messages.append(&mut s.messages);
    s.messages = messages;
    s
  }

  pub fn load_from(dir: Option<&Path>, truecolor: bool) -> Self {
    let mut messages = Vec::new();
    let config = match dir.map(|d| d.join("config.yaml")) {
      Some(path) if path.exists() => match read_yaml::<Config>(&path) {
        Ok(c) => c,
        Err(e) => {
          messages.push(e);
          Config::default()
        }
      },
      _ => Config::default(),
    };
    let mut s = Self::from_config(config, dir, truecolor);
    messages.append(&mut s.messages);
    s.messages = messages;
    s
  }

  fn from_config(config: Config, dir: Option<&Path>, truecolor: bool) -> Self {
    let (keymap, mut messages) = Keymap::new(&config.keymap, &config.leader);
    let theme = match load_theme(dir, &config.theme) {
      Ok(t) => t,
      Err(e) => {
        messages.push(e);
        Theme::default()
      }
    };
    let n = &config.number;
    let numbers =
      match NumberSettings::new(&n.decimal_separator, &n.thousands_separator).and_then(|ns| {
        ns.with_currency_and_date(&n.currency_symbol, &n.currency_position, &n.date_format)
      }) {
        Ok(ns) => ns,
        Err(e) => {
          messages.push(format!("number: {e}"));
          NumberSettings::default()
        }
      };
    Self {
      undo_limit: config.undo_limit,
      key_timeout: Duration::from_millis(config.key_timeout_ms),
      keymap,
      styles: theme.resolve(truecolor),
      numbers,
      system_clipboard: config.system_clipboard,
      messages,
    }
  }
}

/// First line of every generated config; marks a file as written by the app.
const GENERATED_MARKER: &str = "# sheet configuration.";

#[derive(Debug, PartialEq)]
pub enum ConfigFile {
  Unchanged,
  Created,
  /// An outdated generated config without user changes was replaced by the current template.
  Updated,
}

/// Write the bundled themes that are missing in `themes/` (existing files are kept, so a
/// user's changes survive and new app versions add their new themes), and the standard
/// `config.yaml` if it does not exist.
/// An existing `config.yaml` is only replaced if it is outdated, was generated by the app
/// (marker line) and all its settings still have their default values, so no user setting can
/// be lost. Other files are never overwritten.
pub fn ensure_default_files(dir: &Path) -> std::io::Result<ConfigFile> {
  // Best effort: a read-only config dir must not keep the app from starting.
  if fs::create_dir_all(dir.join("themes")).is_ok() {
    for (name, text) in BUNDLED_THEMES {
      let path = dir.join("themes").join(format!("{name}.yaml"));
      if !path.exists() {
        let _ = fs::write(path, text);
      }
    }
  }
  let config = dir.join("config.yaml");
  let template = default_config_text();
  let result = if config.exists() {
    let text = fs::read_to_string(&config)?;
    let pristine = text.starts_with(GENERATED_MARKER)
      && serde_norway::from_str::<Config>(&text).is_ok_and(|c| c == Config::default());
    if text == template || !pristine {
      return Ok(ConfigFile::Unchanged);
    }
    ConfigFile::Updated
  } else {
    ConfigFile::Created
  };
  fs::create_dir_all(dir)?;
  fs::write(config, template)?;
  Ok(result)
}

/// The standard config: all settings with their default values, documented, and the default key
/// bindings listed as comments (generated from the keymap, so they never go stale).
pub fn default_config_text() -> String {
  let d = Config::default();
  let mut s = String::new();
  let _ = write!(
    s,
    r#"{GENERATED_MARKER}
# Generated with the default values. Delete this file to get a fresh copy. While all settings
# keep their default values, the app replaces this file when a newer version of it exists.

# Theme: "default" (built in) or the name of a file in themes/ without .yaml: "dark", "light",
# "tokyo-night" (shipped with the app) or your own.
theme: {theme}

# Number of undo steps kept.
undo_limit: {undo}

# Milliseconds to wait for the next key of a key sequence.
key_timeout_ms: {timeout}

# Leader key, like in vim: "<leader>" in key bindings stands for this key. App commands live
# under the leader to avoid collisions with terminal, tmux and window manager shortcuts. After
# pressing it, the status line shows which keys can follow. Must be ctrl/alt or a special key.
leader: "{leader}"

# Copy cells also to the system clipboard (as tab-separated text) with the OSC 52 terminal
# sequence. Works in most modern terminals; in tmux it needs "set -g set-clipboard on".
system_clipboard: {clip}

# Separators for displaying and typing numbers. decimal_separator: "." or ",";
# thousands_separator: ",", ".", " ", "'" or "" (none). Formulas and saved files always use "."
# as decimal point, so files are the same on every machine.
# currency_symbol is written as is before or after (currency_position) numbers with the
# currency format, e.g. "$" before or " kr" after.
# date_format: how dates are shown and typed: yyyy-mm-dd, dd.mm.yyyy, dd/mm/yyyy or
# mm/dd/yyyy (ISO dates can always be typed; files always store ISO dates).
number:
  decimal_separator: "{dec}"
  thousands_separator: "{thou}"
  currency_symbol: "{cur}"
  currency_position: {curpos}
  date_format: {datefmt}

# Key bindings per mode (navigate, edit, menu, dialog). Entries here are added to the defaults
# below; map a key to null to remove a default binding.
#
# Keys: ctrl+, alt+, shift+ combined with a character or a key name (enter, esc, tab, backtab,
# backspace, delete, insert, home, end, pageup, pagedown, up, down, left, right, space,
# f1..f12). A key sequence is several keys separated by spaces. A binding must start with
# ctrl/alt or a special key: plain characters always type text.
#
# Examples:
#   navigate:
#     "<leader> t": next_sheet
#     "ctrl+g g": goto_first_cell
#     "f5": null
#   edit:
#     "ctrl+e": cursor_line_end
"#,
    GENERATED_MARKER = GENERATED_MARKER,
    theme = d.theme,
    undo = d.undo_limit,
    timeout = d.key_timeout_ms,
    leader = d.leader,
    clip = d.system_clipboard,
    dec = d.number.decimal_separator,
    thou = d.number.thousands_separator,
    cur = d.number.currency_symbol,
    curpos = d.number.currency_position,
    datefmt = d.number.date_format,
  );
  s.push_str("#\n# Default bindings:\n");
  for mode in KeyMode::ALL {
    let _ = writeln!(s, "#   {}:", mode.name());
    for (key, action) in mode.defaults() {
      let _ = writeln!(s, "#     {:<18} {action}", format!("\"{key}\":"));
    }
  }
  s.push_str("keymap:\n  navigate: {}\n  edit: {}\n  menu: {}\n");
  s
}

fn load_theme(dir: Option<&Path>, name: &str) -> Result<Theme, String> {
  if name.contains(['/', '\\']) || name.starts_with('.') {
    return Err(format!("invalid theme name '{name}'"));
  }
  let path: Option<PathBuf> = dir.map(|d| d.join("themes").join(format!("{name}.yaml")));
  match path {
    Some(p) if p.exists() => {
      let t: Theme = read_yaml(&p)?;
      t.validate().map_err(|e| format!("{}: {e}", p.display()))?;
      Ok(t)
    }
    _ if name == "default" => Ok(Theme::default()),
    _ => Err(format!("theme '{name}' not found")),
  }
}

fn read_yaml<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<T, String> {
  let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
  serde_norway::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::keymap::{Action, Chord};
  use ratatui::style::Color;

  fn temp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("sheet-cfg-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    d
  }

  #[test]
  fn no_config_dir_gives_defaults() {
    let s = Settings::load_from(None, false);
    assert!(s.messages.is_empty());
    assert_eq!(s.undo_limit, 1000);
  }

  #[test]
  fn generated_config_is_valid_and_not_overwritten() {
    let d = temp_dir("gen");
    assert_eq!(ensure_default_files(&d).unwrap(), ConfigFile::Created);
    assert_eq!(ensure_default_files(&d).unwrap(), ConfigFile::Unchanged);
    let text = fs::read_to_string(d.join("config.yaml")).unwrap();
    assert!(text.contains("\"ctrl+z\":"), "defaults listed:\n{text}");
    let s = Settings::load_from(Some(&d), false);
    assert!(s.messages.is_empty(), "{:?}", s.messages);
    assert_eq!(s.undo_limit, 1000);

    // Outdated but untouched generated file: replaced.
    let old = format!("{GENERATED_MARKER}\n# old docs\ntheme: default\nundo_limit: 1000\n");
    fs::write(d.join("config.yaml"), &old).unwrap();
    assert_eq!(ensure_default_files(&d).unwrap(), ConfigFile::Updated);
    assert_eq!(
      fs::read_to_string(d.join("config.yaml")).unwrap(),
      default_config_text()
    );

    // A changed setting, or a file not written by the app: kept.
    let edited = old.replace("undo_limit: 1000", "undo_limit: 5");
    fs::write(d.join("config.yaml"), &edited).unwrap();
    assert_eq!(ensure_default_files(&d).unwrap(), ConfigFile::Unchanged);
    fs::write(d.join("config.yaml"), "theme: default\n").unwrap();
    assert_eq!(ensure_default_files(&d).unwrap(), ConfigFile::Unchanged);
    fs::write(d.join("config.yaml"), "undo_limit: 5").unwrap();
    assert_eq!(Settings::load_from(Some(&d), false).undo_limit, 5);
    fs::remove_dir_all(&d).unwrap();
  }

  #[test]
  fn bundled_themes_load() {
    let d = temp_dir("bundled");
    ensure_default_files(&d).unwrap();
    for (name, _) in BUNDLED_THEMES {
      fs::write(d.join("config.yaml"), format!("theme: {name}")).unwrap();
      let s = Settings::load_from(Some(&d), true);
      assert!(s.messages.is_empty(), "{name}: {:?}", s.messages);
      assert!(matches!(s.styles.cell.bg, Some(Color::Rgb(..))), "{name}");
    }
    // A missing theme is added again; an existing (edited) one is kept.
    fs::remove_file(d.join("themes/light.yaml")).unwrap();
    fs::write(d.join("themes/dark.yaml"), "cell: { fg: red }").unwrap();
    ensure_default_files(&d).unwrap();
    assert!(d.join("themes/light.yaml").exists());
    assert_eq!(
      fs::read_to_string(d.join("themes/dark.yaml")).unwrap(),
      "cell: { fg: red }"
    );
    fs::remove_dir_all(&d).unwrap();
  }

  #[test]
  fn user_config_with_dark_theme_and_sequence() {
    let d = temp_dir("dark");
    ensure_default_files(&d).unwrap();
    let cfg = "theme: dark\nkeymap:\n  navigate:\n    \"ctrl+g g\": goto_first_cell\n";
    fs::write(d.join("config.yaml"), cfg).unwrap();
    let s = Settings::load_from(Some(&d), true);
    assert!(s.messages.is_empty(), "{:?}", s.messages);
    assert!(matches!(s.styles.cell.bg, Some(Color::Rgb(..))));
    let seq = [Chord::parse("ctrl+g").unwrap(), Chord::parse("g").unwrap()];
    assert_eq!(
      s.keymap.lookup(KeyMode::Navigate, &seq).exact,
      Some(Action::FirstCell)
    );
    fs::remove_dir_all(&d).unwrap();
  }

  #[test]
  fn number_separators() {
    let d = temp_dir("num");
    ensure_default_files(&d).unwrap();
    let cfg = "number: { decimal_separator: \",\", thousands_separator: \".\" }";
    fs::write(d.join("config.yaml"), cfg).unwrap();
    let s = Settings::load_from(Some(&d), false);
    assert!(s.messages.is_empty(), "{:?}", s.messages);
    assert_eq!((s.numbers.decimal, s.numbers.thousands), (',', Some('.')));
    fs::write(
      d.join("config.yaml"),
      "number: { decimal_separator: \",\" }",
    )
    .unwrap();
    let s = Settings::load_from(Some(&d), false);
    assert!(s.messages[0].contains("must differ"), "{:?}", s.messages);
    assert_eq!(s.numbers, NumberSettings::default());
    let cfg =
      "number: { currency_symbol: \" kr\", currency_position: after, date_format: dd.mm.yyyy }";
    fs::write(d.join("config.yaml"), cfg).unwrap();
    let s = Settings::load_from(Some(&d), false);
    assert!(s.messages.is_empty(), "{:?}", s.messages);
    assert_eq!(
      (
        s.numbers.currency.as_str(),
        s.numbers.currency_after,
        s.numbers.date
      ),
      (" kr", true, crate::date::DateStyle::DayDot)
    );
    fs::write(d.join("config.yaml"), "number: { date_format: ddmmyy }").unwrap();
    let s = Settings::load_from(Some(&d), false);
    assert!(s.messages[0].contains("date_format"), "{:?}", s.messages);
    fs::remove_dir_all(&d).unwrap();
  }

  #[test]
  fn broken_files_become_messages() {
    let d = temp_dir("broken");
    fs::create_dir_all(d.join("themes")).unwrap();
    fs::write(d.join("config.yaml"), "undo_limit: lots").unwrap();
    let s = Settings::load_from(Some(&d), false);
    assert_eq!(s.messages.len(), 1, "{:?}", s.messages);
    assert_eq!(s.undo_limit, 1000);

    fs::write(d.join("config.yaml"), "theme: nope").unwrap();
    let s = Settings::load_from(Some(&d), false);
    assert!(s.messages[0].contains("not found"));

    fs::write(d.join("config.yaml"), "theme: bad").unwrap();
    fs::write(d.join("themes/bad.yaml"), "menu: { fg: purple }").unwrap();
    let s = Settings::load_from(Some(&d), false);
    assert!(s.messages[0].contains("purple"), "{:?}", s.messages);

    fs::write(d.join("config.yaml"), "theme: ../x").unwrap();
    assert!(Settings::load_from(Some(&d), false).messages[0].contains("invalid"));
    fs::remove_dir_all(&d).unwrap();
  }
}
