//! Tables (like the usual "Format as table"): a named range with a header row, optional totals
//! row and banded rows; formulas refer to its parts by name (`Sales[Amount]`,
//! `Sales[@Amount]`, `Sales[[#Totals],[Amount]]`, see CLAUDE.md "Tables").

use crate::address::CellAddr;

#[derive(Debug, Clone, PartialEq)]
pub struct Table {
  pub name: String,
  /// The whole table: header row first, totals row last when `totals`.
  pub lo: CellAddr,
  pub hi: CellAddr,
  pub totals: bool,
  pub banded: bool,
}

/// Which rows a structured reference takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
  All,
  Data,
  Headers,
  Totals,
  ThisRow,
}

impl Table {
  /// First and last data row (between header and totals).
  pub fn data_rows(&self) -> (u32, u32) {
    let first = self.lo.row + 1;
    let last = if self.totals {
      self.hi.row - 1
    } else {
      self.hi.row
    };
    (first, last.max(first))
  }

  pub fn contains(&self, a: CellAddr) -> bool {
    a.col >= self.lo.col && a.col <= self.hi.col && a.row >= self.lo.row && a.row <= self.hi.row
  }

  /// A table name: like a named range's (letter or `_` first, no cell address).
  pub fn valid_name(name: &str) -> bool {
    crate::workbook::NamedRange::valid_name(name)
  }

  /// The cells of a structured reference `spec` (what is inside the brackets after the
  /// table name; empty = the data). `headers` are the column names, `row` the row of the
  /// formula (for `@`). Unknown columns or a `@` outside the data rows are `None`.
  pub fn resolve(&self, spec: &str, headers: &[String], row: u32) -> Option<(CellAddr, CellAddr)> {
    let spec = spec.trim();
    let mut part: Option<Part> = None;
    let mut cols: Option<(u32, u32)> = None;
    let col_of = |name: &str| -> Option<u32> {
      let name = name.trim();
      headers
        .iter()
        .position(|h| h.trim().eq_ignore_ascii_case(name))
        .map(|i| self.lo.col + i as u32)
    };
    let special = |s: &str| -> Option<Part> {
      match s.trim().to_ascii_lowercase().as_str() {
        "#all" => Some(Part::All),
        "#data" => Some(Part::Data),
        "#headers" => Some(Part::Headers),
        "#totals" => Some(Part::Totals),
        "#this row" | "@" => Some(Part::ThisRow),
        _ => None,
      }
    };
    if spec.is_empty() {
      part = Some(Part::Data);
    } else if !spec.starts_with('[') {
      // `Amount`, `#Totals`, `@Amount`.
      if let Some(p) = special(spec) {
        part = Some(p);
      } else if let Some(name) = spec.strip_prefix('@') {
        part = Some(Part::ThisRow);
        let c = col_of(name.trim_start_matches('[').trim_end_matches(']'))?;
        cols = Some((c, c));
      } else {
        let c = col_of(spec)?;
        cols = Some((c, c));
      }
    } else {
      // `[#Totals],[Amount]`, `[Amount]:[Tax]`, `@[Amount]`.
      for item in split_items(spec) {
        let item = item.trim();
        if let Some((a, b)) = item.split_once("]:[") {
          let (a, b) = (
            col_of(a.trim_start_matches('['))?,
            col_of(b.trim_end_matches(']'))?,
          );
          cols = Some((a.min(b), a.max(b)));
          continue;
        }
        let inner = item.trim_start_matches('[').trim_end_matches(']');
        if let Some(p) = special(inner) {
          part = Some(p);
        } else {
          let c = col_of(inner)?;
          cols = Some((c, c));
        }
      }
    }
    let (c0, c1) = cols.unwrap_or((self.lo.col, self.hi.col));
    let (d0, d1) = self.data_rows();
    let (r0, r1) = match part.unwrap_or(Part::Data) {
      Part::All => (self.lo.row, self.hi.row),
      Part::Data => (d0, d1),
      Part::Headers => (self.lo.row, self.lo.row),
      Part::Totals if self.totals => (self.hi.row, self.hi.row),
      Part::Totals => return None,
      Part::ThisRow if (d0..=d1).contains(&row) => (row, row),
      Part::ThisRow => return None,
    };
    Some((CellAddr::new(c0, r0), CellAddr::new(c1, r1)))
  }
}

/// `[a],[b]:[c]` -> `[a]`, `[b]:[c]` (commas between bracket groups at depth 0).
fn split_items(spec: &str) -> Vec<String> {
  let mut out = Vec::new();
  let mut depth = 0;
  let mut cur = String::new();
  for ch in spec.chars() {
    match ch {
      '[' => depth += 1,
      ']' => depth -= 1,
      ',' if depth == 0 => {
        out.push(std::mem::take(&mut cur));
        continue;
      }
      _ => {}
    }
    cur.push(ch);
  }
  if !cur.trim().is_empty() {
    out.push(cur);
  }
  out
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn structured_references() {
    let t = Table {
      name: "Sales".into(),
      lo: CellAddr::new(1, 2),
      hi: CellAddr::new(3, 7),
      totals: true,
      banded: true,
    };
    let h: Vec<String> = ["Item", "Amount", "Tax"].map(String::from).to_vec();
    let a = |c, r| CellAddr::new(c, r);
    assert_eq!(t.resolve("", &h, 0), Some((a(1, 3), a(3, 6))), "data");
    assert_eq!(t.resolve("Amount", &h, 0), Some((a(2, 3), a(2, 6))));
    assert_eq!(
      t.resolve("amount", &h, 0),
      Some((a(2, 3), a(2, 6))),
      "no case"
    );
    assert_eq!(t.resolve("#All", &h, 0), Some((a(1, 2), a(3, 7))));
    assert_eq!(t.resolve("#Headers", &h, 0), Some((a(1, 2), a(3, 2))));
    assert_eq!(
      t.resolve("[#Totals],[Tax]", &h, 0),
      Some((a(3, 7), a(3, 7)))
    );
    assert_eq!(t.resolve("[Amount]:[Tax]", &h, 0), Some((a(2, 3), a(3, 6))));
    assert_eq!(t.resolve("@Amount", &h, 4), Some((a(2, 4), a(2, 4))));
    assert_eq!(t.resolve("@[Amount]", &h, 4), Some((a(2, 4), a(2, 4))));
    assert_eq!(
      t.resolve("@Amount", &h, 7),
      None,
      "the totals row is no data row"
    );
    assert_eq!(t.resolve("Price", &h, 0), None);
  }
}
