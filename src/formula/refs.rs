//! Rewriting references in formula source text: shifting on paste, renaming and deleting
//! sheets (see CLAUDE.md "Copy and paste", "Multiple sheets").
//!
//! Works on the source text, so spacing, function name case and everything else the user typed
//! stays as it is; only the references change.

use super::parser::CellRef;
use crate::address::{CellAddr, MAX_COLS, MAX_ROWS, col_to_letters};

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
    // `[...]`: a linked workbook before a sheet name (`[b.sheet.yaml]Sheet1!`), or the
    // column part of a table reference; copied as it is.
    if c == '[' {
      let start = i;
      let mut depth = 0;
      while i < n {
        match chars[i] {
          '[' => depth += 1,
          ']' => depth -= 1,
          _ => {}
        }
        i += 1;
        if depth == 0 {
          break;
        }
      }
      let bracket = text(start, i);
      let pos = out.len();
      out.push_str(&bracket);
      // `[book]Sheet!`: the whole is the sheet prefix of the next reference.
      let id_end = ident_end(i);
      let j = skip_ws(id_end);
      if id_end > i && chars.get(j) == Some(&'!') {
        let name = format!("{bracket}{}", text(i, id_end));
        out.push_str(&text(i, j + 1));
        i = j + 1;
        prefix = Some((pos, name));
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
        // Function name, or a table name (`Table1[Sales]`).
        Some('(') | Some('[') => {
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

/// Rename table `old` (case-insensitive) to `new`: the identifier before `[` and the name
/// alone; text in quotes and inside brackets stays.
pub fn rename_table_references(src: &str, old: &str, new: &str) -> String {
  let chars: Vec<char> = src.chars().collect();
  let mut out = String::with_capacity(src.len());
  let mut i = 0;
  while i < chars.len() {
    let c = chars[i];
    match c {
      '"' | '\'' => {
        // Quoted text or sheet name, the quote doubled inside.
        out.push(c);
        i += 1;
        while i < chars.len() {
          out.push(chars[i]);
          if chars[i] == c {
            if chars.get(i + 1) == Some(&c) {
              out.push(c);
              i += 2;
              continue;
            }
            i += 1;
            break;
          }
          i += 1;
        }
      }
      '[' => {
        let mut depth = 0;
        while i < chars.len() {
          out.push(chars[i]);
          match chars[i] {
            '[' => depth += 1,
            ']' => depth -= 1,
            _ => {}
          }
          i += 1;
          if depth == 0 {
            break;
          }
        }
      }
      c if c.is_alphabetic() || c == '_' => {
        let start = i;
        while i < chars.len() && (chars[i].is_alphanumeric() || matches!(chars[i], '_' | '.' | '$'))
        {
          i += 1;
        }
        let ident: String = chars[start..i].iter().collect();
        let next = chars[i..].iter().find(|c| !c.is_whitespace());
        // Not a function name or a sheet prefix.
        if ident.eq_ignore_ascii_case(old) && !matches!(next, Some('(') | Some('!')) {
          out.push_str(new);
        } else {
          out.push_str(&ident);
        }
      }
      c => {
        out.push(c);
        i += 1;
      }
    }
  }
  out
}

/// A sheet name as written in formulas: bare if it is a plain identifier, otherwise in single
/// quotes (`'My Sheet'`, `'2024'`, `'It''s'`). Names that look like cells (`Sheet2`, `A1`) can
/// stay bare: a name followed by `!` is always read as a sheet.
pub fn quote_sheet_name(name: &str) -> String {
  let mut chars = name.chars();
  let plain = chars.next().is_some_and(|c| c.is_alphabetic() || c == '_')
    && name
      .chars()
      .all(|c| c.is_alphanumeric() || matches!(c, '_' | '.'));
  if plain {
    name.to_string()
  } else {
    format!("'{}'", name.replace('\'', "''"))
  }
}

fn shift_ref(r: &CellRef, dc: i64, dr: i64) -> Option<String> {
  let move_by = |v: u32, d: i64, abs: bool, axis: Axis| {
    let v = if abs { v as i64 } else { v as i64 + d };
    (0..i64::from(axis.size())).contains(&v).then_some(v as u32)
  };
  let col = move_by(r.addr.col, dc, r.col_abs, Axis::Col)?;
  let row = move_by(r.addr.row, dr, r.row_abs, Axis::Row)?;
  Some(ref_text(r, CellAddr::new(col, row)))
}

/// A reference's text with its `$` flags at another address.
fn ref_text(r: &CellRef, addr: CellAddr) -> String {
  format!(
    "{}{}{}{}",
    if r.col_abs { "$" } else { "" },
    col_to_letters(addr.col),
    if r.row_abs { "$" } else { "" },
    addr.row + 1
  )
}

/// A block of cells moved by cut and paste: `from_lo..=from_hi` on `from_sheet` goes to the
/// rectangle of the same size at `to_lo` on `to_sheet` (sheet names).
pub struct BlockMove<'a> {
  pub from_sheet: &'a str,
  pub from_lo: CellAddr,
  pub from_hi: CellAddr,
  pub to_sheet: &'a str,
  pub to_lo: CellAddr,
}

impl BlockMove<'_> {
  fn inside(lo: CellAddr, hi: CellAddr, a: CellAddr) -> bool {
    (lo.col..=hi.col).contains(&a.col) && (lo.row..=hi.row).contains(&a.row)
  }

  pub fn in_source(&self, sheet: &str, a: CellAddr) -> bool {
    sheet.eq_ignore_ascii_case(self.from_sheet) && Self::inside(self.from_lo, self.from_hi, a)
  }

  pub fn in_target(&self, sheet: &str, a: CellAddr) -> bool {
    let hi = CellAddr::new(
      self.to_lo.col + (self.from_hi.col - self.from_lo.col),
      self.to_lo.row + (self.from_hi.row - self.from_lo.row),
    );
    sheet.eq_ignore_ascii_case(self.to_sheet) && Self::inside(self.to_lo, hi, a)
  }

  /// Where a source cell goes.
  pub fn moved(&self, a: CellAddr) -> CellAddr {
    CellAddr::new(
      a.col - self.from_lo.col + self.to_lo.col,
      a.row - self.from_lo.row + self.to_lo.row,
    )
  }
}

/// Adjust references for a moved block, like common spreadsheets: references to cells of the block (a range
/// only if it lies completely inside) follow it, also to another sheet; references to cells
/// the block was pasted over become `#REF!`. `home` is the sheet unprefixed references point
/// to, `here` the sheet the formula is on now (they differ for formulas that move with the
/// block to another sheet, whose other references then get a sheet prefix).
pub fn move_references(src: &str, home: &str, here: &str, mv: &BlockMove) -> String {
  let eq = |a: &str, b: &str| a.eq_ignore_ascii_case(b);
  rewrite_references(src, |s| {
    let target = s.sheet.as_deref().unwrap_or(home);
    let ends: Vec<&CellRef> = std::iter::once(&s.first).chain(s.second.as_ref()).collect();
    let (sheet, refs) = if ends.iter().all(|r| mv.in_source(target, r.addr)) {
      let texts: Vec<String> = ends.iter().map(|r| ref_text(r, mv.moved(r.addr))).collect();
      (mv.to_sheet, Some(texts.join(":")))
    } else if ends.iter().all(|r| mv.in_target(target, r.addr)) {
      return Some("#REF!".into());
    } else {
      (target, None)
    };
    let same_sheet = eq(sheet, target);
    if refs.is_none() && same_sheet && (s.sheet.is_some() || eq(home, here)) {
      return None;
    }
    let refs = refs.unwrap_or_else(|| s.refs.clone());
    let prefix = if s.sheet.is_some() && same_sheet {
      s.prefix.clone()
    } else if eq(sheet, here) {
      String::new()
    } else {
      format!("{}!", quote_sheet_name(sheet))
    };
    Some(format!("{prefix}{refs}"))
  })
}

/// Rows or columns, for inserting and deleting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
  Row,
  Col,
}

