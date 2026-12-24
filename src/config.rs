//! `config.yaml` and theme loading. Loading never fails: problems become messages and defaults are
//! used, so a broken config cannot keep the app from starting.
//!
//! Config directory: `$CALCRS_CONFIG_DIR` if set; otherwise `<project>/dev-config` in debug builds
//! (development) and `$XDG_CONFIG_HOME/calcrs` in release builds. A standard config is generated
//! there if `config.yaml` does not exist.

use std::collections::BTreeMap;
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

#[derive(Debug, Clone, PartialEq, Deserialize)]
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
  /// Mouse: click cells, wheel, drag charts.
  pub mouse: bool,
  /// Suggest the rest of a text from the column while typing.
  pub autocomplete: bool,
  /// Minutes between autosaves of unsaved changes into a recovery file; 0 = off.
  pub autosave_minutes: u32,
  /// Keep the previous version as `<file>.bak` when saving.
  pub backup_on_save: bool,
  pub keymap: KeymapConfig,
}

/// Separators, currency and date style for displaying and typing numbers.
#[derive(Debug, Clone, PartialEq, Deserialize)]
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
      mouse: true,
      autocomplete: true,
      autosave_minutes: 5,
      backup_on_save: false,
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
  pub mouse: bool,
  pub autocomplete: bool,
  /// Autosave interval (`None` = off) and backups on save.
  pub autosave: Option<Duration>,
  pub backup_on_save: bool,
  /// Notes and problems from loading, shown in the status line at startup.
  pub messages: Vec<String>,
  /// The config directory the settings came from (where the setup dialog saves them).
  pub dir: Option<PathBuf>,
}

impl Default for Settings {
  fn default() -> Self {
    Self::from_config(Config::default(), None, false)
  }
}

/// The config directory for this build (see module docs).
pub fn config_dir() -> Option<PathBuf> {
  if let Some(d) = std::env::var_os("CALCRS_CONFIG_DIR") {
    return Some(PathBuf::from(d));
  }
  if cfg!(debug_assertions) {
    Some(PathBuf::from(concat!(
      env!("CARGO_MANIFEST_DIR"),
      "/dev-config"
    )))
  } else {
    dirs::config_dir().map(|d| d.join("calcrs"))
  }
}

/// Copy the config folder of the app's former name (`sheet`) to `dir` when `dir` does not
/// exist yet (release builds with the XDG folder only). Returns a note for the status line.
fn migrate_old_config(dir: &Path) -> Option<String> {
  if cfg!(debug_assertions) || std::env::var_os("CALCRS_CONFIG_DIR").is_some() || dir.exists() {
    return None;
  }
  let old = dir.parent()?.join("sheet");
  if !old.join("config.yaml").exists() {
    return None;
  }
  copy_dir(&old, dir).ok()?;
  Some(format!(
    "copied config from {} to {}",
    old.display(),
    dir.display()
  ))
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
  fs::create_dir_all(to)?;
  for e in fs::read_dir(from)? {
    let e = e?;
    let target = to.join(e.file_name());
    if e.file_type()?.is_dir() {
      copy_dir(&e.path(), &target)?;
    } else {
      fs::copy(e.path(), target)?;
    }
  }
  Ok(())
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
    let mut messages: Vec<String> = migrate_old_config(&dir).into_iter().collect();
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
      mouse: config.mouse,
      autocomplete: config.autocomplete,
      autosave: (config.autosave_minutes > 0)
        .then(|| Duration::from_secs(60 * u64::from(config.autosave_minutes.min(120)))),
      backup_on_save: config.backup_on_save,
      messages,
      dir: dir.map(Path::to_path_buf),
    }
  }
}

/// First line of every generated config; marks a file as written by the app.
const GENERATED_MARKER: &str = "# calcrs configuration.";
/// Marker of configs generated under the app's former name.
const OLD_GENERATED_MARKER: &str = "# sheet configuration.";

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
    let pristine = (text.starts_with(GENERATED_MARKER) || text.starts_with(OLD_GENERATED_MARKER))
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

# Mouse: click a cell to move there, the wheel scrolls, drag a chart to move it (its
# bottom-right corner resizes it). While it is on, the terminal's own text selection and
# middle-click paste need Shift held down.
mouse: {mouse}

# While typing text into a cell, suggest the rest of a matching text from the cells above and
# below in the column (like the usual AutoComplete); Enter or Tab take it, Backspace drops it.
autocomplete: {auto}

# Minutes between autosaves: unsaved changes are written to a recovery file in the
# "autosave" folder next to this file (never over your workbook). After a crash, File ›
# Recover autosave brings them back. 0 switches it off; at most 120.
autosave_minutes: {autosave}

# When saving, keep the previous version of the file as "<file>.bak".
backup_on_save: {backup}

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

