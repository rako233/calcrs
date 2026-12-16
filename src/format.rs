//! Cell formatting model (see CLAUDE.md "Formatting"): attributes that can be set on cell, range
//! and sheet level, resolved per attribute (cell -> range -> sheet -> theme), plus number display
//! with the configured separators.

use crate::address::CellAddr;
use crate::date::{self, DateStyle, LiteralKind};
use crate::numfmt::Code;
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
  /// How numbers are shown: general, percent, currency, scientific, date, time, date and
  /// time.
  pub number: Option<NumberKind>,
  /// A number format code; it and `number` are resolved together (the level that
  /// sets either wins), and a code replaces `number`/`decimals`/`thousands` when shown.
  pub code: Option<Code>,
  /// Long text breaks into several lines within the column (the row gets taller).
  pub wrap: Option<bool>,
  /// Cell borders: the sides in `border::*` bits (`Some(0)` = none, overriding lower
  /// levels).
  pub border: Option<u8>,
}

/// Border sides (bits of `Format::border`).
pub mod border {
  pub const TOP: u8 = 1;
  pub const BOTTOM: u8 = 2;
  pub const LEFT: u8 = 4;
  pub const RIGHT: u8 = 8;
  pub const ALL: u8 = 15;

  /// `top+bottom`, `all`, `none`.
  pub fn name(mask: u8) -> String {
    if mask == 0 {
      return "none".into();
    }
    if mask == ALL {
      return "all".into();
    }
    [
      (TOP, "top"),
      (BOTTOM, "bottom"),
      (LEFT, "left"),
      (RIGHT, "right"),
    ]
    .iter()
    .filter(|(b, _)| mask & b != 0)
    .map(|(_, n)| *n)
    .collect::<Vec<_>>()
    .join("+")
  }

  pub fn parse(s: &str) -> Option<u8> {
    let s = s.trim().to_ascii_lowercase();
    match s.as_str() {
      "none" => return Some(0),
      "all" => return Some(ALL),
      _ => {}
    }
    s.split(['+', ' ', ','])
      .filter(|w| !w.is_empty())
      .map(|w| match w {
        "top" => Some(TOP),
        "bottom" => Some(BOTTOM),
        "left" => Some(LEFT),
        "right" => Some(RIGHT),
        _ => None,
      })
      .try_fold(0, |m, b| Some(m | b?))
  }
}

/// Number display kind. Dates and times are serial numbers (see `date`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NumberKind {
  General,
  Percent,
  Currency,
  Scientific,
  Date,
  Time,
  DateTime,
}

impl NumberKind {
  pub const ALL: [NumberKind; 7] = [
    NumberKind::General,
    NumberKind::Percent,
    NumberKind::Currency,
    NumberKind::Scientific,
    NumberKind::Date,
    NumberKind::Time,
    NumberKind::DateTime,
  ];

  pub fn name(self) -> &'static str {
    match self {
      NumberKind::General => "general",
      NumberKind::Percent => "percent",
      NumberKind::Currency => "currency",
      NumberKind::Scientific => "scientific",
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
      number: if self.number.is_some() || self.code.is_some() {
        self.number
      } else {
        lower.number
      },
      code: if self.number.is_some() || self.code.is_some() {
        self.code
      } else {
        lower.code
      },
      border: self.border.or(lower.border),
      wrap: self.wrap.or(lower.wrap),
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
      code: pick(self.code, initial.code, edited.code),
      border: pick(self.border, initial.border, edited.border),
      wrap: pick(self.wrap, initial.wrap, edited.wrap),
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
        Some(NumberKind::General) if inherited.number.is_none() && self.code.is_none() => None,
        n if self.code.is_some() => n,
        n => o(n, inherited.number),
      },
      code: o(self.code, inherited.code),
      border: match self.border {
        Some(0) if inherited.border.unwrap_or(0) == 0 => None,
        b => o(b, inherited.border),
      },
      wrap: b(self.wrap, inherited.wrap),
    }
  }
}