impl Axis {
  /// The number of rows / columns of a sheet.
  pub fn size(self) -> u32 {
    match self {
      Axis::Row => MAX_ROWS,
      Axis::Col => MAX_COLS,
    }
  }

  pub fn get(self, a: CellAddr) -> u32 {
    match self {
      Axis::Row => a.row,
      Axis::Col => a.col,
    }
  }

  pub fn with(self, a: CellAddr, v: u32) -> CellAddr {
    match self {
      Axis::Row => CellAddr::new(a.col, v),
      Axis::Col => CellAddr::new(v, a.row),
    }
  }
}

/// Inserting (`n > 0`) or deleting (`n < 0`) `|n|` rows or columns before index `at`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shift {
  pub axis: Axis,
  pub at: u32,
  pub n: i64,
}

impl Shift {
  /// New position of index `p`; `None` if it is deleted or pushed off the sheet.
  pub fn pos(&self, p: u32) -> Option<u32> {
    let (p64, at) = (p as i64, self.at as i64);
    if self.n >= 0 {
      let new = if p >= self.at { p64 + self.n } else { p64 };
      return (new < i64::from(self.axis.size())).then_some(new as u32);
    }
    let d = -self.n;
    match p64 {
      p if p < at => Some(p as u32),
      p if p < at + d => None,
      p => Some((p - d) as u32),
    }
  }

