//! Cell formatting model (see CLAUDE.md "Formatting"): attributes that can be set on cell, range
//! and sheet level, resolved per attribute (cell -> range -> sheet -> theme), plus number display
//! with the configured separators.

use crate::address::CellAddr;
use crate::date::{self, LiteralKind};
use crate::value::{self, Value};

/// Names of the 16 ANSI colors, in palette order (index = ANSI color number).
pub const ANSI_NAMES: [&str; 16] = [
  "black",
  "red",
  "green",
  "yellow",
  "blue",
  "magenta",
  "cyan",
  "white",
  "bright_black",
  "bright_red",
  "bright_green",
  "bright_yellow",
  "bright_blue",
  "bright_magenta",
  "bright_cyan",
  "bright_white",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Color {
  /// The terminal's default foreground/background.
  Default,
  /// One of the 16 ANSI colors (0..16), drawn with the terminal's (or the theme's) palette.
  Ansi(u8),
  /// Custom color; exact on 24 bit terminals, nearest 256 color elsewhere.
  Rgb(u8, u8, u8),
}

impl Color {
  /// `default`, an ANSI name (`bright_red`, `Bright-Red`), or `#rrggbb`.
  pub fn parse(s: &str) -> Option<Self> {
    let s = s.trim();
    if let Some(hex) = s.strip_prefix('#') {
      if hex.len() != 6 || !hex.is_ascii() {
        return None;
      }
      let ch = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
      return Some(Color::Rgb(ch(0)?, ch(2)?, ch(4)?));
    }
    let name = s.to_ascii_lowercase().replace(['-', ' '], "_");
    if name == "default" {
      return Some(Color::Default);
    }
    ANSI_NAMES
      .iter()
      .position(|n| *n == name)
      .map(|i| Color::Ansi(i as u8))
  }

  pub fn name(&self) -> String {
    match *self {
      Color::Default => "default".into(),
      Color::Ansi(i) => ANSI_NAMES[i as usize % 16].into(),
      Color::Rgb(r, g, b) => format!("#{r:02x}{g:02x}{b:02x}"),
    }
  }
}

/// Horizontal alignment. `General`: text left, numbers and booleans right.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Align {
  General,
  Left,
  Center,
  Right,
}

impl Align {
  pub const ALL: [Align; 4] = [Align::General, Align::Left, Align::Center, Align::Right];

  pub fn parse(s: &str) -> Option<Self> {
    Self::ALL
      .into_iter()
      .find(|a| a.name().eq_ignore_ascii_case(s.trim()))
  }

  pub fn name(self) -> &'static str {
    match self {
      Align::General => "general",
      Align::Left => "left",
      Align::Center => "center",
      Align::Right => "right",
    }
  }
}

/// Formatting attributes. `None` = inherit from the next level.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Format {
  pub fg: Option<Color>,
  pub bg: Option<Color>,
  pub bold: Option<bool>,
  pub italic: Option<bool>,
  pub underline: Option<bool>,
  pub strikethrough: Option<bool>,
  pub align: Option<Align>,
  /// Digits after the decimal separator (0..=MAX_DECIMALS); `None` = general display.
  pub decimals: Option<u8>,
  pub thousands: Option<bool>,
  /// How numbers are shown: general, percent, date, time, date and time.
  pub number: Option<NumberKind>,
}

/// Number display kind. Dates and times are serial numbers (see `date`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NumberKind {
  General,
  Percent,
  Date,
  Time,
  DateTime,
}

impl NumberKind {
  pub const ALL: [NumberKind; 5] = [
    NumberKind::General,
    NumberKind::Percent,
    NumberKind::Date,
    NumberKind::Time,
    NumberKind::DateTime,
  ];

  pub fn name(self) -> &'static str {
    match self {
      NumberKind::General => "general",
      NumberKind::Percent => "percent",
      NumberKind::Date => "date",
      NumberKind::Time => "time",
      NumberKind::DateTime => "datetime",
    }
  }

  pub fn parse(s: &str) -> Option<Self> {
    Self::ALL
      .into_iter()
      .find(|k| k.name().eq_ignore_ascii_case(s.trim()))
  }

  /// The kind a typed literal gets automatically (like common spreadsheets).
  pub fn of_literal(k: LiteralKind) -> Self {
    match k {
      LiteralKind::Date => NumberKind::Date,
      LiteralKind::Time => NumberKind::Time,
      LiteralKind::DateTime => NumberKind::DateTime,
      LiteralKind::Percent => NumberKind::Percent,
    }
  }
}

