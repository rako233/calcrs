//! Workbook model: sheets, cells, dependency graph and recalculation.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::rc::Rc;

use crate::address::{CellAddr, col_to_letters};
use crate::chart::Chart;
use crate::conditional::{self, CondFormat, ICON_COLORS, ICON_SETS, RuleKind};
use crate::filter::{AutoFilter, value_key};
use crate::format::{
  Color, Format, NumberKind, NumberSettings, RangeFormat, display_value, wrap_lines,
};
use crate::formula::{
  self, Axis, Ctx, Expr, Lookup, ParseError, Shift, VOLATILE, adjust_references,
};
use crate::pdf::PrintSettings;
use crate::pivot::Pivot;
use crate::validation::{Validation, ValidationKind};
use crate::value::{self, ErrorKind, Value};

/// Stable sheet identity; survives renames and reordering.
pub type SheetId = u32;
/// Global cell identity.
type Key = (SheetId, CellAddr);

#[derive(Debug)]
pub struct Cell {
  /// Content exactly as typed by the user.
  pub raw: String,
  /// `Some` if `raw` starts with `=`.
  formula: Option<Result<Expr, ParseError>>,
  /// Literal value or last computed formula result.
  pub value: Value,
}

impl Cell {
  /// Parse raw content. Formula values are filled in by recalculation.
  fn new(raw: String) -> Self {
    match raw.strip_prefix('=') {
      Some(src) => Cell {
        formula: Some(formula::parse(src)),
        raw,
        value: Value::Empty,
      },
      None => Cell {
        value: Value::from_literal(&raw),
        formula: None,
        raw,
      },
    }
  }
}

#[derive(Debug)]
pub struct Sheet {
  pub id: SheetId,
  pub name: String,
  pub cells: HashMap<CellAddr, Cell>,
  /// Cell-level formats, independent of content (a formatted cell may be empty). Empty formats
  /// are not stored.
  pub formats: HashMap<CellAddr, Format>,
  /// Range-level formats; later entries win where ranges overlap.
  pub ranges: Vec<RangeFormat>,
  /// Sheet-level format.
  pub format: Format,
  /// Column widths in screen columns; columns not listed have `DEFAULT_COL_WIDTH`.
  pub col_widths: BTreeMap<u32, u16>,
  /// Frozen panes: the first cell that scrolls; rows above and columns left of it stay in
  /// place. `A1` = nothing frozen.
  pub freeze: CellAddr,
  /// Conditional formats in priority order (first wins).
  pub conditional: Vec<CondFormat>,
  /// Charts, drawn in this order (later ones on top).
  pub charts: Vec<Chart>,
  /// Hidden rows and columns (by the user; see also the AutoFilter).
  pub hidden_rows: BTreeSet<u32>,
  pub hidden_cols: BTreeSet<u32>,
  pub filter: Option<AutoFilter>,
  /// Data validation rules (the first containing a cell applies).
  pub validation: Vec<Validation>,
  /// Notes (comments) on cells.
  pub notes: BTreeMap<CellAddr, String>,
  /// Page setup for printing.
  pub print: PrintSettings,
  /// Row heights in screen lines set by hand (rows not listed fit their wrapped text).
  pub row_heights: BTreeMap<u32, u16>,
  /// Pivot tables whose output is on this sheet.
  pub pivots: Vec<Pivot>,
  /// Merged cell areas (top-left, bottom-right; at least two cells, not overlapping).
  pub merges: Vec<(CellAddr, CellAddr)>,
  /// Fitted heights of rows with wrapped text (derived, see `Workbook::refit`).
  pub auto_heights: BTreeMap<u32, u16>,
}

/// How deep number kinds are inferred through chains of formulas.
const INFER_DEPTH: u8 = 16;

/// Width of a column without explicit width (including the 1 character gap to the next one).
pub const DEFAULT_COL_WIDTH: u16 = 10;
pub const MIN_COL_WIDTH: u16 = 2;
/// Tallest row, in screen lines.
pub const MAX_ROW_HEIGHT: u16 = 20;
pub const MAX_COL_WIDTH: u16 = 200;

/// Sheet content without identity: loading files, and restoring a deleted sheet on undo.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SheetData {
  pub name: String,
  pub cells: Vec<(CellAddr, String)>,
  pub formats: Vec<(CellAddr, Format)>,
  pub ranges: Vec<RangeFormat>,
  pub format: Format,
  pub col_widths: BTreeMap<u32, u16>,
  pub freeze: CellAddr,
  pub conditional: Vec<CondFormat>,
  pub charts: Vec<Chart>,
  pub hidden_rows: BTreeSet<u32>,
  pub hidden_cols: BTreeSet<u32>,
  pub filter: Option<AutoFilter>,
  /// Data validation rules (the first containing a cell applies).
  pub validation: Vec<Validation>,
  /// Notes (comments) on cells.
  pub notes: BTreeMap<CellAddr, String>,
  /// Page setup for printing.
  pub print: PrintSettings,
  /// Row heights in screen lines set by hand (rows not listed fit their wrapped text).
  pub row_heights: BTreeMap<u32, u16>,
  /// Pivot tables whose output is on this sheet.
  pub pivots: Vec<Pivot>,
  /// Merged cell areas (top-left, bottom-right; at least two cells, not overlapping).
  pub merges: Vec<(CellAddr, CellAddr)>,
}

impl SheetData {
  /// The sheet after inserting/deleting rows or columns: cells, formats, range formats and
  /// column widths move; formulas in it are adjusted (`name` is this sheet's name).
  pub fn shifted(&self, shift: Shift) -> SheetData {
    let name = &self.name;
    let own = |s: Option<&str>| s.is_none_or(|n| n.eq_ignore_ascii_case(name));
    let cells = self
      .cells
      .iter()
      .filter_map(|(a, raw)| {
        let raw = match raw.strip_prefix('=') {
          Some(f) => format!("={}", adjust_references(f, own, shift)),
          None => raw.clone(),
        };
        Some((shift.addr(*a)?, raw))
      })
      .collect();
    let formats = self
      .formats
      .iter()
      .filter_map(|(a, f)| Some((shift.addr(*a)?, *f)))
      .collect();
    let ranges = self
      .ranges
      .iter()
      .filter_map(|r| {
        let (lo, hi) = shift.rect(r.lo, r.hi)?;
        Some(RangeFormat::new(lo, hi, r.format))
      })
      .collect();
    let col_widths = match shift.axis {
      Axis::Row => self.col_widths.clone(),
      Axis::Col => self
        .col_widths
        .iter()
        .filter_map(|(c, w)| Some((shift.pos(*c)?, *w)))
        .collect(),
    };
    SheetData {
      name: self.name.clone(),
      cells,
      formats,
      ranges,
      freeze: shift
        .axis
        .with(self.freeze, shift.count(shift.axis.get(self.freeze))),
      conditional: self
        .conditional
        .iter()
        .filter_map(|c| {
          let (lo, hi) = shift.rect(c.lo, c.hi)?;
          let values = c.values.clone().map(|v| match v.strip_prefix('=') {
            Some(f) => format!("={}", adjust_references(f, own, shift)),
            None if c.kind == RuleKind::Formula => adjust_references(&v, own, shift),
            None => v,
          });
          Some(c.with_rect(lo, hi).with_values(values))
        })
        .collect(),
      format: self.format,
      col_widths,
      charts: self
        .charts
        .iter()
        .filter_map(|c| shift_chart(c, shift))
        .collect(),
      // Hidden rows/columns move; deleted ones are gone.
      hidden_rows: match shift.axis {
        Axis::Row => self
          .hidden_rows
          .iter()
          .filter_map(|r| shift.pos(*r))
          .collect(),
        Axis::Col => self.hidden_rows.clone(),
      },
      hidden_cols: match shift.axis {
        Axis::Col => self
          .hidden_cols
          .iter()
          .filter_map(|c| shift.pos(*c))
          .collect(),
        Axis::Row => self.hidden_cols.clone(),
      },
      // The filter range moves and grows/shrinks; column filters follow their columns.
      filter: self.filter.as_ref().and_then(|f| {
        let (lo, hi) = shift.rect(f.lo, f.hi)?;
        let columns = match shift.axis {
          Axis::Row => f.columns.clone(),
          Axis::Col => f
            .columns
            .iter()
            .filter_map(|(c, cf)| Some((shift.pos(*c)?, cf.clone())))
            .collect(),
        };
        Some(AutoFilter { lo, hi, columns })
      }),
      // Merged areas move and grow/shrink like ranges; gone when deleted or one cell.
      merges: self
        .merges
        .iter()
        .filter_map(|(lo, hi)| shift.rect(*lo, *hi))
        .filter(|(lo, hi)| lo != hi)
        .collect(),
      pivots: self
        .pivots
        .iter()
        .filter_map(|p| {
          // The output moves like a cell range; a source on this sheet like a range too.
          let anchor = shift.addr(p.anchor)?;
          let out_hi = shift.rect(p.anchor, p.out_hi).map_or(anchor, |r| r.1);
          let p = Pivot {
            anchor,
            out_hi,
            ..p.clone()
          };
          if p.src_sheet.eq_ignore_ascii_case(name) {
            p.shift_source(shift)
          } else {
            Some(p)
          }
        })
        .collect(),
      row_heights: match shift.axis {
        Axis::Row => self
          .row_heights
          .iter()
          .filter_map(|(r, h)| Some((shift.pos(*r)?, *h)))
          .collect(),
        Axis::Col => self.row_heights.clone(),
      },
      print: PrintSettings {
        area: self.print.area.and_then(|(lo, hi)| shift.rect(lo, hi)),
        repeat_rows: match shift.axis {
          Axis::Col => self.print.repeat_rows,
          Axis::Row => self.print.repeat_rows.and_then(|(a, b)| {
            let (lo, hi) = shift.rect(CellAddr::new(0, a), CellAddr::new(0, b))?;
            Some((lo.row, hi.row))
          }),
        },
        ..self.print
      },
      notes: self
        .notes
        .iter()
        .filter_map(|(a, n)| Some((shift.addr(*a)?, n.clone())))
        .collect(),
      validation: self
        .validation
        .iter()
        .filter_map(|v| {
          let (lo, hi) = shift.rect(v.lo, v.hi)?;
          Some(Validation {
            lo,
            hi,
            ..v.clone()
          })
        })
        .collect(),
    }
  }
}

/// A chart after inserting/deleting rows or columns: its data range moves and grows/shrinks
/// like a range format, its anchor moves like a cell (to the deletion point when deleted).
/// `None` when all of its data is deleted.
pub fn shift_chart(c: &Chart, shift: Shift) -> Option<Chart> {
  // Data on another sheet stays where it is (that sheet's changes move it).
  let (lo, hi) = if c.data_sheet.is_some() {
    (c.lo, c.hi)
  } else {
    shift.rect(c.lo, c.hi)?
  };
  let at = shift.axis.get(c.anchor);
  let pos = shift.pos(at).unwrap_or(shift.at.min(at));
  Some(Chart {
    lo,
    hi,
    anchor: shift.axis.with(c.anchor, pos),
    ..c.clone()
  })
}

/// A named range: refers to a rectangle on a sheet (by name; empty = the sheet was deleted).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedRange {
  pub name: String,
  pub sheet: String,
  pub lo: CellAddr,
  pub hi: CellAddr,
}

impl NamedRange {
  /// `Sheet1!$B$2:$B$13` (`#REF!` when the sheet was deleted); a single cell without `:`.
  pub fn refers_to(&self) -> String {
    let abs = |a: CellAddr| format!("${}${}", col_to_letters(a.col), a.row + 1);
    let range = if self.lo == self.hi {
      abs(self.lo)
    } else {
      format!("{}:{}", abs(self.lo), abs(self.hi))
    };
    if self.sheet.is_empty() {
      format!("#REF!{range}")
    } else {
      format!("{}!{range}", crate::formula::quote_sheet_name(&self.sheet))
    }
  }

  /// Whether a text can be a name: a letter or `_` first, then letters, digits, `_` or
  /// `.`; not a cell address (`AB12`), not `TRUE`/`FALSE`.
  pub fn valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    let first_ok = chars.next().is_some_and(|c| c.is_alphabetic() || c == '_');
    first_ok
      && name
        .chars()
        .all(|c| c.is_alphanumeric() || c == '_' || c == '.')
      && CellAddr::parse(&name.to_ascii_uppercase()).is_none()
      && !name.eq_ignore_ascii_case("true")
      && !name.eq_ignore_ascii_case("false")
  }
}

pub struct Workbook {
  pub sheets: Vec<Sheet>,
  /// Named ranges, in definition order (names unique case-insensitively).
  pub names: Vec<NamedRange>,
  next_id: SheetId,
  deps: Deps,
  /// Statistics of rule ranges (top N, average, duplicates, scales), computed when first
  /// needed and dropped on every value change.
  stats: RefCell<HashMap<(SheetId, CellAddr, CellAddr), Rc<RangeStats>>>,
}