  /// New extent of the span `lo..=hi`: grows when rows are inserted inside it, shrinks when
  /// some of it is deleted; `None` if all of it is deleted.
  pub fn span(&self, lo: u32, hi: u32) -> Option<(u32, u32)> {
    if self.n >= 0 {
      // A range reaching the edge is cut there.
      let last = self.axis.size() - 1;
      return Some((self.pos(lo)?, self.pos(hi).unwrap_or(last)));
    }
    let end = self.at as i64 - self.n; // first index after the deleted band
    if lo >= self.at && (hi as i64) < end {
      return None;
    }
    let lo = self.pos(lo).unwrap_or(self.at);
    let hi = self.pos(hi).unwrap_or(self.at - 1);
    Some((lo, hi))
  }

  /// New size of the leading band `0..c` (frozen rows/columns): inserting inside it grows it,
  /// deleting part of it shrinks it.
  pub fn count(&self, c: u32) -> u32 {
    let (c64, at) = (c as i64, self.at as i64);
    if self.n >= 0 {
      return if at < c64 {
        (c64 + self.n).min(i64::from(self.axis.size()) - 1) as u32
      } else {
        c
      };
    }
    let removed = (c64.min(at - self.n) - at).max(0);
    (c64 - removed) as u32
  }

  /// New address of a cell; `None` if it is deleted.
  pub fn addr(&self, a: CellAddr) -> Option<CellAddr> {
    Some(self.axis.with(a, self.pos(self.axis.get(a))?))
  }

  /// New corners of a rectangle; `None` if all of it is deleted.
  pub fn rect(&self, lo: CellAddr, hi: CellAddr) -> Option<(CellAddr, CellAddr)> {
    let (l, h) = self.span(self.axis.get(lo), self.axis.get(hi))?;
    Some((self.axis.with(lo, l), self.axis.with(hi, h)))
  }
}

