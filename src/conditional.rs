//! Conditional formats: rules that format cells of a range when a condition holds (see
//! CLAUDE.md "Conditional formatting"). Evaluation lives in `workbook`.

use crate::address::CellAddr;
use crate::format::{Color, Format};
use crate::formula::{self, Expr};

/// What a rule tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleKind {
  Greater,
  Less,
  GreaterEq,
  LessEq,
  Equal,
  NotEqual,
  Between,
  NotBetween,
  Contains,
  NotContains,
  BeginsWith,
  EndsWith,
  Blank,
  NotBlank,
  Error,
  NoError,
  OddRows,
  EvenRows,
  OddColumns,
  EvenColumns,
  Formula,
  TopN,
  BottomN,
  TopPercent,
  BottomPercent,
  AboveAverage,
  BelowAverage,
  Duplicate,
  Unique,
  ColorScale,
  DataBar,
  IconSet,
}

impl RuleKind {
  pub const ALL: [RuleKind; 32] = [
    RuleKind::Greater,
    RuleKind::Less,
    RuleKind::GreaterEq,
    RuleKind::LessEq,
    RuleKind::Equal,
    RuleKind::NotEqual,
    RuleKind::Between,
    RuleKind::NotBetween,
    RuleKind::Contains,
    RuleKind::NotContains,
    RuleKind::BeginsWith,
    RuleKind::EndsWith,
    RuleKind::Blank,
    RuleKind::NotBlank,
    RuleKind::Error,
    RuleKind::NoError,
    RuleKind::OddRows,
    RuleKind::EvenRows,
    RuleKind::OddColumns,
    RuleKind::EvenColumns,
    RuleKind::Formula,
    RuleKind::TopN,
    RuleKind::BottomN,
    RuleKind::TopPercent,
    RuleKind::BottomPercent,
    RuleKind::AboveAverage,
    RuleKind::BelowAverage,
    RuleKind::Duplicate,
    RuleKind::Unique,
    RuleKind::ColorScale,
    RuleKind::DataBar,
    RuleKind::IconSet,
  ];

