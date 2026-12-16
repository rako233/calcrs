//! Undo/redo: every workbook change is an `Op` that can be applied and reverted. Ops that belong
//! together form one `Step` (one undo).

use std::collections::BTreeSet;

use crate::address::CellAddr;
use crate::chart::Chart;
use crate::conditional::CondFormat;
use crate::format::{Format, RangeFormat};
use crate::workbook::{SheetData, SheetId, Workbook};

#[derive(Debug, Clone, PartialEq)]
pub enum Op {
  SetCell {
    sheet: SheetId,
    addr: CellAddr,
    old: String,
    new: String,
  },
  SetFormat {
    sheet: SheetId,
    addr: CellAddr,
    old: Format,
    new: Format,
  },
  /// Whole list of a sheet's range formats (add, edit, remove, reorder).
  SetRanges {
    sheet: SheetId,
    old: Vec<RangeFormat>,
    new: Vec<RangeFormat>,
  },
  SetSheetFormat {
    sheet: SheetId,
    old: Format,
    new: Format,
  },
  /// Conditional formats of a sheet (old/new list).
  SetConditional {
    sheet: SheetId,
    old: Vec<CondFormat>,
    new: Vec<CondFormat>,
  },
  /// Hidden rows and columns of a sheet (old/new).
  SetHidden {
    sheet: SheetId,
    old: (BTreeSet<u32>, BTreeSet<u32>),
    new: (BTreeSet<u32>, BTreeSet<u32>),
  },
  /// The outline groups of a sheet: (rows, columns), old and new.
  SetGroups {
    sheet: SheetId,
    old: (Vec<crate::workbook::Group>, Vec<crate::workbook::Group>),
    new: (Vec<crate::workbook::Group>, Vec<crate::workbook::Group>),
  },
  /// The tables of a sheet (old/new list).
  SetTables {
    sheet: SheetId,
    old: Vec<crate::table::Table>,
    new: Vec<crate::table::Table>,
  },
  /// The workbook's calculation settings.
  SetCalc {
    old: crate::workbook::CalcSettings,
    new: crate::workbook::CalcSettings,
  },
  /// The merged areas of a sheet (old/new list).
  SetMerges {
    sheet: SheetId,
    old: Vec<(CellAddr, CellAddr)>,
    new: Vec<(CellAddr, CellAddr)>,
  },
  /// The pivot tables of a sheet (old/new list).
  SetPivots {
    sheet: SheetId,
    old: Vec<crate::pivot::Pivot>,
    new: Vec<crate::pivot::Pivot>,
  },
  /// A row's height set by hand (`None` = fitted automatically).
  SetRowHeight {
    sheet: SheetId,
    row: u32,
    old: Option<u16>,
    new: Option<u16>,
  },
  /// The page setup of a sheet.
  SetPrint {
    sheet: SheetId,
    old: crate::pdf::PrintSettings,
    new: crate::pdf::PrintSettings,
  },
  /// The note of a cell (`None` = no note).
  SetNote {
    sheet: SheetId,
    addr: CellAddr,
    old: Option<String>,
    new: Option<String>,
  },
  /// Validation rules of a sheet (old/new list).
  SetValidation {
    sheet: SheetId,
    old: Vec<crate::validation::Validation>,
    new: Vec<crate::validation::Validation>,
  },
  /// The AutoFilter of a sheet (old/new).
  SetFilter {
    sheet: SheetId,
    old: Option<crate::filter::AutoFilter>,
    new: Option<crate::filter::AutoFilter>,
  },
  /// The workbook's named ranges (old/new list).
  SetNames {
    old: Vec<crate::workbook::NamedRange>,
    new: Vec<crate::workbook::NamedRange>,
  },
  /// Charts of a sheet (old/new list).
  SetCharts {
    sheet: SheetId,
    old: Vec<Chart>,
    new: Vec<Chart>,
  },
  /// Frozen panes of a sheet (first scrolling cell).
  SetFreeze {
    sheet: SheetId,
    old: CellAddr,
    new: CellAddr,
  },
  /// Whole content of a sheet (inserting/deleting rows and columns).
  SetSheetContent {
    sheet: SheetId,
    old: Box<SheetData>,
    new: Box<SheetData>,
  },
  /// Column width; `None` = default width.
  SetColWidth {
    sheet: SheetId,
    col: u32,
    old: Option<u16>,
    new: Option<u16>,
  },
  AddSheet {
    id: SheetId,
    index: usize,
    name: String,
  },
  /// Delete a sheet; `data` restores it on undo.
  RemoveSheet {
    id: SheetId,
    index: usize,
    data: Box<SheetData>,
  },
  RenameSheet {
    id: SheetId,
    old: String,
    new: String,
  },
  MoveSheet {
    id: SheetId,
    from: usize,
    to: usize,
  },
}

