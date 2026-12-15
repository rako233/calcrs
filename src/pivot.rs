//! Pivot tables (see CLAUDE.md "Pivot tables"): a summary of a source range by the values
//! of one column (rows) and optionally another (columns). The output is written into cells:
//! labels as values, numbers as live `SUMIFS`/`COUNTIFS`/... formulas, so they follow
//! changes of the source; a refresh picks up new or removed categories.

use std::cmp::Ordering;

use crate::address::{CellAddr, col_to_letters};
use crate::format::{Format, border};
use crate::value::{Value, compare};
use crate::workbook::Workbook;

/// How a value field is summarized.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Agg {
  Sum,
  Count,
  Average,
  Min,
  Max,
}

impl Agg {
  pub const ALL: [Agg; 5] = [Agg::Sum, Agg::Count, Agg::Average, Agg::Min, Agg::Max];

  pub fn name(self) -> &'static str {
    match self {
      Agg::Sum => "sum",
      Agg::Count => "count",
      Agg::Average => "average",
      Agg::Min => "min",
      Agg::Max => "max",
    }
  }

  pub fn parse(s: &str) -> Option<Self> {
    Self::ALL
      .into_iter()
      .find(|a| a.name().eq_ignore_ascii_case(s.trim()))
  }

  /// `Sum of Sales`.
  pub fn label(self, field: &str) -> String {
    let what = match self {
      Agg::Sum => "Sum",
      Agg::Count => "Count",
      Agg::Average => "Average",
      Agg::Min => "Min",
      Agg::Max => "Max",
    };
    format!("{what} of {field}")
  }
}

/// A pivot table, kept with the sheet that holds its output.
#[derive(Debug, Clone, PartialEq)]
pub struct Pivot {
  /// Sheet of the source range ("" = deleted).
  pub src_sheet: String,
  /// The source range; its first row holds the field names.
  pub src_lo: CellAddr,
  pub src_hi: CellAddr,
  /// Column of the row field (offset from `src_lo.col`).
  pub rows: u32,
  /// Column of the column field, if any.
  pub cols: Option<u32>,
  /// Value fields (offset, summary); with a column field only the first is used.
  pub values: Vec<(u32, Agg)>,
  /// Top-left cell of the output.
  pub anchor: CellAddr,
  /// Bottom-right cell of the output written last.
  pub out_hi: CellAddr,
}

/// One output cell: content and cell format.
pub type OutCell = (CellAddr, String, Format);

impl Pivot {
  pub fn width(&self) -> u32 {
    self.src_hi.col - self.src_lo.col + 1
  }

  /// The pivot after rows/columns were inserted or deleted on its source sheet: the range
  /// moves and grows/shrinks, field columns follow theirs (`None` when the source or the
  /// row field is gone; a deleted column field is dropped, so are deleted value fields).
  pub fn shift_source(&self, shift: crate::formula::Shift) -> Option<Pivot> {
    let (lo, hi) = shift.rect(self.src_lo, self.src_hi)?;
    let field = |off: u32| -> Option<u32> {
      match shift.axis {
        crate::formula::Axis::Row => Some(off),
        crate::formula::Axis::Col => Some(shift.pos(self.src_lo.col + off)? - lo.col),
      }
    };
    Some(Pivot {
      src_lo: lo,
      src_hi: hi,
      rows: field(self.rows)?,
      cols: self.cols.and_then(field),
      values: self
        .values
        .iter()
        .filter_map(|(off, agg)| Some((field(*off)?, *agg)))
        .collect(),
      ..self.clone()
    })
  }

  /// Whether a cell lies in the last output.
  pub fn covers(&self, a: CellAddr) -> bool {
    a.col >= self.anchor.col
      && a.col <= self.out_hi.col
      && a.row >= self.anchor.row
      && a.row <= self.out_hi.row
  }

  /// The source sheet's index.
  pub fn source(&self, wb: &Workbook) -> Result<usize, String> {
    wb.sheets
      .iter()
      .position(|s| !self.src_sheet.is_empty() && s.name.eq_ignore_ascii_case(&self.src_sheet))
      .ok_or_else(|| "The pivot table's source sheet was deleted".to_string())
  }

  /// The field names (header row, `Column N` for empty ones).
  pub fn field_names(&self, wb: &Workbook) -> Vec<String> {
    let Ok(si) = self.source(wb) else {
      return Vec::new();
    };
    (0..self.width())
      .map(|off| {
        let v = wb.value(si, CellAddr::new(self.src_lo.col + off, self.src_lo.row));
        match v.display() {
          t if t.trim().is_empty() => format!("Column {}", col_to_letters(self.src_lo.col + off)),
          t => t,
        }
      })
      .collect()
  }