/// Break text into lines of at most `width` characters, at spaces where possible (longer
/// words are cut). Always at least one line.
pub fn wrap_lines(text: &str, width: usize) -> Vec<String> {
  let width = width.max(1);
  let mut lines = Vec::new();
  let mut line = String::new();
  let mut len = 0;
  for word in text.split(' ') {
    let mut word: Vec<char> = word.chars().collect();
    // The word goes on the current line if it fits (with a space before it).
    let extra = usize::from(len > 0);
    if len > 0 && len + extra + word.len() > width {
      lines.push(std::mem::take(&mut line));
      len = 0;
    }
    if len > 0 {
      line.push(' ');
      len += 1;
    }
    // A word longer than a line is cut into pieces.
    while len + word.len() > width {
      let take = width - len;
      line.extend(word.drain(..take));
      lines.push(std::mem::take(&mut line));
      len = 0;
    }
    len += word.len();
    line.extend(word);
  }
  lines.push(line);
  lines
}

#[cfg(test)]
#[test]
fn wrapping_lines() {
  assert_eq!(
    wrap_lines("one two three four", 9),
    ["one two", "three", "four"]
  );
  assert_eq!(wrap_lines("abcdefghij", 4), ["abcd", "efgh", "ij"]);
  assert_eq!(
    wrap_lines("a verylongword b", 6),
    ["a", "verylo", "ngword", "b"]
  );
  assert_eq!(wrap_lines("", 5), [""]);
  assert_eq!(wrap_lines("fits", 9), ["fits"]);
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

/// Decimal and thousands separator, currency symbol and date style (global settings, see
/// CLAUDE.md).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct NumberSettings {
  pub decimal: char,
  pub thousands: Option<char>,
  /// Currency symbol, written as is before or after the number (`"$"`, `" kr"`).
  pub currency: String,
  pub currency_after: bool,
  pub date: DateStyle,
}