pub const MAX_DECIMALS: u8 = 15;

impl Format {
  pub fn is_empty(&self) -> bool {
    *self == Self::default()
  }

  /// Fill attributes not set here from `lower` (a lower-priority level).
  pub fn or(self, lower: &Format) -> Format {
    Format {
      fg: self.fg.or(lower.fg),
      bg: self.bg.or(lower.bg),
      bold: self.bold.or(lower.bold),
      italic: self.italic.or(lower.italic),
      underline: self.underline.or(lower.underline),
      strikethrough: self.strikethrough.or(lower.strikethrough),
      align: self.align.or(lower.align),
      decimals: self.decimals.or(lower.decimals),
      thousands: self.thousands.or(lower.thousands),
      number: self.number.or(lower.number),
    }
  }

  /// `self` with the attributes that differ between `initial` and `edited` taken from `edited`
  /// (applying a dialog to several cells changes only what the user changed).
  pub fn with_changes(self, initial: &Format, edited: &Format) -> Format {
    fn pick<T: PartialEq + Copy>(own: Option<T>, i: Option<T>, e: Option<T>) -> Option<T> {
      if i != e { e } else { own }
    }
    Format {
      fg: pick(self.fg, initial.fg, edited.fg),
      bg: pick(self.bg, initial.bg, edited.bg),
      bold: pick(self.bold, initial.bold, edited.bold),
      italic: pick(self.italic, initial.italic, edited.italic),
      underline: pick(self.underline, initial.underline, edited.underline),
      strikethrough: pick(
        self.strikethrough,
        initial.strikethrough,
        edited.strikethrough,
      ),
      align: pick(self.align, initial.align, edited.align),
      decimals: pick(self.decimals, initial.decimals, edited.decimals),
      thousands: pick(self.thousands, initial.thousands, edited.thousands),
      number: pick(self.number, initial.number, edited.number),
    }
  }

  /// Drop attributes that would be inherited anyway (unset booleans count as `false`), so a
  /// toggle back to the inherited state leaves no explicit value behind.
  pub fn without_inherited(self, inherited: &Format) -> Format {
    let b = |mine: Option<bool>, inh: Option<bool>| match mine {
      Some(v) if v == inh.unwrap_or(false) => None,
      m => m,
    };
    fn o<T: PartialEq>(mine: Option<T>, inh: Option<T>) -> Option<T> {
      if mine == inh { None } else { mine }
    }
    Format {
      fg: o(self.fg, inherited.fg),
      bg: o(self.bg, inherited.bg),
      bold: b(self.bold, inherited.bold),
      italic: b(self.italic, inherited.italic),
      underline: b(self.underline, inherited.underline),
      strikethrough: b(self.strikethrough, inherited.strikethrough),
      align: o(self.align, inherited.align),
      decimals: o(self.decimals, inherited.decimals),
      thousands: b(self.thousands, inherited.thousands),
      number: match self.number {
        Some(NumberKind::General) if inherited.number.is_none() => None,
        n => o(n, inherited.number),
      },
    }
  }
}

/// A format applied to a rectangle of cells.
#[derive(Debug, Clone, PartialEq)]
pub struct RangeFormat {
  /// Top-left and bottom-right (normalized).
  pub lo: CellAddr,
  pub hi: CellAddr,
  pub format: Format,
}

impl RangeFormat {
  pub fn new(a: CellAddr, b: CellAddr, format: Format) -> Self {
    Self {
      lo: CellAddr::new(a.col.min(b.col), a.row.min(b.row)),
      hi: CellAddr::new(a.col.max(b.col), a.row.max(b.row)),
      format,
    }
  }

  pub fn contains(&self, a: CellAddr) -> bool {
    (self.lo.col..=self.hi.col).contains(&a.col) && (self.lo.row..=self.hi.row).contains(&a.row)
  }
}

/// Decimal and thousands separator (global setting, see CLAUDE.md).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NumberSettings {
  pub decimal: char,
  pub thousands: Option<char>,
}

impl Default for NumberSettings {
  fn default() -> Self {
    Self {
      decimal: '.',
      thousands: Some(','),
    }
  }
}

