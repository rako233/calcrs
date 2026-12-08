//! Themes: YAML files in `<config dir>/themes/<name>.yaml`, built-in default in code.

use ratatui::style::{Color, Modifier, Style};
use serde::{Deserialize, Deserializer};

#[derive(Debug, Clone, PartialEq)]
pub enum ColorDef {
  Rgb(u8, u8, u8),
  Indexed(u8),
  Named(Color),
}

impl<'de> Deserialize<'de> for ColorDef {
  fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
    use serde::de::Error;
    use serde_norway::Value as Y;
    match Y::deserialize(d)? {
      Y::Number(n) => n
        .as_u64()
        .and_then(|n| u8::try_from(n).ok())
        .map(ColorDef::Indexed)
        .ok_or_else(|| D::Error::custom("color index must be 0..255")),
      Y::String(s) => {
        ColorDef::parse(&s).ok_or_else(|| D::Error::custom(format!("invalid color '{s}'")))
      }
      _ => Err(D::Error::custom(
        "color must be \"#rrggbb\", a name or 0..255",
      )),
    }
  }
}

impl ColorDef {
  fn parse(s: &str) -> Option<Self> {
    if let Some(hex) = s.strip_prefix('#') {
      if hex.len() != 6 || !hex.is_ascii() {
        return None;
      }
      let ch = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
      return Some(ColorDef::Rgb(ch(0)?, ch(2)?, ch(4)?));
    }
    let named = match s.to_ascii_lowercase().replace(['_', '-', ' '], "").as_str() {
      "default" | "reset" => Color::Reset,
      "black" => Color::Black,
      "red" => Color::Red,
      "green" => Color::Green,
      "yellow" => Color::Yellow,
      "blue" => Color::Blue,
      "magenta" => Color::Magenta,
      "cyan" => Color::Cyan,
      "gray" | "grey" => Color::Gray,
      "darkgray" | "darkgrey" => Color::DarkGray,
      "lightred" => Color::LightRed,
      "lightgreen" => Color::LightGreen,
      "lightyellow" => Color::LightYellow,
      "lightblue" => Color::LightBlue,
      "lightmagenta" => Color::LightMagenta,
      "lightcyan" => Color::LightCyan,
      "white" => Color::White,
      _ => return None,
    };
    Some(ColorDef::Named(named))
  }

  fn to_color(&self, truecolor: bool) -> Color {
    match *self {
      ColorDef::Rgb(r, g, b) if truecolor => Color::Rgb(r, g, b),
      ColorDef::Rgb(r, g, b) => Color::Indexed(rgb_to_256(r, g, b)),
      ColorDef::Indexed(i) => Color::Indexed(i),
      ColorDef::Named(c) => c,
    }
  }
}

/// Nearest xterm-256 color: either from the 6x6x6 cube (16..231) or the gray ramp (232..255).
pub fn rgb_to_256(r: u8, g: u8, b: u8) -> u8 {
  const LEVELS: [i32; 6] = [0, 95, 135, 175, 215, 255];
  let nearest_level = |v: u8| {
    (0..6)
      .min_by_key(|&i| (LEVELS[i] - v as i32).abs())
      .expect("non-empty")
  };
  let (ri, gi, bi) = (nearest_level(r), nearest_level(g), nearest_level(b));
  let dist = |(x, y, z): (i32, i32, i32)| {
    (x - r as i32).pow(2) + (y - g as i32).pow(2) + (z - b as i32).pow(2)
  };
  let cube = (LEVELS[ri], LEVELS[gi], LEVELS[bi]);
  let avg = (r as i32 + g as i32 + b as i32) / 3;
  let gray_i = ((avg - 8 + 5) / 10).clamp(0, 23);
  let gray_v = 8 + 10 * gray_i;
  if dist((gray_v, gray_v, gray_v)) < dist(cube) {
    232 + gray_i as u8
  } else {
    16 + 36 * ri as u8 + 6 * gi as u8 + bi as u8
  }
}