impl Op {
  pub fn apply(&self, wb: &mut Workbook) {
    match self {
      Op::SetCell {
        sheet, addr, new, ..
      } => set(wb, *sheet, *addr, new),
      Op::SetFormat {
        sheet, addr, new, ..
      } => set_format(wb, *sheet, *addr, *new),
      Op::SetRanges { sheet, new, .. } => set_ranges(wb, *sheet, new),
      Op::SetSheetFormat { sheet, new, .. } => set_sheet_format(wb, *sheet, *new),
      Op::SetFreeze { sheet, new, .. } => set_freeze(wb, *sheet, *new),
      Op::SetConditional { sheet, new, .. } => set_conditional(wb, *sheet, new),
      Op::SetCharts { sheet, new, .. } => set_charts(wb, *sheet, new),
      Op::SetNames { new, .. } => {
        wb.set_names(new.clone());
      }
      Op::SetHidden { sheet, new, .. } => set_hidden(wb, *sheet, new),
      Op::SetFilter { sheet, new, .. } => set_filter(wb, *sheet, new),
      Op::SetValidation { sheet, new, .. } => set_validation(wb, *sheet, new),
      Op::SetPrint { sheet, new, .. } => set_print(wb, *sheet, *new),
      Op::SetPivots { sheet, new, .. } => set_pivots(wb, *sheet, new),
      Op::SetMerges { sheet, new, .. } => set_merges(wb, *sheet, new),
      Op::SetGroups { sheet, new, .. } => set_groups(wb, *sheet, new),
      Op::SetTables { sheet, new, .. } => {
        if let Some(i) = wb.index_of(*sheet) {
          wb.set_tables(i, new.clone());
        }
      }
      Op::SetCalc { new, .. } => {
        wb.set_calc(*new);
      }
      Op::SetRowHeight {
        sheet, row, new, ..
      } => set_row_height(wb, *sheet, *row, *new),
      Op::SetNote {
        sheet, addr, new, ..
      } => set_note(wb, *sheet, *addr, new),
      Op::SetColWidth {
        sheet, col, new, ..
      } => col_width(wb, *sheet, *col, *new),
      Op::SetSheetContent { sheet, new, .. } => content(wb, *sheet, new),
      Op::AddSheet { id, index, name } => wb.insert_sheet(*index, *id, name),
      Op::RemoveSheet { id, .. } => {
        wb.remove_sheet(*id);
      }
      Op::RenameSheet { id, new, .. } => rename(wb, *id, new),
      Op::MoveSheet { id, to, .. } => move_sheet(wb, *id, *to),
    }
  }

  pub fn revert(&self, wb: &mut Workbook) {
    match self {
      Op::SetCell {
        sheet, addr, old, ..
      } => set(wb, *sheet, *addr, old),
      Op::SetFormat {
        sheet, addr, old, ..
      } => set_format(wb, *sheet, *addr, *old),
      Op::SetRanges { sheet, old, .. } => set_ranges(wb, *sheet, old),
      Op::SetSheetFormat { sheet, old, .. } => set_sheet_format(wb, *sheet, *old),
      Op::SetFreeze { sheet, old, .. } => set_freeze(wb, *sheet, *old),
      Op::SetConditional { sheet, old, .. } => set_conditional(wb, *sheet, old),
      Op::SetCharts { sheet, old, .. } => set_charts(wb, *sheet, old),
      Op::SetNames { old, .. } => {
        wb.set_names(old.clone());
      }
      Op::SetHidden { sheet, old, .. } => set_hidden(wb, *sheet, old),
      Op::SetFilter { sheet, old, .. } => set_filter(wb, *sheet, old),
      Op::SetValidation { sheet, old, .. } => set_validation(wb, *sheet, old),
      Op::SetPrint { sheet, old, .. } => set_print(wb, *sheet, *old),
      Op::SetPivots { sheet, old, .. } => set_pivots(wb, *sheet, old),
      Op::SetMerges { sheet, old, .. } => set_merges(wb, *sheet, old),
      Op::SetGroups { sheet, old, .. } => set_groups(wb, *sheet, old),
      Op::SetTables { sheet, old, .. } => {
        if let Some(i) = wb.index_of(*sheet) {
          wb.set_tables(i, old.clone());
        }
      }
      Op::SetCalc { old, .. } => {
        wb.set_calc(*old);
      }
      Op::SetRowHeight {
        sheet, row, old, ..
      } => set_row_height(wb, *sheet, *row, *old),
      Op::SetNote {
        sheet, addr, old, ..
      } => set_note(wb, *sheet, *addr, old),
      Op::SetColWidth {
        sheet, col, old, ..
      } => col_width(wb, *sheet, *col, *old),
      Op::SetSheetContent { sheet, old, .. } => content(wb, *sheet, old),
      Op::AddSheet { id, .. } => {
        wb.remove_sheet(*id);
      }
      Op::RemoveSheet { id, index, data } => wb.insert_sheet_data(*index, *id, data),
      Op::RenameSheet { id, old, .. } => rename(wb, *id, old),
      Op::MoveSheet { id, from, .. } => move_sheet(wb, *id, *from),
    }
  }
}