  /// Name in the file.
  pub fn name(self) -> &'static str {
    match self {
      RuleKind::Greater => "greater_than",
      RuleKind::Less => "less_than",
      RuleKind::GreaterEq => "greater_or_equal",
      RuleKind::LessEq => "less_or_equal",
      RuleKind::Equal => "equal",
      RuleKind::NotEqual => "not_equal",
      RuleKind::Between => "between",
      RuleKind::NotBetween => "not_between",
      RuleKind::Contains => "text_contains",
      RuleKind::NotContains => "text_not_contains",
      RuleKind::BeginsWith => "begins_with",
      RuleKind::EndsWith => "ends_with",
      RuleKind::Blank => "blank",
      RuleKind::NotBlank => "not_blank",
      RuleKind::Error => "error",
      RuleKind::NoError => "no_error",
      RuleKind::OddRows => "odd_rows",
      RuleKind::EvenRows => "even_rows",
      RuleKind::OddColumns => "odd_columns",
      RuleKind::EvenColumns => "even_columns",
      RuleKind::Formula => "formula",
      RuleKind::TopN => "top_n",
      RuleKind::BottomN => "bottom_n",
      RuleKind::TopPercent => "top_percent",
      RuleKind::BottomPercent => "bottom_percent",
      RuleKind::AboveAverage => "above_average",
      RuleKind::BelowAverage => "below_average",
      RuleKind::Duplicate => "duplicate",
      RuleKind::Unique => "unique",
      RuleKind::ColorScale => "color_scale",
      RuleKind::DataBar => "data_bar",
      RuleKind::IconSet => "icon_set",
    }
  }

  pub fn parse(s: &str) -> Option<Self> {
    Self::ALL
      .into_iter()
      .find(|k| k.name().eq_ignore_ascii_case(s.trim()))
  }

  /// Label in the rule dialog.
  pub fn label(self) -> &'static str {
    match self {
      RuleKind::Greater => "cell value >",
      RuleKind::Less => "cell value <",
      RuleKind::GreaterEq => "cell value >=",
      RuleKind::LessEq => "cell value <=",
      RuleKind::Equal => "cell value =",
      RuleKind::NotEqual => "cell value <>",
      RuleKind::Between => "cell value between",
      RuleKind::NotBetween => "cell value not between",
      RuleKind::Contains => "text contains",
      RuleKind::NotContains => "text does not contain",
      RuleKind::BeginsWith => "text begins with",
      RuleKind::EndsWith => "text ends with",
      RuleKind::Blank => "blank",
      RuleKind::NotBlank => "not blank",
      RuleKind::Error => "error",
      RuleKind::NoError => "no error",
      RuleKind::OddRows => "odd rows (1st, 3rd, ...)",
      RuleKind::EvenRows => "even rows (2nd, 4th, ...)",
      RuleKind::OddColumns => "odd columns (1st, 3rd, ...)",
      RuleKind::EvenColumns => "even columns (2nd, 4th, ...)",
      RuleKind::Formula => "formula is true",
      RuleKind::TopN => "top N values",
      RuleKind::BottomN => "bottom N values",
      RuleKind::TopPercent => "top N % values",
      RuleKind::BottomPercent => "bottom N % values",
      RuleKind::AboveAverage => "above average",
      RuleKind::BelowAverage => "below average",
      RuleKind::Duplicate => "duplicate values",
      RuleKind::Unique => "unique values",
      RuleKind::ColorScale => "color scale",
      RuleKind::DataBar => "data bar",
      RuleKind::IconSet => "icon set",
    }
  }

  /// How many values the rule takes (0, 1 or 2).
  pub fn values(self) -> usize {
    match self {
      RuleKind::Between | RuleKind::NotBetween => 2,
      RuleKind::Blank
      | RuleKind::NotBlank
      | RuleKind::Error
      | RuleKind::NoError
      | RuleKind::OddRows
      | RuleKind::EvenRows
      | RuleKind::OddColumns
      | RuleKind::EvenColumns
      | RuleKind::AboveAverage
      | RuleKind::BelowAverage
      | RuleKind::Duplicate
      | RuleKind::Unique => 0,
      _ => 1,
    }
  }

  /// Rules that draw on their own (color, bar, icon) and need no format.
  pub fn is_visual(self) -> bool {
    matches!(
      self,
      RuleKind::ColorScale | RuleKind::DataBar | RuleKind::IconSet
    )
  }

  /// Label of the value fields in the rule dialog.
  pub fn value_labels(self) -> [&'static str; 2] {
    match self {
      RuleKind::Between | RuleKind::NotBetween => ["From", "To"],
      RuleKind::TopN | RuleKind::BottomN => ["Count", ""],
      RuleKind::TopPercent | RuleKind::BottomPercent => ["Percent", ""],
      RuleKind::ColorScale => ["Colors", ""],
      RuleKind::DataBar => ["Color", ""],
      RuleKind::IconSet => ["Icons", ""],
      RuleKind::Formula => ["Formula", ""],
      _ => ["Value", ""],
    }
  }

  /// Value the rule dialog fills in when this kind is chosen.
  pub fn default_value(self) -> &'static str {
    match self {
      RuleKind::TopN | RuleKind::BottomN | RuleKind::TopPercent | RuleKind::BottomPercent => "10",
      RuleKind::ColorScale => "red yellow green",
      RuleKind::DataBar => "blue",
      RuleKind::IconSet => "arrows",
      _ => "",
    }
  }
}

/// Icon sets: name and the icons for the top, middle and bottom third of the range's values
/// (colored green, yellow, red).
pub const ICON_SETS: [(&str, [char; 3]); 3] = [
  ("arrows", ['↑', '→', '↓']),
  ("triangles", ['▲', '▬', '▼']),
  ("circles", ['●', '●', '●']),
];

/// Colors of the icon thirds: green, yellow, red (ANSI).
pub const ICON_COLORS: [Color; 3] = [Color::Ansi(2), Color::Ansi(3), Color::Ansi(1)];

/// Colors of a color scale: 2 or 3 names or `#rrggbb`, separated by spaces or commas.
pub fn parse_colors(s: &str) -> Option<Vec<Color>> {
  let colors: Option<Vec<Color>> = s
    .split([' ', ','])
    .filter(|w| !w.is_empty())
    .map(|w| Color::parse(w).filter(|c| *c != Color::Default))
    .collect();
  colors.filter(|c| (2..=3).contains(&c.len()))
}