/// Values of a conditional rule's range, for the rules that compare a cell with the others.
#[derive(Debug, Default)]
pub struct RangeStats {
  /// Numbers, ascending.
  pub numbers: Vec<f64>,
  /// How often each non-empty, non-error value occurs (text case-insensitive).
  pub counts: HashMap<String, usize>,
}

impl RangeStats {
  fn mean(&self) -> Option<f64> {
    (!self.numbers.is_empty()).then(|| self.numbers.iter().sum::<f64>() / self.numbers.len() as f64)
  }

  fn min_max(&self) -> Option<(f64, f64)> {
    Some((*self.numbers.first()?, *self.numbers.last()?))
  }

  /// Where `n` lies between the smallest and largest number, 0..=1 (0.5 when all are
  /// equal).
  fn position(&self, n: f64) -> Option<f64> {
    let (lo, hi) = self.min_max()?;
    Some(if hi > lo { (n - lo) / (hi - lo) } else { 0.5 })
  }
}

/// Key of a value for duplicate counting.
fn dup_key(v: &Value) -> Option<String> {
  match v {
    Value::Empty | Value::Error(_) => None,
    Value::Text(t) => Some(format!("t{}", t.to_lowercase())),
    v => Some(format!("v{}", v.display())),
  }
}

/// What a data bar or icon rule draws in a cell (besides formats).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Decor {
  /// Filled part of the cell (0..=1) and the bar color.
  pub bar: Option<(f64, Color)>,
  /// Icon shown before the value, with its color.
  pub icon: Option<(char, Color)>,
}

static EMPTY: Value = Value::Empty;

impl Workbook {
  pub fn new() -> Self {
    let mut wb = Self {
      sheets: Vec::new(),
      names: Vec::new(),
      next_id: 0,
      deps: Deps::default(),
      stats: RefCell::default(),
    };
    wb.add_sheet("Sheet1");
    wb
  }

  /// Build a workbook from loaded data: (sheet name, [(address, raw content)]).
  pub fn from_sheets(sheets: Vec<SheetData>) -> Self {
    let mut wb = Self {
      sheets: Vec::new(),
      names: Vec::new(),
      next_id: 0,
      deps: Deps::default(),
      stats: RefCell::default(),
    };
    for data in sheets {
      let id = wb.next_id;
      wb.next_id += 1;
      let cells = data
        .cells
        .into_iter()
        .filter(|(_, raw)| !raw.is_empty())
        .map(|(addr, raw)| (addr, Cell::new(raw)))
        .collect();
      let formats = data
        .formats
        .into_iter()
        .filter(|(_, f)| !f.is_empty())
        .collect();
      wb.sheets.push(Sheet {
        id,
        name: data.name,
        cells,
        formats,
        ranges: data.ranges,
        format: data.format,
        col_widths: data.col_widths,
        freeze: data.freeze,
        conditional: data.conditional,
        charts: data.charts,
        hidden_rows: data.hidden_rows,
        hidden_cols: data.hidden_cols,
        filter: data.filter,
        validation: data.validation,
        notes: data.notes,
        print: data.print,
        row_heights: data.row_heights,
        pivots: data.pivots,
        merges: data.merges,
        auto_heights: BTreeMap::new(),
      });
    }
    wb.rebuild();
    wb
  }

  /// Appends a sheet and returns its index.
  pub fn add_sheet(&mut self, name: &str) -> usize {
    let id = self.next_id;
    self.insert_sheet(self.sheets.len(), id, name);
    self.sheets.len() - 1
  }

  /// Insert an empty sheet with a given id (used by redo to restore the same identity).
  pub fn insert_sheet(&mut self, index: usize, id: SheetId, name: &str) {
    self.next_id = self.next_id.max(id + 1);
    let index = index.min(self.sheets.len());
    self.sheets.insert(
      index,
      Sheet {
        id,
        name: name.to_string(),
        cells: HashMap::new(),
        formats: HashMap::new(),
        ranges: Vec::new(),
        format: Format::default(),
        col_widths: BTreeMap::new(),
        freeze: CellAddr::default(),
        conditional: Vec::new(),
        charts: Vec::new(),
        hidden_rows: BTreeSet::new(),
        hidden_cols: BTreeSet::new(),
        filter: None,
        validation: Vec::new(),
        notes: BTreeMap::new(),
        print: PrintSettings::default(),
        row_heights: BTreeMap::new(),
        pivots: Vec::new(),
        merges: Vec::new(),
        auto_heights: BTreeMap::new(),
      },
    );
    // References to this name may have been dangling until now.
    self.rebuild();
  }

  /// Remove a sheet; formulas referencing it become `#REF!`. The last sheet cannot be removed.
  pub fn remove_sheet(&mut self, id: SheetId) -> Option<Sheet> {
    if self.sheets.len() <= 1 {
      return None;
    }
    let sheet = self.sheets.remove(self.index_of(id)?);
    self.rebuild();
    Some(sheet)
  }

  /// Snapshot of a sheet's content (for undoing its deletion).
  pub fn sheet_data(&self, index: usize) -> SheetData {
    let s = &self.sheets[index];
    let mut cells: Vec<_> = s.cells.iter().map(|(a, c)| (*a, c.raw.clone())).collect();
    cells.sort_by_key(|(a, _)| (a.row, a.col));
    let mut formats: Vec<_> = s.formats.iter().map(|(a, f)| (*a, *f)).collect();
    formats.sort_by_key(|(a, _)| (a.row, a.col));
    SheetData {
      name: s.name.clone(),
      cells,
      formats,
      ranges: s.ranges.clone(),
      format: s.format,
      col_widths: s.col_widths.clone(),
      freeze: s.freeze,
      conditional: s.conditional.clone(),
      charts: s.charts.clone(),
      hidden_rows: s.hidden_rows.clone(),
      hidden_cols: s.hidden_cols.clone(),
      filter: s.filter.clone(),
      validation: s.validation.clone(),
      notes: s.notes.clone(),
      print: s.print,
      row_heights: s.row_heights.clone(),
      pivots: s.pivots.clone(),
      merges: s.merges.clone(),
    }
  }

  /// Insert a sheet with given id and content (undo of a deletion).
  pub fn insert_sheet_data(&mut self, index: usize, id: SheetId, data: &SheetData) {
    self.next_id = self.next_id.max(id + 1);
    let index = index.min(self.sheets.len());
    self.sheets.insert(
      index,
      Sheet {
        id,
        name: data.name.clone(),
        cells: data
          .cells
          .iter()
          .filter(|(_, raw)| !raw.is_empty())
          .map(|(a, raw)| (*a, Cell::new(raw.clone())))
          .collect(),
        formats: data.formats.iter().copied().collect(),
        ranges: data.ranges.clone(),
        format: data.format,
        col_widths: data.col_widths.clone(),
        freeze: data.freeze,
        conditional: data.conditional.clone(),
        charts: data.charts.clone(),
        hidden_rows: data.hidden_rows.clone(),
        hidden_cols: data.hidden_cols.clone(),
        filter: data.filter.clone(),
        validation: data.validation.clone(),
        notes: data.notes.clone(),
        print: data.print,
        row_heights: data.row_heights.clone(),
        pivots: data.pivots.clone(),
        merges: data.merges.clone(),
        auto_heights: BTreeMap::new(),
      },
    );
    self.rebuild();
  }

  pub fn col_width(&self, sheet: usize, col: u32) -> u16 {
    self.sheets[sheet]
      .col_widths
      .get(&col)
      .copied()
      .unwrap_or(DEFAULT_COL_WIDTH)
  }

  /// The merged area a cell belongs to.
  pub fn merge_at(&self, sheet: usize, a: CellAddr) -> Option<(CellAddr, CellAddr)> {
    self.sheets[sheet]
      .merges
      .iter()
      .find(|(lo, hi)| a.col >= lo.col && a.col <= hi.col && a.row >= lo.row && a.row <= hi.row)
      .copied()
  }

  /// Whether any merged area overlaps a rectangle.
  pub fn merges_in(&self, sheet: usize, lo: CellAddr, hi: CellAddr) -> bool {
    self.sheets[sheet]
      .merges
      .iter()
      .any(|(a, b)| a.col <= hi.col && b.col >= lo.col && a.row <= hi.row && b.row >= lo.row)
  }

  /// Height of a row in screen lines: set by hand, else fitted to wrapped text, else 1.
  pub fn row_height(&self, sheet: usize, row: u32) -> u16 {
    let s = &self.sheets[sheet];
    s.row_heights
      .get(&row)
      .or_else(|| s.auto_heights.get(&row))
      .copied()
      .unwrap_or(1)
  }

  /// Screen line of a row's top, counted from row 1 (hidden rows count too, like the
  /// chart layout always did).
  pub fn row_y(&self, sheet: usize, row: u32) -> u64 {
    let s = &self.sheets[sheet];
    let extra: u64 = s
      .auto_heights
      .range(..row)
      .filter(|(r, _)| !s.row_heights.contains_key(r))
      .chain(s.row_heights.range(..row))
      .map(|(_, h)| u64::from(h.saturating_sub(1)))
      .sum();
    u64::from(row) + extra
  }

  /// The lines a cell shows: its text wrapped into the column (one line without `wrap`).
  pub fn wrapped_lines(&self, sheet: usize, a: CellAddr, nums: &NumberSettings) -> Vec<String> {
    let v = self.value(sheet, a);
    let f = self.display_format(sheet, a);
    let text = display_value(v, &f, nums);
    if f.wrap != Some(true) || !matches!(v, Value::Text(_)) {
      return vec![text];
    }
    let width = usize::from(self.col_width(sheet, a.col)).saturating_sub(1);
    wrap_lines(&text, width)
  }

  /// Heights of the rows whose wrapped text needs more than one line (at most
  /// `MAX_ROW_HEIGHT`).
  pub fn wrap_heights(&self, sheet: usize) -> BTreeMap<u32, u16> {
    let mut out = BTreeMap::new();
    if !self.has_wrap(sheet) {
      return out;
    }
    let nums = NumberSettings::default();
    for a in self.sheets[sheet].cells.keys() {
      if !matches!(self.value(sheet, *a), Value::Text(_))
        || self.effective_format(sheet, *a).wrap != Some(true)
      {
        continue;
      }
      let n = self
        .wrapped_lines(sheet, *a, &nums)
        .len()
        .min(MAX_ROW_HEIGHT as usize) as u16;
      if n > 1 {
        let h = out.entry(a.row).or_insert(1);
        *h = (*h).max(n);
      }
    }
    out
  }

  /// Fit the automatic row heights of a sheet to its wrapped text.
  pub fn refit(&mut self, sheet: usize) {
    let h = self.wrap_heights(sheet);
    self.sheets[sheet].auto_heights = h;
  }

  /// Whether any level of a sheet wraps text.
  pub fn has_wrap(&self, sheet: usize) -> bool {
    let s = &self.sheets[sheet];
    let on = |f: &Format| f.wrap == Some(true);
    on(&s.format)
      || s.ranges.iter().any(|r| on(&r.format))
      || s.formats.values().any(on)
      || s.conditional.iter().any(|c| on(&c.format))
  }

  /// Screen x of a column's left edge, counted from column A (sum of the widths before it).
  /// Hidden columns take no room.
  pub fn col_x(&self, sheet: usize, col: u32) -> u64 {
    let s = &self.sheets[sheet];
    let extra: i64 = s
      .col_widths
      .range(..col)
      .map(|(_, w)| *w as i64 - DEFAULT_COL_WIDTH as i64)
      .sum();
    let hidden: i64 = s
      .hidden_cols
      .range(..col)
      .map(|c| self.col_width(sheet, *c) as i64)
      .sum();
    (col as i64 * DEFAULT_COL_WIDTH as i64 + extra - hidden) as u64
  }

  /// Whether a row is hidden: by the user, or filtered out by the AutoFilter.
  pub fn row_hidden(&self, sheet: usize, row: u32) -> bool {
    let s = &self.sheets[sheet];
    s.hidden_rows.contains(&row)
      || s
        .filter
        .as_ref()
        .is_some_and(|f| !self.row_passes(sheet, f, row))
  }

  /// Whether any level of a sheet sets a border (the table skips the border pass if not).
  pub fn has_borders(&self, sheet: usize) -> bool {
    let s = &self.sheets[sheet];
    let on = |f: &Format| f.border.unwrap_or(0) != 0;
    on(&s.format)
      || s.ranges.iter().any(|r| on(&r.format))
      || s.formats.values().any(on)
      || s.conditional.iter().any(|c| on(&c.format))
  }

  /// The validation rule of a cell, if any.
  pub fn validation_at(&self, sheet: usize, a: CellAddr) -> Option<&Validation> {
    self.sheets[sheet].validation.iter().find(|v| v.contains(a))
  }