/// Adjust references after rows/columns were inserted or deleted on one sheet. `refers` tells
/// whether a reference's sheet (`None` = no prefix) is that sheet. Absolute references move
/// too (they point to the same cells as before); references to deleted cells become `#REF!`.
pub fn adjust_references(src: &str, refers: impl Fn(Option<&str>) -> bool, shift: Shift) -> String {
  rewrite_references(src, |s| {
    if !refers(s.sheet.as_deref()) {
      return None;
    }
    let ax = shift.axis;
    let text = match &s.second {
      None => match shift.addr(s.first.addr) {
        Some(a) => ref_text(&s.first, a),
        None => return Some("#REF!".into()),
      },
      Some(second) => {
        let (a, b) = (ax.get(s.first.addr), ax.get(second.addr));
        let Some((lo, hi)) = shift.span(a.min(b), a.max(b)) else {
          return Some("#REF!".into());
        };
        // Keep the order the user wrote.
        let (na, nb) = if a <= b { (lo, hi) } else { (hi, lo) };
        let first = ref_text(&s.first, ax.with(s.first.addr, na));
        let second_text = ref_text(second, ax.with(second.addr, nb));
        format!("{first}:{second_text}")
      }
    };
    let unchanged = match &s.second {
      None => text.eq_ignore_ascii_case(&s.refs),
      Some(_) => text.eq_ignore_ascii_case(&s.refs.split_whitespace().collect::<String>()),
    };
    (!unchanged).then(|| format!("{}{text}", s.prefix))
  })
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn shift_count() {
    let ins = |at, n| Shift {
      axis: Axis::Row,
      at,
      n,
    };
    assert_eq!(ins(0, 2).count(1), 3, "insert above the frozen row");
    assert_eq!(ins(1, 2).count(1), 1, "insert at the freeze line: below it");
    assert_eq!(ins(0, -1).count(2), 1);
    assert_eq!(ins(1, -5).count(3), 1);
    assert_eq!(ins(3, -1).count(3), 3);
    assert_eq!(ins(0, 1).count(0), 0);
  }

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
    assert_eq!(quote_sheet_name("Sheet2"), "Sheet2");
    assert_eq!(quote_sheet_name("It's"), "'It''s'");
    assert_eq!(quote_sheet_name("2024"), "'2024'");
  }

  #[test]
  fn insert_and_delete() {
    let own = |s: Option<&str>| s.is_none_or(|n| n.eq_ignore_ascii_case("S"));
    let rows = |at, n| Shift {
      axis: Axis::Row,
      at,
      n,
    };
    // Insert 2 rows before row 3 (index 2).
    let f = "A1+A3+$B$5+SUM(A2:A4)+SUM(A3:A4)+Other!A9+s!A9";
    assert_eq!(
      adjust_references(f, own, rows(2, 2)),
      "A1+A5+$B$7+SUM(A2:A6)+SUM(A5:A6)+Other!A9+s!A11"
    );
    // Delete rows 2..3 (indices 1, 2).
    let f = "A1+A2+A4+SUM(A1:A5)+SUM(A2:A3)+SUM(A3:A9)+SUM(A5:A1)";
    assert_eq!(
      adjust_references(f, own, rows(1, -2)),
      "A1+#REF!+A2+SUM(A1:A3)+SUM(#REF!)+SUM(A2:A7)+SUM(A3:A1)"
    );
    let cols = Shift {
      axis: Axis::Col,
      at: 1,
      n: 1,
    };
    assert_eq!(
      adjust_references("a1 + b1", own, cols),
      "a1 + C1",
      "unchanged text stays"
    );
  }

  #[test]
  fn moving_a_block() {
    // A1:B2 on S moves to D5 on S.
    let mv = BlockMove {
      from_sheet: "S",
      from_lo: CellAddr::new(0, 0),
      from_hi: CellAddr::new(1, 1),
      to_sheet: "S",
      to_lo: CellAddr::new(3, 4),
    };
    let f = "A1+$B$2+SUM(A1:B2)+SUM(A1:C3)+C9+E6+SUM(D5:E6)+s!A2";
    assert_eq!(
      move_references(f, "S", "S", &mv),
      "D5+$E$6+SUM(D5:E6)+SUM(A1:C3)+C9+#REF!+SUM(#REF!)+s!D6"
    );
    assert_eq!(
      move_references("S!A1+A1", "T", "T", &mv),
      "S!D5+A1",
      "other sheet"
    );
    // To another sheet.
    let mv = BlockMove {
      to_sheet: "My Data",
      ..mv
    };
    assert_eq!(move_references("A1+C9", "T", "T", &mv), "A1+C9");
    assert_eq!(move_references("S!A1*2", "T", "T", &mv), "'My Data'!D5*2");
    assert_eq!(move_references("A1+C9", "S", "S", &mv), "'My Data'!D5+C9");
    // A formula that moves along keeps pointing at S for cells outside the block.
    assert_eq!(move_references("A1+C9", "S", "My Data", &mv), "D5+S!C9");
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
