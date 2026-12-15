//! AutoFilter: a header row over a range; per column the allowed values and/or a condition.
//! Rows of the range that do not pass are hidden (see `Workbook::row_hidden`).

use std::collections::{BTreeMap, BTreeSet};

use crate::address::CellAddr;
use crate::format::{Format, NumberSettings, display_value};
use crate::value::Value;

/// What one column lets through. Both parts must hold.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ColumnFilter {
  /// Allowed values as shown (see `value_key`); `None` = all.
  pub values: Option<BTreeSet<String>>,
  /// A condition like the `*IF` functions' criteria (`>10`, `<>x`, `a*`); empty = none.
  pub condition: String,
}

impl ColumnFilter {
  pub fn is_empty(&self) -> bool {
    self.values.is_none() && self.condition.trim().is_empty()
  }

  pub fn passes(&self, v: &Value, key: &str) -> bool {
    self.values.as_ref().is_none_or(|set| set.contains(key))
      && (self.condition.trim().is_empty()
        || crate::formula::criterion_matches(self.condition.trim(), v))
  }
}

/// An AutoFilter: the range (its first row is the header) and the filters by column.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutoFilter {
  pub lo: CellAddr,
  pub hi: CellAddr,
  pub columns: BTreeMap<u32, ColumnFilter>,
}

impl AutoFilter {
  pub fn new(lo: CellAddr, hi: CellAddr) -> Self {
    Self {
      lo,
      hi,
      columns: BTreeMap::new(),
    }
  }

  /// Whether a row is one the filter can hide (in the range, below the header).
  pub fn covers_row(&self, row: u32) -> bool {
    row > self.lo.row && row <= self.hi.row
  }

  pub fn has_column(&self, col: u32) -> bool {
    col >= self.lo.col && col <= self.hi.col
  }
}

/// A value as the filter lists and compares it: formatted with the default number settings
/// (ISO dates, `.` decimals), so the stored values do not depend on the configuration.
pub fn value_key(v: &Value, f: &Format) -> String {
  display_value(v, f, &NumberSettings::default())
}