  /// A rule value for a cell: `=formula` evaluated for it (relative references moved from the
  /// rule's top-left), otherwise a literal; `None` when empty or an error.
  fn validation_operand(
    &self,
    sheet: usize,
    rule: &Validation,
    text: &str,
    a: CellAddr,
  ) -> Option<Value> {
    let t = text.trim();
    if t.is_empty() {
      return None;
    }
    let v = match t.strip_prefix('=') {
      Some(f) => {
        let e = crate::formula::parse(f).ok()?;
        Ctx {
          book: self,
          sheet: self.sheets[sheet].id,
          cell: a,
          offset: ((a.col - rule.lo.col) as i64, (a.row - rule.lo.row) as i64),
        }
        .eval(&e)
      }
      None => Value::from_literal(t),
    };
    (!matches!(v, Value::Error(_))).then_some(v)
  }

  /// The allowed values of a list rule, as shown (a range's or name's values; empty ones
  /// left out).
  pub fn validation_items(&self, sheet: usize, rule: &Validation) -> Vec<String> {
    let src = rule.values[0].trim();
    let Some(f) = src.strip_prefix('=') else {
      return src
        .split(',')
        .map(|x| x.trim().to_string())
        .filter(|x| !x.is_empty())
        .collect();
    };
    let Ok(e) = crate::formula::parse(f) else {
      return Vec::new();
    };
    let ctx = Ctx {
      book: self,
      sheet: self.sheets[sheet].id,
      cell: rule.lo,
      offset: (0, 0),
    };
    match ctx.grid(&e) {
      Ok(g) => g
        .values
        .iter()
        .filter(|v| !matches!(v, Value::Empty))
        .map(|v| v.display())
        .collect(),
      Err(_) => Vec::new(),
    }
  }

  /// Whether a cell's value meets its rule (empty cells always do).
  pub fn validation_ok(&self, sheet: usize, rule: &Validation, a: CellAddr) -> bool {
    let v = self.value(sheet, a).clone();
    if matches!(v, Value::Empty) {
      return true;
    }
    let within = |x: f64| {
      let bound = |i: usize| match self.validation_operand(sheet, rule, &rule.values[i], a) {
        Some(Value::Number(n)) => Some(n),
        _ => None,
      };
      bound(0).is_none_or(|lo| x >= lo) && bound(1).is_none_or(|hi| x <= hi)
    };
    match rule.kind {
      ValidationKind::List => {
        let shown = v.display();
        self.validation_items(sheet, rule).iter().any(|item| {
          item.eq_ignore_ascii_case(&shown)
            || matches!((&v, Value::from_literal(item)), (Value::Number(x), Value::Number(y)) if *x == y)
        })
      }
      ValidationKind::Whole => matches!(v, Value::Number(n) if n.fract() == 0.0 && within(n)),
      ValidationKind::Decimal | ValidationKind::Date => matches!(v, Value::Number(n) if within(n)),
      ValidationKind::TextLength => within(v.display().chars().count() as f64),
      ValidationKind::Custom => {
        let src = rule.values[0].trim();
        let f = if src.starts_with('=') {
          src.to_string()
        } else {
          format!("={src}")
        };
        matches!(
          self.validation_operand(sheet, rule, &f, a),
          Some(Value::Bool(true))
        ) || matches!(self.validation_operand(sheet, rule, &f, a), Some(Value::Number(n)) if n != 0.0)
      }
    }
  }

  /// Whether a row passes the AutoFilter (rows outside it and the header always do).
  pub fn row_passes(&self, sheet: usize, f: &AutoFilter, row: u32) -> bool {
    if !f.covers_row(row) {
      return true;
    }
    f.columns.iter().all(|(col, cf)| {
      let a = CellAddr::new(*col, row);
      let v = self.value(sheet, a);
      cf.passes(v, &value_key(v, &self.display_format(sheet, a)))
    })
  }

  /// The distinct values of a filter column (below the header) as the filter lists them,
  /// in sort order (numbers, then text, ...); empty cells (as "") last.
  pub fn filter_values(&self, sheet: usize, f: &AutoFilter, col: u32) -> Vec<String> {
    let mut seen: Vec<(Value, String)> = Vec::new();
    for row in f.lo.row + 1..=f.hi.row {
      let a = CellAddr::new(col, row);
      let v = self.value(sheet, a).clone();
      let key = value_key(&v, &self.display_format(sheet, a));
      if !seen.iter().any(|(_, k)| *k == key) {
        seen.push((v, key));
      }
    }
    seen.sort_by(|a, b| match (&a.0, &b.0) {
      (Value::Empty, Value::Empty) => std::cmp::Ordering::Equal,
      (Value::Empty, _) => std::cmp::Ordering::Greater,
      (_, Value::Empty) => std::cmp::Ordering::Less,
      (x, y) => value::compare(x, y).unwrap_or(std::cmp::Ordering::Equal),
    });
    seen.into_iter().map(|(_, k)| k).collect()
  }

  pub fn col_hidden(&self, sheet: usize, col: u32) -> bool {
    self.sheets[sheet].hidden_cols.contains(&col)
  }

  /// The column whose span contains screen x `x` (counted from column A).
  pub fn col_at_x(&self, sheet: usize, x: u64) -> u32 {
    // Columns are at least MIN_COL_WIDTH wide, so the column is at most x / MIN_COL_WIDTH.
    let (mut lo, mut hi) = (0u32, (x / MIN_COL_WIDTH as u64) as u32 + 1);
    while lo < hi {
      let mid = lo + (hi - lo).div_ceil(2);
      if self.col_x(sheet, mid) <= x {
        lo = mid;
      } else {
        hi = mid - 1;
      }
    }
    lo
  }

  /// Whether a chart covers (part of) a cell.
  pub fn chart_covers(&self, sheet: usize, c: &Chart, addr: CellAddr) -> bool {
    if !c.covers_row(addr.row) || addr.col < c.anchor.col {
      return false;
    }
    self.col_x(sheet, addr.col) < self.col_x(sheet, c.anchor.col) + c.width as u64
  }

  /// The topmost chart covering a cell.
  pub fn chart_at(&self, sheet: usize, addr: CellAddr) -> Option<usize> {
    let charts = &self.sheets[sheet].charts;
    (0..charts.len())
      .rev()
      .find(|&i| self.chart_covers(sheet, &charts[i], addr))
  }

  /// Set a column's width (`None` = default) and return the previous explicit width.
  pub fn set_col_width(&mut self, sheet: usize, col: u32, width: Option<u16>) -> Option<u16> {
    let widths = &mut self.sheets[sheet].col_widths;
    match width {
      Some(w) if w != DEFAULT_COL_WIDTH => {
        widths.insert(col, w.clamp(MIN_COL_WIDTH, MAX_COL_WIDTH))
      }
      _ => widths.remove(&col),
    }
  }

  /// Replace a sheet's content (not its id or name) and recalculate.
  pub fn replace_sheet_content(&mut self, index: usize, data: &SheetData) {
    let s = &mut self.sheets[index];
    s.cells = data
      .cells
      .iter()
      .filter(|(_, raw)| !raw.is_empty())
      .map(|(a, raw)| (*a, Cell::new(raw.clone())))
      .collect();
    s.formats = data.formats.iter().copied().collect();
    s.ranges = data.ranges.clone();
    s.format = data.format;
    s.col_widths = data.col_widths.clone();
    s.freeze = data.freeze;
    s.conditional = data.conditional.clone();
    s.charts = data.charts.clone();
    s.hidden_rows = data.hidden_rows.clone();
    s.hidden_cols = data.hidden_cols.clone();
    s.filter = data.filter.clone();
    s.validation = data.validation.clone();
    s.notes = data.notes.clone();
    s.print = data.print;
    s.row_heights = data.row_heights.clone();
    s.pivots = data.pivots.clone();
    s.merges = data.merges.clone();
    self.rebuild();
  }

  /// Rename a sheet; references by name are resolved again.
  pub fn rename_sheet(&mut self, index: usize, name: &str) {
    self.sheets[index].name = name.to_string();
    self.rebuild();
  }

  /// Move a sheet to another position (ids stay, so nothing is recalculated).
  pub fn move_sheet(&mut self, from: usize, to: usize) {
    let s = self.sheets.remove(from);
    self.sheets.insert(to.min(self.sheets.len()), s);
  }

  /// Is `name` free for a sheet (case-insensitive), not counting sheet `except`?
  pub fn sheet_name_free(&self, name: &str, except: Option<usize>) -> bool {
    !self
      .sheets
      .iter()
      .enumerate()
      .any(|(i, s)| Some(i) != except && s.name.eq_ignore_ascii_case(name))
  }

  pub fn index_of(&self, id: SheetId) -> Option<usize> {
    self.sheets.iter().position(|s| s.id == id)
  }

  /// First free name of the form `SheetN`.
  pub fn unique_sheet_name(&self) -> String {
    (1..)
      .map(|n| format!("Sheet{n}"))
      .find(|n| self.sheet_by_name(n).is_none())
      .expect("infinite range")
  }

  pub fn raw(&self, sheet: usize, addr: CellAddr) -> &str {
    self.sheets[sheet]
      .cells
      .get(&addr)
      .map_or("", |c| c.raw.as_str())
  }

  /// Cell-level format (not resolved).
  pub fn format(&self, sheet: usize, addr: CellAddr) -> Format {
    self.sheets[sheet]
      .formats
      .get(&addr)
      .copied()
      .unwrap_or_default()
  }

  /// What a cell inherits from range and sheet level (later ranges first).
  pub fn inherited_format(&self, sheet: usize, addr: CellAddr) -> Format {
    let s = &self.sheets[sheet];
    s.ranges
      .iter()
      .rev()
      .filter(|r| r.contains(addr))
      .fold(Format::default(), |acc, r| acc.or(&r.format))
      .or(&s.format)
  }

  /// Effective format: cell -> ranges -> sheet, resolved per attribute; a formula without a
  /// number format gets the one inferred from its inputs (`=A1+30` of a date is a date).
  pub fn effective_format(&self, sheet: usize, addr: CellAddr) -> Format {
    self.format_at_depth(sheet, addr, INFER_DEPTH)
  }

  /// Format a cell is shown with: the formats of the conditional rules that hold for it
  /// (first rule wins per attribute) over the effective format. Not used for copying.
  pub fn display_format(&self, sheet: usize, addr: CellAddr) -> Format {
    let mut base = self.effective_format(sheet, addr);
    // A format code's section color (`[Red]`) beats the cell's text color, like common spreadsheets;
    // conditional formats beat both.
    if let Some(code) = base.code
      && let Some((_, Some(c))) = crate::numfmt::render(
        &code.text(),
        self.value(sheet, addr),
        &crate::format::NumberSettings::default(),
      )
    {
      base.fg = Some(c);
    }
    self.sheets[sheet]
      .conditional
      .iter()
      .filter(|c| c.contains(addr) && self.rule_holds(sheet, c, addr))
      .fold(Format::default(), |acc, c| {
        let mut f = c.format;
        // A color scale colors the background by the value's place in the range.
        if c.kind == RuleKind::ColorScale
          && let Value::Number(n) = self.value(sheet, addr)
          && let Some(colors) = conditional::parse_colors(&c.values[0])
          && let Some(t) = self.range_stats(sheet, c).position(*n)
        {
          f.bg = f.bg.or(Some(conditional::blend(&colors, t)));
        }
        acc.or(&f)
      })
      .or(&base)
  }

  /// Data bar and icon of a cell from the first data bar / icon set rule that covers it (a
  /// number cell).
  pub fn decor(&self, sheet: usize, addr: CellAddr) -> Decor {
    let mut d = Decor::default();
    let Value::Number(n) = *self.value(sheet, addr) else {
      return d;
    };
    for c in &self.sheets[sheet].conditional {
      if !c.contains(addr) {
        continue;
      }
      let stats = || self.range_stats(sheet, c);
      match c.kind {
        RuleKind::DataBar if d.bar.is_none() => {
          let Some(color) = Color::parse(&c.values[0]) else {
            continue;
          };
          let Some((lo, hi)) = stats().min_max() else {
            continue;
          };
          // Bars start at 0 (or the smallest value below 0), like the usual automatic bars.
          let (lo, hi) = (lo.min(0.0), hi.max(0.0));
          let t = if hi > lo { (n - lo) / (hi - lo) } else { 1.0 };
          d.bar = Some((t.clamp(0.0, 1.0), color));
        }
        RuleKind::IconSet if d.icon.is_none() => {
          let name = c.values[0].trim().to_ascii_lowercase();
          let Some((_, icons)) = ICON_SETS.iter().find(|(n, _)| *n == name) else {
            continue;
          };
          let Some(t) = stats().position(n) else {
            continue;
          };
          // Thirds of the value range, like the usual default 67% / 33% thresholds.
          let i = if t >= 2.0 / 3.0 {
            0
          } else if t >= 1.0 / 3.0 {
            1
          } else {
            2
          };
          d.icon = Some((icons[i], ICON_COLORS[i]));
        }
        _ => {}
      }
    }
    d
  }

