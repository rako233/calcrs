//! Data validation: rules for what may be typed into a range (see CLAUDE.md "Data
//! validation"). Checked when an edit is confirmed; bounds and custom formulas are evaluated
//! like conditional format rules (`Workbook::validation_ok`).

use crate::address::CellAddr;

/// What a rule allows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValidationKind {
  /// One of a list: `a,b,c`, or `=A1:A5` / `=Name` (the values of a range).
  List,
  /// A whole number between the bounds.
  Whole,
  /// A number between the bounds.
  Decimal,
  /// A date between the bounds.
  Date,
  /// Text whose length is between the bounds.
  TextLength,
  /// A formula (for the range's top-left cell) that must be TRUE.
  Custom,
}

impl ValidationKind {
  pub const ALL: [ValidationKind; 6] = [
    ValidationKind::List,
    ValidationKind::Whole,
    ValidationKind::Decimal,
    ValidationKind::Date,
    ValidationKind::TextLength,
    ValidationKind::Custom,
  ];

  pub fn name(self) -> &'static str {
    match self {
      ValidationKind::List => "list",
      ValidationKind::Whole => "whole",
      ValidationKind::Decimal => "decimal",
      ValidationKind::Date => "date",
      ValidationKind::TextLength => "text_length",
      ValidationKind::Custom => "custom",
    }
  }

  pub fn parse(s: &str) -> Option<Self> {
    Self::ALL
      .into_iter()
      .find(|k| k.name().eq_ignore_ascii_case(s.trim()))
  }

  /// Whether the rule has a minimum and a maximum (otherwise one value).
  pub fn bounded(self) -> bool {
    matches!(
      self,
      ValidationKind::Whole
        | ValidationKind::Decimal
        | ValidationKind::Date
        | ValidationKind::TextLength
    )
  }
}

/// A validation rule on a range.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Validation {
  pub lo: CellAddr,
  pub hi: CellAddr,
  pub kind: ValidationKind,
  /// List source or formula in `[0]`; minimum and maximum for bounded kinds (empty = no
  /// bound; literals with `.` as decimal point, ISO dates, or `=formulas`).
  pub values: [String; 2],
  /// Stop: invalid input is refused; otherwise only a warning.
  pub stop: bool,
}

impl Validation {
  pub fn contains(&self, a: CellAddr) -> bool {
    a.col >= self.lo.col && a.col <= self.hi.col && a.row >= self.lo.row && a.row <= self.hi.row
  }

  /// The rule in words, for the status line and messages.
  pub fn describe(&self) -> String {
    let [a, b] = [self.values[0].trim(), self.values[1].trim()];
    let between = |what: &str| match (a.is_empty(), b.is_empty()) {
      (false, false) => format!("{what} from {a} to {b}"),
      (false, true) => format!("{what} of at least {a}"),
      (true, false) => format!("{what} of at most {b}"),
      (true, true) => format!("any {what}"),
    };
    match self.kind {
      ValidationKind::List => format!("one of: {a}"),
      ValidationKind::Whole => between("a whole number"),
      ValidationKind::Decimal => between("a number"),
      ValidationKind::Date => between("a date"),
      ValidationKind::TextLength => between("a text length"),
      ValidationKind::Custom => format!("{a} must be TRUE"),
    }
  }

  /// Check the rule's own values: a list or formula is given, a list/formula source with
  /// `=` parses, bounds are numbers, dates or formulas, min not above max.
  pub fn check(&self) -> Result<(), String> {
    let first = self.values[0].trim();
    match self.kind {
      ValidationKind::List | ValidationKind::Custom if first.is_empty() => {
        Err("Enter the allowed values or a formula".into())
      }
      ValidationKind::Custom | ValidationKind::List if first.starts_with('=') => {
        crate::formula::parse(&first[1..])
          .map(|_| ())
          .map_err(|e| format!("Formula error: {}", e.0))
      }
      ValidationKind::Custom => crate::formula::parse(first)
        .map(|_| ())
        .map_err(|e| format!("Formula error: {}", e.0)),
      ValidationKind::List => Ok(()),
      _ => {
        let bound = |t: &str| -> Result<Option<f64>, String> {
          let t = t.trim();
          if t.is_empty() || t.starts_with('=') {
            return Ok(None);
          }
          match crate::value::Value::from_literal(t) {
            crate::value::Value::Number(n) => Ok(Some(n)),
            _ => Err(format!("'{t}' is not a number or date")),
          }
        };
        if let (Some(a), Some(b)) = (bound(&self.values[0])?, bound(&self.values[1])?)
          && a > b
        {
          return Err("The minimum is above the maximum".into());
        }
        Ok(())
      }
    }
  }
}