impl NumberSettings {
  pub fn new(decimal: &str, thousands: &str) -> Result<Self, String> {
    let decimal = match decimal {
      "." => '.',
      "," => ',',
      other => {
        return Err(format!(
          "decimal_separator must be \".\" or \",\", not {other:?}"
        ));
      }
    };
    let thousands = match thousands {
      "" => None,
      "," | "." | " " | "'" => thousands.chars().next(),
      other => {
        return Err(format!(
          "thousands_separator must be \",\", \".\", \" \", \"'\" or \"\", not {other:?}"
        ));
      }
    };
    if thousands == Some(decimal) {
      return Err("decimal_separator and thousands_separator must differ".into());
    }
    Ok(Self { decimal, thousands })
  }

  /// Display a number: fixed `decimals` (rounded half away from zero) or general format,
  /// optional digit grouping, configured separators.
  pub fn format_number(&self, n: f64, decimals: Option<u8>, thousands: bool) -> String {
    let s = match decimals {
      Some(d) => fixed(n, d.min(MAX_DECIMALS) as usize),
      None => value::format_number(n),
    };
    if s.contains(['e', 'E']) {
      return s.replace('.', &self.decimal.to_string());
    }
    let (sign, rest) = match s.strip_prefix('-') {
      Some(r) => ("-", r),
      None => ("", s.as_str()),
    };
    let (int, frac) = match rest.split_once('.') {
      Some((i, f)) => (i, Some(f)),
      None => (rest, None),
    };
    let int = match (thousands, self.thousands) {
      (true, Some(sep)) => group(int, sep),
      _ => int.to_string(),
    };
    match frac {
      Some(f) => format!("{sign}{int}{}{f}", self.decimal),
      None => format!("{sign}{int}"),
    }
  }

  /// Parse a typed literal number with the configured separators and return it in canonical form
  /// (`.` decimal point, no grouping). Thousands separators must form groups of three.
  pub fn canonicalize(&self, s: &str) -> Option<String> {
    let t = s.trim();
    let (sign, body) = match t.chars().next()? {
      c @ ('-' | '+') => (if c == '-' { "-" } else { "" }, &t[1..]),
      _ => ("", t),
    };
    let (mantissa, exp) = match body.find(['e', 'E']) {
      Some(i) => (&body[..i], &body[i..]),
      None => (body, ""),
    };
    let (int, frac) = match mantissa.split_once(self.decimal) {
      Some((i, f)) => (i, Some(f)),
      None => (mantissa, None),
    };
    let int = match self.thousands {
      Some(sep) if int.contains(sep) => {
        let groups: Vec<&str> = int.split(sep).collect();
        let ok = groups.iter().all(|g| g.bytes().all(|b| b.is_ascii_digit()))
          && (1..=3).contains(&groups[0].len())
          && groups[1..].iter().all(|g| g.len() == 3);
        if !ok {
          return None;
        }
        groups.concat()
      }
      _ => int.to_string(),
    };
    let canonical = match frac {
      Some(f) => format!("{sign}{int}.{f}{exp}"),
      None => format!("{sign}{int}{exp}"),
    };
    value::parse_number(&canonical).map(|_| canonical)
  }

  /// Show a stored literal number with the configured decimal separator (for editing).
  pub fn localize(&self, raw: &str) -> String {
    let is_number = !raw.starts_with(['=', '\'']) && value::parse_number(raw.trim()).is_some();
    if self.decimal == '.' || !is_number {
      raw.to_string()
    } else {
      raw.replace('.', &self.decimal.to_string())
    }
  }
}

/// A value as displayed in a cell: numbers by the format's number kind (percent with
/// decimals, ISO date/time) or with decimals, grouping and the configured separators;
/// everything else as is. A date out of range shows `#####`.
pub fn display_value(v: &Value, f: &Format, numbers: &NumberSettings) -> String {
  let Value::Number(n) = v else {
    return v.display();
  };
  let thousands = f.thousands.unwrap_or(false);
  let dt = || date::to_datetime(*n);
  let shown = match f.number.unwrap_or(NumberKind::General) {
    NumberKind::General => None,
    NumberKind::Percent => {
      return format!(
        "{}%",
        numbers.format_number(n * 100.0, f.decimals, thousands)
      );
    }
    NumberKind::Date => dt().map(|d| d.format("%Y-%m-%d").to_string()),
    NumberKind::Time => dt().map(|d| d.format("%H:%M:%S").to_string()),
    NumberKind::DateTime => dt().map(|d| d.format("%Y-%m-%d %H:%M").to_string()),
  };
  match (f.number, shown) {
    (_, Some(s)) => s,
    (Some(NumberKind::General) | None, None) => numbers.format_number(*n, f.decimals, thousands),
    (_, None) => "#####".into(),
  }
}