  /// Statistics of a rule's range (cached until a value changes).
  pub fn range_stats(&self, sheet: usize, c: &CondFormat) -> Rc<RangeStats> {
    let s = &self.sheets[sheet];
    let key = (s.id, c.lo, c.hi);
    if let Some(st) = self.stats.borrow().get(&key) {
      return st.clone();
    }
    let mut st = RangeStats::default();
    let mut add = |v: &Value| {
      if let Value::Number(n) = v {
        st.numbers.push(*n);
      }
      if let Some(k) = dup_key(v) {
        *st.counts.entry(k).or_default() += 1;
      }
    };
    let area = (c.hi.col - c.lo.col + 1) as u64 * (c.hi.row - c.lo.row + 1) as u64;
    if area <= s.cells.len() as u64 {
      for row in c.lo.row..=c.hi.row {
        for col in c.lo.col..=c.hi.col {
          add(self.value(sheet, CellAddr::new(col, row)));
        }
      }
    } else {
      for (a, cell) in &s.cells {
        if c.contains(*a) {
          add(&cell.value);
        }
      }
    }
    st.numbers.sort_by(f64::total_cmp);
    let st = Rc::new(st);
    self.stats.borrow_mut().insert(key, st.clone());
    st
  }

  /// Replace a sheet's conditional formats and return the previous list.
  pub fn set_conditional(&mut self, sheet: usize, rules: Vec<CondFormat>) -> Vec<CondFormat> {
    std::mem::replace(&mut self.sheets[sheet].conditional, rules)
  }

  /// Whether a rule holds for `addr` (inside its range). Value and text rules never match
  /// empty cells or errors; a value that cannot be evaluated never matches.
  pub fn rule_holds(&self, sheet: usize, c: &CondFormat, addr: CellAddr) -> bool {
    let (dc, dr) = (addr.col - c.lo.col, addr.row - c.lo.row);
    let v = self.value(sheet, addr);
    // A rule value: `=formula` evaluated for this cell, otherwise a literal.
    let operand = |i: usize| -> Option<Value> {
      match c.expr(i) {
        Some(Ok(e)) => {
          let ctx = Ctx {
            book: self,
            sheet: self.sheets[sheet].id,
            cell: addr,
            offset: (dc as i64, dr as i64),
          };
          match ctx.eval(e) {
            Value::Error(_) => None,
            v => Some(v),
          }
        }
        Some(Err(())) => None,
        None => Some(Value::from_literal(&c.values[i])),
      }
    };
    // Like common spreadsheets, an empty cell compares as 0 (or "" with text); errors never match.
    let cmp = |i: usize| -> Option<std::cmp::Ordering> { value::compare(v, &operand(i)?).ok() };
    let text = || match v {
      Value::Error(_) => None,
      v => Some(v.display().to_lowercase()),
    };
    let needle = || c.values[0].to_lowercase();
    use RuleKind::*;
    match c.kind {
      Greater => cmp(0).is_some_and(|o| o.is_gt()),
      Less => cmp(0).is_some_and(|o| o.is_lt()),
      GreaterEq => cmp(0).is_some_and(|o| o.is_ge()),
      LessEq => cmp(0).is_some_and(|o| o.is_le()),
      Equal => cmp(0).is_some_and(|o| o.is_eq()),
      NotEqual => cmp(0).is_some_and(|o| o.is_ne()),
      Between | NotBetween => {
        let (Some(a), Some(b)) = (cmp(0), cmp(1)) else {
          return false;
        };
        // Between the two values in either order.
        let inside = (a.is_ge() && b.is_le()) || (a.is_le() && b.is_ge());
        inside == (c.kind == Between)
      }
      Contains => text().is_some_and(|t| t.contains(&needle())),
      NotContains => text().is_some_and(|t| !t.contains(&needle())),
      BeginsWith => text().is_some_and(|t| t.starts_with(&needle())),
      EndsWith => text().is_some_and(|t| t.ends_with(&needle())),
      Blank => matches!(v, Value::Empty),
      NotBlank => !matches!(v, Value::Empty),
      Error => matches!(v, Value::Error(_)),
      NoError => !matches!(v, Value::Error(_)),
      OddRows => dr % 2 == 0,
      EvenRows => dr % 2 == 1,
      OddColumns => dc % 2 == 0,
      EvenColumns => dc % 2 == 1,
      Formula => matches!(operand(0), Some(r) if r.as_bool().unwrap_or(false)),
      TopN | BottomN | TopPercent | BottomPercent => {
        let Value::Number(n) = *v else {
          return false;
        };
        let st = self.range_stats(sheet, c);
        let len = st.numbers.len();
        let arg = c.values[0].trim();
        let count = match c.kind {
          TopN | BottomN => arg.parse::<usize>().unwrap_or(0),
          _ => {
            let p = arg.parse::<f64>().unwrap_or(0.0).clamp(0.0, 100.0);
            ((len as f64 * p / 100.0).floor() as usize).max(1)
          }
        }
        .min(len);
        if count == 0 {
          return false;
        }
        match c.kind {
          TopN | TopPercent => n >= st.numbers[len - count],
          _ => n <= st.numbers[count - 1],
        }
      }
      AboveAverage | BelowAverage => {
        let (Value::Number(n), Some(mean)) = (v, self.range_stats(sheet, c).mean()) else {
          return false;
        };
        if c.kind == AboveAverage {
          *n > mean
        } else {
          *n < mean
        }
      }
      Duplicate | Unique => {
        let Some(k) = dup_key(v) else { return false };
        let count = self
          .range_stats(sheet, c)
          .counts
          .get(&k)
          .copied()
          .unwrap_or(0);
        (count > 1) == (c.kind == Duplicate)
      }
      ColorScale | DataBar | IconSet => matches!(v, Value::Number(_)),
    }
  }

  fn format_at_depth(&self, sheet: usize, addr: CellAddr, depth: u8) -> Format {
    let mut f = self
      .format(sheet, addr)
      .or(&self.inherited_format(sheet, addr));
    if f.number.is_none() && depth > 0 {
      f.number = self.inferred_kind(sheet, addr, depth - 1);
    }
    f
  }

  /// Number kind a formula's result inherits from its inputs, like common spreadsheets: references pass
  /// their kind on; `date + number` is a date, `date - date` a number of days, `date + time`
  /// a date and time; `TODAY`/`DATE` are dates, `NOW` a date and time; `MIN`, `MAX`, `SUM`,
  /// `AVERAGE`, `ROUND` take the kind of their first argument (of a range: its top-left
  /// cell); `IF`/`IFERROR` that of their result branches; `x%` is a percentage. `General`
  /// is never inferred. Chains are followed `depth` levels deep (this also stops cycles).
  fn inferred_kind(&self, sheet: usize, addr: CellAddr, depth: u8) -> Option<NumberKind> {
    let Some(Ok(e)) = &self.sheets[sheet].cells.get(&addr)?.formula else {
      return None;
    };
    self.infer(sheet, e, depth)
  }

  fn infer(&self, sheet: usize, e: &Expr, depth: u8) -> Option<NumberKind> {
    use NumberKind::*;
    use formula::BinOp;
    let at = |name: &Option<String>| match name {
      None => Some(sheet),
      Some(n) => self
        .sheets
        .iter()
        .position(|s| s.name.eq_ignore_ascii_case(n)),
    };
    // Kind of a referenced cell: its own number format, else inferred.
    let cell_kind = |s: usize, a: CellAddr| {
      self
        .format_at_depth(s, a, depth)
        .number
        .filter(|k| *k != General)
    };
    let arg = |e: &Expr| match e {
      Expr::Range {
        sheet: n,
        start,
        end,
      } => {
        let (a, b) = (start.addr, end.addr);
        cell_kind(at(n)?, CellAddr::new(a.col.min(b.col), a.row.min(b.row)))
      }
      e => self.infer(sheet, e, depth),
    };
    match e {
      Expr::Ref { sheet: n, cell } => cell_kind(at(n)?, cell.addr),
      Expr::Percent(_) => Some(Percent),
      Expr::Unary(_, e) => self.infer(sheet, e, depth),
      Expr::Binary(op @ (BinOp::Add | BinOp::Sub), a, b) => {
        let (ka, kb) = (self.infer(sheet, a, depth), self.infer(sheet, b, depth));
        match (op, ka, kb) {
          (BinOp::Add, Some(Date), Some(Time)) | (BinOp::Add, Some(Time), Some(Date)) => {
            Some(DateTime)
          }
          (_, Some(Date | DateTime), Some(Date | DateTime)) => None,
          (_, Some(DateTime), Some(Time)) => Some(DateTime),
          (BinOp::Add, Some(Time), Some(DateTime)) => Some(DateTime),
          (_, Some(k), Some(k2)) if k == k2 => Some(k),
          (_, Some(k), None) => Some(k),
          (BinOp::Add, None, Some(k)) => Some(k),
          _ => None,
        }
      }
      // Money times or divided by a plain number stays money.
      Expr::Binary(op @ (BinOp::Mul | BinOp::Div), a, b) => {
        match (op, self.infer(sheet, a, depth), self.infer(sheet, b, depth)) {
          (_, Some(Currency), None) | (BinOp::Mul, None, Some(Currency)) => Some(Currency),
          _ => None,
        }
      }
      Expr::Call(name, args) => match name.as_str() {
        "TODAY" | "DATE" | "EDATE" | "EOMONTH" | "WORKDAY" | "DATEVALUE" => Some(Date),
        "TIME" | "TIMEVALUE" => Some(Time),
        "NOW" => Some(DateTime),
        "MIN" | "MAX" | "SUM" | "AVERAGE" | "ROUND" | "ROUNDUP" | "ROUNDDOWN" | "MEDIAN"
        | "LARGE" | "SMALL" | "CEILING" | "FLOOR" | "PRODUCT" => args.first().and_then(arg),
        "SUMIFS" | "AVERAGEIFS" | "MAXIFS" | "MINIFS" => args.first().and_then(arg),
        "IF" => args
          .get(1)
          .and_then(arg)
          .or_else(|| args.get(2).and_then(arg)),
        "IFERROR" => args.first().and_then(arg),
        _ => None,
      },
      _ => None,
    }
  }

  /// Set a cell's format and return the previous one.
  pub fn set_format(&mut self, sheet: usize, addr: CellAddr, format: Format) -> Format {
    let formats = &mut self.sheets[sheet].formats;
    let old = if format.is_empty() {
      formats.remove(&addr)
    } else {
      formats.insert(addr, format)
    };
    old.unwrap_or_default()
  }

  /// Replace a sheet's range formats and return the previous list.
  pub fn set_ranges(&mut self, sheet: usize, ranges: Vec<RangeFormat>) -> Vec<RangeFormat> {
    std::mem::replace(&mut self.sheets[sheet].ranges, ranges)
  }

  /// Replace a sheet's sheet-level format and return the previous one.
  pub fn set_sheet_format(&mut self, sheet: usize, format: Format) -> Format {
    std::mem::replace(&mut self.sheets[sheet].format, format)
  }

  pub fn value(&self, sheet: usize, addr: CellAddr) -> &Value {
    self.sheets[sheet]
      .cells
      .get(&addr)
      .map_or(&EMPTY, |c| &c.value)
  }

  /// Sets the raw content of a cell (empty string clears it), recalculates dependents and
  /// returns the previous raw content.
  pub fn set_cell(&mut self, sheet: usize, addr: CellAddr, raw: &str) -> String {
    self.stats.get_mut().clear();
    let id = self.sheets[sheet].id;
    let key = (id, addr);
    let old = if raw.is_empty() {
      self.deps.set(key, Vec::new());
      self.sheets[sheet].cells.remove(&addr)
    } else {
      let cell = Cell::new(raw.to_string());
      let precs = match &cell.formula {
        Some(Ok(e)) => self.precedents(id, e),
        _ => Vec::new(),
      };
      self.deps.set(key, precs);
      self.sheets[sheet].cells.insert(addr, cell)
    };
    self.recalc_from(key);
    old.map(|c| c.raw).unwrap_or_default()
  }

  /// Rebuild the dependency graph and recalculate every formula (after load, sheet add/rename).
  pub fn rebuild(&mut self) {
    let mut deps = Deps::default();
    let mut all = HashSet::new();
    for s in &self.sheets {
      for (addr, cell) in &s.cells {
        if let Some(Ok(e)) = &cell.formula {
          deps.set((s.id, *addr), self.precedents(s.id, e));
        }
        if cell.formula.is_some() {
          all.insert((s.id, *addr));
        }
      }
    }
    self.deps = deps;
    self.evaluate(all);
  }