fn set(wb: &mut Workbook, id: SheetId, addr: CellAddr, raw: &str) {
  if let Some(i) = wb.index_of(id) {
    wb.set_cell(i, addr, raw);
  }
}

fn set_format(wb: &mut Workbook, id: SheetId, addr: CellAddr, f: Format) {
  if let Some(i) = wb.index_of(id) {
    wb.set_format(i, addr, f);
  }
}

fn set_ranges(wb: &mut Workbook, id: SheetId, ranges: &[RangeFormat]) {
  if let Some(i) = wb.index_of(id) {
    wb.set_ranges(i, ranges.to_vec());
  }
}

fn set_sheet_format(wb: &mut Workbook, id: SheetId, f: Format) {
  if let Some(i) = wb.index_of(id) {
    wb.set_sheet_format(i, f);
  }
}

fn set_conditional(wb: &mut Workbook, id: SheetId, rules: &[CondFormat]) {
  if let Some(i) = wb.index_of(id) {
    wb.set_conditional(i, rules.to_vec());
  }
}

fn set_hidden(wb: &mut Workbook, id: SheetId, (rows, cols): &(BTreeSet<u32>, BTreeSet<u32>)) {
  if let Some(i) = wb.index_of(id) {
    wb.sheets[i].hidden_rows = rows.clone();
    wb.sheets[i].hidden_cols = cols.clone();
  }
}

fn set_filter(wb: &mut Workbook, id: SheetId, f: &Option<crate::filter::AutoFilter>) {
  if let Some(i) = wb.index_of(id) {
    wb.sheets[i].filter = f.clone();
  }
}

type Groups = (Vec<crate::workbook::Group>, Vec<crate::workbook::Group>);

fn set_groups(wb: &mut Workbook, id: SheetId, g: &Groups) {
  if let Some(i) = wb.index_of(id) {
    wb.sheets[i].row_groups = g.0.clone();
    wb.sheets[i].col_groups = g.1.clone();
  }
}

fn set_merges(wb: &mut Workbook, id: SheetId, m: &[(CellAddr, CellAddr)]) {
  if let Some(i) = wb.index_of(id) {
    wb.sheets[i].merges = m.to_vec();
  }
}

fn set_pivots(wb: &mut Workbook, id: SheetId, p: &[crate::pivot::Pivot]) {
  if let Some(i) = wb.index_of(id) {
    wb.sheets[i].pivots = p.to_vec();
  }
}

fn set_row_height(wb: &mut Workbook, id: SheetId, row: u32, h: Option<u16>) {
  if let Some(i) = wb.index_of(id) {
    match h {
      Some(h) => wb.sheets[i].row_heights.insert(row, h),
      None => wb.sheets[i].row_heights.remove(&row),
    };
  }
}

fn set_print(wb: &mut Workbook, id: SheetId, p: crate::pdf::PrintSettings) {
  if let Some(i) = wb.index_of(id) {
    wb.sheets[i].print = p;
  }
}

fn set_note(wb: &mut Workbook, id: SheetId, a: CellAddr, n: &Option<String>) {
  if let Some(i) = wb.index_of(id) {
    match n {
      Some(n) => wb.sheets[i].notes.insert(a, n.clone()),
      None => wb.sheets[i].notes.remove(&a),
    };
  }
}

fn set_validation(wb: &mut Workbook, id: SheetId, v: &[crate::validation::Validation]) {
  if let Some(i) = wb.index_of(id) {
    wb.sheets[i].validation = v.to_vec();
  }
}

fn set_charts(wb: &mut Workbook, id: SheetId, charts: &[Chart]) {
  if let Some(i) = wb.index_of(id) {
    wb.sheets[i].charts = charts.to_vec();
  }
}