/// RGB of a color for blending (ANSI colors with the usual xterm values).
pub fn rgb(c: Color) -> (u8, u8, u8) {
  const ANSI: [(u8, u8, u8); 16] = [
    (0, 0, 0),
    (205, 0, 0),
    (0, 205, 0),
    (205, 205, 0),
    (0, 0, 238),
    (205, 0, 205),
    (0, 205, 205),
    (229, 229, 229),
    (127, 127, 127),
    (255, 0, 0),
    (0, 255, 0),
    (255, 255, 0),
    (92, 92, 255),
    (255, 0, 255),
    (0, 255, 255),
    (255, 255, 255),
  ];
  match c {
    Color::Rgb(r, g, b) => (r, g, b),
    Color::Ansi(i) => ANSI[i as usize % 16],
    Color::Default => (0, 0, 0),
  }
}

/// The color at `t` (0..=1) of a scale through `colors`, evenly spaced.
pub fn blend(colors: &[Color], t: f64) -> Color {
  let t = t.clamp(0.0, 1.0);
  let segments = (colors.len() - 1) as f64;
  let i = ((t * segments).floor() as usize).min(colors.len() - 2);
  let local = t * segments - i as f64;
  let (a, b) = (rgb(colors[i]), rgb(colors[i + 1]));
  let mix = |x: u8, y: u8| (x as f64 + (y as f64 - x as f64) * local).round() as u8;
  Color::Rgb(mix(a.0, b.0), mix(a.1, b.1), mix(a.2, b.2))
}

/// A conditional format: when `kind` (with its values) holds for a cell of `lo..=hi`, the
/// cell gets `format`. Values are literals (`.` as decimal point) or `=formulas`, written for
/// the top-left cell (relative references move with the cell, like common spreadsheets).
#[derive(Debug, Clone, PartialEq)]
pub struct CondFormat {
  pub lo: CellAddr,
  pub hi: CellAddr,
  pub kind: RuleKind,
  pub values: [String; 2],
  pub format: Format,
  /// Parsed `=formulas` of `values` (`Some(Err)` = syntax error: never matches).
  exprs: [Option<Result<Expr, ()>>; 2],
}

impl CondFormat {
  pub fn new(
    lo: CellAddr,
    hi: CellAddr,
    kind: RuleKind,
    values: [String; 2],
    format: Format,
  ) -> Self {
    let lo2 = CellAddr::new(lo.col.min(hi.col), lo.row.min(hi.row));
    let hi2 = CellAddr::new(lo.col.max(hi.col), lo.row.max(hi.row));
    let parse = |v: &str| {
      let src = if kind == RuleKind::Formula {
        v.strip_prefix('=').unwrap_or(v)
      } else {
        v.strip_prefix('=')?
      };
      Some(formula::parse(src).map_err(|_| ()))
    };
    let exprs = [parse(&values[0]), parse(&values[1])];
    Self {
      lo: lo2,
      hi: hi2,
      kind,
      values,
      format,
      exprs,
    }
  }

  /// The same rule with other values (formulas parsed again).
  pub fn with_values(&self, values: [String; 2]) -> Self {
    Self::new(self.lo, self.hi, self.kind, values, self.format)
  }

  pub fn with_rect(&self, lo: CellAddr, hi: CellAddr) -> Self {
    Self::new(lo, hi, self.kind, self.values.clone(), self.format)
  }

  /// The part `lo..=hi` of this rule's range as a rule of its own that formats its cells the
  /// same way: relative references in formulas shift to the new top-left, and banding swaps
  /// odd/even when the part starts an odd number of rows/columns in.
  pub fn piece(&self, lo: CellAddr, hi: CellAddr) -> Self {
    let (dc, dr) = (
      lo.col as i64 - self.lo.col as i64,
      lo.row as i64 - self.lo.row as i64,
    );
    let values = self.values.clone().map(|v| match v.strip_prefix('=') {
      Some(f) => format!("={}", formula::shift_references(f, dc, dr)),
      None if self.kind == RuleKind::Formula => formula::shift_references(&v, dc, dr),
      None => v,
    });
    let kind = match self.kind {
      RuleKind::OddRows if dr % 2 != 0 => RuleKind::EvenRows,
      RuleKind::EvenRows if dr % 2 != 0 => RuleKind::OddRows,
      RuleKind::OddColumns if dc % 2 != 0 => RuleKind::EvenColumns,
      RuleKind::EvenColumns if dc % 2 != 0 => RuleKind::OddColumns,
      k => k,
    };
    Self::new(lo, hi, kind, values, self.format)
  }