  fn sheet_by_id(&self, id: SheetId) -> Option<&Sheet> {
    self.sheets.iter().find(|s| s.id == id)
  }

  fn cell(&self, (id, addr): Key) -> Option<&Cell> {
    self.sheet_by_id(id)?.cells.get(&addr)
  }

  /// Cells and ranges an expression reads. References to unknown sheets are skipped
  /// (they evaluate to `#REF!`).
  fn precedents(&self, own: SheetId, e: &Expr) -> Vec<Prec> {
    let mut out = Vec::new();
    let resolve = |s: &Option<String>| match s {
      None => Some(own),
      Some(name) => self.sheet_by_name(name),
    };
    walk(e, &mut |e| match e {
      Expr::Ref { sheet, cell } => {
        if let Some(id) = resolve(sheet) {
          out.push(Prec::Cell((id, cell.addr)));
        }
      }
      Expr::Range { sheet, start, end } => {
        if let Some(id) = resolve(sheet) {
          let (a, b) = (start.addr, end.addr);
          let lo = CellAddr::new(a.col.min(b.col), a.row.min(b.row));
          let hi = CellAddr::new(a.col.max(b.col), a.row.max(b.row));
          out.push(Prec::Range(id, lo, hi));
        }
      }
      Expr::Call(name, _) if VOLATILE.contains(&name.as_str()) => out.push(Prec::Volatile),
      Expr::Name(n) => {
        if let Some(Some((id, lo, hi))) = Lookup::name(self, n) {
          out.push(Prec::Range(id, lo, hi));
        }
      }
      _ => {}
    });
    out
  }

  /// Replace the named ranges and recalculate (formulas using names are resolved again).
  pub fn set_names(&mut self, names: Vec<NamedRange>) -> Vec<NamedRange> {
    let old = std::mem::replace(&mut self.names, names);
    self.rebuild();
    old
  }

  /// Recalculate `changed` (if it is a formula) and everything that depends on it.
  fn recalc_from(&mut self, changed: Key) {
    let mut dirty = HashSet::new();
    if self.cell(changed).is_some_and(|c| c.formula.is_some()) {
      dirty.insert(changed);
    }
    // Volatile cells (TODAY, NOW) and their dependents are recalculated on every change.
    let mut stack = vec![changed];
    for &v in &self.deps.volatile {
      dirty.insert(v);
      stack.push(v);
    }
    while let Some(k) = stack.pop() {
      for d in self.deps.dependents(k) {
        if dirty.insert(d) {
          stack.push(d);
        }
      }
    }
    self.evaluate(dirty);
  }

  /// Evaluate the dirty formula cells in topological order (Kahn). Cells left over are part of,
  /// or depend on, a cycle and get `#CIRC!`.
  fn evaluate(&mut self, dirty: HashSet<Key>) {
    self.stats.get_mut().clear();
    let mut indeg: HashMap<Key, usize> = dirty.iter().map(|k| (*k, 0)).collect();
    let mut edges: HashMap<Key, Vec<Key>> = HashMap::new();
    for p in &dirty {
      for q in self.deps.dependents(*p) {
        if dirty.contains(&q) {
          edges.entry(*p).or_default().push(q);
          *indeg.get_mut(&q).expect("dirty") += 1;
        }
      }
    }
    let mut queue: VecDeque<Key> = indeg
      .iter()
      .filter(|(_, n)| **n == 0)
      .map(|(k, _)| *k)
      .collect();
    while let Some(k) = queue.pop_front() {
      let v = self.eval_cell(k);
      self.set_value(k, v);
      indeg.remove(&k);
      for q in edges.get(&k).into_iter().flatten() {
        let n = indeg.get_mut(q).expect("dirty");
        *n -= 1;
        if *n == 0 {
          queue.push_back(*q);
        }
      }
    }
    for k in indeg.into_keys() {
      self.set_value(k, Value::Error(ErrorKind::Circ));
    }
  }

  fn eval_cell(&self, key: Key) -> Value {
    match self.cell(key).and_then(|c| c.formula.as_ref()) {
      Some(Ok(e)) => Ctx {
        book: self,
        sheet: key.0,
        cell: key.1,
        offset: (0, 0),
      }
      .eval(e),
      Some(Err(_)) => Value::Error(ErrorKind::Parse),
      None => Value::Empty,
    }
  }

  fn set_value(&mut self, (id, addr): Key, v: Value) {
    if let Some(c) = self
      .sheets
      .iter_mut()
      .find(|s| s.id == id)
      .and_then(|s| s.cells.get_mut(&addr))
    {
      c.value = v;
    }
  }
}

impl Lookup for Workbook {
  fn sheet_by_name(&self, name: &str) -> Option<SheetId> {
    self
      .sheets
      .iter()
      .find(|s| s.name.eq_ignore_ascii_case(name))
      .map(|s| s.id)
  }

  fn value(&self, sheet: SheetId, addr: CellAddr) -> Value {
    self
      .cell((sheet, addr))
      .map_or(Value::Empty, |c| c.value.clone())
  }

  fn name(&self, name: &str) -> Option<Option<(SheetId, CellAddr, CellAddr)>> {
    let n = self
      .names
      .iter()
      .find(|n| n.name.eq_ignore_ascii_case(name))?;
    if n.sheet.is_empty() {
      return Some(None);
    }
    Some(self.sheet_by_name(&n.sheet).map(|id| (id, n.lo, n.hi)))
  }
}

fn walk(e: &Expr, f: &mut impl FnMut(&Expr)) {
  f(e);
  match e {
    Expr::Unary(_, x) | Expr::Percent(x) => walk(x, f),
    Expr::Binary(_, a, b) => {
      walk(a, f);
      walk(b, f);
    }
    Expr::Call(_, args) => args.iter().for_each(|a| walk(a, f)),
    _ => {}
  }
}

// ---- dependency graph

#[derive(Debug, Clone, Copy)]
enum Prec {
  /// Calls a volatile function (`TODAY`, `NOW`): recalculated on every change.
  Volatile,
  Cell(Key),
  /// Sheet, top-left, bottom-right (normalized).
  Range(SheetId, CellAddr, CellAddr),
}

#[derive(Default)]
struct Deps {
  /// formula cell -> what it reads
  precedents: HashMap<Key, Vec<Prec>>,
  /// cell -> formula cells reading it directly
  cell_rev: HashMap<Key, HashSet<Key>>,
  /// Ranges read by formulas, by (sheet, column, block of `BLOCK_ROWS` rows) they cover:
  /// (formula cell, range).
  range_blocks: HashMap<(SheetId, u32, u32), Vec<RangeUse>>,
  /// Ranges covering more than `MAX_BLOCKS` blocks (whole columns, ...): scanned on lookup.
  wide: Vec<(Key, SheetId, CellAddr, CellAddr)>,
  /// formula cells calling a volatile function
  volatile: HashSet<Key>,
}

/// A formula cell reading a range.
type RangeUse = (Key, CellAddr, CellAddr);

const BLOCK_ROWS: u32 = 64;
const MAX_BLOCKS: u64 = 4096;

/// The (column, row block) pairs a range covers, unless there are too many.
fn blocks(lo: CellAddr, hi: CellAddr) -> Option<impl Iterator<Item = (u32, u32)>> {
  let (b0, b1) = (lo.row / BLOCK_ROWS, hi.row / BLOCK_ROWS);
  let n = (hi.col - lo.col + 1) as u64 * (b1 - b0 + 1) as u64;
  (n <= MAX_BLOCKS).then(|| (lo.col..=hi.col).flat_map(move |c| (b0..=b1).map(move |b| (c, b))))
}

impl Deps {
  fn set(&mut self, k: Key, precs: Vec<Prec>) {
    for p in self.precedents.remove(&k).unwrap_or_default() {
      match p {
        Prec::Cell(c) => {
          if let Some(set) = self.cell_rev.get_mut(&c) {
            set.remove(&k);
            if set.is_empty() {
              self.cell_rev.remove(&c);
            }
          }
        }
        Prec::Range(s, lo, hi) => match blocks(lo, hi) {
          Some(bs) => {
            for (c, b) in bs {
              if let Some(v) = self.range_blocks.get_mut(&(s, c, b)) {
                v.retain(|e| e.0 != k);
                if v.is_empty() {
                  self.range_blocks.remove(&(s, c, b));
                }
              }
            }
          }
          None => self.wide.retain(|e| e.0 != k),
        },
        Prec::Volatile => {}
      }
    }
    self.volatile.remove(&k);
    if precs.is_empty() {
      return;
    }
    for p in &precs {
      match *p {
        Prec::Cell(c) => {
          self.cell_rev.entry(c).or_default().insert(k);
        }
        Prec::Range(s, lo, hi) => match blocks(lo, hi) {
          Some(bs) => {
            for (c, b) in bs {
              self
                .range_blocks
                .entry((s, c, b))
                .or_default()
                .push((k, lo, hi));
            }
          }
          None => self.wide.push((k, s, lo, hi)),
        },
        Prec::Volatile => {
          self.volatile.insert(k);
        }
      }
    }
    self.precedents.insert(k, precs);
  }