/// `n` with exactly `d` decimals, rounded half away from zero on its 15 significant decimal
/// digits (like common spreadsheets), so `2.675` (binary 2.67499999...) gives `2.68`.
pub fn fixed(n: f64, d: usize) -> String {
  let sci = format!("{:.14e}", n.abs());
  let (mantissa, exp) = sci.split_once('e').expect("exponent form");
  let exp: i32 = exp.parse().expect("exponent");
  let mut digits: Vec<u8> = mantissa
    .bytes()
    .filter(u8::is_ascii_digit)
    .map(|b| b - b'0')
    .collect();
  // Number of digits before the decimal point.
  let mut point = exp + 1;
  if point < 0 {
    digits.splice(0..0, std::iter::repeat_n(0, (-point) as usize));
    point = 0;
  }
  let mut point = point as usize;
  let keep = point + d;
  if digits.len() <= keep {
    digits.resize(keep + 1, 0);
  }
  let round_up = digits[keep] >= 5;
  digits.truncate(keep);
  if round_up {
    let mut i = keep;
    loop {
      if i == 0 {
        digits.insert(0, 1);
        point += 1;
        break;
      }
      i -= 1;
      if digits[i] == 9 {
        digits[i] = 0;
      } else {
        digits[i] += 1;
        break;
      }
    }
  }
  let to_str = |ds: &[u8]| ds.iter().map(|x| (b'0' + x) as char).collect::<String>();
  let int = to_str(&digits[..point]);
  let int = int.trim_start_matches('0');
  let int = if int.is_empty() { "0" } else { int };
  let frac = to_str(&digits[point..]);
  let zero = digits.iter().all(|x| *x == 0);
  let sign = if n < 0.0 && !zero { "-" } else { "" };
  if d == 0 {
    format!("{sign}{int}")
  } else {
    format!("{sign}{int}.{frac}")
  }
}

/// Insert `sep` every three digits from the right.
fn group(digits: &str, sep: char) -> String {
  let n = digits.len();
  let mut out = String::with_capacity(n + n / 3);
  for (i, c) in digits.chars().enumerate() {
    if i > 0 && (n - i).is_multiple_of(3) {
      out.push(sep);
    }
    out.push(c);
  }
  out
}

#[cfg(test)]
mod tests {
  use super::*;

  fn eu() -> NumberSettings {
    NumberSettings::new(",", ".").unwrap()
  }

  #[test]
  fn colors() {
    assert_eq!(Color::parse("Bright-Red"), Some(Color::Ansi(9)));
    assert_eq!(Color::parse("#FF8000"), Some(Color::Rgb(255, 128, 0)));
    assert_eq!(Color::parse("default"), Some(Color::Default));
    assert_eq!(Color::parse("purple"), None);
    assert_eq!(Color::parse("#12345"), None);
    for c in [Color::Default, Color::Ansi(14), Color::Rgb(1, 2, 255)] {
      assert_eq!(Color::parse(&c.name()), Some(c));
    }
  }

  #[test]
  fn resolution_per_attribute() {
    let sheet = Format {
      fg: Some(Color::Ansi(1)),
      bold: Some(true),
      ..Default::default()
    };
    let cell = Format {
      bold: Some(false),
      decimals: Some(2),
      ..Default::default()
    };
    let eff = cell.or(&sheet);
    assert_eq!(eff.fg, Some(Color::Ansi(1)));
    assert_eq!(eff.bold, Some(false));
    assert_eq!(eff.decimals, Some(2));
  }

  #[test]
  fn without_inherited_drops_redundant_values() {
    let none = Format::default();
    let bold_off = Format {
      bold: Some(false),
      ..Default::default()
    };
    assert!(
      bold_off.without_inherited(&none).is_empty(),
      "false equals unset"
    );
    let inherited = Format {
      bold: Some(true),
      ..Default::default()
    };
    assert_eq!(
      bold_off.without_inherited(&inherited),
      bold_off,
      "needed to override"
    );
  }