  pub fn contains(&self, a: CellAddr) -> bool {
    (self.lo.col..=self.hi.col).contains(&a.col) && (self.lo.row..=self.hi.row).contains(&a.row)
  }

  pub fn expr(&self, i: usize) -> Option<&Result<Expr, ()>> {
    self.exprs[i].as_ref()
  }

  /// Check the values of a rule: counts, percentages, colors and icon set names.
  pub fn check(&self) -> Result<(), String> {
    let v = self.values[0].trim();
    match self.kind {
      RuleKind::TopN | RuleKind::BottomN => match v.parse::<usize>() {
        Ok(n) if n >= 1 => Ok(()),
        _ => Err(format!("Count must be a whole number from 1: {v}")),
      },
      RuleKind::TopPercent | RuleKind::BottomPercent => match v.parse::<f64>() {
        Ok(p) if p > 0.0 && p <= 100.0 => Ok(()),
        _ => Err(format!("Percent must be from 1 to 100: {v}")),
      },
      RuleKind::ColorScale => parse_colors(v)
        .map(|_| ())
        .ok_or_else(|| format!("Two or three colors (names or #rrggbb): {v}")),
      RuleKind::DataBar => Color::parse(v)
        .filter(|c| *c != Color::Default)
        .map(|_| ())
        .ok_or_else(|| format!("Not a color: {v}")),
      RuleKind::IconSet => {
        let names: Vec<&str> = ICON_SETS.iter().map(|(n, _)| *n).collect();
        if names.contains(&v.to_ascii_lowercase().as_str()) {
          Ok(())
        } else {
          Err(format!("Icon set must be one of {}", names.join(", ")))
        }
      }
      _ => Ok(()),
    }
  }

  /// Short description for the rules manager: `value > 10`, `even rows`, ...
  pub fn describe(&self) -> String {
    let [a, b] = &self.values;
    match self.kind.values() {
      0 => self
        .kind
        .label()
        .split(" (")
        .next()
        .unwrap_or("")
        .to_string(),
      1 if self.kind == RuleKind::Formula => {
        format!("formula {}{a}", if a.starts_with('=') { "" } else { "=" })
      }
      1 if matches!(self.kind, RuleKind::TopN | RuleKind::BottomN) => {
        self.kind.label().replace('N', a)
      }
      1 if matches!(self.kind, RuleKind::TopPercent | RuleKind::BottomPercent) => {
        self.kind.label().replace("N ", a)
      }
      1 => format!("{} {a}", self.kind.label()),
      _ => format!("{} {a} and {b}", self.kind.label()),
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn kinds_and_descriptions() {
    for k in RuleKind::ALL {
      assert_eq!(RuleKind::parse(k.name()), Some(k));
    }
    let a = CellAddr::new;
    let r = |k, v: &str, w: &str| {
      CondFormat::new(a(2, 5), a(0, 1), k, [v.into(), w.into()], Format::default())
    };
    let between = r(RuleKind::Between, "1", "=$F$1");
    assert_eq!((between.lo, between.hi), (a(0, 1), a(2, 5)), "normalized");
    assert_eq!(between.describe(), "cell value between 1 and =$F$1");
    assert!(between.expr(0).is_none() && between.expr(1).unwrap().is_ok());
    assert_eq!(r(RuleKind::EvenRows, "", "").describe(), "even rows");
    let f = r(RuleKind::Formula, "B2>3", "");
    assert_eq!(f.describe(), "formula =B2>3");
    assert!(f.expr(0).unwrap().is_ok(), "formula without '='");
    assert!(r(RuleKind::Formula, "=1+", "").expr(0).unwrap().is_err());
    // Pieces keep formatting the same cells.
    let odd = r(RuleKind::OddRows, "", "");
    assert_eq!(odd.piece(a(0, 2), a(2, 5)).kind, RuleKind::EvenRows);
    assert_eq!(odd.piece(a(1, 3), a(2, 5)).kind, RuleKind::OddRows);
    let f = r(RuleKind::Formula, "B2>$C$1", "").piece(a(1, 3), a(2, 5));
    assert_eq!(f.values[0], "C4>$C$1");
    let b = between.piece(a(0, 2), a(2, 5));
    assert_eq!(b.values, ["1".to_string(), "=$F$1".to_string()]);
  }
}
