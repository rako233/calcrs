//! Rewriting references in formula source text: shifting on paste, renaming and deleting
//! sheets (see CLAUDE.md "Copy and paste", "Multiple sheets").
//!
//! Works on the source text, so spacing, function name case and everything else the user typed
//! stays as it is; only the references change.

use super::parser::CellRef;
use crate::address::{CellAddr, col_to_letters};

/// A reference found in a formula: optional sheet prefix plus a cell or a range.
pub struct RefSite {
  /// Sheet name (unquoted), if the reference has a prefix.
  pub sheet: Option<String>,
  /// Original text of the prefix including `!` (empty without prefix).
  pub prefix: String,
  /// Original text of the cell or range.
  pub refs: String,
  pub first: CellRef,
  pub second: Option<CellRef>,
}

/// Call `f` for every reference in a formula (source without `=`); `Some(text)` replaces the
/// whole reference including its sheet prefix.
pub fn rewrite_references(src: &str, mut f: impl FnMut(&RefSite) -> Option<String>) -> String {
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
  // Sheet prefix (`Sheet2!`, `'My Sheet'!`) of the next reference: start in `out` and name.
  let mut prefix: Option<(usize, String)> = None;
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
        let inner = text(start + 1, i.saturating_sub(1).max(start + 1));
        out.push_str(&text(i, j + 1));
        i = j + 1;
        prefix = Some((pos, inner.replace("''", "'")));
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
          prefix = Some((out.len(), ident));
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
      let (pos, sheet) = match prefix.take() {
        Some((pos, name)) => (pos, Some(name)),
        None => (out.len(), None),
      };
      let site = RefSite {
        sheet,
        prefix: out[pos..].to_string(),
        refs: text(start, i),
        first,
        second,
      };
      if let Some(replacement) = f(&site) {
        out.truncate(pos);
        out.push_str(&replacement);
      } else {
        out.push_str(&site.refs);
      }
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

/// Shift the relative parts of all cell references by `dc` columns and `dr` rows. `$` parts
/// stay. A reference that would leave the sheet becomes `#REF!` (a whole range if one of its
/// ends leaves; a sheet prefix goes with it).
pub fn shift_references(src: &str, dc: i64, dr: i64) -> String {
  rewrite_references(src, |s| {
    let a = shift_ref(&s.first, dc, dr);
    let b = s.second.as_ref().map(|r| shift_ref(r, dc, dr));
    Some(match (a, b) {
      (Some(a), None) => format!("{}{a}", s.prefix),
      (Some(a), Some(Some(b))) => format!("{}{a}:{b}", s.prefix),
      _ => "#REF!".to_string(),
    })
  })
}

/// Point references to sheet `old` (case-insensitive) to `new`.
pub fn rename_sheet_references(src: &str, old: &str, new: &str) -> String {
  rewrite_references(src, |s| {
    let hit = s
      .sheet
      .as_deref()
      .is_some_and(|n| n.eq_ignore_ascii_case(old));
    hit.then(|| format!("{}!{}", quote_sheet_name(new), s.refs))
  })
}

/// Replace references to sheet `name` (case-insensitive) with `#REF!`.
pub fn remove_sheet_references(src: &str, name: &str) -> String {
  rewrite_references(src, |s| {
    let hit = s
      .sheet
      .as_deref()
      .is_some_and(|n| n.eq_ignore_ascii_case(name));
    hit.then(|| "#REF!".to_string())
  })
}

/// A sheet name as written in formulas: bare if it is a plain identifier that cannot be read as
/// something else, otherwise in single quotes (`'My Sheet'`, `'A1'`, `'It''s'`).
pub fn quote_sheet_name(name: &str) -> String {
  let mut chars = name.chars();
  let plain = chars.next().is_some_and(|c| c.is_alphabetic() || c == '_')
    && name
      .chars()
      .all(|c| c.is_alphanumeric() || matches!(c, '_' | '.'))
    && CellRef::parse(name).is_none();
  if plain {
    name.to_string()
  } else {
    format!("'{}'", name.replace('\'', "''"))
  }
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
  fn rename_and_remove_sheets() {
    let f = "Sheet2!A1+sheet2!B1:B3+'Other'!A1+A1";
    assert_eq!(
      rename_sheet_references(f, "Sheet2", "My Data"),
      "'My Data'!A1+'My Data'!B1:B3+'Other'!A1+A1"
    );
    assert_eq!(
      rename_sheet_references("'My Data'!A1", "my data", "X"),
      "X!A1"
    );
    assert_eq!(
      remove_sheet_references(f, "SHEET2"),
      "#REF!+#REF!+'Other'!A1+A1"
    );
    assert_eq!(quote_sheet_name("Data_2"), "Data_2");
    assert_eq!(quote_sheet_name("A1"), "'A1'", "would be read as a cell");
    assert_eq!(quote_sheet_name("It's"), "'It''s'");
    assert_eq!(quote_sheet_name("2024"), "'2024'");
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