  /// The output cells (and its bottom-right corner).
  pub fn build(&self, wb: &Workbook) -> Result<(Vec<OutCell>, CellAddr), String> {
    let si = self.source(wb)?;
    if self.src_hi.row <= self.src_lo.row {
      return Err("The source needs a header row and data below it".into());
    }
    if self.values.is_empty() {
      return Err("Choose a value field".into());
    }
    let names = self.field_names(wb);
    let sheet = crate::formula::quote_sheet_name(&wb.sheets[si].name);
    let (r1, r2) = (self.src_lo.row + 2, self.src_hi.row + 1);
    let range = |off: u32| {
      let c = col_to_letters(self.src_lo.col + off);
      format!("{sheet}!${c}${r1}:${c}${r2}")
    };
    let categories = |off: u32| -> Vec<Value> {
      let mut out: Vec<Value> = Vec::new();
      for row in self.src_lo.row + 1..=self.src_hi.row {
        let v = wb
          .value(si, CellAddr::new(self.src_lo.col + off, row))
          .clone();
        if matches!(v, Value::Error(_)) {
          continue;
        }
        if !out.iter().any(|o| same(o, &v)) {
          out.push(v);
        }
      }
      out.sort_by(order);
      out
    };
    let formula = |value: (u32, Agg), crits: &[(u32, &Value)]| -> String {
      let (voff, agg) = value;
      let vr = range(voff);
      if crits.is_empty() {
        let f = match agg {
          Agg::Sum => "SUM",
          Agg::Count => "COUNTA",
          Agg::Average => "AVERAGE",
          Agg::Min => "MIN",
          Agg::Max => "MAX",
        };
        return format!("={f}({vr})");
      }
      let pairs: Vec<String> = crits
        .iter()
        .map(|(off, v)| format!("{}, {}", range(*off), criterion(v)))
        .collect();
      let pairs = pairs.join(", ");
      match agg {
        Agg::Count => format!("=COUNTIFS({pairs}, {vr}, \"<>\")"),
        Agg::Sum => format!("=SUMIFS({vr}, {pairs})"),
        Agg::Average => format!("=AVERAGEIFS({vr}, {pairs})"),
        Agg::Min => format!("=MINIFS({vr}, {pairs})"),
        Agg::Max => format!("=MAXIFS({vr}, {pairs})"),
      }
    };
    let bold = Format {
      bold: Some(true),
      ..Format::default()
    };
    let header = Format {
      border: Some(border::BOTTOM),
      ..bold
    };
    let total = Format {
      border: Some(border::TOP),
      ..bold
    };
    let at = |c: u32, r: u32| CellAddr::new(self.anchor.col + c, self.anchor.row + r);
    let mut out: Vec<OutCell> = Vec::new();
    let row_values = categories(self.rows);
    let n = row_values.len() as u32;
    match self.cols {
      Some(coff) => {
        let value = self.values[0];
        let col_values = categories(coff);
        let m = col_values.len() as u32;
        out.push((
          at(0, 0),
          text(&value.1.label(&names[value.0 as usize])),
          header,
        ));
        for (j, cv) in col_values.iter().enumerate() {
          out.push((at(j as u32 + 1, 0), label(cv), header));
        }
        out.push((at(m + 1, 0), "Total".into(), header));
        for (i, rv) in row_values.iter().enumerate() {
          let r = i as u32 + 1;
          out.push((at(0, r), label(rv), bold));
          for (j, cv) in col_values.iter().enumerate() {
            let f = formula(value, &[(self.rows, rv), (coff, cv)]);
            out.push((at(j as u32 + 1, r), f, Format::default()));
          }
          out.push((at(m + 1, r), formula(value, &[(self.rows, rv)]), bold));
        }
        out.push((at(0, n + 1), "Total".into(), total));
        for (j, cv) in col_values.iter().enumerate() {
          out.push((
            at(j as u32 + 1, n + 1),
            formula(value, &[(coff, cv)]),
            total,
          ));
        }
        out.push((at(m + 1, n + 1), formula(value, &[]), total));
        Ok((out, at(m + 1, n + 1)))
      }
      None => {
        let k = self.values.len() as u32;
        out.push((at(0, 0), text(&names[self.rows as usize]), header));
        for (j, v) in self.values.iter().enumerate() {
          out.push((
            at(j as u32 + 1, 0),
            text(&v.1.label(&names[v.0 as usize])),
            header,
          ));
        }
        for (i, rv) in row_values.iter().enumerate() {
          let r = i as u32 + 1;
          out.push((at(0, r), label(rv), bold));
          for (j, v) in self.values.iter().enumerate() {
            out.push((
              at(j as u32 + 1, r),
              formula(*v, &[(self.rows, rv)]),
              Format::default(),
            ));
          }
        }
        out.push((at(0, n + 1), "Total".into(), total));
        for (j, v) in self.values.iter().enumerate() {
          out.push((at(j as u32 + 1, n + 1), formula(*v, &[]), total));
        }
        Ok((out, at(k, n + 1)))
      }
    }
  }
}

/// Values that are the same category (text without case).
fn same(a: &Value, b: &Value) -> bool {
  match (a, b) {
    (Value::Empty, Value::Empty) => true,
    (Value::Empty, _) | (_, Value::Empty) => false,
    _ => compare(a, b) == Ok(Ordering::Equal),
  }
}

