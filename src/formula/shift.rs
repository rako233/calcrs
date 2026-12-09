//! Moving relative references when a formula is copied (see CLAUDE.md "Copy and paste").
//!
//! Works on the source text, so spacing, function name case and everything else the user typed
//! stays as it is; only the references change.

use super::parser::CellRef;
use crate::address::{CellAddr, col_to_letters};

/// Shift the relative parts of all cell references in a formula (source without `=`) by
/// `dc` columns and `dr` rows. `$` parts stay. A reference that would leave the sheet becomes
/// `#REF!` (a whole range if one of its ends leaves; a sheet prefix goes with it).
pub fn shift_references(src: &str, dc: i64, dr: i64) -> String {
  let chars: Vec<char> = src.chars().collect();
  let n = chars.len();
  let skip_ws = |mut j: usize| {
    while j < n && chars[j].is_whitespace() {
      j += 1;
    }
    j
  };
  let ident_end = |mut j: usize| {
    while j < n && (chars[j].is_alphanumeric() || matches!(chars[j], '_' | '$' | '.')) {
      j += 1;
    }
    j
  };
  let text = |a: usize, b: usize| chars[a..b].iter().collect::<String>();

  let mut out = String::with_capacity(src.len());
  // Where the sheet prefix (`Sheet2!`, `'My Sheet'!`) of the next reference starts in `out`.
  let mut prefix: Option<usize> = None;
  let mut i = 0;
  while i < n {
    let c = chars[i];
    // Quoted text or sheet name, `""`/`''` escape the quote.
    if c == '"' || c == '\'' {
      let start = i;
      i += 1;
      while i < n {
        if chars[i] == c {
          if chars.get(i + 1) == Some(&c) {
            i += 2;
            continue;
          }
          i += 1;
          break;
        }
        i += 1;
      }
      let pos = out.len();
      out.push_str(&text(start, i));
      let j = skip_ws(i);
      if c == '\'' && chars.get(j) == Some(&'!') {
        out.push_str(&text(i, j + 1));
        i = j + 1;
        prefix = Some(pos);
      } else {
        prefix = None;
      }
      continue;
    }
    // Numbers, including exponents like `1e5` (which must not be read as a reference `E5`).
    if c.is_ascii_digit() || (c == '.' && chars.get(i + 1).is_some_and(|d| d.is_ascii_digit())) {
      let start = i;
      while i < n && (chars[i].is_ascii_digit() || chars[i] == '.') {
        i += 1;
      }
      if i < n && matches!(chars[i], 'e' | 'E') {
        let mut j = i + 1;
        if j < n && matches!(chars[j], '+' | '-') {
          j += 1;
        }
        if j < n && chars[j].is_ascii_digit() {
          i = j;
          while i < n && chars[i].is_ascii_digit() {
            i += 1;
          }
        }
      }
      out.push_str(&text(start, i));
      prefix = None;
      continue;
    }
    if c.is_alphabetic() || c == '_' || c == '$' {
      let start = i;
      i = ident_end(i);
      let ident = text(start, i);
      let j = skip_ws(i);
      match chars.get(j) {
        // Sheet name.
        Some('!') => {
          prefix = Some(out.len());
          out.push_str(&text(start, j + 1));
          i = j + 1;
          continue;
        }
        // Function name.
        Some('(') => {
          out.push_str(&ident);
          prefix = None;
          continue;
        }
        _ => {}
      }
      let Some(first) = CellRef::parse(&ident) else {
        out.push_str(&ident);
        prefix = None;
        continue;
      };
      // A range `A1:B2`?
      let mut second = None;
      if chars.get(j) == Some(&':') {
        let k = skip_ws(j + 1);
        let end = ident_end(k);
        if let Some(r) = CellRef::parse(&text(k, end)) {
          second = Some(r);
          i = end;
        }
      }
      let a = shift_ref(&first, dc, dr);
      let b = second.as_ref().map(|r| shift_ref(r, dc, dr));
      match (a, b) {
        (Some(a), None) => out.push_str(&a),
        (Some(a), Some(Some(b))) => out.push_str(&format!("{a}:{b}")),
        _ => {
          out.truncate(prefix.unwrap_or(out.len()));
          out.push_str("#REF!");
        }
      }
      prefix = None;
      continue;
    }
    out.push(c);
    if !c.is_whitespace() {
      prefix = None;
    }
    i += 1;
  }
  out
}

/// Largest column/row index a shifted reference may have.
const MAX_INDEX: i64 = u32::MAX as i64 / 2;

fn shift_ref(r: &CellRef, dc: i64, dr: i64) -> Option<String> {
  let move_by = |v: u32, d: i64, abs: bool| {
    let v = if abs { v as i64 } else { v as i64 + d };
    (0..=MAX_INDEX).contains(&v).then_some(v as u32)
  };
  let col = move_by(r.addr.col, dc, r.col_abs)?;
  let row = move_by(r.addr.row, dr, r.row_abs)?;
  let addr = CellAddr::new(col, row);
  Some(format!(
    "{}{}{}{}",
    if r.col_abs { "$" } else { "" },
    col_to_letters(addr.col),
    if r.row_abs { "$" } else { "" },
    addr.row + 1
  ))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn relative_and_absolute() {
    assert_eq!(shift_references("A1+B2", 1, 2), "B3+C4");
    assert_eq!(shift_references("$A$1+$A1+A$1", 2, 3), "$A$1+$A4+C$1");
    assert_eq!(shift_references("SUM(A1:B3) * 2", 0, 1), "SUM(A2:B4) * 2");
    assert_eq!(shift_references("sum( a1 : b2 )", 1, 0), "sum( B1:C2 )");
  }

  #[test]
  fn leaves_other_text_alone() {
    assert_eq!(
      shift_references("\"A1\"&A1", 1, 0),
      "\"A1\"&B1",
      "text literal"
    );
    assert_eq!(
      shift_references("1e5+E5", 0, 1),
      "1e5+E6",
      "exponent is not a reference"
    );
    assert_eq!(
      shift_references("LOG10(A1)", 0, 1),
      "LOG10(A2)",
      "function name"
    );
    assert_eq!(shift_references("TRUE", 1, 1), "TRUE");
  }

  #[test]
  fn sheet_references() {
    assert_eq!(shift_references("Sheet2!A1", 1, 0), "Sheet2!B1");
    assert_eq!(
      shift_references("'My Sheet'!A1:A2", 0, 1),
      "'My Sheet'!A2:A3"
    );
    assert_eq!(shift_references("'It''s'!B2", -1, -1), "'It''s'!A1");
  }

  #[test]
  fn outside_the_sheet() {
    assert_eq!(shift_references("A1+1", 0, -1), "#REF!+1");
    assert_eq!(shift_references("SUM(A1:B2)", -1, 0), "SUM(#REF!)");
    assert_eq!(shift_references("Sheet2!A1*2", -1, 0), "#REF!*2");
    assert_eq!(
      shift_references("$A1", -5, 0),
      "$A1",
      "absolute part does not move"
    );
  }
}
