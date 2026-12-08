//! Cell addressing in `<COL><ROW>` format, e.g. `A1`, `AA100`.
//!
//! Internally columns and rows are 0-based; in text they are letters (base-26) and 1-based numbers.

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct CellAddr {
  pub col: u32,
  pub row: u32,
}

impl CellAddr {
  pub const fn new(col: u32, row: u32) -> Self {
    Self { col, row }
  }

  /// Parse `A1`, `aa100` (case-insensitive). `$` markers are handled by the formula parser.
  pub fn parse(s: &str) -> Option<Self> {
    let split = s.find(|c: char| !c.is_ascii_alphabetic())?;
    let (letters, digits) = s.split_at(split);
    let col = col_from_letters(letters)?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
      return None;
    }
    let row: u32 = digits.parse().ok()?;
    if row == 0 {
      return None;
    }
    Some(Self::new(col, row - 1))
  }
}

impl fmt::Display for CellAddr {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    write!(f, "{}{}", col_to_letters(self.col), self.row + 1)
  }
}

/// `A` -> 0, `Z` -> 25, `AA` -> 26.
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
  Some(n - 1)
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
  }
}