/// Category order: numbers, text, booleans; empty last.
fn order(a: &Value, b: &Value) -> Ordering {
  match (a, b) {
    (Value::Empty, Value::Empty) => Ordering::Equal,
    (Value::Empty, _) => Ordering::Greater,
    (_, Value::Empty) => Ordering::Less,
    _ => compare(a, b).unwrap_or(Ordering::Equal),
  }
}

/// A `*IFS` criterion matching exactly this value: `5`, `"=apple"` (wildcards escaped),
/// `TRUE`, `""` for empty cells.
fn criterion(v: &Value) -> String {
  match v {
    Value::Number(n) => crate::transfer::number_text(*n),
    Value::Bool(b) => if *b { "TRUE" } else { "FALSE" }.into(),
    Value::Text(t) => {
      let escaped: String = t
        .chars()
        .flat_map(|c| match c {
          '~' | '*' | '?' => vec!['~', c],
          '"' => vec!['"', '"'],
          c => vec![c],
        })
        .collect();
      format!("\"={escaped}\"")
    }
    _ => "\"\"".into(),
  }
}

/// Content for a label cell: the category as shown (`(blank)` for empty).
fn label(v: &Value) -> String {
  match v {
    Value::Empty => "(blank)".into(),
    Value::Number(n) => crate::transfer::number_text(*n),
    Value::Bool(b) => if *b { "TRUE" } else { "FALSE" }.into(),
    other => text(&other.display()),
  }
}

/// Content that stays text even if it looks like a number, date or formula.
fn text(t: &str) -> String {
  let plain = matches!(Value::from_literal(t), Value::Text(ref s) if s == t);
  if plain && !t.starts_with(['=', '\'']) {
    t.to_string()
  } else {
    format!("'{t}")
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn a(s: &str) -> CellAddr {
    CellAddr::parse(s).unwrap()
  }

  fn data() -> Workbook {
    let mut wb = Workbook::new();
    let rows = [
      ["Fruit", "Region", "Sales"],
      ["apple", "north", "10"],
      ["pear", "south", "20"],
      ["Apple", "south", "5"],
      ["fig*", "north", "7"],
      ["", "north", "1"],
    ];
    for (r, row) in rows.iter().enumerate() {
      for (c, v) in row.iter().enumerate() {
        wb.set_cell(0, CellAddr::new(c as u32, r as u32), v);
      }
    }
    wb
  }

  fn pivot(cols: Option<u32>, values: Vec<(u32, Agg)>) -> Pivot {
    Pivot {
      src_sheet: "Sheet1".into(),
      src_lo: a("A1"),
      src_hi: a("C6"),
      rows: 0,
      cols,
      values,
      anchor: a("E1"),
      out_hi: a("E1"),
    }
  }

  /// Write the output and show the grid as text.
  fn grid(wb: &mut Workbook, p: &Pivot) -> Vec<Vec<String>> {
    let (cells, hi) = p.build(wb).unwrap();
    for (addr, content, _) in &cells {
      wb.set_cell(0, *addr, content);
    }
    (p.anchor.row..=hi.row)
      .map(|r| {
        (p.anchor.col..=hi.col)
          .map(|c| wb.value(0, CellAddr::new(c, r)).display())
          .collect()
      })
      .collect()
  }

  #[test]
  fn rows_and_values() {
    let mut wb = data();
    let p = pivot(None, vec![(2, Agg::Sum), (2, Agg::Count)]);
    let g = grid(&mut wb, &p);
    assert_eq!(
      g,
      [
        ["Fruit", "Sum of Sales", "Count of Sales"],
        ["apple", "15", "2"],
        ["fig*", "7", "1"],
        ["pear", "20", "1"],
        ["(blank)", "1", "1"],
        ["Total", "43", "5"],
      ]
    );
    // Live: a changed source value shows at once.
    wb.set_cell(0, a("C2"), "100");
    assert_eq!(wb.value(0, a("F2")).display(), "105");
  }

  #[test]
  fn rows_and_columns() {
    let mut wb = data();
    let p = pivot(Some(1), vec![(2, Agg::Sum)]);
    let g = grid(&mut wb, &p);
    assert_eq!(
      g,
      [
        ["Sum of Sales", "north", "south", "Total"],
        ["apple", "10", "5", "15"],
        ["fig*", "7", "0", "7"],
        ["pear", "0", "20", "20"],
        ["(blank)", "1", "0", "1"],
        ["Total", "18", "25", "43"],
      ]
    );
    let avg = pivot(Some(1), vec![(2, Agg::Average)]);
    let mut wb = data();
    let g = grid(&mut wb, &avg);
    assert_eq!(g[1], ["apple", "10", "5", "7.5"]);
    assert_eq!(g[2][2], "#DIV/0!", "no fig in the south");
  }

  #[test]
  fn criteria_and_labels() {
    assert_eq!(criterion(&Value::Text("a*b\"c".into())), "\"=a~*b\"\"c\"");
    assert_eq!(criterion(&Value::Number(2.5)), "2.5");
    assert_eq!(criterion(&Value::Empty), "\"\"");
    assert_eq!(label(&Value::Text("12".into())), "'12");
    assert_eq!(label(&Value::Empty), "(blank)");
  }
}