fn set_freeze(wb: &mut Workbook, id: SheetId, at: CellAddr) {
  if let Some(i) = wb.index_of(id) {
    wb.sheets[i].freeze = at;
  }
}

fn col_width(wb: &mut Workbook, id: SheetId, col: u32, w: Option<u16>) {
  if let Some(i) = wb.index_of(id) {
    wb.set_col_width(i, col, w);
  }
}

fn content(wb: &mut Workbook, id: SheetId, data: &SheetData) {
  if let Some(i) = wb.index_of(id) {
    wb.replace_sheet_content(i, data);
  }
}

fn rename(wb: &mut Workbook, id: SheetId, name: &str) {
  if let Some(i) = wb.index_of(id) {
    wb.rename_sheet(i, name);
  }
}

fn move_sheet(wb: &mut Workbook, id: SheetId, to: usize) {
  if let Some(i) = wb.index_of(id) {
    wb.move_sheet(i, to);
  }
}

/// Where the cursor goes when a step is undone or redone.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Location {
  pub sheet: SheetId,
  pub cursor: CellAddr,
  /// Selection anchor at the time of the change, restored with the cursor.
  pub anchor: Option<CellAddr>,
}

#[derive(Debug)]
struct Step {
  id: u64,
  ops: Vec<Op>,
  loc: Location,
}

pub struct History {
  undo: Vec<Step>,
  redo: Vec<Step>,
  limit: usize,
  next_id: u64,
  /// Id of the top undo step when the file was last saved/loaded.
  saved: Option<u64>,
}

impl History {
  /// Change the number of steps kept (dropping the oldest ones beyond it).
  pub fn set_limit(&mut self, limit: usize) {
    self.limit = limit.max(1);
    let excess = self.undo.len().saturating_sub(self.limit);
    self.undo.drain(..excess);
  }

  pub fn new(limit: usize) -> Self {
    Self {
      undo: Vec::new(),
      redo: Vec::new(),
      limit: limit.max(1),
      next_id: 0,
      saved: None,
    }
  }

  /// Record ops that have already been applied. A new change clears the redo stack.
  pub fn record(&mut self, ops: Vec<Op>, loc: Location) {
    if ops.is_empty() {
      return;
    }
    self.redo.clear();
    self.undo.push(Step {
      id: self.next_id,
      ops,
      loc,
    });
    self.next_id += 1;
    if self.undo.len() > self.limit {
      self.undo.remove(0);
    }
  }

  pub fn undo(&mut self, wb: &mut Workbook) -> Option<Location> {
    let step = self.undo.pop()?;
    for op in step.ops.iter().rev() {
      op.revert(wb);
    }
    let loc = step.loc;
    self.redo.push(step);
    Some(loc)
  }

  pub fn redo(&mut self, wb: &mut Workbook) -> Option<Location> {
    let step = self.redo.pop()?;
    for op in &step.ops {
      op.apply(wb);
    }
    let loc = step.loc;
    self.undo.push(step);
    Some(loc)
  }

  /// Changes whenever a step is recorded, undone or redone.
  pub fn version(&self) -> (usize, usize, Option<u64>) {
    (
      self.undo.len(),
      self.redo.len(),
      self.undo.last().map(|s| s.id),
    )
  }

  /// Count as modified until the next save (a recovered autosave).
  pub fn mark_unsaved(&mut self) {
    self.saved = Some(u64::MAX);
  }

  pub fn mark_saved(&mut self) {
    self.saved = self.undo.last().map(|s| s.id);
  }