# Key bindings per mode (navigate, edit, menu, dialog, chart). Entries here are added to
# the defaults below; map a key to null to remove a default binding.
#
# Keys: ctrl+, alt+, shift+ combined with a character or a key name (enter, esc, tab, backtab,
# backspace, delete, insert, home, end, pageup, pagedown, up, down, left, right, space,
# f1..f12). A key sequence is several keys separated by spaces. A binding must start with
# ctrl/alt or a special key: plain characters always type text. The one exception is ":" in
# navigate mode (default: command line; ":": null makes it type text again).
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
    mouse = d.mouse,
    auto = d.autocomplete,
    autosave = d.autosave_minutes,
    backup = d.backup_on_save,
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

/// Theme names to choose from: `default` and the files in `themes/`, sorted.
pub fn theme_names(dir: Option<&Path>) -> Vec<String> {
  let mut names: Vec<String> = dir
    .and_then(|d| fs::read_dir(d.join("themes")).ok())
    .into_iter()
    .flatten()
    .flatten()
    .filter_map(|e| {
      let name = e.file_name().into_string().ok()?;
      let stem = name.strip_suffix(".yaml")?;
      (!stem.starts_with('.') && stem != "default").then(|| stem.to_string())
    })
    .collect();
  names.sort();
  names.insert(0, "default".into());
  names
}

/// Styles of a theme, for previewing it.
pub fn theme_styles(dir: Option<&Path>, name: &str, truecolor: bool) -> Result<Styles, String> {
  load_theme(dir, name).map(|t| t.resolve(truecolor))
}

/// The settings in `config.yaml` of `dir` (defaults when missing or invalid).
pub fn read_config(dir: &Path) -> Config {
  read_yaml(&dir.join("config.yaml")).unwrap_or_default()
}

/// Check the settings the setup dialog edits; the error names the bad one.
pub fn check_config(c: &Config) -> Result<(), String> {
  let n = &c.number;
  NumberSettings::new(&n.decimal_separator, &n.thousands_separator)?.with_currency_and_date(
    &n.currency_symbol,
    &n.currency_position,
    &n.date_format,
  )?;
  crate::keymap::check_leader(&c.leader, &c.keymap)?;
  if c.undo_limit == 0 {
    return Err("Undo steps must be at least 1".into());
  }
  if !(100..=10_000).contains(&c.key_timeout_ms) {
    return Err("Key timeout must be 100..10000 ms".into());
  }
  if c.autosave_minutes > 120 {
    return Err("Autosave must be 0..120 minutes".into());
  }
  Ok(())
}

/// Store the settings the setup dialog edits (theme, leader, numbers, undo limit, key
/// timeout, system clipboard, mouse) in `config.yaml`, changing only their lines: comments and key
/// bindings stay as they are. A missing file starts from the standard config.
pub fn save_settings(dir: &Path, c: &Config) -> Result<(), String> {
  let path = dir.join("config.yaml");
  let mut text = if path.exists() {
    fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?
  } else {
    default_config_text()
  };
  // Double-quoted, so "." or "," never read as something else.
  let q = |s: &str| format!("{s:?}");
  let n = &c.number;
  text = set_top(&text, "theme", &q(&c.theme));
  text = set_top(&text, "leader", &q(c.leader.trim()));
  text = set_top(&text, "undo_limit", &c.undo_limit.to_string());
  text = set_top(&text, "key_timeout_ms", &c.key_timeout_ms.to_string());
  text = set_top(&text, "system_clipboard", &c.system_clipboard.to_string());
  text = set_top(&text, "mouse", &c.mouse.to_string());
  text = set_top(&text, "autocomplete", &c.autocomplete.to_string());
  text = set_top(&text, "autosave_minutes", &c.autosave_minutes.to_string());
  text = set_top(&text, "backup_on_save", &c.backup_on_save.to_string());
  for (key, value) in [
    ("decimal_separator", &n.decimal_separator),
    ("thousands_separator", &n.thousands_separator),
    ("currency_symbol", &n.currency_symbol),
    ("currency_position", &n.currency_position),
    ("date_format", &n.date_format),
  ] {
    text = set_nested(&text, "number", key, &q(value));
  }
  // Never write a file that does not load back to these settings.
  let back: Config = serde_norway::from_str(&text).map_err(|e| format!("config.yaml: {e}"))?;
  if back.leader != c.leader.trim()
    || (
      &back.theme,
      back.undo_limit,
      back.key_timeout_ms,
      back.system_clipboard,
      back.mouse,
      back.autocomplete,
      back.autosave_minutes,
      back.backup_on_save,
      &back.number,
    ) != (
      &c.theme,
      c.undo_limit,
      c.key_timeout_ms,
      c.system_clipboard,
      c.mouse,
      c.autocomplete,
      c.autosave_minutes,
      c.backup_on_save,
      &c.number,
    )
  {
    return Err("config.yaml could not be updated (unusual layout?)".into());
  }
  let tmp = path.with_extension("yaml.tmp");
  fs::create_dir_all(dir)
    .and_then(|_| fs::write(&tmp, &text))
    .and_then(|_| fs::rename(&tmp, &path))
    .map_err(|e| format!("{}: {e}", path.display()))
}

