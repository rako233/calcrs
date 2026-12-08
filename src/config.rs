//! `config.yaml` and theme loading. Loading never fails: problems become warnings and defaults are
//! used, so a broken config cannot keep the app from starting.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;

use crate::keymap::Keymap;
use crate::theme::{Styles, Theme, truecolor_supported};

#[derive(Debug, Deserialize)]
#[serde(default)]
pub struct Config {
  /// Theme name: `themes/<name>.yaml` in the config dir, or `default` for the built-in theme.
  pub theme: String,
  pub undo_limit: usize,
  /// How long to wait for the next key of a key sequence.
  pub key_timeout_ms: u64,
  pub keymap: KeymapConfig,
}

impl Default for Config {
  fn default() -> Self {
    Self {
      theme: "default".into(),
      undo_limit: 1000,
      key_timeout_ms: 1000,
      keymap: KeymapConfig::default(),
    }
  }
}

/// Per mode: key or key sequence -> action name (`null` or `none` removes a binding).
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct KeymapConfig {
  pub navigate: BTreeMap<String, Option<String>>,
  pub edit: BTreeMap<String, Option<String>>,
}

/// Everything the app needs from configuration, ready to use.
pub struct Settings {
  pub undo_limit: usize,
  pub key_timeout: Duration,
  pub keymap: Keymap,
  pub styles: Styles,
  /// Problems found while loading, shown in the status line at startup.
  pub warnings: Vec<String>,
}

impl Default for Settings {
  fn default() -> Self {
    Self::from_config(Config::default(), None, false)
  }
}

impl Settings {
  /// Load from the user's config directory (`$XDG_CONFIG_HOME/sheet`).
  pub fn load() -> Self {
    let dir = dirs::config_dir().map(|d| d.join("sheet"));
    Self::load_from(dir.as_deref(), truecolor_supported())
  }

  pub fn load_from(dir: Option<&Path>, truecolor: bool) -> Self {
    let mut warnings = Vec::new();
    let config = match dir.map(|d| d.join("config.yaml")) {
      Some(path) if path.exists() => match read_yaml::<Config>(&path) {
        Ok(c) => c,
        Err(e) => {
          warnings.push(e);
          Config::default()
        }
      },
      _ => Config::default(),
    };
    let mut s = Self::from_config(config, dir, truecolor);
    warnings.append(&mut s.warnings);
    s.warnings = warnings;
    s
  }

  fn from_config(config: Config, dir: Option<&Path>, truecolor: bool) -> Self {
    let (keymap, mut warnings) = Keymap::new(&config.keymap.navigate, &config.keymap.edit);
    let theme = match load_theme(dir, &config.theme) {
      Ok(t) => t,
      Err(e) => {
        warnings.push(e);
        Theme::default()
      }
    };
    Self {
      undo_limit: config.undo_limit,
      key_timeout: Duration::from_millis(config.key_timeout_ms),
      keymap,
      styles: theme.resolve(truecolor),
      warnings,
    }
  }
}

fn load_theme(dir: Option<&Path>, name: &str) -> Result<Theme, String> {
  if name.contains(['/', '\\']) || name.starts_with('.') {
    return Err(format!("invalid theme name '{name}'"));
  }
  let path: Option<PathBuf> = dir.map(|d| d.join("themes").join(format!("{name}.yaml")));
  match path {
    Some(p) if p.exists() => read_yaml(&p),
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
  use crate::keymap::{Action, Chord, KeyMode};
  use ratatui::style::Color;

  fn temp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("sheet-cfg-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(d.join("themes")).unwrap();
    d
  }

  #[test]
  fn no_config_dir_gives_defaults() {
    let s = Settings::load_from(None, false);
    assert!(s.warnings.is_empty());
    assert_eq!(s.undo_limit, 1000);
  }

  #[test]
  fn example_files_load_without_warnings() {
    let d = temp_dir("examples");
    fs::write(
      d.join("config.yaml"),
      include_str!("../examples/config.yaml"),
    )
    .unwrap();
    fs::write(
      d.join("themes/dark.yaml"),
      include_str!("../examples/themes/dark.yaml"),
    )
    .unwrap();
    let s = Settings::load_from(Some(&d), true);
    assert!(s.warnings.is_empty(), "{:?}", s.warnings);
    assert!(matches!(s.styles.cell.bg, Some(Color::Rgb(..))));
    let seq = [Chord::parse("ctrl+g").unwrap(), Chord::parse("g").unwrap()];
    assert_eq!(
      s.keymap.lookup(KeyMode::Navigate, &seq).exact,
      Some(Action::FirstCell)
    );
    fs::remove_dir_all(&d).unwrap();
  }

  #[test]
  fn broken_files_become_warnings() {
    let d = temp_dir("broken");
    fs::write(d.join("config.yaml"), "undo_limit: lots").unwrap();
    let s = Settings::load_from(Some(&d), false);
    assert_eq!(s.warnings.len(), 1, "{:?}", s.warnings);
    assert_eq!(s.undo_limit, 1000);

    fs::write(d.join("config.yaml"), "theme: nope").unwrap();
    let s = Settings::load_from(Some(&d), false);
    assert!(s.warnings[0].contains("not found"));

    fs::write(d.join("config.yaml"), "theme: bad").unwrap();
    fs::write(d.join("themes/bad.yaml"), "menu: { fg: purple }").unwrap();
    let s = Settings::load_from(Some(&d), false);
    assert!(s.warnings[0].contains("purple"), "{:?}", s.warnings);

    fs::write(d.join("config.yaml"), "theme: ../x").unwrap();
    assert!(Settings::load_from(Some(&d), false).warnings[0].contains("invalid"));
    fs::remove_dir_all(&d).unwrap();
  }
}