  /// True if the workbook differs from the last saved state (undoing back to it counts as clean).
  pub fn is_modified(&self) -> bool {
    self.undo.last().map(|s| s.id) != self.saved
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn a(s: &str) -> CellAddr {
    CellAddr::parse(s).unwrap()
  }

  /// Set a cell on sheet 0 and record it, like the app does.
  fn edit(wb: &mut Workbook, h: &mut History, addr: &str, raw: &str) {
    let old = wb.set_cell(0, a(addr), raw);
    let sheet = wb.sheets[0].id;
    let op = Op::SetCell {
      sheet,
      addr: a(addr),
      old,
      new: raw.into(),
    };
    h.record(
      vec![op],
      Location {
        sheet,
        cursor: a(addr),
        anchor: None,
      },
    );
  }

  #[test]
  fn undo_redo_cells_and_recalc() {
    let (mut wb, mut h) = (Workbook::new(), History::new(100));
    edit(&mut wb, &mut h, "A1", "1");
    edit(&mut wb, &mut h, "A2", "=A1*10");
    edit(&mut wb, &mut h, "A1", "5");
    assert_eq!(wb.value(0, a("A2")).display(), "50");

    let loc = h.undo(&mut wb).unwrap();
    assert_eq!(loc.cursor, a("A1"));
    assert_eq!(wb.value(0, a("A2")).display(), "10");
    h.undo(&mut wb);
    assert_eq!(wb.raw(0, a("A2")), "");
    h.redo(&mut wb);
    h.redo(&mut wb);
    assert_eq!(wb.value(0, a("A2")).display(), "50");
    assert!(h.redo(&mut wb).is_none());
  }

  #[test]
  fn undo_redo_format() {
    let (mut wb, mut h) = (Workbook::new(), History::new(100));
    let sheet = wb.sheets[0].id;
    let bold = Format {
      bold: Some(true),
      ..Default::default()
    };
    let old = wb.set_format(0, a("B2"), bold);
    let op = Op::SetFormat {
      sheet,
      addr: a("B2"),
      old,
      new: bold,
    };
    h.record(
      vec![op],
      Location {
        sheet,
        cursor: a("B2"),
        anchor: None,
      },
    );
    h.undo(&mut wb);
    assert!(wb.format(0, a("B2")).is_empty());
    assert!(
      wb.sheets[0].formats.is_empty(),
      "default format is not stored"
    );
    h.redo(&mut wb);
    assert_eq!(wb.format(0, a("B2")).bold, Some(true));
  }

  #[test]
  fn new_change_clears_redo() {
    let (mut wb, mut h) = (Workbook::new(), History::new(100));
    edit(&mut wb, &mut h, "A1", "1");
    h.undo(&mut wb);
    edit(&mut wb, &mut h, "B1", "2");
    assert!(h.redo(&mut wb).is_none());
    assert_eq!(wb.raw(0, a("A1")), "");
  }

  #[test]
  fn grouped_step_undoes_together() {
    let (mut wb, mut h) = (Workbook::new(), History::new(100));
    let sheet = wb.sheets[0].id;
    let mut ops = Vec::new();
    for (addr, raw) in [("A1", "1"), ("A2", "2")] {
      let old = wb.set_cell(0, a(addr), raw);
      ops.push(Op::SetCell {
        sheet,
        addr: a(addr),
        old,
        new: raw.into(),
      });
    }
    h.record(
      ops,
      Location {
        sheet,
        cursor: a("A1"),
        anchor: None,
      },
    );
    h.undo(&mut wb);
    assert_eq!((wb.raw(0, a("A1")), wb.raw(0, a("A2"))), ("", ""));
  }

  #[test]
  fn limit_drops_oldest() {
    let (mut wb, mut h) = (Workbook::new(), History::new(2));
    for v in ["1", "2", "3"] {
      edit(&mut wb, &mut h, "A1", v);
    }
    h.undo(&mut wb);
    h.undo(&mut wb);
    assert!(h.undo(&mut wb).is_none());
    assert_eq!(wb.raw(0, a("A1")), "1");
  }

  #[test]
  fn modified_tracking() {
    let (mut wb, mut h) = (Workbook::new(), History::new(100));
    assert!(!h.is_modified());
    edit(&mut wb, &mut h, "A1", "1");
    assert!(h.is_modified());
    h.mark_saved();
    assert!(!h.is_modified());
    edit(&mut wb, &mut h, "A1", "2");
    assert!(h.is_modified());
    h.undo(&mut wb);
    assert!(!h.is_modified());
    h.undo(&mut wb);
    assert!(h.is_modified());
  }

  #[test]
  fn add_sheet_undo_redo_keeps_identity() {
    let (mut wb, mut h) = (Workbook::new(), History::new(100));
    edit(&mut wb, &mut h, "A1", "=Data!A1+1");
    let index = wb.add_sheet("Data");
    let id = wb.sheets[index].id;
    let loc = Location {
      sheet: id,
      cursor: a("A1"),
      anchor: None,
    };
    h.record(
      vec![Op::AddSheet {
        id,
        index,
        name: "Data".into(),
      }],
      loc,
    );
    wb.set_cell(index, a("A1"), "1");
    // (cell edit on Data intentionally not recorded; sheet removal discards it)
    assert_eq!(wb.value(0, a("A1")).display(), "2");

    h.undo(&mut wb);
    assert_eq!(wb.sheets.len(), 1);
    assert_eq!(wb.value(0, a("A1")).display(), "#REF!");
    h.redo(&mut wb);
    assert_eq!(wb.sheets[1].id, id);
    assert_eq!(wb.value(0, a("A1")).display(), "1");
  }
}