  #[test]
  fn with_changes_keeps_untouched_attributes() {
    let own = Format {
      bold: Some(true),
      decimals: Some(1),
      ..Default::default()
    };
    let initial = Format {
      decimals: Some(1),
      ..Default::default()
    };
    let edited = Format {
      decimals: Some(3),
      italic: Some(true),
      ..Default::default()
    };
    let r = own.with_changes(&initial, &edited);
    assert_eq!(
      (r.bold, r.italic, r.decimals),
      (Some(true), Some(true), Some(3))
    );
  }

  #[test]
  fn number_kinds() {
    let us = NumberSettings::default();
    let f = |k| Format {
      number: Some(k),
      ..Default::default()
    };
    let show = |n: f64, f: &Format| display_value(&Value::Number(n), f, &us);
    assert_eq!(show(46365.75, &f(NumberKind::Date)), "2026-12-09");
    assert_eq!(show(46365.75, &f(NumberKind::Time)), "18:00:00");
    assert_eq!(show(46365.75, &f(NumberKind::DateTime)), "2026-12-09 18:00");
    assert_eq!(show(1e12, &f(NumberKind::Date)), "#####");
    assert_eq!(show(0.125, &f(NumberKind::Percent)), "12.5%");
    let pct2 = Format {
      decimals: Some(2),
      ..f(NumberKind::Percent)
    };
    assert_eq!(show(0.5, &pct2), "50.00%");
    assert_eq!(show(2.5, &f(NumberKind::General)), "2.5");
    assert_eq!(NumberKind::parse("DateTime"), Some(NumberKind::DateTime));
  }

  #[test]
  fn number_display() {
    let us = NumberSettings::default();
    assert_eq!(us.format_number(1234.5, Some(2), true), "1,234.50");
    assert_eq!(us.format_number(1234567.0, None, true), "1,234,567");
    assert_eq!(
      us.format_number(-1234.5, Some(0), false),
      "-1235",
      "half away from zero"
    );
    assert_eq!(us.format_number(2.675, Some(2), false), "2.68");
    assert_eq!(us.format_number(-0.001, Some(2), false), "0.00");
    assert_eq!(us.format_number(0.1 + 0.2, None, false), "0.3");
    assert_eq!(us.format_number(1e20, None, true), "1e20");
    assert_eq!(eu().format_number(1234.5, Some(2), true), "1.234,50");
    assert_eq!(eu().format_number(0.5, None, false), "0,5");
    let none = NumberSettings::new(".", "").unwrap();
    assert_eq!(none.format_number(1234.0, None, true), "1234");
  }

  #[test]
  fn fixed_rounding() {
    assert_eq!(fixed(2.675, 2), "2.68");
    assert_eq!(fixed(1.005, 2), "1.01");
    assert_eq!(fixed(0.6, 0), "1");
    assert_eq!(fixed(9.995, 2), "10.00");
    assert_eq!(fixed(-2.5, 0), "-3");
    assert_eq!(fixed(0.000123, 3), "0.000");
    assert_eq!(fixed(-0.0001, 2), "0.00");
    assert_eq!(fixed(123456789.125, 2), "123456789.13");
    assert_eq!(fixed(1e20, 1), "100000000000000000000.0");
  }

  #[test]
  fn number_input() {
    let us = NumberSettings::default();
    assert_eq!(us.canonicalize("1,234.5").as_deref(), Some("1234.5"));
    assert_eq!(us.canonicalize(" -12 ").as_deref(), Some("-12"));
    assert_eq!(us.canonicalize("1,5"), None, "bad grouping stays text");
    assert_eq!(us.canonicalize("abc"), None);
    assert_eq!(eu().canonicalize("1.234,5").as_deref(), Some("1234.5"));
    assert_eq!(eu().canonicalize("0,5e3").as_deref(), Some("0.5e3"));
    assert_eq!(eu().localize("1234.5"), "1234,5");
    assert_eq!(eu().localize("=A1*1.5"), "=A1*1.5", "formulas keep '.'");
    assert_eq!(eu().localize("'1.5"), "'1.5");
  }

  #[test]
  fn separator_settings() {
    assert!(NumberSettings::new(",", ",").is_err());
    assert!(NumberSettings::new(";", "").is_err());
    assert!(NumberSettings::new(".", "_").is_err());
    assert_eq!(NumberSettings::new(",", " ").unwrap().thousands, Some(' '));
  }
}