/// True if the terminal announces 24 bit color support.
pub fn truecolor_supported() -> bool {
  std::env::var("COLORTERM").is_ok_and(|v| v == "truecolor" || v == "24bit")
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct StyleDef {
  pub fg: Option<ColorDef>,
  pub bg: Option<ColorDef>,
  pub bold: bool,
  pub italic: bool,
  pub underline: bool,
  pub reverse: bool,
}

impl StyleDef {
  fn reverse() -> Self {
    Self {
      reverse: true,
      ..Default::default()
    }
  }

  fn to_style(&self, truecolor: bool) -> Style {
    let mut s = Style::new();
    if let Some(c) = &self.fg {
      s = s.fg(c.to_color(truecolor));
    }
    if let Some(c) = &self.bg {
      s = s.bg(c.to_color(truecolor));
    }
    for (on, m) in [
      (self.bold, Modifier::BOLD),
      (self.italic, Modifier::ITALIC),
      (self.underline, Modifier::UNDERLINED),
      (self.reverse, Modifier::REVERSED),
    ] {
      if on {
        s = s.add_modifier(m);
      }
    }
    s
  }
}

macro_rules! theme {
  ($( $(#[$doc:meta])* $field:ident ),* $(,)?) => {
    /// Theme file content. Elements missing in a file use the built-in default.
    #[derive(Debug, Clone, PartialEq, Deserialize)]
    #[serde(default)]
    pub struct Theme { $( $(#[$doc])* pub $field: StyleDef, )* }

    /// Theme resolved to terminal styles.
    #[derive(Debug, Clone)]
    pub struct Styles { $( pub $field: Style, )* }

    impl Theme {
      pub fn resolve(&self, truecolor: bool) -> Styles {
        Styles { $( $field: self.$field.to_style(truecolor), )* }
      }
    }
  };
}

theme! {
  /// Menu line.
  menu,
  /// Accelerator letter in the menu (e.g. the F of File).
  menu_key,
  /// Title of the open menu in the menu line.
  menu_active,
  /// Selected item in an open menu.
  menu_selected,
  /// Menu items that are not available.
  menu_disabled,
  /// Cell address in the edit line.
  edit_address,
  /// Content in the edit line.
  edit_content,
  /// Column letters and row numbers.
  header,
  /// Header of the cursor's column and row.
  header_active,
  /// Table cells.
  cell,
  /// The cell under the cursor (applied on top of `cell`).
  cell_cursor,
  /// Selected cells other than the cursor cell (applied on top of `cell`).
  cell_selected,
  /// Cells showing an error value (applied on top of `cell`).
  cell_error,
  /// Sheet tab line.
  tabs,
  /// Active sheet tab.
  tab_active,
  /// Status line.
  status,
}

impl Default for Theme {
  /// Works on any terminal: only reverse video, bold, underline and basic ANSI colors.
  fn default() -> Self {
    let bold = StyleDef {
      bold: true,
      ..Default::default()
    };
    Self {
      menu: StyleDef::reverse(),
      menu_key: StyleDef {
        underline: true,
        ..StyleDef::reverse()
      },
      menu_active: bold.clone(),
      menu_selected: bold.clone(),
      menu_disabled: StyleDef {
        italic: true,
        ..StyleDef::reverse()
      },
      edit_address: bold,
      edit_content: StyleDef::default(),
      header: StyleDef::reverse(),
      header_active: StyleDef {
        bold: true,
        ..StyleDef::reverse()
      },
      cell: StyleDef::default(),
      cell_cursor: StyleDef::reverse(),
      cell_selected: StyleDef {
        fg: Some(ColorDef::Named(Color::White)),
        bg: Some(ColorDef::Named(Color::Blue)),
        ..Default::default()
      },
      cell_error: StyleDef {
        fg: Some(ColorDef::Named(Color::Red)),
        ..Default::default()
      },
      tabs: StyleDef::default(),
      tab_active: StyleDef {
        bold: true,
        ..StyleDef::reverse()
      },
      status: StyleDef::reverse(),
    }
  }
}

impl Default for Styles {
  fn default() -> Self {
    Theme::default().resolve(false)
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn colors() {
    let p = |s: &str| serde_norway::from_str::<ColorDef>(s);
    assert_eq!(p("'#ff8000'").unwrap(), ColorDef::Rgb(255, 128, 0));
    assert_eq!(p("Light_Blue").unwrap(), ColorDef::Named(Color::LightBlue));
    assert_eq!(p("42").unwrap(), ColorDef::Indexed(42));
    for bad in ["300", "'#ff80'", "'#gg0000'", "purple", "[1]"] {
      assert!(p(bad).is_err(), "{bad}");
    }
  }

  #[test]
  fn rgb_fallback() {
    assert_eq!(rgb_to_256(0, 0, 0), 16);
    assert_eq!(rgb_to_256(255, 255, 255), 231);
    assert_eq!(rgb_to_256(255, 0, 0), 196);
    assert_eq!(rgb_to_256(128, 128, 128), 244);
    assert_eq!(rgb_to_256(0, 95, 135), 24);
  }

  #[test]
  fn partial_theme_uses_defaults() {
    let t: Theme = serde_norway::from_str("status: { fg: '#102030', bold: true }").unwrap();
    assert_eq!(t.menu, Theme::default().menu);
    let s = t.resolve(true).status;
    assert_eq!(s.fg, Some(Color::Rgb(16, 32, 48)));
    assert!(s.add_modifier.contains(Modifier::BOLD));
    assert_eq!(
      t.resolve(false).status.fg,
      Some(Color::Indexed(rgb_to_256(16, 32, 48)))
    );
  }
}