/// Whether `line` sets top-level `key` (`key:` at column 0).
fn is_key(line: &str, key: &str) -> bool {
  line
    .strip_prefix(key)
    .is_some_and(|rest| rest.trim_start().starts_with(':'))
}

/// Replace (or append) the top-level scalar `key: value`.
fn set_top(text: &str, key: &str, value: &str) -> String {
  let mut lines: Vec<String> = text.lines().map(String::from).collect();
  match lines.iter().position(|l| is_key(l, key)) {
    Some(i) => lines[i] = format!("{key}: {value}"),
    None => lines.push(format!("{key}: {value}")),
  }
  lines.join("\n") + "\n"
}

/// Replace (or add) `key: value` inside the top-level mapping `block` (block style; a flow
/// style `block: {...}` line is turned into block style first).
fn set_nested(text: &str, block: &str, key: &str, value: &str) -> String {
  let mut lines: Vec<String> = text.lines().map(String::from).collect();
  let Some(start) = lines.iter().position(|l| is_key(l, block)) else {
    lines.push(format!("{block}:"));
    lines.push(format!("  {key}: {value}"));
    return lines.join("\n") + "\n";
  };
  // Flow style: expand to one line per entry.
  let after = lines[start]
    .split_once(':')
    .map_or("", |(_, r)| r)
    .trim()
    .to_string();
  if after.starts_with('{') {
    let map: BTreeMap<String, serde_norway::Value> =
      serde_norway::from_str(&after).unwrap_or_default();
    let mut expanded = vec![format!("{block}:")];
    for (k, v) in map {
      let v = serde_norway::to_string(&v).unwrap_or_default();
      expanded.push(format!("  {k}: {}", v.trim_end()));
    }
    lines.splice(start..=start, expanded);
  }
  // The block's lines: indented or blank/comment lines after the header.
  let mut end = start + 1;
  let mut found = None;
  let mut last = start;
  while end < lines.len() {
    let l = &lines[end];
    if !(l.starts_with(' ') || l.trim().is_empty() || l.trim_start().starts_with('#')) {
      break;
    }
    if l.starts_with(' ') {
      last = end;
      if is_key(l.trim_start(), key) {
        found = Some(end);
      }
    }
    end += 1;
  }
  match found {
    Some(i) => {
      let indent = lines[i].len() - lines[i].trim_start().len();
      lines[i] = format!("{}{key}: {value}", " ".repeat(indent));
    }
    None => lines.insert(last + 1, format!("  {key}: {value}")),
  }
  lines.join("\n") + "\n"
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
    let d = std::env::temp_dir().join(format!("calcrs-cfg-{name}-{}", std::process::id()));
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

    // Generated under the former name: replaced too.
    let former = old.replace(GENERATED_MARKER, OLD_GENERATED_MARKER);
    fs::write(d.join("config.yaml"), &former).unwrap();
    assert_eq!(ensure_default_files(&d).unwrap(), ConfigFile::Updated);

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
  fn saving_settings_keeps_the_rest() {
    let d = temp_dir("save");
    let cfg = "# my notes\ntheme: dark\nleader: \"f9\"\nnumber: { decimal_separator: \",\", thousands_separator: \".\" }\nkeymap:\n  navigate:\n    \"f5\": null\n";
    fs::create_dir_all(&d).unwrap();
    fs::write(d.join("config.yaml"), cfg).unwrap();
    let mut c = read_config(&d);
    assert_eq!(c.number.decimal_separator, ",");
    c.theme = "tokyo-night".into();
    c.undo_limit = 50;
    c.number.currency_symbol = " kr".into();
    c.number.currency_position = "after".into();
    c.number.date_format = "dd.mm.yyyy".into();
    check_config(&c).unwrap();
    save_settings(&d, &c).unwrap();
    let text = fs::read_to_string(d.join("config.yaml")).unwrap();
    assert!(
      text.starts_with("# my notes\ntheme: \"tokyo-night\"\n"),
      "{text}"
    );
    assert!(
      text.contains("leader: \"f9\"") && text.contains("\"f5\": null"),
      "{text}"
    );
    assert!(
      text.contains("  thousands_separator: \".\"\n  currency_symbol: \" kr\"\n"),
      "{text}"
    );
    assert_eq!(read_config(&d), c);
    // The generated config: values replaced in place, comments kept.
    fs::remove_file(d.join("config.yaml")).unwrap();
    save_settings(&d, &c).unwrap();
    let text = fs::read_to_string(d.join("config.yaml")).unwrap();
    assert!(
      text.contains("# Number of undo steps kept.\nundo_limit: 50\n"),
      "{text}"
    );
    assert!(text.contains("  date_format: \"dd.mm.yyyy\"\n"), "{text}");
    assert_eq!(
      text.matches("date_format:").count(),
      2,
      "comment + value: {text}"
    );
    assert_eq!(read_config(&d).number, c.number);
    // Bad values are refused.
    c.number.thousands_separator = ",".into();
    assert!(check_config(&c).unwrap_err().contains("must differ"));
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
