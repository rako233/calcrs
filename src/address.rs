//! Cell addressing in `<COL><ROW>` format, e.g. `A1`, `AA100`.
//!
//! Internally columns and rows are 0-based; in text they are letters (base-26) and 1-based numbers.

use std::fmt;

/// The size of a sheet: the last cell is `XFD1048576`.
pub const MAX_ROWS: u32 = 1_048_576;
pub const MAX_COLS: u32 = 16_384;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct CellAddr {
  pub col: u32,
  pub row: u32,
}

impl CellAddr {
  pub const fn new(col: u32, row: u32) -> Self {
    Self { col, row }
  }

  /// Whether a block of `width` x `height` cells from here on lies on the sheet.
  pub fn has_room(self, width: u32, height: u32) -> bool {
    u64::from(self.col) + u64::from(width) <= u64::from(MAX_COLS)
      && u64::from(self.row) + u64::from(height) <= u64::from(MAX_ROWS)
  }

  /// This cell, or the nearest one on the sheet when it lies beyond the edge.
  pub fn on_sheet(self) -> Self {
    Self::new(self.col.min(MAX_COLS - 1), self.row.min(MAX_ROWS - 1))
  }

  /// Parse `A1`, `aa100` (case-insensitive); `None` beyond the last row or column. `$` markers are handled by the formula parser.
  pub fn parse(s: &str) -> Option<Self> {
    let split = s.find(|c: char| !c.is_ascii_alphabetic())?;
    let (letters, digits) = s.split_at(split);
    let col = col_from_letters(letters)?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
      return None;
    }
    let row: u32 = digits.parse().ok()?;
    if row == 0 || row > MAX_ROWS {
      return None;
    }
    Some(Self::new(col, row - 1))
  }
}

/// The rectangle `lo..=hi` cut by `blo..=bhi`: the overlap, if any, and the rest as up to four
/// rectangles (full-width bands above and below the overlap, then left and right of it).
pub type Rect = (CellAddr, CellAddr);

pub fn split_rect((lo, hi): Rect, (blo, bhi): Rect) -> (Option<Rect>, Vec<Rect>) {
  let ilo = CellAddr::new(lo.col.max(blo.col), lo.row.max(blo.row));
  let ihi = CellAddr::new(hi.col.min(bhi.col), hi.row.min(bhi.row));
  if ilo.col > ihi.col || ilo.row > ihi.row {
    return (None, vec![(lo, hi)]);
  }
  let a = CellAddr::new;
  let mut rest = Vec::new();
  if lo.row < ilo.row {
    rest.push((lo, a(hi.col, ilo.row - 1)));
  }
  if ihi.row < hi.row {
    rest.push((a(lo.col, ihi.row + 1), hi));
  }
  if lo.col < ilo.col {
    rest.push((a(lo.col, ilo.row), a(ilo.col - 1, ihi.row)));
  }
  if ihi.col < hi.col {
    rest.push((a(ihi.col + 1, ilo.row), a(hi.col, ihi.row)));
  }
  (Some((ilo, ihi)), rest)
}

impl fmt::Display for CellAddr {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "{}{}", col_to_letters(self.col), self.row + 1)
  }
}

/// `A` -> 0, `Z` -> 25, `AA` -> 26; `None` beyond the last column (`XFD`).
pub fn col_from_letters(s: &str) -> Option<u32> {
  if s.is_empty() {
    return None;
  }
  let mut n: u32 = 0;
  for b in s.bytes() {
    if !b.is_ascii_alphabetic() {
      return None;
    }
    let d = (b.to_ascii_uppercase() - b'A') as u32 + 1;
    n = n.checked_mul(26)?.checked_add(d)?;
  }
  (n <= MAX_COLS).then(|| n - 1)
}

/// 0 -> `A`, 25 -> `Z`, 26 -> `AA`.
pub fn col_to_letters(mut col: u32) -> String {
  let mut out = Vec::new();
  loop {
    out.push(b'A' + (col % 26) as u8);
    if col < 26 {
      break;
    }
    col = col / 26 - 1;
  }
  out.reverse();
  String::from_utf8(out).expect("ASCII letters")
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn letters_roundtrip() {
    for (col, s) in [
      (0, "A"),
      (25, "Z"),
      (26, "AA"),
      (51, "AZ"),
      (52, "BA"),
      (701, "ZZ"),
      (702, "AAA"),
    ] {
      assert_eq!(col_to_letters(col), s);
      assert_eq!(col_from_letters(s), Some(col));
    }
  }

  #[test]
  fn parse_and_display() {
    assert_eq!(CellAddr::parse("A1"), Some(CellAddr::new(0, 0)));
    assert_eq!(CellAddr::parse("ab12"), Some(CellAddr::new(27, 11)));
    assert_eq!(CellAddr::new(27, 11).to_string(), "AB12");
  }

  #[test]
  fn parse_rejects_invalid() {
    for s in ["", "A", "1", "A0", "1A", "A1B", "A-1", "Ä1"] {
      assert_eq!(CellAddr::parse(s), None, "{s}");
    }
    // The last cell of a sheet.
    let last = CellAddr::new(MAX_COLS - 1, MAX_ROWS - 1);
    assert_eq!(CellAddr::parse("XFD1048576"), Some(last));
    for s in ["XFE1", "A1048577", "AAAA1", "A99999999999"] {
      assert_eq!(CellAddr::parse(s), None, "{s}");
    }
    assert!(last.has_room(1, 1) && !last.has_room(2, 1) && !last.has_room(1, 2));
  }

  #[test]
  fn splitting_rectangles() {
    let r = |a: &str, b: &str| (CellAddr::parse(a).unwrap(), CellAddr::parse(b).unwrap());
    let (inter, rest) = split_rect(r("A1", "D4"), r("B2", "C3"));
    assert_eq!(inter, Some(r("B2", "C3")));
    assert_eq!(
      rest,
      vec![r("A1", "D1"), r("A4", "D4"), r("A2", "A3"), r("D2", "D3")]
    );
    assert_eq!(
      split_rect(r("A1", "B2"), r("C1", "D9")),
      (None, vec![r("A1", "B2")])
    );
    assert_eq!(
      split_rect(r("B2", "C3"), r("A1", "Z9")),
      (Some(r("B2", "C3")), vec![])
    );
    let (inter, rest) = split_rect(r("A1", "A9"), r("A5", "C20"));
    assert_eq!((inter, rest), (Some(r("A5", "A9")), vec![r("A1", "A4")]));
  }
}
