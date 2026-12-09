//! Conditional formats: rules that format cells of a range when a condition holds (see
//! CLAUDE.md "Conditional formatting"). Evaluation lives in `workbook`.

use crate::address::CellAddr;
use crate::format::Format;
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
}

impl RuleKind {
  pub const ALL: [RuleKind; 21] = [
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
      | RuleKind::EvenColumns => 0,
      _ => 1,
    }
  }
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