  /// Formula cells that read `k` directly.
  fn dependents(&self, (sid, a): Key) -> HashSet<Key> {
    let mut out = self.cell_rev.get(&(sid, a)).cloned().unwrap_or_default();
    let covers = |lo: &CellAddr, hi: &CellAddr| {
      (lo.col..=hi.col).contains(&a.col) && (lo.row..=hi.row).contains(&a.row)
    };
    let block = self.range_blocks.get(&(sid, a.col, a.row / BLOCK_ROWS));
    for (f, lo, hi) in block.into_iter().flatten() {
      if covers(lo, hi) {
        out.insert(*f);
      }
    }
    for (f, s, lo, hi) in &self.wide {
      if *s == sid && covers(lo, hi) {
        out.insert(*f);
      }
    }
    out
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn a(s: &str) -> CellAddr {
    CellAddr::parse(s).unwrap()
  }

  /// Build sheet 0 from (address, raw) pairs.
  fn book(cells: &[(&str, &str)]) -> Workbook {
    let mut wb = Workbook::new();
    for (addr, raw) in cells {
      wb.set_cell(0, a(addr), raw);
    }
    wb
  }

  fn val(wb: &Workbook, addr: &str) -> String {
    wb.value(0, a(addr)).display()
  }

  fn eval(formula: &str) -> String {
    let wb = book(&[
      ("A1", "1"),
      ("A2", "2"),
      ("A3", "3"),
      ("B1", "hello"),
      ("Z1", formula),
    ]);
    val(&wb, "Z1")
  }

  #[test]
  fn fourth_functions() {
    let wb = book(&[
      ("A1", "apple"),
      ("B1", "1"),
      ("B2", "5"),
      ("B3", "3"),
      ("B4", "8"),
      ("E1", "3"),
      ("E2", "9"),
      ("E3", "4"),
      ("E4", "12"),
      ("F1", "-100"),
      ("F2", "30"),
      ("F3", "40"),
      ("F4", "50"),
      ("G1", "2026-01-01"),
      ("G2", "2026-07-01"),
      ("G3", "2027-01-01"),
      ("G4", "2027-07-01"),
    ]);
    let ev = |f: &str| {
      let mut w = Workbook::from_sheets(vec![wb.sheet_data(0)]);
      w.set_cell(0, a("Z9"), f);
      w.value(0, a("Z9")).display()
    };
    for (f, want) in [
      // References
      ("=SUM(OFFSET(B1,1,0,2,1))", "8"),
      ("=OFFSET(B1,3,0)", "8"),
      ("=OFFSET(B1,-1,0)", "#REF!"),
      ("=OFFSET(B1,0,0,2,1)", "#VALUE!"),
      ("=SUM(INDIRECT(\"B1:B4\"))", "17"),
      ("=INDIRECT(\"B\"&2)", "5"),
      ("=INDIRECT(\"nope!\")", "#REF!"),
      ("=CHOOSE(2,\"a\",\"b\",\"c\")", "b"),
      ("=SUM(CHOOSE(1,B1:B2,B3:B4))", "6"),
      ("=CHOOSE(4,1,2)", "#VALUE!"),
      ("=ROWS(A1:C4)", "4"),
      ("=COLUMNS(A1:C4)", "3"),
      ("=ROW(OFFSET(A1,2,1))", "3"),
      ("=COLUMN(INDIRECT(\"C5\"))", "3"),
      ("=COUNTIF(OFFSET(B1,0,0,4,1),\">2\")", "3"),
      // Statistics
      ("=COUNTBLANK(A1:B4)", "3"),
      ("=SUMSQ(B1:B4)", "99"),
      ("=SLOPE(E1:E4,B1:B4)", "1.3831775701"),
      ("=INTERCEPT(E1:E4,B1:B4)", "1.1214953271"),
      ("=CORREL(B1:B4,E1:E4)", "0.9735156802"),
      ("=RSQ(E1:E4,B1:B4)", "0.9477327795"),
      ("=FORECAST(10,E1:E4,B1:B4)", "14.953271028"),
      ("=FORECAST.LINEAR(10,E1:E4,B1:B4)", "14.953271028"),
      ("=SLOPE(E1:E4,B1:B3)", "#N/A"),
      // Dates and times
      ("=TIME(14,30,0)", "0.6041666667"),
      ("=TIME(25,0,0)", "0.0416666667"),
      ("=DATEVALUE(\"2026-12-24\")", "46380"),
      ("=DATEVALUE(\"x\")", "#VALUE!"),
      ("=TIMEVALUE(\"2026-12-24 06:00\")", "0.25"),
      ("=WEEKNUM(DATE(2026,1,4))", "2"),
      ("=WEEKNUM(DATE(2026,1,4),2)", "1"),
      ("=ISOWEEKNUM(DATE(2026,1,1))", "1"),
      ("=WEEKNUM(DATE(2027,1,1),21)", "53"),
      // Text
      ("=CHAR(65)&CHAR(128)", "A€"),
      ("=CODE(\"€\")+CODE(\"A\")", "193"),
      ("=UNICHAR(9731)", "☃"),
      ("=UNICODE(\"☃\")", "9731"),
      ("=CLEAN(CHAR(9)&\"a\")", "a"),
      // Finance
      ("=ROUND(RATE(360,-1073.64,200000)*12,4)", "0.05"),
      ("=ROUND(NPER(5%/12,-1073.64,200000),1)", "360"),
      ("=ROUND(IRR(F1:F4),6)", "0.088963"),
      ("=ROUND(XNPV(0.1,F1:F4,G1:G4),6)", "8.334907"),
      ("=IRR(B1:B4)", "#NUM!"),
    ] {
      assert_eq!(ev(f), want, "{f}");
    }
    // OFFSET and INDIRECT are volatile: they follow changes they do not name.
    let mut w = Workbook::from_sheets(vec![wb.sheet_data(0)]);
    w.set_cell(0, a("Z1"), "=INDIRECT(\"B4\")*2");
    w.set_cell(0, a("B4"), "10");
    assert_eq!(w.value(0, a("Z1")).display(), "20");
  }

  #[test]
  fn added_functions() {
    let wb = book(&[
      ("A1", "apple"),
      ("A2", "pear"),
      ("A3", "apple"),
      ("A4", "fig"),
      ("B1", "1"),
      ("B2", "5"),
      ("B3", "3"),
      ("B4", "8"),
      ("C1", "x"),
      ("C2", "x"),
      ("C3", "y"),
      ("C4", "x"),
      ("D1", "2026-01-31"),
      ("D2", "2026-12-24"),
      ("D3", "2027-01-04"),
    ]);
    let ev = |f: &str| {
      let mut w = Workbook::from_sheets(vec![wb.sheet_data(0)]);
      w.set_cell(0, a("Z9"), f);
      w.value(0, a("Z9")).display()
    };
    for (f, want) in [
      // Conditional aggregates with several criteria
      ("=SUMIFS(B1:B4, A1:A4, \"apple\", C1:C4, \"x\")", "1"),
      ("=SUMIFS(B1:B4, A1:A4, \"apple\")", "4"),
      ("=COUNTIFS(A1:A4, \"apple\", B1:B4, \">2\")", "1"),
      ("=AVERAGEIFS(B1:B4, C1:C4, \"x\")", "4.6666666667"),
      ("=MAXIFS(B1:B4, C1:C4, \"x\")", "8"),
      ("=MINIFS(B1:B4, C1:C4, \"x\", B1:B4, \">1\")", "5"),
      ("=MAXIFS(B1:B4, C1:C4, \"z\")", "0"),
      ("=SUMIFS(B1:B4, A1:A3, \"apple\")", "#VALUE!"),
      ("=AVERAGEIFS(B1:B4, C1:C4, \"z\")", "#DIV/0!"),
      // Statistics
      ("=MEDIAN(B1:B4)", "4"),
      ("=MEDIAN(1, 2, 9)", "2"),
      ("=STDEV(B1:B4)", "2.9860788112"),
      ("=STDEV.S(B1:B4)", "2.9860788112"),
      ("=STDEVP(B1:B4)", "2.5860201082"),
      ("=VAR(B1:B4)", "8.9166666667"),
      ("=VAR.P(B1:B4)", "6.6875"),
      ("=LARGE(B1:B4, 2)", "5"),
      ("=SMALL(B1:B4, 1)", "1"),
      ("=LARGE(B1:B4, 5)", "#NUM!"),
      ("=RANK(5, B1:B4)", "2"),
      ("=RANK(5, B1:B4, 1)", "3"),
      ("=RANK(4, B1:B4)", "#N/A"),
      ("=STDEV(1)", "#DIV/0!"),
      // Math
      ("=PRODUCT(B1:B4)", "120"),
      ("=SUMPRODUCT(B1:B2, B3:B4)", "43"),
      ("=ROUNDUP(2.341, 2)", "2.35"),
      ("=ROUNDUP(-2.341, 1)", "-2.4"),
      ("=ROUNDDOWN(2.349, 2)", "2.34"),
      ("=ROUNDDOWN(1234, -2)", "1200"),
      ("=ROUNDUP(2.675, 2)", "2.68"),
      ("=CEILING(7.2, 0.5)", "7.5"),
      ("=FLOOR(7.7, 2)", "6"),
      ("=CEILING(5, -1)", "#NUM!"),
      ("=SIGN(-3)", "-1"),
      ("=ROUND(PI(), 4)", "3.1416"),
      ("=LN(EXP(2))", "2"),
      ("=LOG(8, 2)", "3"),
      ("=LOG10(1000)", "3"),
      ("=LN(0)", "#NUM!"),
      // Logic
      ("=IFS(B2>9, \"big\", B2>4, \"mid\", TRUE, \"small\")", "mid"),
      ("=IFS(FALSE, 1)", "#N/A"),
      ("=SWITCH(A2, \"apple\", 1, \"pear\", 2, 0)", "2"),
      ("=SWITCH(A4, \"apple\", 1, \"pear\", 2, 0)", "0"),
      ("=SWITCH(A4, \"apple\", 1)", "#N/A"),
      ("=IFNA(NA(), \"none\")", "none"),
      ("=IFNA(1/0, \"none\")", "#DIV/0!"),
      // Text
      ("=TEXT(1234.567, \"#,##0.00\")", "1,234.57"),
      ("=TEXT(0.256, \"0.0%\")", "25.6%"),
      ("=TEXT(5, \"000\")", "005"),
      ("=TEXT(3.5, \"0.##\")", "3.5"),
      ("=TEXT(-12, \"0 \"\"pcs\"\"\")", "-12 pcs"),
      ("=TEXT(D2, \"yyyy-mm-dd\")", "2026-12-24"),
      (
        "=TEXT(D2, \"dddd, d mmmm yyyy\")",
        "Thursday, 24 December 2026",
      ),
      ("=TEXT(D2, \"ddd dd.mm.yy\")", "Thu 24.12.26"),
      ("=TEXT(0.75, \"hh:mm\")", "18:00"),
      ("=TEXT(0.75, \"h:mm AM/PM\")", "6:00 PM"),
      ("=SUBSTITUTE(\"a-b-c\", \"-\", \"+\")", "a+b+c"),
      ("=SUBSTITUTE(\"a-b-c\", \"-\", \"+\", 2)", "a-b+c"),
      ("=REPLACE(\"abcdef\", 2, 3, \"X\")", "aXef"),
      ("=FIND(\"b\", \"abcb\")", "2"),
      ("=FIND(\"B\", \"abcb\")", "#VALUE!"),
      ("=FIND(\"b\", \"abcb\", 3)", "4"),
      ("=SEARCH(\"B\", \"abcb\")", "2"),
      ("=SEARCH(\"c?\", \"abcb\")", "3"),
      ("=REPT(\"ab\", 3)", "ababab"),
      ("=PROPER(\"hello WORLD-wide\")", "Hello World-Wide"),
      ("=VALUE(\"12.5%\")", "0.125"),
      ("=VALUE(\"abc\")", "#VALUE!"),
      (
        "=TEXTJOIN(\", \", TRUE, A1:A4, \"\", \"end\")",
        "apple, pear, apple, fig, end",
      ),
      ("=EXACT(\"a\", \"A\")", "FALSE"),
      // Dates (serials)
      ("=TEXT(EDATE(D1, 1), \"yyyy-mm-dd\")", "2026-02-28"),
      ("=TEXT(EDATE(D1, -2), \"yyyy-mm-dd\")", "2025-11-30"),
      ("=TEXT(EOMONTH(D2, 2), \"yyyy-mm-dd\")", "2027-02-28"),
      ("=DAYS(D3, D2)", "11"),
      ("=DATEDIF(D1, D3, \"M\")", "11"),
      ("=DATEDIF(D1, D3, \"Y\")", "0"),
      ("=DATEDIF(D1, D3, \"MD\")", "4"),
      ("=DATEDIF(D3, D1, \"D\")", "#NUM!"),
      ("=NETWORKDAYS(D2, D3)", "8"),
      ("=NETWORKDAYS(D2, D3, D2)", "7"),
      ("=TEXT(WORKDAY(D2, 2), \"yyyy-mm-dd\")", "2026-12-28"),
      ("=TEXT(WORKDAY(D3, -1), \"yyyy-mm-dd\")", "2027-01-01"),
      // Finance
      ("=ROUND(PMT(0.05/12, 360, 200000), 2)", "-1073.64"),
      ("=ROUND(FV(0.06/12, 10, -200, -500, 1), 2)", "2581.4"),
      ("=ROUND(PV(0.08/12, 240, 500), 2)", "-59777.15"),
      ("=ROUND(NPV(0.1, -10000, 3000, 4200, 6800), 2)", "1188.44"),
      ("=PMT(0, 10, 100)", "-10"),
    ] {
      assert_eq!(ev(f), want, "{f}");
    }
  }

  #[test]
  fn arithmetic_and_operators() {
    for (f, want) in [
      ("=1+2*3", "7"),
      ("=(1+2)*3", "9"),
      ("=2^3^2", "512"),
      ("=-2^2", "4"),
      ("=50%", "0.5"),
      ("=A1+A2*A3", "7"),
      ("=1/0", "#DIV/0!"),
      ("=B1+1", "#VALUE!"),
      ("=\"a\"&1&TRUE", "a1TRUE"),
      ("=A1<A2", "TRUE"),
      ("=B1=\"HELLO\"", "TRUE"),
      ("=C99+1", "1"),
      ("=foo", "#NAME?"),
      ("=1+", "#PARSE!"),
      ("=Nope!A1", "#REF!"),
      ("=A1:A3", "#VALUE!"),
    ] {
      assert_eq!(eval(f), want, "{f}");
    }
  }

  #[test]
  fn functions() {
    for (f, want) in [
      ("=SUM(A1:A3)", "6"),
      ("=SUM(A1:B1, 10)", "11"),
      ("=sum(A1, \"2\")", "3"),
      ("=AVERAGE(A1:A3)", "2"),
      ("=AVERAGE(C1:C3)", "#DIV/0!"),
      ("=MIN(A1:A3)", "1"),
      ("=MAX(A1:A3, 7)", "7"),
      ("=COUNT(A1:B1, 5, \"x\")", "2"),
      ("=ABS(-3)", "3"),
      ("=ROUND(2.5)", "3"),
      ("=ROUND(-2.5)", "-3"),
      ("=ROUND(1234.567, -2)", "1200"),
      ("=ROUND(3.14159, 2)", "3.14"),
      ("=ROUND(2.675, 2)", "2.68"),
      ("=#REF!+1", "#REF!"),
      ("=SUM(1,#ref!)", "#REF!"),
      ("=INT(-1.5)", "-2"),
      ("=MOD(-3, 2)", "1"),
      ("=MOD(1, 0)", "#DIV/0!"),
      ("=SQRT(16)", "4"),
      ("=SQRT(-1)", "#NUM!"),
      ("=POWER(2, 10)", "1024"),
      ("=IF(A1>0, \"pos\", \"neg\")", "pos"),
      ("=IF(FALSE, 1/0, 2)", "2"),
      ("=IF(FALSE, 1)", "FALSE"),
      ("=AND(TRUE, A1)", "TRUE"),
      ("=OR(FALSE, 0)", "FALSE"),
      ("=NOT(A1)", "FALSE"),
      ("=CONCAT(B1, \" \", A1:A3)", "hello 123"),
      ("=LEN(B1)", "5"),
      ("=UPPER(B1)", "HELLO"),
      ("=LOWER(\"ABC\")", "abc"),
      ("=TRIM(\"  a   b  \")", "a b"),
      ("=LEFT(B1, 2)", "he"),
      ("=LEFT(B1)", "h"),
      ("=RIGHT(B1, 3)", "llo"),
      ("=MID(B1, 2, 3)", "ell"),
      ("=MID(B1, 0, 3)", "#VALUE!"),
      ("=SUM()", "#VALUE!"),
      ("=ABS(1, 2)", "#VALUE!"),
      ("=NOSUCH(1)", "#NAME?"),
      ("=SUM(A1, 1/0)", "#DIV/0!"),
    ] {
      assert_eq!(eval(f), want, "{f}");
    }
  }

  #[test]
  fn conditional_and_lookup_functions() {
    // A: fruit, B: amount, C: price table key, D: price
    let cells = [
      ("A1", "apple"),
      ("B1", "3"),
      ("A2", "Banana"),
      ("B2", "5"),
      ("A3", "apple"),
      ("B3", "7"),
      ("A4", "cherry"),
      ("B4", "x"),
      ("C1", "0"),
      ("D1", "low"),
      ("C2", "10"),
      ("D2", "mid"),
      ("C3", "100"),
      ("D3", "high"),
    ];
    let ev = |f: &str| {
      let mut wb = book(&cells);
      wb.set_cell(0, a("Z1"), f);
      val(&wb, "Z1")
    };
    for (f, want) in [
      ("=SUMIF(A1:A4, \"apple\", B1:B4)", "10"),
      ("=SUMIF(A1:A4, \"APPLE\", B1:B4)", "10"),
      ("=SUMIF(B1:B4, \">4\")", "12"),
      ("=SUMIF(A1:A4, \"<>apple\", B1:B4)", "5"),
      ("=COUNTIF(A1:A4, \"*an*\")", "1"),
      ("=COUNTIF(A1:A4, \"?pple\")", "2"),
      ("=COUNTIF(B1:B4, 5)", "1"),
      ("=COUNTIF(B1:B9, \"\")", "5"),
      ("=AVERAGEIF(A1:A4, \"apple\", B1:B4)", "5"),
      ("=AVERAGEIF(A1:A4, \"none\", B1:B4)", "#DIV/0!"),
      ("=COUNTA(A1:B5)", "8"),
      ("=VLOOKUP(\"banana\", A1:B4, 2, FALSE)", "5"),
      ("=VLOOKUP(\"kiwi\", A1:B4, 2, FALSE)", "#N/A"),
      ("=VLOOKUP(\"apple\", A1:B4, 3, FALSE)", "#REF!"),
      ("=VLOOKUP(42, C1:D3, 2)", "mid"),
      ("=VLOOKUP(100, C1:D3, 2, TRUE)", "high"),
      ("=VLOOKUP(-1, C1:D3, 2)", "#N/A"),
      ("=HLOOKUP(\"Banana\", A2:B2, 2, FALSE)", "#REF!"),
      ("=HLOOKUP(\"Banana\", A2:B3, 2, FALSE)", "apple"),
      ("=XLOOKUP(\"cherry\", A1:A4, B1:B4)", "x"),
      ("=XLOOKUP(\"kiwi\", A1:A4, B1:B4, \"-\")", "-"),
      ("=XLOOKUP(\"kiwi\", A1:A4, B1:B3)", "#VALUE!"),
      ("=MATCH(\"banana\", A1:A4, 0)", "2"),
      ("=MATCH(50, C1:C3)", "2"),
      ("=MATCH(50, C1:C3, 0)", "#N/A"),
      ("=MATCH(5, C1:C3, -1)", "#N/A"),
      ("=MATCH(50, C1:D3)", "#N/A"),
      ("=INDEX(C1:D3, 3, 2)", "high"),
      ("=INDEX(D1:D3, 2)", "mid"),
      ("=INDEX(C1:D3, 4, 1)", "#REF!"),
      ("=INDEX(D1:D3, MATCH(\"apple\", A1:A3, 0))", "low"),
      ("=IFERROR(1/0, \"none\")", "none"),
      ("=IFERROR(VLOOKUP(\"kiwi\", A1:B4, 2, FALSE), 0)", "0"),
      ("=IFERROR(2, 1/0)", "2"),
      ("=NA()", "#N/A"),
      ("=SUM(B1, NA())", "#N/A"),
    ] {
      assert_eq!(ev(f), want, "{f}");
    }
  }

  #[test]
  fn date_functions() {
    for (f, want) in [
      ("=DATE(2026, 12, 9)", "46365"),
      ("=DATE(2026, 14, 1) - DATE(2027, 2, 1)", "0"),
      ("=DATE(126, 1, 1) = DATE(2026, 1, 1)", "TRUE"),
      ("=DATE(1899, 1, 1) = DATE(3799, 1, 1)", "TRUE"),
      ("=DATE(-1, 1, 1)", "#NUM!"),
      ("=YEAR(46365)", "2026"),
      ("=MONTH(\"2026-12-09\")", "12"),
      ("=DAY(46365.9)", "9"),
      ("=HOUR(0.75)", "18"),
      ("=MINUTE(\"14:35\")", "35"),
      ("=SECOND(\"14:35:07\")", "7"),
      ("=\"2026-12-09\" + 1", "46366"),
      ("=WEEKDAY(46365)", "4"),
      ("=WEEKDAY(46365, 2)", "3"),
      ("=WEEKDAY(46365, 3)", "2"),
      ("=WEEKDAY(46365, 9)", "#NUM!"),
      ("=YEAR(-1e9)", "#NUM!"),
      ("=TODAY() > 46000", "TRUE"),
      ("=NOW() >= TODAY()", "TRUE"),
    ] {
      assert_eq!(eval(f), want, "{f}");
    }
  }

  #[test]
  fn typed_dates_and_percents_are_numbers() {
    let wb = book(&[
      ("A1", "2026-12-09"),
      ("A2", "50%"),
      ("A3", "=A1+A2"),
      ("A4", "06:00"),
    ]);
    assert_eq!(val(&wb, "A3"), "46365.5");
    assert_eq!(val(&wb, "A4"), "0.25");
  }

  #[test]
  fn volatile_cells_recalculate_on_any_change() {
    let mut wb = book(&[("A1", "=TODAY()"), ("A2", "=A1+1")]);
    // Fake a stale value, then change an unrelated cell.
    let id = wb.sheets[0].id;
    wb.sheets[0].cells.get_mut(&a("A1")).unwrap().value = Value::Number(1.0);
    wb.set_cell(0, a("C9"), "x");
    assert!(matches!(wb.value(0, a("A1")), Value::Number(n) if *n > 46000.0));
    assert!(wb.deps.volatile.contains(&(id, a("A1"))));
    wb.set_cell(0, a("A1"), "5");
    assert!(wb.deps.volatile.is_empty(), "no longer volatile");
  }

  #[test]
  fn number_kind_inferred_from_inputs() {
    let mut wb = book(&[
      ("A1", "2026-12-09"),
      ("A2", "06:00"),
      ("A3", "50%"),
      ("A4", "7"),
      ("B1", "=A1+30"),
      ("B2", "=B1-A1"),
      ("B3", "=A1+A2"),
      ("B4", "=A2+A2"),
      ("B5", "=A3*2"),
      ("B6", "=MAX(A1:A2)"),
      ("B7", "=IF(A4>1, B1, 0)"),
      ("B8", "=TODAY()+1"),
      ("B9", "=NOW()"),
      ("C1", "=B1+1"),
      ("C2", "=C2+1"),
      ("C3", "=A3"),
      ("C4", "=4-A1"),
      ("C5", "=A4+1"),
      ("C6", "=20%"),
    ]);
    // Typed literals get formats in the app; set them here.
    for (cell, k) in [
      ("A1", NumberKind::Date),
      ("A2", NumberKind::Time),
      ("A3", NumberKind::Percent),
    ] {
      wb.set_format(
        0,
        a(cell),
        Format {
          number: Some(k),
          ..Default::default()
        },
      );
    }
    let kind = |wb: &Workbook, c: &str| wb.effective_format(0, a(c)).number;
    use NumberKind::*;
    for (c, want) in [
      ("B1", Some(Date)),
      ("B2", None),
      ("B3", Some(DateTime)),
      ("B4", Some(Time)),
      ("B5", None),
      ("B6", Some(Date)),
      ("B7", Some(Date)),
      ("B8", Some(Date)),
      ("B9", Some(DateTime)),
      ("C1", Some(Date)),
      ("C2", None),
      ("C3", Some(Percent)),
      ("C4", None),
      ("C5", None),
      ("C6", Some(Percent)),
    ] {
      assert_eq!(kind(&wb, c), want, "{c}");
    }
    // An explicit format wins; general stops the inference.
    let general = Format {
      number: Some(General),
      ..Default::default()
    };
    wb.set_format(0, a("B1"), general);
    assert_eq!(kind(&wb, "B1"), Some(General));
    assert_eq!(kind(&wb, "C1"), None);
  }

  fn rule(range: &str, kind: RuleKind, v: &str, w: &str, f: Format) -> CondFormat {
    let (lo, hi) = range.split_once(':').unwrap();
    CondFormat::new(a(lo), a(hi), kind, [v.into(), w.into()], f)
  }

  #[test]
  fn conditional_rules() {
    let wb = book(&[
      ("A1", "5"),
      ("A2", "15"),
      ("A3", "apple pie"),
      ("A4", ""),
      ("A5", "=1/0"),
      ("A6", "10"),
      ("B1", "10"),
      ("B2", "10"),
      ("F1", "12"),
    ]);
    let holds = |r: &CondFormat, c: &str| wb.rule_holds(0, r, a(c));
    let f = Format::default();
    use RuleKind::*;
    let gt = rule("A1:A6", Greater, "10", "", f);
    assert!(!holds(&gt, "A1") && holds(&gt, "A2") && !holds(&gt, "A6"));
    assert!(!holds(&gt, "A4"));
    let lt = rule("A1:A6", Less, "10", "", f);
    assert!(holds(&lt, "A4"), "empty counts as 0 as usual");
    assert!(
      holds(&rule("A1:A6", Equal, "", "", f), "A4"),
      "and as \"\" with text"
    );
    assert!(holds(&rule("A1:A6", NotContains, "x", "", f), "A4"));
    assert!(!holds(&rule("A1:A6", Contains, "x", "", f), "A4"));
    assert!(!holds(&gt, "A5"), "errors neither");
    assert!(holds(&gt, "A3"), "text > number like the usual comparison");
    let ge = rule("A1:A6", GreaterEq, "10", "", f);
    assert!(holds(&ge, "A6"));
    let between = rule("A1:A6", Between, "20", "5", f);
    assert!(holds(&between, "A1") && holds(&between, "A2") && holds(&between, "A6"));
    let not_between = rule("A1:A6", NotBetween, "6", "14", f);
    assert!(holds(&not_between, "A1") && !holds(&not_between, "A6"));
    // Absolute and relative references in values: A1 vs B1, A2 vs B2, ...; $F$1 fixed.
    let vs_b = rule("A1:A6", Greater, "=B1", "", f);
    assert!(!holds(&vs_b, "A1") && holds(&vs_b, "A2"));
    let vs_f = rule("A1:A6", Greater, "=$F$1", "", f);
    assert!(holds(&vs_f, "A2") && !holds(&vs_f, "A6"));
    let contains = rule("A1:A6", Contains, "PIE", "", f);
    assert!(holds(&contains, "A3") && !holds(&contains, "A1"));
    assert!(holds(&rule("A1:A6", BeginsWith, "app", "", f), "A3"));
    assert!(
      holds(&rule("A1:A6", EndsWith, "5", "", f), "A2"),
      "numbers as text"
    );
    assert!(holds(&rule("A1:A6", NotContains, "x", "", f), "A3"));
    assert!(holds(&rule("A1:A6", Blank, "", "", f), "A4"));
    assert!(holds(&rule("A1:A6", NotBlank, "", "", f), "A1"));
    assert!(holds(&rule("A1:A6", Error, "", "", f), "A5"));
    assert!(!holds(&rule("A1:A6", NoError, "", "", f), "A5"));
    // Banding counts from the range's first row/column.
    let odd = rule("A2:C9", OddRows, "", "", f);
    assert!(holds(&odd, "B2") && !holds(&odd, "B3") && holds(&odd, "B4"));
    let even_cols = rule("A2:C9", EvenColumns, "", "", f);
    assert!(!holds(&even_cols, "A5") && holds(&even_cols, "B5"));
    // Formula, relative to the top-left cell, with ROW() of the current cell.
    let formula = rule("A1:A6", Formula, "=$B1=10", "", f);
    assert!(holds(&formula, "A1") && holds(&formula, "A2") && !holds(&formula, "A3"));
    let mod3 = rule("A1:A6", Formula, "MOD(ROW(), 3) = 0", "", f);
    assert!(holds(&mod3, "A3") && !holds(&mod3, "A4") && holds(&mod3, "A6"));
    assert!(
      !holds(&rule("A1:A6", Formula, "=1/0", "", f), "A1"),
      "error is false"
    );
  }

  #[test]
  fn statistical_rules() {
    let mut wb = book(&[
      ("A1", "5"),
      ("A2", "1"),
      ("A3", "9"),
      ("A4", "3"),
      ("A5", "apple"),
      ("A6", "Apple"),
      ("A7", "7"),
    ]);
    let f = Format::default();
    use RuleKind::*;
    let which = |wb: &Workbook, r: &CondFormat| -> String {
      (1..=7)
        .filter(|i| wb.rule_holds(0, r, a(&format!("A{i}"))))
        .map(|i| i.to_string())
        .collect()
    };
    assert_eq!(which(&wb, &rule("A1:A7", TopN, "2", "", f)), "37");
    assert_eq!(which(&wb, &rule("A1:A7", BottomN, "1", "", f)), "2");
    assert_eq!(
      which(&wb, &rule("A1:A7", TopN, "99", "", f)),
      "12347",
      "all numbers"
    );
    // 40% of 5 numbers = 2.
    assert_eq!(which(&wb, &rule("A1:A7", TopPercent, "40", "", f)), "37");
    assert_eq!(
      which(&wb, &rule("A1:A7", BottomPercent, "1", "", f)),
      "2",
      "at least one"
    );
    // Average 5.
    assert_eq!(which(&wb, &rule("A1:A7", AboveAverage, "", "", f)), "37");
    assert_eq!(which(&wb, &rule("A1:A7", BelowAverage, "", "", f)), "24");
    assert_eq!(
      which(&wb, &rule("A1:A7", Duplicate, "", "", f)),
      "56",
      "case-insensitive"
    );
    assert_eq!(which(&wb, &rule("A1:A7", Unique, "", "", f)), "12347");
    // Statistics follow value changes.
    wb.set_cell(0, a("A2"), "100");
    assert_eq!(which(&wb, &rule("A1:A7", TopN, "1", "", f)), "2");
    wb.set_cell(0, a("A6"), "pear");
    assert_eq!(which(&wb, &rule("A1:A7", Duplicate, "", "", f)), "");
  }

  #[test]
  fn color_scales_bars_and_icons() {
    use crate::format::Color;
    let mut wb = book(&[("A1", "0"), ("A2", "5"), ("A3", "10"), ("A4", "x")]);
    let f = Format::default();
    wb.sheets[0].conditional = vec![
      rule("A1:A4", RuleKind::ColorScale, "#000000 #ffffff", "", f),
      rule("A1:A4", RuleKind::DataBar, "blue", "", f),
      rule("A1:A4", RuleKind::IconSet, "arrows", "", f),
    ];
    let bg = |wb: &Workbook, c| wb.display_format(0, a(c)).bg;
    assert_eq!(bg(&wb, "A1"), Some(Color::Rgb(0, 0, 0)));
    assert_eq!(bg(&wb, "A2"), Some(Color::Rgb(128, 128, 128)));
    assert_eq!(bg(&wb, "A3"), Some(Color::Rgb(255, 255, 255)));
    assert_eq!(bg(&wb, "A4"), None, "text is not colored");
    let d = wb.decor(0, a("A2"));
    assert_eq!(d.bar, Some((0.5, Color::Ansi(4))));
    assert_eq!(d.icon, Some(('→', Color::Ansi(3))));
    assert_eq!(wb.decor(0, a("A3")).icon, Some(('↑', Color::Ansi(2))));
    assert_eq!(wb.decor(0, a("A1")).icon, Some(('↓', Color::Ansi(1))));
    assert_eq!(wb.decor(0, a("A4")), Decor::default());
    // Bars start at 0.
    wb.set_cell(0, a("A1"), "8");
    assert_eq!(wb.decor(0, a("A2")).bar, Some((0.5, Color::Ansi(4))));
    // A rule's color goes under its own format.
    let red_scale = rule("B1:B2", RuleKind::ColorScale, "red green", "", f);
    assert!(red_scale.check().is_ok());
    assert!(
      rule("B1:B2", RuleKind::ColorScale, "red", "", f)
        .check()
        .is_err()
    );
    assert!(
      rule("B1:B2", RuleKind::IconSet, "stars", "", f)
        .check()
        .is_err()
    );
    assert!(rule("B1:B2", RuleKind::TopN, "0", "", f).check().is_err());
    assert!(
      rule("B1:B2", RuleKind::TopPercent, "101", "", f)
        .check()
        .is_err()
    );
  }

  #[test]
  fn display_format_layers_rules_over_formats() {
    let mut wb = book(&[("A1", "1"), ("A2", "2")]);
    let bold = Format {
      bold: Some(true),
      ..Default::default()
    };
    let red = Format {
      fg: Some(crate::format::Color::Ansi(1)),
      bold: Some(false),
      ..Default::default()
    };
    let blue = Format {
      fg: Some(crate::format::Color::Ansi(4)),
      ..Default::default()
    };
    wb.set_format(0, a("A1"), bold);
    wb.sheets[0].conditional = vec![
      rule("A1:A2", RuleKind::Equal, "1", "", red),
      rule("A1:A2", RuleKind::NotBlank, "", "", blue),
    ];
    let shown = wb.display_format(0, a("A1"));
    assert_eq!(shown.fg, red.fg, "first matching rule wins");
    assert_eq!(shown.bold, Some(false), "rules win over the cell format");
    assert_eq!(wb.display_format(0, a("A2")).fg, blue.fg);
    assert_eq!(
      wb.effective_format(0, a("A1")),
      bold,
      "effective format has no rules"
    );
  }

  #[test]
  fn conditional_rules_move_with_inserted_rows() {
    let f = Format::default();
    let data = SheetData {
      name: "S".into(),
      conditional: vec![rule("A2:B5", RuleKind::Formula, "=$A2>B$1", "", f)],
      ..Default::default()
    };
    let shifted = data.shifted(Shift {
      axis: Axis::Row,
      at: 0,
      n: 1,
    });
    let c = &shifted.conditional[0];
    assert_eq!((c.lo, c.hi), (a("A3"), a("B6")));
    assert_eq!(c.values[0], "=$A3>B$2");
    let deleted = data.shifted(Shift {
      axis: Axis::Row,
      at: 1,
      n: -4,
    });
    assert!(deleted.conditional.is_empty(), "range deleted completely");
  }

  #[test]
  fn recalculates_dependents() {
    let mut wb = book(&[
      ("A1", "1"),
      ("A2", "=A1*2"),
      ("A3", "=A2+1"),
      ("B1", "=SUM(A1:A3)"),
    ]);
    assert_eq!((val(&wb, "A3"), val(&wb, "B1")), ("3".into(), "6".into()));
    wb.set_cell(0, a("A1"), "10");
    assert_eq!((val(&wb, "A3"), val(&wb, "B1")), ("21".into(), "51".into()));
    wb.set_cell(0, a("A1"), "");
    assert_eq!(val(&wb, "A3"), "1");
  }

  #[test]
  fn formula_entered_before_its_inputs() {
    let mut wb = book(&[("B1", "=A1+A2")]);
    assert_eq!(val(&wb, "B1"), "0");
    wb.set_cell(0, a("A2"), "5");
    assert_eq!(val(&wb, "B1"), "5");
  }

  #[test]
  fn cycles() {
    let mut wb = book(&[("A1", "=A1")]);
    assert_eq!(val(&wb, "A1"), "#CIRC!");

    wb = book(&[("A1", "=B1"), ("B1", "=A1+1"), ("C1", "=B1")]);
    assert_eq!(val(&wb, "A1"), "#CIRC!");
    assert_eq!(val(&wb, "C1"), "#CIRC!");
    // Breaking the cycle recovers all cells.
    wb.set_cell(0, a("A1"), "1");
    assert_eq!((val(&wb, "B1"), val(&wb, "C1")), ("2".into(), "2".into()));

    wb = book(&[("A5", "=SUM(A1:A10)")]);
    assert_eq!(val(&wb, "A5"), "#CIRC!");
  }

  #[test]
  fn long_chain_no_stack_overflow() {
    let mut wb = book(&[("A1", "1")]);
    for r in 2..=5000 {
      wb.set_cell(0, CellAddr::new(0, r - 1), &format!("=A{}+1", r - 1));
    }
    assert_eq!(val(&wb, "A5000"), "5000");
    wb.set_cell(0, a("A1"), "0");
    assert_eq!(val(&wb, "A5000"), "4999");
  }

  #[test]
  fn cross_sheet() {
    let mut wb = book(&[("A1", "=Data!B2*2"), ("A2", "='My Data'!A1")]);
    assert_eq!(val(&wb, "A1"), "#REF!");
    let data = wb.add_sheet("Data");
    assert_eq!(val(&wb, "A1"), "0");
    wb.set_cell(data, a("B2"), "21");
    assert_eq!(val(&wb, "A1"), "42");
    let my = wb.add_sheet("My Data");
    wb.set_cell(my, a("A1"), "x");
    assert_eq!(val(&wb, "A2"), "x");
  }

  #[test]
  fn replacing_formula_drops_old_dependencies() {
    let mut wb = book(&[("A1", "1"), ("B1", "=A1")]);
    wb.set_cell(0, a("B1"), "=5");
    wb.set_cell(0, a("A1"), "2");
    assert_eq!(val(&wb, "B1"), "5");
    assert!(wb.deps.cell_rev.is_empty());
    // Ranges, also wide ones, are dropped from the index too.
    wb.set_cell(0, a("E2"), "=SUM(A1:C200)+SUM(A1:A1000000)");
    assert!(!wb.deps.range_blocks.is_empty() && wb.deps.wide.len() == 1);
    wb.set_cell(0, a("A1"), "3");
    assert_eq!(val(&wb, "E2"), "11", "A1 twice and B1");
    wb.set_cell(0, a("A150"), "1");
    assert_eq!(val(&wb, "E2"), "13");
    wb.set_cell(0, a("A999999"), "1");
    assert_eq!(val(&wb, "E2"), "14", "wide range");
    wb.set_cell(0, a("E2"), "");
    assert!(wb.deps.range_blocks.is_empty() && wb.deps.wide.is_empty());
  }

  #[test]
  fn many_ranges_recalculate_quickly() {
    // Running totals: B{n} = SUM(A$1:A{n}). Changing A1 updates all of them.
    let mut wb = Workbook::new();
    let n = 2000;
    for r in 1..=n {
      wb.set_cell(0, a(&format!("A{r}")), "1");
      wb.set_cell(0, a(&format!("B{r}")), &format!("=SUM(A$1:A{r})"));
    }
    let start = std::time::Instant::now();
    wb.set_cell(0, a("A1"), "2");
    assert_eq!(val(&wb, &format!("B{n}")), (n + 1).to_string());
    wb.set_cell(0, a(&format!("A{n}")), "2");
    assert_eq!(val(&wb, "B1"), "2");
    assert!(start.elapsed().as_secs() < 5, "{:?}", start.elapsed());
  }

  #[test]
  fn format_levels() {
    use crate::format::Color;
    let mut wb = Workbook::new();
    wb.sheets[0].format = Format {
      fg: Some(Color::Ansi(1)),
      ..Default::default()
    };
    let bold = Format {
      bold: Some(true),
      ..Default::default()
    };
    let italic = Format {
      italic: Some(true),
      bold: Some(false),
      ..Default::default()
    };
    wb.sheets[0]
      .ranges
      .push(RangeFormat::new(a("A1"), a("C3"), bold));
    wb.sheets[0]
      .ranges
      .push(RangeFormat::new(a("B2"), a("D4"), italic));
    wb.set_format(
      0,
      a("C3"),
      Format {
        decimals: Some(2),
        ..Default::default()
      },
    );

    let e = wb.effective_format(0, a("A1"));
    assert_eq!(
      (e.fg, e.bold, e.italic),
      (Some(Color::Ansi(1)), Some(true), None)
    );
    let e = wb.effective_format(0, a("C3"));
    assert_eq!(e.bold, Some(false), "later range wins");
    assert_eq!((e.italic, e.decimals), (Some(true), Some(2)));
    assert_eq!(
      wb.effective_format(0, a("Z9")).fg,
      Some(Color::Ansi(1)),
      "sheet level"
    );
  }

  #[test]
  fn set_cell_returns_old_raw() {
    let mut wb = Workbook::new();
    assert_eq!(wb.set_cell(0, a("A1"), "x"), "");
    assert_eq!(wb.set_cell(0, a("A1"), "=1"), "x");
    assert_eq!(wb.set_cell(0, a("A1"), ""), "=1");
    assert_eq!(wb.raw(0, a("A1")), "");
  }
}