impl Default for NumberSettings {
  fn default() -> Self {
    Self {
      decimal: '.',
      thousands: Some(','),
      currency: "$".into(),
      currency_after: false,
      date: DateStyle::Iso,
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
    Ok(Self {
      decimal,
      thousands,
      ..Self::default()
    })
  }

  /// The same with a currency symbol (`before` or `after` the number) and a date style
  /// (`yyyy-mm-dd`, `dd.mm.yyyy`, `dd/mm/yyyy`, `mm/dd/yyyy`).
  pub fn with_currency_and_date(
    self,
    symbol: &str,
    position: &str,
    date: &str,
  ) -> Result<Self, String> {
    let currency_after = match position.trim().to_ascii_lowercase().as_str() {
      "before" => false,
      "after" => true,
      other => {
        return Err(format!(
          "currency_position must be before or after, not {other:?}"
        ));
      }
    };
    if symbol.trim().is_empty() || symbol.chars().any(|c| c.is_ascii_digit() || c.is_control()) {
      return Err(format!(
        "currency_symbol {symbol:?} must be non-empty text without digits"
      ));
    }
    let date = DateStyle::parse(date).ok_or_else(|| {
      let names: Vec<_> = DateStyle::ALL.iter().map(|d| d.name()).collect();
      format!(
        "date_format must be one of {}, not {date:?}",
        names.join(", ")
      )
    })?;
    Ok(Self {
      currency: symbol.to_string(),
      currency_after,
      date,
      ..self
    })
  }

  /// A number with the currency symbol (2 decimals and grouping unless the format sets
  /// them); the sign goes before the symbol: `-$1,234.50`, `-1 234,50 kr`.
  pub fn format_currency(&self, n: f64, decimals: Option<u8>, thousands: Option<bool>) -> String {
    let s = self.format_number(n.abs(), decimals.or(Some(2)), thousands.unwrap_or(true));
    let zero = s.bytes().all(|b| !(b'1'..=b'9').contains(&b));
    let sign = if n < 0.0 && !zero { "-" } else { "" };
    if self.currency_after {
      format!("{sign}{s}{}", self.currency)
    } else {
      format!("{sign}{}{s}", self.currency)
    }
  }

  /// Scientific display with `decimals` (default 2) mantissa digits: `1.23E+04`.
  pub fn format_scientific(&self, n: f64, decimals: Option<u8>) -> String {
    let d = decimals.unwrap_or(2).min(MAX_DECIMALS) as usize;
    let s = format!("{n:.d$e}");
    let (mantissa, exp) = s.split_once('e').expect("exponent form");
    let exp: i32 = exp.parse().expect("exponent");
    let sign = if exp < 0 { '-' } else { '+' };
    let mantissa = mantissa.replace('.', &self.decimal.to_string());
    format!("{mantissa}E{sign}{:02}", exp.abs())
  }

  /// Typed currency (`$1,234.50`, `-$5`, `12 kr` with the configured symbol): the canonical
  /// number, or `None`.
  pub fn parse_currency(&self, s: &str) -> Option<String> {
    let t = s.trim();
    let (neg, t) = match t.strip_prefix('-') {
      Some(r) => (true, r.trim_start()),
      None => (false, t),
    };
    let sym = self.currency.trim();
    let body = if self.currency_after {
      t.strip_suffix(sym)?
    } else {
      t.strip_prefix(sym)?
    };
    let n = self.canonicalize(body.trim())?;
    if n.starts_with('-') {
      return None;
    }
    Some(if neg { format!("-{n}") } else { n })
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
    if raw.starts_with(['=', '\'']) {
      return raw.to_string();
    }
    let is_number = value::parse_number(raw.trim()).is_some();
    if !is_number {
      date::localize(raw, self.date)
    } else if self.decimal == '.' {
      raw.to_string()
    } else {
      raw.replace('.', &self.decimal.to_string())
    }
  }
}

/// A value as displayed in a cell: numbers by the format's number kind (percent and currency
/// with decimals and grouping, scientific, date in the configured style, time) or with
/// decimals, grouping and the configured separators; everything else as is. A date out of
/// range shows `#####`.
/// A number shown in General format (also a percentage without set decimals) that does not
/// fit, like common spreadsheets: fewer decimals (rounded, trailing zeros dropped) until it fits, then
/// scientific notation; `None` when nothing fits (the caller shows `#`s) or when the
/// format fixes the decimals (`decimals`, a code, currency, dates). `fits` measures.
pub fn fit_number(
  v: &Value,
  f: &Format,
  numbers: &NumberSettings,
  fits: impl Fn(&str) -> bool,
) -> Option<String> {
  let Value::Number(n) = v else { return None };
  let kind = f.number.unwrap_or(NumberKind::General);
  if f.code.is_some()
    || f.decimals.is_some()
    || !matches!(kind, NumberKind::General | NumberKind::Percent)
  {
    return None;
  }
  // Trailing zeros of the decimals go, like the General display.
  let trim = |s: String| -> String {
    let (body, suffix) = match s.strip_suffix('%') {
      Some(b) => (b.to_string(), "%"),
      None => (s.clone(), ""),
    };
    if !body.contains(numbers.decimal) || body.contains(['E', 'e']) {
      return s;
    }
    let body = body.trim_end_matches('0').trim_end_matches(numbers.decimal);
    format!("{body}{suffix}")
  };
  for d in (0..=9u8).rev() {
    let s = trim(display_value(
      v,
      &Format {
        decimals: Some(d),
        ..*f
      },
      numbers,
    ));
    // A number that is not zero is never shown as 0.
    let all_zero = !s.chars().any(|c| c.is_ascii_digit() && c != '0');
    if fits(&s) && !(all_zero && *n != 0.0) {
      return Some(s);
    }
  }
  if n.abs() >= 1.0 || kind == NumberKind::General {
    for d in (0..=5u8).rev() {
      let sci = Format {
        number: Some(NumberKind::Scientific),
        decimals: Some(d),
        ..*f
      };
      let s = display_value(v, &sci, numbers);
      if fits(&s) {
        return Some(s);
      }
    }
  }
  None
}

pub fn display_value(v: &Value, f: &Format, numbers: &NumberSettings) -> String {
  if let Some(code) = f.code
    && let Some((s, _)) = crate::numfmt::render(&code.text(), v, numbers)
  {
    return s;
  }
  let Value::Number(n) = v else {
    return v.display();
  };
  let thousands = f.thousands.unwrap_or(false);
  let parts = || date::parts(*n);
  let shown = match f.number.unwrap_or(NumberKind::General) {
    NumberKind::General => None,
    NumberKind::Percent => {
      return format!(
        "{}%",
        numbers.format_number(n * 100.0, f.decimals, thousands)
      );
    }
    NumberKind::Currency => return numbers.format_currency(*n, f.decimals, f.thousands),
    NumberKind::Scientific => return numbers.format_scientific(*n, f.decimals),
    NumberKind::Date => parts().map(|p| numbers.date.show(p.ymd)),
    NumberKind::Time => parts().map(|p| {
      let (h, m, s) = p.hms;
      format!("{h:02}:{m:02}:{s:02}")
    }),
    NumberKind::DateTime => parts().map(|p| {
      let (h, m, _) = p.hms;
      format!("{} {h:02}:{m:02}", numbers.date.show(p.ymd))
    }),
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

  #[test]
  fn general_numbers_fit_by_losing_decimals() {
    let ns = NumberSettings::default();
    let fit = |n: f64, f: &Format, w: usize| {
      fit_number(&Value::Number(n), f, &ns, |t| t.chars().count() <= w)
    };
    let general = Format::default();
    assert_eq!(
      fit(32775.8693612916, &general, 10).as_deref(),
      Some("32775.8694")
    );
    assert_eq!(fit(32775.8693612916, &general, 5).as_deref(), Some("32776"));
    assert_eq!(fit(32775.8693612916, &general, 4), None, "nothing fits: #s");
    assert_eq!(
      fit(-1073.6432460243, &general, 8).as_deref(),
      Some("-1073.64")
    );
    assert_eq!(
      fit(0.30000000004, &general, 6).as_deref(),
      Some("0.3"),
      "trailing zeros go"
    );
    assert_eq!(
      fit(1234567890123.0, &general, 9).as_deref(),
      Some("1.235E+12")
    );
    assert_eq!(
      fit(-0.0001234, &general, 6).as_deref(),
      Some("-1E-04"),
      "never -0"
    );
    let percent = Format {
      number: Some(NumberKind::Percent),
      ..Default::default()
    };
    assert_eq!(fit(0.0077014725, &percent, 6).as_deref(), Some("0.77%"));
    // Formats with fixed decimals are not changed.
    let two = Format {
      decimals: Some(2),
      ..Default::default()
    };
    assert_eq!(fit(32775.87, &two, 4), None);
    let money = Format {
      number: Some(NumberKind::Currency),
      ..Default::default()
    };
    assert_eq!(fit(32775.87, &money, 4), None);
  }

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
    assert_eq!(show(60.0, &f(NumberKind::Date)), "1900-02-29");
    assert_eq!(show(1234.5, &f(NumberKind::Currency)), "$1,234.50");
    assert_eq!(show(-0.004, &f(NumberKind::Currency)), "$0.00");
    assert_eq!(show(-5.0, &f(NumberKind::Currency)), "-$5.00");
    assert_eq!(show(12345.678, &f(NumberKind::Scientific)), "1.23E+04");
    assert_eq!(show(0.000123, &f(NumberKind::Scientific)), "1.23E-04");
    assert_eq!(show(0.0, &f(NumberKind::Scientific)), "0.00E+00");
    let sci0 = Format {
      decimals: Some(0),
      ..f(NumberKind::Scientific)
    };
    assert_eq!(show(-5e100, &sci0), "-5E+100");
    let nok = eu()
      .with_currency_and_date(" kr", "after", "dd.mm.yyyy")
      .unwrap();
    let shown = |n: f64, k| display_value(&Value::Number(n), &f(k), &nok);
    assert_eq!(shown(-1234.5, NumberKind::Currency), "-1.234,50 kr");
    assert_eq!(shown(1.5, NumberKind::Scientific), "1,50E+00");
    assert_eq!(shown(46365.75, NumberKind::Date), "09.12.2026");
    assert_eq!(shown(46365.75, NumberKind::DateTime), "09.12.2026 18:00");
    let no_group = Format {
      thousands: Some(false),
      ..f(NumberKind::Currency)
    };
    assert_eq!(show(1234.0, &no_group), "$1234.00");
  }

  #[test]
  fn currency_and_date_settings() {
    let us = NumberSettings::default();
    assert_eq!(us.parse_currency("$1,234.50").as_deref(), Some("1234.50"));
    assert_eq!(us.parse_currency("-$5").as_deref(), Some("-5"));
    assert_eq!(us.parse_currency("$-5"), None);
    assert_eq!(us.parse_currency("5$"), None);
    assert_eq!(us.parse_currency("$abc"), None);
    let nok = eu()
      .with_currency_and_date(" kr", "after", "dd.mm.yyyy")
      .unwrap();
    assert_eq!(nok.parse_currency("1.234,5 kr").as_deref(), Some("1234.5"));
    assert_eq!(nok.parse_currency("12kr").as_deref(), Some("12"));
    assert_eq!(nok.localize("2026-12-09"), "09.12.2026");
    assert_eq!(nok.localize("1.5"), "1,5");
    assert!(
      us.clone()
        .with_currency_and_date("$", "middle", "yyyy-mm-dd")
        .is_err()
    );
    assert!(
      us.clone()
        .with_currency_and_date("", "before", "yyyy-mm-dd")
        .is_err()
    );
    assert!(
      us.with_currency_and_date("$", "before", "dd-mm-yy")
        .is_err()
    );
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
