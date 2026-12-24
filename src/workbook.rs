//! Workbook model: sheets, cells, dependency graph and recalculation.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::rc::Rc;

use crate::address::{CellAddr, MAX_COLS, col_to_letters};
use crate::chart::Chart;
use crate::conditional::{self, CondFormat, ICON_COLORS, ICON_SETS, RuleKind};
use crate::filter::{AutoFilter, value_key};
use crate::format::{
  Color, Format, NumberKind, NumberSettings, RangeFormat, display_value, wrap_lines,
};
use crate::formula::{
  self, Axis, Ctx, Expr, Grid, Lookup, ParseError, Shift, VOLATILE, adjust_references,
};
use crate::pdf::PrintSettings;
use crate::pivot::Pivot;
use crate::table::Table;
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
  /// Tables (named, with header row; names unique in the workbook).
  pub tables: Vec<Table>,
  /// Outline groups of rows and of columns (nested or apart, never partly overlapping).
  pub row_groups: Vec<Group>,
  pub col_groups: Vec<Group>,
  /// Fitted heights of rows with wrapped text (derived, see `Workbook::refit`).
  pub auto_heights: BTreeMap<u32, u16>,
  /// Values spilled by array formulas into other cells: cell -> (anchor, value). Derived
  /// (recomputed), not saved.
  pub spills: HashMap<CellAddr, (CellAddr, Value)>,
  /// Array formulas by anchor: (rows, columns, blocked) of their result.
  pub spill_areas: HashMap<CellAddr, (u32, u32, bool)>,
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
  /// Tables (named, with header row; names unique in the workbook).
  pub tables: Vec<Table>,
  /// Outline groups of rows and of columns (nested or apart, never partly overlapping).
  pub row_groups: Vec<Group>,
  pub col_groups: Vec<Group>,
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
      // Groups move with their rows/columns (gone when deleted completely).
      row_groups: match shift.axis {
        Axis::Row => shift_groups(&self.row_groups, shift),
        Axis::Col => self.row_groups.clone(),
      },
      col_groups: match shift.axis {
        Axis::Col => shift_groups(&self.col_groups, shift),
        Axis::Row => self.col_groups.clone(),
      },
      // Tables move and grow/shrink like ranges (gone when deleted or only the header is
      // left).
      tables: self
        .tables
        .iter()
        .filter_map(|t| {
          let (lo, hi) = shift.rect(t.lo, t.hi)?;
          (hi.row > lo.row).then(|| Table {
            lo,
            hi,
            ..t.clone()
          })
        })
        .collect(),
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
  /// Iterative calculation of circular references.
  pub calc: CalcSettings,
  /// Folder of the workbook file: linked workbooks (`[other.sheet.yaml]Sheet1!A1`) are
  /// found relative to it.
  pub base_dir: Option<std::path::PathBuf>,
  /// Linked workbooks, loaded when first needed: (file as written, the workbook or `None`
  /// when it cannot be loaded).
  externals: RefCell<Vec<(String, Option<Rc<Workbook>>)>>,
  next_id: SheetId,
  deps: Deps,
  /// Statistics of rule ranges (top N, average, duplicates, scales), computed when first
  /// needed and dropped on every value change.
  stats: RefCell<HashMap<(SheetId, CellAddr, CellAddr), Rc<RangeStats>>>,
}

/// An outline group: rows (or columns) `lo..=hi`, collapsed = hidden.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Group {
  pub lo: u32,
  pub hi: u32,
  pub collapsed: bool,
}

impl Group {
  pub fn contains(&self, i: u32) -> bool {
    (self.lo..=self.hi).contains(&i)
  }
}

/// Groups after inserting/deleting rows or columns along them.
fn shift_groups(groups: &[Group], shift: Shift) -> Vec<Group> {
  groups
    .iter()
    .filter_map(|g| {
      let (lo, hi) = shift.rect(CellAddr::new(g.lo, g.lo), CellAddr::new(g.hi, g.hi))?;
      Some(Group {
        lo: if shift.axis == Axis::Row {
          lo.row
        } else {
          lo.col
        },
        hi: if shift.axis == Axis::Row {
          hi.row
        } else {
          hi.col
        },
        ..*g
      })
    })
    .collect()
}

/// Iterative calculation (like the usual option): circular references are calculated in
/// turns until the values change less than `max_change` or `max_iterations` is reached;
/// without it they are `#CIRC!`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CalcSettings {
  pub iterative: bool,
  pub max_iterations: u32,
  pub max_change: f64,
}

impl Default for CalcSettings {
  fn default() -> Self {
    Self {
      iterative: false,
      max_iterations: 100,
      max_change: 0.001,
    }
  }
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
      calc: CalcSettings::default(),
      base_dir: None,
      externals: RefCell::new(Vec::new()),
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
      calc: CalcSettings::default(),
      base_dir: None,
      externals: RefCell::new(Vec::new()),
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
        tables: data.tables,
        row_groups: data.row_groups,
        col_groups: data.col_groups,
        auto_heights: BTreeMap::new(),
        spills: HashMap::new(),
        spill_areas: HashMap::new(),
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
        tables: Vec::new(),
        row_groups: Vec::new(),
        col_groups: Vec::new(),
        auto_heights: BTreeMap::new(),
        spills: HashMap::new(),
        spill_areas: HashMap::new(),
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
  /// Whether rows/columns can be inserted without pushing cells off the sheet (cells with
  /// content or a format, merged areas and tables count).
  pub fn room_to_insert(&self, index: usize, shift: Shift) -> bool {
    let s = &self.sheets[index];
    let last = (s.cells.keys().chain(s.formats.keys()).copied())
      .chain(s.merges.iter().map(|m| m.1))
      .chain(s.tables.iter().map(|t| t.hi))
      .map(|a| shift.axis.get(a))
      .max();
    last.is_none_or(|l| l < shift.at || i64::from(l) + shift.n < i64::from(shift.axis.size()))
  }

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
      tables: s.tables.clone(),
      row_groups: s.row_groups.clone(),
      col_groups: s.col_groups.clone(),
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
        tables: data.tables.clone(),
        row_groups: data.row_groups.clone(),
        col_groups: data.col_groups.clone(),
        auto_heights: BTreeMap::new(),
        spills: HashMap::new(),
        spill_areas: HashMap::new(),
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
      .sum::<i64>()
      + s
        .col_groups
        .iter()
        .filter(|g| g.collapsed)
        .flat_map(|g| g.lo..=g.hi.min(col.saturating_sub(1)))
        .filter(|c| *c < col && !s.hidden_cols.contains(c))
        .collect::<BTreeSet<u32>>()
        .iter()
        .map(|c| self.col_width(sheet, *c) as i64)
        .sum::<i64>();
    (col as i64 * DEFAULT_COL_WIDTH as i64 + extra - hidden) as u64
  }

  /// Whether a row is hidden: by the user, or filtered out by the AutoFilter.
  pub fn row_hidden(&self, sheet: usize, row: u32) -> bool {
    let s = &self.sheets[sheet];
    s.hidden_rows.contains(&row)
      || s.row_groups.iter().any(|g| g.collapsed && g.contains(row))
      || s
        .filter
        .as_ref()
        .is_some_and(|f| !self.row_passes(sheet, f, row))
  }

  /// Replace a sheet's tables and recalculate (table references are resolved again).
  pub fn set_tables(&mut self, sheet: usize, tables: Vec<Table>) -> Vec<Table> {
    let old = std::mem::replace(&mut self.sheets[sheet].tables, tables);
    self.rebuild();
    old
  }

  /// The table a cell belongs to (index on its sheet).
  pub fn table_at(&self, sheet: usize, a: CellAddr) -> Option<usize> {
    self.sheets[sheet].tables.iter().position(|t| t.contains(a))
  }

  /// A table anywhere in the workbook by name: (sheet index, table).
  pub fn table_named(&self, name: &str) -> Option<(usize, &Table)> {
    self.sheets.iter().enumerate().find_map(|(i, s)| {
      s.tables
        .iter()
        .find(|t| t.name.eq_ignore_ascii_case(name))
        .map(|t| (i, t))
    })
  }

  /// A table's column names (header texts).
  pub fn table_headers(&self, sheet: usize, t: &Table) -> Vec<String> {
    (t.lo.col..=t.hi.col)
      .map(|c| self.value(sheet, CellAddr::new(c, t.lo.row)).display())
      .collect()
  }

  /// The look a table gives a cell: header bold with a line below, totals bold with a line
  /// above (below the cell's own formats).
  fn table_format(&self, sheet: usize, a: CellAddr) -> Format {
    let Some(i) = self.table_at(sheet, a) else {
      return Format::default();
    };
    let t = &self.sheets[sheet].tables[i];
    let edge = |b: u8| Format {
      bold: Some(true),
      border: Some(b),
      ..Format::default()
    };
    if a.row == t.lo.row {
      edge(crate::format::border::BOTTOM)
    } else if t.totals && a.row == t.hi.row {
      edge(crate::format::border::TOP)
    } else {
      Format::default()
    }
  }

  /// Whether a cell is on a banded (every second) data row of a table.
  pub fn table_band(&self, sheet: usize, a: CellAddr) -> bool {
    self.table_at(sheet, a).is_some_and(|i| {
      let t = &self.sheets[sheet].tables[i];
      let (d0, d1) = t.data_rows();
      t.banded && (d0..=d1).contains(&a.row) && (a.row - d0) % 2 == 1
    })
  }

  /// Whether any level of a sheet sets a border (the table skips the border pass if not).
  pub fn has_borders(&self, sheet: usize) -> bool {
    let s = &self.sheets[sheet];
    let on = |f: &Format| f.border.unwrap_or(0) != 0;
    !s.tables.is_empty()
      || on(&s.format)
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
          vars: None,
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
      vars: None,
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
    let s = &self.sheets[sheet];
    s.hidden_cols.contains(&col) || s.col_groups.iter().any(|g| g.collapsed && g.contains(col))
  }

  /// How many groups contain a row / column (its outline level).
  pub fn group_depth(&self, sheet: usize, i: u32, rows: bool) -> usize {
    let s = &self.sheets[sheet];
    let groups = if rows { &s.row_groups } else { &s.col_groups };
    groups.iter().filter(|g| g.contains(i)).count()
  }

  /// Whether a collapsed group ends right before this row / column (its `+` marker).
  pub fn after_collapsed(&self, sheet: usize, i: u32, rows: bool) -> bool {
    let s = &self.sheets[sheet];
    let groups = if rows { &s.row_groups } else { &s.col_groups };
    groups.iter().any(|g| g.collapsed && g.hi + 1 == i)
  }

  /// The column whose span contains screen x `x` (counted from column A).
  pub fn col_at_x(&self, sheet: usize, x: u64) -> u32 {
    // Columns are at least MIN_COL_WIDTH wide, so the column is at most x / MIN_COL_WIDTH.
    let most = (x / MIN_COL_WIDTH as u64 + 1).min(u64::from(MAX_COLS - 1));
    let (mut lo, mut hi) = (0u32, most as u32);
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
    s.tables = data.tables.clone();
    s.row_groups = data.row_groups.clone();
    s.col_groups = data.col_groups.clone();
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
    let mut base = self
      .effective_format(sheet, addr)
      .or(&self.table_format(sheet, addr));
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
            vars: None,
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
      // Interest rates (`RATE`, `IRR`, ...) show as percentages with 2 decimals.
      if f.number == Some(NumberKind::Percent)
        && f.decimals.is_none()
        && self.rate_formula(sheet, addr)
      {
        f.decimals = Some(2);
      }
    }
    f
  }

  /// Whether a cell's formula is a call of a function that gives an interest rate.
  fn rate_formula(&self, sheet: usize, addr: CellAddr) -> bool {
    matches!(
      self.sheets[sheet].cells.get(&addr).and_then(|c| c.formula.as_ref()),
      Some(Ok(Expr::Call(n, _))) if formula::RATE_FUNCTIONS.contains(&n.as_str())
    )
  }

  /// Number kind a formula's result inherits from its inputs, like common spreadsheets: references pass
  /// their kind on; `date + number` is a date, `date - date` a number of days, `date + time`
  /// a date and time; `TODAY`/`DATE` are dates, `NOW` a date and time; `MIN`, `MAX`, `SUM`,
  /// `AVERAGE`, `ROUND` take the kind of their first argument (of a range: its top-left
  /// cell); `IF`/`IFERROR` that of their result branches; `x%` is a percentage. `General`
  /// is never inferred. Chains are followed `depth` levels deep (this also stops cycles).
  fn inferred_kind(&self, sheet: usize, addr: CellAddr, depth: u8) -> Option<NumberKind> {
    // A spilled cell is shown like its array formula's result.
    let s = &self.sheets[sheet];
    let at = match s.cells.get(&addr) {
      Some(_) => addr,
      None => s.spills.get(&addr)?.0,
    };
    let Some(Ok(e)) = &s.cells.get(&at)?.formula else {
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
        // Finance, like common spreadsheets: amounts of money are currency, interest rates percentages.
        n if formula::MONEY_FUNCTIONS.contains(&n) => Some(Currency),
        n if formula::RATE_FUNCTIONS.contains(&n) => Some(Percent),
        "NOW" => Some(DateTime),
        "MIN" | "MAX" | "SUM" | "AVERAGE" | "ROUND" | "ROUNDUP" | "ROUNDDOWN" | "MEDIAN"
        | "LARGE" | "SMALL" | "CEILING" | "FLOOR" | "PRODUCT" => args.first().and_then(arg),
        "SUMIFS" | "AVERAGEIFS" | "MAXIFS" | "MINIFS" => args.first().and_then(arg),
        // Array functions that rearrange their input keep its kind.
        "SORT" | "SORTBY" | "UNIQUE" | "FILTER" | "TRANSPOSE" | "TAKE" | "DROP" | "CHOOSEROWS"
        | "CHOOSECOLS" | "VSTACK" | "HSTACK" | "TOCOL" | "TOROW" => args.first().and_then(arg),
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
    let s = &self.sheets[sheet];
    match s.cells.get(&addr) {
      Some(c) => &c.value,
      None => s.spills.get(&addr).map_or(&EMPTY, |(_, v)| v),
    }
  }

  /// Whether a cell shows a value spilled by an array formula in another cell.
  pub fn is_spilled(&self, sheet: usize, addr: CellAddr) -> bool {
    self.sheets[sheet].spills.contains_key(&addr)
  }

  /// The array formula cell a spilled cell's value comes from.
  pub fn spill_anchor(&self, sheet: usize, addr: CellAddr) -> Option<CellAddr> {
    self.sheets[sheet].spills.get(&addr).map(|(a, _)| *a)
  }

  /// The anchors whose result area (spilled or blocked) covers a cell other than itself.
  fn spill_owners(&self, sheet: usize, addr: CellAddr) -> Vec<CellAddr> {
    self.sheets[sheet]
      .spill_areas
      .iter()
      .filter(|(a, (rows, cols, _))| {
        **a != addr
          && (a.col..a.col + cols).contains(&addr.col)
          && (a.row..a.row + rows).contains(&addr.row)
      })
      .map(|(a, _)| *a)
      .collect()
  }

  /// Sets the raw content of a cell (empty string clears it), recalculates dependents and
  /// returns the previous raw content.
  pub fn set_cell(&mut self, sheet: usize, addr: CellAddr, raw: &str) -> String {
    self.stats.get_mut().clear();
    let id = self.sheets[sheet].id;
    let key = (id, addr);
    // Array formulas whose area covers this cell are blocked or freed by it; an array
    // formula replaced here gives its spilled cells back.
    let anchors: Vec<Key> = self
      .spill_owners(sheet, addr)
      .into_iter()
      .map(|a| (id, a))
      .collect();
    let cleared = self.clear_spill(key);
    let old = if raw.is_empty() {
      self.deps.set(key, Vec::new());
      self.sheets[sheet].cells.remove(&addr)
    } else {
      let cell = Cell::new(raw.to_string());
      let precs = match &cell.formula {
        Some(Ok(e)) => self.precedents(id, addr.row, e),
        _ => Vec::new(),
      };
      self.deps.set(key, precs);
      self.sheets[sheet].cells.insert(addr, cell)
    };
    // A table header names a column: formulas may refer to it by name.
    if self.sheets[sheet]
      .tables
      .iter()
      .any(|t| t.lo.row == addr.row && t.contains(addr))
    {
      self.rebuild();
    } else {
      self.recalc_with(key, anchors, cleared);
    }
    old.map(|c| c.raw).unwrap_or_default()
  }

  /// Rebuild the dependency graph and recalculate every formula (after load, sheet add/rename).
  pub fn rebuild(&mut self) {
    for s in &mut self.sheets {
      s.spills.clear();
      s.spill_areas.clear();
    }
    let mut deps = Deps::default();
    let mut all = HashSet::new();
    for s in &self.sheets {
      for (addr, cell) in &s.cells {
        if let Some(Ok(e)) = &cell.formula {
          deps.set((s.id, *addr), self.precedents(s.id, addr.row, e));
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
  fn precedents(&self, own: SheetId, row: u32, e: &Expr) -> Vec<Prec> {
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
      Expr::Structured { table, spec } => {
        if let Some(Some((id, lo, hi))) = self.table_ref(table, spec, row) {
          out.push(Prec::Range(id, lo, hi));
        }
      }
      // `A1#` depends on the array formula in A1 (its spill changes with it).
      Expr::SpillRef { sheet, cell } => {
        if let Some(id) = resolve(sheet) {
          out.push(Prec::Cell((id, cell.addr)));
        }
      }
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

  /// Recalculate `changed` (if it is a formula) and everything that depends on it, plus the
  /// array formulas `anchors` and what depends on the cells in `freed`.
  fn recalc_with(&mut self, changed: Key, anchors: Vec<Key>, freed: Vec<Key>) {
    let mut dirty = HashSet::new();
    if self.cell(changed).is_some_and(|c| c.formula.is_some()) {
      dirty.insert(changed);
    }
    // Volatile cells (TODAY, NOW) and their dependents are recalculated on every change.
    let mut stack = vec![changed];
    stack.extend(&freed);
    for a in anchors {
      if dirty.insert(a) {
        stack.push(a);
      }
    }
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
  /// or depend on, a cycle and get `#CIRC!`. When array results changed their spilled
  /// cells, the formulas reading those cells (and array formulas they may unblock) are
  /// evaluated in another pass (at most 20).
  fn evaluate(&mut self, dirty: HashSet<Key>) {
    let mut dirty = dirty;
    for _ in 0..20 {
      let changed = self.evaluate_pass(dirty);
      if changed.is_empty() {
        return;
      }
      dirty = HashSet::new();
      let mut stack = Vec::new();
      for k in changed {
        if let Some(si) = self.index_of(k.0) {
          for a in self.spill_owners(si, k.1) {
            if dirty.insert((k.0, a)) {
              stack.push((k.0, a));
            }
          }
        }
        stack.push(k);
      }
      while let Some(k) = stack.pop() {
        for d in self.deps.dependents(k) {
          if dirty.insert(d) {
            stack.push(d);
          }
        }
      }
      if dirty.is_empty() {
        return;
      }
    }
  }

  /// One Kahn pass; returns the spilled cells whose value changed.
  fn evaluate_pass(&mut self, dirty: HashSet<Key>) -> Vec<Key> {
    self.stats.get_mut().clear();
    let mut spilled = Vec::new();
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
      let g = self.eval_cell(k);
      spilled.extend(self.set_result(k, g));
      indeg.remove(&k);
      for q in edges.get(&k).into_iter().flatten() {
        let n = indeg.get_mut(q).expect("dirty");
        *n -= 1;
        if *n == 0 {
          queue.push_back(*q);
        }
      }
    }
    // Left over: in a cycle, or depending on one.
    let mut left: Vec<Key> = indeg.into_keys().collect();
    if !self.calc.iterative {
      for k in left {
        spilled.extend(self.set_result(k, Grid::error(ErrorKind::Circ)));
      }
      return spilled;
    }
    // Iterative calculation: evaluate them in turns (each sees the newest values of the
    // others) until the largest change is below `max_change`.
    left.sort();
    // Cells still holding #CIRC! start empty (as 0), like the usual first iteration.
    for &k in &left {
      if let Some(si) = self.index_of(k.0)
        && let Some(c) = self.sheets[si].cells.get_mut(&k.1)
        && c.value == Value::Error(ErrorKind::Circ)
      {
        c.value = Value::Empty;
      }
    }
    for _ in 0..self.calc.max_iterations.max(1) {
      let mut largest: f64 = 0.0;
      for &k in &left {
        let old = self.cell(k).map(|c| c.value.clone()).unwrap_or_default();
        let g = self.eval_cell(k);
        let new = g.first();
        largest = largest.max(match (&old, &new) {
          (Value::Number(a), Value::Number(b)) => (a - b).abs(),
          (a, b) if a == b => 0.0,
          _ => f64::INFINITY,
        });
        spilled.extend(self.set_result(k, g));
      }
      if largest < self.calc.max_change {
        break;
      }
    }
    spilled
  }

  /// Load linked workbooks again (they may have changed) and recalculate; returns how many
  /// are linked.
  pub fn refresh_links(&mut self) -> usize {
    self.externals.get_mut().clear();
    self.rebuild();
    self.externals.borrow().len()
  }

  /// The linked workbook `file` (index into `externals`), loading it when needed.
  fn external(&self, file: &str) -> Option<usize> {
    if let Some(i) = self.externals.borrow().iter().position(|(f, _)| f == file) {
      return Some(i);
    }
    // Relative to the workbook's folder; absolute paths and `~/` work too.
    let path = match (file.strip_prefix("~/"), dirs::home_dir(), &self.base_dir) {
      (Some(rest), Some(home), _) => home.join(rest),
      (_, _, Some(dir)) => dir.join(file),
      _ => std::path::PathBuf::from(file),
    };
    // Workbooks that link each other in a circle: the one already loading counts as missing.
    thread_local! {
      static LOADING: RefCell<Vec<std::path::PathBuf>> = const { RefCell::new(Vec::new()) };
    }
    let canon = path.canonicalize().unwrap_or(path.clone());
    let book = if LOADING.with(|l| l.borrow().contains(&canon)) {
      None
    } else {
      LOADING.with(|l| l.borrow_mut().push(canon.clone()));
      let b = crate::file::load(&path).ok().map(Rc::new);
      LOADING.with(|l| l.borrow_mut().retain(|p| p != &canon));
      b
    };
    let mut ext = self.externals.borrow_mut();
    ext.push((file.to_string(), book));
    Some(ext.len() - 1)
  }

  /// A linked workbook's sheet: (book, sheet index) of an external sheet id.
  fn external_sheet(&self, id: SheetId) -> Option<(Rc<Workbook>, usize)> {
    if id & EXTERNAL == 0 {
      return None;
    }
    let ext = self.externals.borrow();
    let book = ext.get(((id & !EXTERNAL) >> 12) as usize)?.1.clone()?;
    Some((book, (id & 0xfff) as usize))
  }

  /// Change the calculation settings and recalculate everything.
  pub fn set_calc(&mut self, calc: CalcSettings) -> CalcSettings {
    let old = std::mem::replace(&mut self.calc, calc);
    self.rebuild();
    old
  }

  /// A formula's result: an array when it may give one (it then spills).
  fn eval_cell(&self, key: Key) -> Grid {
    match self.cell(key).and_then(|c| c.formula.as_ref()) {
      Some(Ok(e)) => {
        let ctx = Ctx {
          book: self,
          sheet: key.0,
          cell: key.1,
          offset: (0, 0),
          vars: None,
        };
        if ctx.could_be_array(e) {
          ctx.eval_array(e)
        } else {
          Grid::scalar(ctx.eval(e))
        }
      }
      Some(Err(_)) => Grid::error(ErrorKind::Parse),
      None => Grid::scalar(Value::Empty),
    }
  }

  /// Remove the spill of an array formula; returns the cells that lost their value.
  fn clear_spill(&mut self, (id, anchor): Key) -> Vec<Key> {
    let Some(si) = self.index_of(id) else {
      return Vec::new();
    };
    let s = &mut self.sheets[si];
    let Some((rows, cols, blocked)) = s.spill_areas.remove(&anchor) else {
      return Vec::new();
    };
    let mut out = Vec::new();
    if !blocked {
      for r in 0..rows {
        for c in 0..cols {
          let a = CellAddr::new(anchor.col + c, anchor.row + r);
          if s.spills.get(&a).is_some_and(|o| o.0 == anchor) {
            s.spills.remove(&a);
            out.push((id, a));
          }
        }
      }
    }
    out
  }

  /// Store a formula's result: a single value in the cell, or an array spilled from it
  /// into the cells right and below (`#SPILL!` when any of them has content or another
  /// array's value). Returns the spilled cells whose value changed.
  fn set_result(&mut self, key: Key, g: Grid) -> Vec<Key> {
    let (id, anchor) = key;
    let Some(si) = self.index_of(id) else {
      return Vec::new();
    };
    // The old spilled values, to report only real changes.
    let old: HashMap<CellAddr, Value> = {
      let s = &self.sheets[si];
      match s.spill_areas.get(&anchor) {
        Some((rows, cols, false)) => (0..*rows)
          .flat_map(|r| (0..*cols).map(move |c| CellAddr::new(anchor.col + c, anchor.row + r)))
          .filter_map(|a| {
            s.spills
              .get(&a)
              .filter(|o| o.0 == anchor)
              .map(|o| (a, o.1.clone()))
          })
          .collect(),
        _ => HashMap::new(),
      }
    };
    self.clear_spill(key);
    let s = &mut self.sheets[si];
    let mut new: HashMap<CellAddr, Value> = HashMap::new();
    let value = if g.is_scalar() || g.values.is_empty() {
      g.first()
    } else {
      let (rows, cols) = (g.rows as u32, g.cols as u32);
      let fits = g.values.len() <= MAX_SPILL && anchor.has_room(cols, rows);
      let blocked = !fits
        || (0..rows).any(|r| {
          (0..cols).any(|c| {
            let a = CellAddr::new(anchor.col + c, anchor.row + r);
            a != anchor
              && (s.cells.contains_key(&a) || s.spills.get(&a).is_some_and(|o| o.0 != anchor))
          })
        });
      if blocked {
        s.spill_areas.insert(anchor, (rows, cols, true));
        Value::Error(ErrorKind::Spill)
      } else {
        for r in 0..g.rows {
          for c in 0..g.cols {
            if r == 0 && c == 0 {
              continue;
            }
            let a = CellAddr::new(anchor.col + c as u32, anchor.row + r as u32);
            let v = g.get(r, c).clone();
            s.spills.insert(a, (anchor, v.clone()));
            new.insert(a, v);
          }
        }
        s.spill_areas.insert(anchor, (rows, cols, false));
        g.first()
      }
    };
    if let Some(c) = s.cells.get_mut(&anchor) {
      c.value = value;
    }
    let mut changed: Vec<Key> = old
      .iter()
      .filter(|(a, v)| new.get(a) != Some(v))
      .map(|(a, _)| (id, *a))
      .collect();
    changed.extend(
      new
        .iter()
        .filter(|(a, v)| old.get(a) != Some(v))
        .map(|(a, _)| (id, *a)),
    );
    changed
  }
}

/// Sheet ids of linked workbooks' sheets: this bit, the book index from bit 12, the sheet
/// index below.
const EXTERNAL: SheetId = 0x8000_0000;

impl Lookup for Workbook {
  fn sheet_by_name(&self, name: &str) -> Option<SheetId> {
    // `[file]Sheet`: a sheet of a linked workbook.
    if let Some(rest) = name.strip_prefix('[')
      && let Some((file, sheet)) = rest.split_once(']')
    {
      let book = self.external(file)?;
      let ext = self.externals.borrow();
      let wb = ext[book].1.as_ref()?;
      let si = wb
        .sheets
        .iter()
        .position(|s| s.name.eq_ignore_ascii_case(sheet))?;
      if book >= 1 << 18 || si >= 1 << 12 {
        return None;
      }
      return Some(EXTERNAL | ((book as u32) << 12) | si as u32);
    }
    self
      .sheets
      .iter()
      .find(|s| s.name.eq_ignore_ascii_case(name))
      .map(|s| s.id)
  }

  fn value(&self, sheet: SheetId, addr: CellAddr) -> Value {
    if let Some((book, si)) = self.external_sheet(sheet) {
      return book.value(si, addr).clone();
    }
    let Some(s) = self.sheet_by_id(sheet) else {
      return Value::Empty;
    };
    match s.cells.get(&addr) {
      Some(c) => c.value.clone(),
      None => s.spills.get(&addr).map_or(Value::Empty, |(_, v)| v.clone()),
    }
  }

  fn last_used(&self, sheet: SheetId) -> Option<CellAddr> {
    if let Some((book, si)) = self.external_sheet(sheet) {
      return book.last_used(book.sheets[si].id);
    }
    let s = self.sheet_by_id(sheet)?;
    s.cells
      .keys()
      .chain(s.spills.keys())
      .copied()
      .reduce(|a, b| CellAddr::new(a.col.max(b.col), a.row.max(b.row)))
  }

  fn spill_area(&self, sheet: SheetId, anchor: CellAddr) -> Option<(u32, u32)> {
    match self.sheet_by_id(sheet)?.spill_areas.get(&anchor)? {
      (rows, cols, false) => Some((*rows, *cols)),
      _ => None,
    }
  }

  fn table_ref(
    &self,
    table: &str,
    spec: &str,
    row: u32,
  ) -> Option<Option<(SheetId, CellAddr, CellAddr)>> {
    let (si, t) = self.table_named(table)?;
    let headers = self.table_headers(si, t);
    Some(
      t.resolve(spec, &headers, row)
        .map(|(lo, hi)| (self.sheets[si].id, lo, hi)),
    )
  }

  fn row_hidden(&self, sheet: SheetId, row: u32) -> bool {
    self
      .index_of(sheet)
      .is_some_and(|i| Workbook::row_hidden(self, i, row))
  }

  fn is_subtotal(&self, sheet: SheetId, addr: CellAddr) -> bool {
    self.index_of(sheet).is_some_and(|i| {
      let raw = self.raw(i, addr);
      let up = raw.to_ascii_uppercase();
      raw.starts_with('=') && (up.contains("SUBTOTAL(") || up.contains("AGGREGATE("))
    })
  }

  fn row_filtered(&self, sheet: SheetId, row: u32) -> bool {
    self.index_of(sheet).is_some_and(|i| {
      self.sheets[i]
        .filter
        .as_ref()
        .is_some_and(|f| !self.row_passes(i, f, row))
    })
  }

  fn name(&self, name: &str) -> Option<Option<(SheetId, CellAddr, CellAddr)>> {
    let Some(n) = self
      .names
      .iter()
      .find(|n| n.name.eq_ignore_ascii_case(name))
    else {
      // A table name alone means its data.
      let (si, t) = self.table_named(name)?;
      let (d0, d1) = t.data_rows();
      return Some(Some((
        self.sheets[si].id,
        CellAddr::new(t.lo.col, d0),
        CellAddr::new(t.hi.col, d1),
      )));
    };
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
    Expr::Array(rows) => rows.iter().flatten().for_each(|a| walk(a, f)),
    Expr::Invoke(g, args) => {
      walk(g, f);
      args.iter().for_each(|a| walk(a, f));
    }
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

/// The most cells an array result may spill into (`#SPILL!` beyond).
const MAX_SPILL: usize = 1 << 21;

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

  /// Run with the stack size of the app (tests have only 2 MB).
  fn with_app_stack(f: fn()) {
    std::thread::Builder::new()
      .stack_size(crate::STACK)
      .spawn(f)
      .unwrap()
      .join()
      .unwrap();
  }

  fn result(formula: &str) -> String {
    book(&[("A1", formula)]).value(0, a("A1")).display()
  }

  #[test]
  fn deep_formulas_do_not_overflow_the_stack() {
    with_app_stack(|| {
      let nest = |n: usize| format!("={}1{}", "(".repeat(n), ")".repeat(n));
      assert_eq!(result(&nest(8000)), "1");
      assert_eq!(result(&nest(100_000)), "#PARSE!");
      assert_eq!(result(&format!("=1{}", "+1".repeat(8000))), "8001");
      assert_eq!(result(&format!("=1{}", "+1".repeat(50_000))), "#PARSE!");
      assert_eq!(result(&format!("={}1", "-".repeat(8000))), "1");
      let abs = format!("={}1{}", "ABS(".repeat(8000), ")".repeat(8000));
      assert_eq!(result(&abs), "1");
      let lets = format!("=LET({}x)", "x,1,".repeat(8000));
      assert_eq!(result(&lets), "1");
      let lambda = format!(
        "=LET(f,LAMBDA(g,g(g)+{}1{}),f(f))",
        "(".repeat(4000),
        ")".repeat(4000)
      );
      assert_eq!(result(&lambda), "#NUM!");
    });
  }

  #[test]
  fn endless_lambdas_stop() {
    with_app_stack(|| {
      assert_eq!(result("=LET(f,LAMBDA(g,g(g)),f(f))"), "#NUM!");
      assert_eq!(result("=LET(f,LAMBDA(g,g(g)+g(g)),f(f))"), "#NUM!");
      // Real recursion works, also after a failed one.
      let sum = |n: u32| {
        result(&format!(
          "=LET(f,LAMBDA(g,n,IF(n=0,0,n+g(g,n-1))),f(f,{n}))"
        ))
      };
      assert_eq!(sum(500), "125250");
      assert_eq!(sum(1_000_000), "#NUM!");
      assert_eq!(sum(10), "55");
    });
  }

  #[test]
  fn nested_lifted_functions_are_evaluated_once() {
    // Doubling the work per level would take 2^40 steps.
    let f = format!("=LET(x,-2,{}x{})", "ABS(".repeat(40), ")".repeat(40));
    assert_eq!(result(&f), "2");
  }

  #[test]
  fn if_with_one_condition_gives_the_chosen_array() {
    let wb = book(&[
      ("A1", "1"),
      ("A2", "2"),
      ("B1", "5"),
      ("B2", "6"),
      ("B3", "7"),
      ("D1", "=IF(A1=1,A1:A2,B1:B3)"),
      ("E1", "=IF(A1:A2=1,\"y\",\"n\")"),
    ]);
    let v = |x: &str| wb.value(0, a(x)).display();
    assert_eq!([v("D1"), v("D2"), v("D3")], ["1", "2", ""]);
    assert_eq!([v("E1"), v("E2")], ["y", "n"]);
  }

  #[test]
  fn references_end_with_the_sheet() {
    use crate::formula::{Axis, Shift, adjust_references, shift_references};
    assert_eq!(result("=XFD1048576"), "");
    assert_eq!(result("=XFE1"), "#NAME?");
    assert_eq!(result("=ROWS(OFFSET(B1,0,0,1048576))"), "1048576");
    assert_eq!(result("=OFFSET(B1,1048576,0)"), "#REF!");
    assert_eq!(result("=OFFSET(B1,0,16383)"), "#REF!");
    assert_eq!(result("=SEQUENCE(1,16385)"), "#SPILL!");
    assert_eq!(shift_references("XFD1", 1, 0), "#REF!");
    assert_eq!(shift_references("A1048576", 0, 1), "#REF!");
    let insert = |src: &str| {
      let shift = Shift {
        axis: Axis::Row,
        at: 0,
        n: 1,
      };
      adjust_references(src, |_| true, shift)
    };
    assert_eq!(insert("A1048576"), "#REF!");
    assert_eq!(insert("SUM(A2:A1048576)"), "SUM(A3:A1048576)");
  }

  #[test]
  fn huge_ranges_and_arrays() {
    let mut wb = book(&[("B1", "1"), ("C9", "2")]);
    for (f, want) in [
      ("=SUM(B1:ZZ1000000)", "3"),
      ("=SUM(D1:ZZ1000000)", "0"),
      ("=SUBTOTAL(9,B1:ZZ1000000)", "3"),
      ("=AGGREGATE(9,4,B1:ZZ1000000)", "3"),
      ("=COUNTBLANK(B1:ZZ1000000)", "#NUM!"),
      ("=SUM(SEQUENCE(1000000)+SEQUENCE(1,1000000))", "#NUM!"),
      ("=B1:Z1000000", "#SPILL!"),
    ] {
      wb.set_cell(0, a("A1"), f);
      assert_eq!(wb.value(0, a("A1")).display(), want, "{f}");
    }
  }

  #[test]
  fn huge_arguments_end_quickly() {
    for (f, want) in [
      ("=COMBIN(1E15,5E14)", "#NUM!"),
      ("=COMBIN(1E15,2)*0+COMBIN(10,3)", "120"),
      ("=PERMUT(1E15,5E14)", "#NUM!"),
      ("=BINOM.DIST(5E14,1E15,0.5,TRUE)", "#NUM!"),
      (
        "=ROUND(BINOM.DIST(5000000,10000000,0.5,TRUE),6)",
        "0.500126",
      ),
      ("=ROUND(BINOM.DIST(6,10,0.5,TRUE),10)", "0.828125"),
      ("=BINOM.DIST(3,10,0,TRUE)+BINOM.DIST(3,10,1,TRUE)", "1"),
      ("=BINOM.INV(10000000,0.5,0.5)", "5000000"),
      ("=NETWORKDAYS(1E300,1E300)", "#NUM!"),
      ("=WORKDAY(DATE(9999,12,1),100)", "#NUM!"),
      ("=EDATE(1,1E300)", "#NUM!"),
      ("=EOMONTH(1,-1E300)", "#NUM!"),
      ("=DATE(1E300,1E300,-1E300)", "#NUM!"),
      ("=OFFSET(B2,1E300,-1E300)", "#REF!"),
    ] {
      assert_eq!(result(f), want, "{f}");
    }
  }

  /// Every function with extreme arguments: no panic (debug builds check overflow).
  #[test]
  fn functions_survive_extreme_arguments() {
    let args = [
      "1E300", "-1E300", "1E15", "-1", "0", "1", "0.5", "2958465", "\"\"", "\"é1\"", "C1:D3", "",
    ];
    let mut wb = book(&[("C1", "3"), ("C2", "x"), ("D3", "-1E300")]);
    let names: Vec<_> = crate::formula::function_names().collect();
    let mut bad = std::collections::BTreeMap::new();
    for name in names {
      for n in 1..=5 {
        for i in 0..args.len() {
          // The same value everywhere, and mixed with its neighbours in the list.
          for step in [0, 1, 5] {
            let list: Vec<_> = (0..n).map(|j| args[(i + j * step) % args.len()]).collect();
            let f = format!("={name}({})", list.join(","));
            let start = std::time::Instant::now();
            let run = std::panic::AssertUnwindSafe(|| wb.set_cell(0, a("A9"), &f));
            if std::panic::catch_unwind(run).is_err() || start.elapsed().as_secs() >= 5 {
              bad.entry(name).or_insert(f);
            }
          }
        }
      }
    }
    assert!(bad.is_empty(), "panic or too slow: {bad:#?}");
  }

  #[test]
  fn trend_and_growth() {
    let mut wb = Workbook::new();
    let a = |s: &str| CellAddr::parse(s).unwrap();
    let mut show = |f: &str, cells: &[&str]| -> Vec<String> {
      wb.set_cell(0, a("J1"), f);
      cells.iter().map(|c| wb.value(0, a(c)).display()).collect()
    };
    assert_eq!(
      show("=TREND({1;3},{1;2},{3;4;5})", &["J1", "J2", "J3"]),
      ["5", "7", "9"]
    );
    assert_eq!(
      show("=TREND({3;5;7;9},,{5;6})", &["J1", "J2"]),
      ["11", "13"],
      "x = 1, 2, ..."
    );
    assert_eq!(
      show("=TREND({1;3})", &["J1", "J2"]),
      ["1", "3"],
      "at the known x"
    );
    assert_eq!(
      show("=TREND({1;2;4},,{4})", &["J1"]),
      ["5.3333333333"],
      "least squares, like Fill series"
    );
    assert_eq!(
      show("=TREND({2;4;6},{1;2;3},{4},FALSE)", &["J1"]),
      ["8"],
      "through 0"
    );
    assert_eq!(
      show("=GROWTH({2;4;8;16},,{5;6})", &["J1", "J2"]),
      ["32", "64"]
    );
    assert_eq!(show("=GROWTH({2;4},{1;2},{3},FALSE)", &["J1"]), ["8"]);
    assert_eq!(show("=TREND({1;2},{1;2;3})", &["J1"]), ["#REF!"]);
    assert_eq!(show("=GROWTH({1;-1})", &["J1"]), ["#NUM!"]);
    assert_eq!(show("=TREND({\"a\";1})", &["J1"]), ["#VALUE!"]);
  }

  /// The math functions against Python's `math` module (values computed there).
  #[test]
  fn math_functions_match_python() {
    let mut wb = Workbook::new();
    let at = CellAddr::new(0, 0);
    for (f, want) in [
      ("=SIN(1)", 0.8414709848078965),
      ("=COS(2)", -0.4161468365471424),
      ("=TAN(0.7)", 0.8422883804630794),
      ("=ASIN(0.3)", 0.3046926540153975),
      ("=ACOS(0.3)", 1.2661036727794992),
      ("=ATAN(3)", 1.2490457723982544),
      ("=ATAN2(-2, 1)", 2.677945044588987),
      ("=SINH(2)", 3.6268604078470186),
      ("=COSH(2)", 3.7621956910836314),
      ("=TANH(2)", 0.9640275800758169),
      ("=ASINH(2)", 1.4436354751788103),
      ("=ACOSH(2)", 1.3169578969248168),
      ("=ATANH(0.3)", 0.3095196042031117),
      ("=CBRT(10)", 2.154434690031884),
      ("=EXP2(0.5)", std::f64::consts::SQRT_2),
      ("=EXPM1(0.001)", 0.0010005001667083417),
      ("=LOG1P(0.001)", 0.0009995003330835331),
      ("=LOG2(10)", std::f64::consts::LOG2_10),
      ("=ERF(0.3)", 0.3286267594591274),
      ("=ERFC(2)", 0.004677734981047266),
      ("=ERF(-1)", -0.8427007929497149),
      ("=ERFC(-0.5)", 1.5204998778130465),
      ("=HYPOT(5, 12)", 13.0),
      ("=COMB(30, 7)", 2035800.0),
      ("=PERM(10, 4)", 5040.0),
      ("=FACTORIAL(20)", 2432902008176640000.0),
      ("=GCD(1071, 462)", 21.0),
      ("=LCM(21, 6)", 42.0),
      ("=ISQRT(99999999)", 9999.0),
      ("=FMOD(7.5, -2)", 1.5),
      ("=REMAINDER(7.5, 2)", -0.5),
      ("=COPYSIGN(3, -0.0)", -3.0),
      ("=LDEXP(3, -2)", 0.75),
      ("=ULP(1000)", 1.1368683772161603e-13),
      ("=DEGREES(1)", 57.29577951308232),
      ("=RADIANS(45)", std::f64::consts::FRAC_PI_4),
      ("=LGAMMA(4.5)", 2.453736570842443),
      ("=FSUM(0.1,0.1,0.1,0.1,0.1,0.1,0.1,0.1,0.1,0.1)", 1.0),
      ("=E()", std::f64::consts::E),
      ("=TAU()", std::f64::consts::TAU),
      ("=TRUNC(-2.718, 1)", -2.7),
      ("=NEXTAFTER(0, 1)", 5e-324),
    ] {
      wb.set_cell(0, at, f);
      let got = wb.value(0, at).as_number().unwrap_or(f64::NAN);
      let want: f64 = want;
      let scale = want.abs().max(f64::MIN_POSITIVE);
      assert!(
        (got - want).abs() / scale < 1e-12,
        "{f} = {got}, Python: {want}"
      );
    }
    // Spilled pairs, booleans and domain errors.
    wb.set_cell(0, at, "=FREXP(-12)");
    assert_eq!(
      (
        wb.value(0, at).display(),
        wb.value(0, CellAddr::new(1, 0)).display()
      ),
      ("-0.75".into(), "4".into())
    );
    wb.set_cell(0, at, "=MODF(-2.5)");
    assert_eq!(
      (
        wb.value(0, at).display(),
        wb.value(0, CellAddr::new(1, 0)).display()
      ),
      ("-0.5".into(), "-2".into())
    );
    for (f, want) in [
      ("=ISCLOSE(1, 1.0000000001)", "TRUE"),
      ("=ISCLOSE(1, 1.1, 0.01)", "FALSE"),
      ("=ISCLOSE(0, 1E-10, , 1E-9)", "TRUE"),
      ("=ACOS(1.5)", "#NUM!"),
      ("=LOG1P(-1)", "#NUM!"),
      ("=COMBIN(3, 5)", "#NUM!"),
      ("=GCD(-4, 6)", "#NUM!"),
      ("=QUOTIENT(1, 0)", "#DIV/0!"),
      ("=SIN({0, 1})", "0"),
    ] {
      wb.set_cell(0, at, f);
      assert_eq!(wb.value(0, at).display(), want, "{f}");
    }
  }

  #[test]
  fn text_lookup_and_aggregate_functions() {
    let mut wb = Workbook::new();
    let a = |s: &str| CellAddr::parse(s).unwrap();
    // `f` in J1; the shown values of `cells` (spilled results included).
    let mut show = |f: &str, cells: &[&str]| -> Vec<String> {
      wb.set_cell(0, a("J1"), f);
      cells.iter().map(|c| wb.value(0, a(c)).display()).collect()
    };
    // TEXTSPLIT
    assert_eq!(
      show(
        "=TEXTSPLIT(\"To be or not\",\" \")",
        &["J1", "K1", "L1", "M1"]
      ),
      ["To", "be", "or", "not"]
    );
    assert_eq!(
      show(
        "=TEXTSPLIT(\"1,2,3;4,5,6\",\",\",\";\")",
        &["J1", "L1", "J2", "L2"]
      ),
      ["1", "3", "4", "6"]
    );
    assert_eq!(
      show("=TEXTSPLIT(\"a,,b\",\",\",,TRUE)", &["J1", "K1", "L1"]),
      ["a", "b", ""]
    );
    assert_eq!(
      show("=TEXTSPLIT(\"1,2;3\",\",\",\";\",,,\"-\")", &["J2", "K2"]),
      ["3", "-"]
    );
    assert_eq!(show("=TEXTSPLIT(\"1,2;3\",\",\",\";\")", &["K2"]), ["#N/A"]);
    assert_eq!(
      show("=TEXTSPLIT(\"aXbxc\",\"x\",,,1)", &["J1", "K1", "L1"]),
      ["a", "b", "c"]
    );
    assert_eq!(show("=TEXTSPLIT(\"a-b+c\",{\"-\",\"+\"})", &["L1"]), ["c"]);
    assert_eq!(show("=TEXTSPLIT(\"abc\",\"\")", &["J1"]), ["#VALUE!"]);
    // TEXTBEFORE / TEXTAFTER
    let red = "\"Red riding hood's, red hood\"";
    let cases = [
      (format!("=TEXTBEFORE({red},\"hood\")"), "Red riding "),
      (
        format!("=TEXTBEFORE({red},\"hood\",2)"),
        "Red riding hood's, red ",
      ),
      (format!("=TEXTBEFORE({red},\"HOOD\",1,1)"), "Red riding "),
      (
        format!("=TEXTBEFORE({red},\"hood\",-1)"),
        "Red riding hood's, red ",
      ),
      (format!("=TEXTBEFORE({red},\"basket\")"), "#N/A"),
      (
        format!("=TEXTBEFORE({red},\"basket\",1,0,0,\"none\")"),
        "none",
      ),
      (
        format!("=TEXTBEFORE({red},\"hood\",3,0,1)"),
        "Red riding hood's, red hood",
      ),
      (format!("=TEXTBEFORE({red},\"hood\",0)"), "#VALUE!"),
      (format!("=TEXTAFTER({red},\"hood\")"), "'s, red hood"),
      (format!("=TEXTAFTER({red},\"HOOD\",2,1)"), ""),
      (format!("=TEXTAFTER({red},\"red\",-1)"), " hood"),
      (
        format!("=TEXTAFTER({red},\"\")"),
        "Red riding hood's, red hood",
      ),
      ("=TEXTAFTER(\"x:y;z\",{\":\",\";\"},2)".to_string(), "z"),
      ("=TEXTBEFORE(\"a-b\",\"-\",-2,0,1)".to_string(), ""),
    ];
    for (f, want) in cases {
      assert_eq!(show(&f, &["J1"]), [want], "{f}");
    }
    assert_eq!(
      show("=TEXTBEFORE({\"a.b\";\"c.d\"},\".\")", &["J1", "J2"]),
      ["a", "c"]
    );
    // XMATCH / XLOOKUP / LOOKUP
    let one =
      |show: &mut dyn FnMut(&str, &[&str]) -> Vec<String>, f: &str| show(f, &["J1"]).remove(0);
    for (f, want) in [
      ("=XMATCH(\"Gra?e\",{\"Apple\",\"Grape\",\"Pear\"},2)", "2"),
      ("=XMATCH(\"Gra?e\",{\"Apple\",\"Grape\",\"Pear\"})", "#N/A"),
      ("=XMATCH(4,{1,3,5},1)", "3"),
      ("=XMATCH(4,{1,3,5},-1)", "2"),
      ("=XMATCH(4,{5,1,3},-1)", "3"),
      ("=XMATCH(4,{1,3,5})", "#N/A"),
      ("=XMATCH(\"b\",{\"a\",\"b\",\"b\"},0,-1)", "3"),
      ("=XMATCH(\"B\",{\"a\",\"b\"})", "2"),
      ("=XMATCH(1,{1,2},3)", "#VALUE!"),
      ("=XLOOKUP(2.5,{1;2;3},{\"a\";\"b\";\"c\"},,1)", "c"),
      ("=XLOOKUP(2.5,{1;2;3},{\"a\";\"b\";\"c\"},,-1)", "b"),
      ("=XLOOKUP(\"z*\",{\"apple\";\"zebra\"},{1;2},,2)", "2"),
      ("=XLOOKUP(\"z*\",{\"apple\";\"zebra\"},{1;2})", "#N/A"),
      ("=XLOOKUP(9,{1;2},{3;4},\"none\")", "none"),
      ("=XLOOKUP(1,{1;1},{3;4},,0,-1)", "4"),
      (
        "=LOOKUP(4.19,{4.14,4.19,5.17},{\"red\",\"orange\",\"yellow\"})",
        "orange",
      ),
      (
        "=LOOKUP(5,{4.14,4.19,5.17},{\"red\",\"orange\",\"yellow\"})",
        "orange",
      ),
      ("=LOOKUP(0,{1,2},{3,4})", "#N/A"),
      ("=LOOKUP(\"c\",{\"a\",\"b\",\"c\",\"d\";1,2,3,4})", "3"),
      ("=LOOKUP(\"bump\",{\"a\",1;\"b\",2;\"c\",3})", "2"),
    ] {
      assert_eq!(one(&mut show, f), want, "{f}");
    }
    assert_eq!(
      show(
        "=XLOOKUP(2,{1;2;3},{\"a\",\"x\";\"b\",\"y\";\"c\",\"z\"})",
        &["J1", "K1"]
      ),
      ["b", "y"]
    );
    assert_eq!(
      show("=XLOOKUP(\"b\",{\"a\",\"b\"},{1,2;3,4})", &["J1", "J2"]),
      ["2", "4"]
    );
    assert_eq!(
      show("=XLOOKUP({1;3},{1;2;3},{10;20;30})", &["J1", "J2"]),
      ["10", "30"]
    );
    // Regular expressions
    for (f, want) in [
      ("=REGEXTEST(\"alpha\",\"^a\")", "TRUE"),
      ("=REGEXTEST(\"Alpha\",\"^a\")", "FALSE"),
      ("=REGEXTEST(\"Alpha\",\"^a\",1)", "TRUE"),
      ("=REGEXTEST(\"x\",\"(\")", "#VALUE!"),
      ("=REGEXEXTRACT(\"DylanWilliams\",\"[A-Z][a-z]+\")", "Dylan"),
      ("=REGEXEXTRACT(\"abc\",\"\\d\")", "#N/A"),
      (
        "=REGEXREPLACE(\"Sonia Brown\",\"(\\w+) (\\w+)\",\"$2, $1\")",
        "Brown, Sonia",
      ),
      ("=REGEXREPLACE(\"a1b2c3\",\"\\d\",\"#\")", "a#b#c#"),
      ("=REGEXREPLACE(\"a1b2c3\",\"\\d\",\"#\",2)", "a1b#c3"),
      ("=REGEXREPLACE(\"a1b2c3\",\"\\d\",\"#\",-1)", "a1b2c#"),
      ("=REGEXREPLACE(\"abc\",\"x\",\"y\")", "abc"),
    ] {
      assert_eq!(one(&mut show, f), want, "{f}");
    }
    assert_eq!(
      show(
        "=REGEXEXTRACT(\"DylanWilliams\",\"[A-Z][a-z]+\",1)",
        &["J1", "J2"]
      ),
      ["Dylan", "Williams"]
    );
    assert_eq!(
      show(
        "=REGEXEXTRACT(\"DylanWilliams\",\"([A-Z][a-z]+)([A-Z][a-z]+)\",2)",
        &["J1", "K1"]
      ),
      ["Dylan", "Williams"]
    );
    assert_eq!(
      show("=REGEXTEST({\"a1\";\"b\"},\"\\d\")", &["J1", "J2"]),
      ["TRUE", "FALSE"]
    );
    // AGGREGATE: A1:A5 = 1, #DIV/0!, 3, SUBTOTAL, 5 (row 5 hidden).
    for (r, v) in ["1", "=1/0", "3", "=SUBTOTAL(9,A1:A3)", "5"]
      .iter()
      .enumerate()
    {
      wb.set_cell(0, CellAddr::new(0, r as u32), v);
    }
    wb.sheets[0].hidden_rows.insert(4);
    wb.rebuild();
    let mut show = |f: &str| {
      wb.set_cell(0, a("J1"), f);
      wb.value(0, a("J1")).display()
    };
    for (f, want) in [
      ("=AGGREGATE(9,6,A1:A5)", "9"),
      ("=AGGREGATE(9,7,A1:A5)", "4"),
      ("=AGGREGATE(9,4,A1:A5)", "#DIV/0!"),
      ("=AGGREGATE(9,0,A1:A5)", "#DIV/0!"),
      ("=AGGREGATE(4,6,A1:A5)", "5"),
      ("=AGGREGATE(2,6,A1:A5)", "3"),
      ("=AGGREGATE(14,6,A1:A5,2)", "3"),
      ("=AGGREGATE(15,7,A1:A5,1)", "1"),
      ("=AGGREGATE(12,6,{1,2,3,4})", "2.5"),
      ("=AGGREGATE(16,6,{1,2,3,4},0.5)", "2.5"),
      ("=AGGREGATE(17,6,{1,2,4,7,8,9,10,12},1)", "3.5"),
      ("=AGGREGATE(14,6,A1:A5)", "#VALUE!"),
      ("=AGGREGATE(20,0,A1)", "#VALUE!"),
      ("=SUBTOTAL(9,A1,J2)", "1"),
    ] {
      assert_eq!(show(f), want, "{f}");
    }
  }

  #[test]
  fn statistics_and_finance_functions() {
    let mut wb = Workbook::new();
    // A: 3 4 5 2 3 4 5 6 4 7 (SKEW/KURT); B: 13 12 11 8 4 3 2 1 1 1 (PERCENTRANK);
    // C: 1 2 3 6 6 6 7 8 9 (EXC); D/E: paired T.TEST data; F/G: XIRR.
    let cols: [(&str, &[&str]); 7] = [
      ("A", &["3", "4", "5", "2", "3", "4", "5", "6", "4", "7"]),
      ("B", &["13", "12", "11", "8", "4", "3", "2", "1", "1", "1"]),
      ("C", &["1", "2", "3", "6", "6", "6", "7", "8", "9"]),
      ("D", &["3", "4", "5", "8", "9", "1", "2", "4", "5"]),
      ("E", &["6", "19", "3", "2", "14", "4", "5", "17", "1"]),
      ("F", &["-10000", "2750", "4250", "3250", "2750"]),
      (
        "G",
        &[
          "2008-01-01",
          "2008-03-01",
          "2008-10-30",
          "2009-02-15",
          "2009-04-01",
        ],
      ),
    ];
    for (col, vals) in cols {
      for (i, v) in vals.iter().enumerate() {
        let a = CellAddr::parse(&format!("{col}{}", i + 1)).unwrap();
        wb.set_cell(0, a, v);
      }
    }
    let at = CellAddr::new(9, 0);
    let mut check = |f: &str, want: &str| {
      wb.set_cell(0, at, f);
      let got = wb.value(0, at).clone();
      match (got.as_number(), want.parse::<f64>()) {
        (Ok(g), Ok(w)) if !matches!(got, Value::Error(_)) => {
          let rel = (g - w).abs() / w.abs().max(1e-300);
          assert!(rel < 5e-6 || (g - w).abs() < 1e-12, "{f} = {g}, want {w}");
        }
        _ => assert_eq!(got.display(), want, "{f}"),
      }
    };
    // Percentiles, ranks, mode.
    check("=PERCENTILE.INC({1,2,3,4},0.3)", "1.9");
    check("=PERCENTILE.EXC(C1:C9,0.25)", "2.5");
    check("=PERCENTILE.EXC(C1:C9,0)", "#NUM!");
    check("=PERCENTILE.EXC(C1:C9,0.01)", "#NUM!");
    check("=QUARTILE.INC({1,2,4,7,8,9,10,12},1)", "3.5");
    check("=QUARTILE.EXC({6,7,15,36,39,40,41,42,43,47,49},1)", "15");
    check("=QUARTILE.EXC({6,7,15,36,39,40,41,42,43,47,49},3)", "43");
    check("=QUARTILE(A1:A10,5)", "#NUM!");
    check("=PERCENTRANK.INC(B1:B10,2)", "0.333");
    check("=PERCENTRANK.INC(B1:B10,4)", "0.555");
    check("=PERCENTRANK.INC(B1:B10,8)", "0.666");
    check("=PERCENTRANK.INC(B1:B10,5)", "0.583");
    check("=PERCENTRANK(B1:B10,14)", "#N/A");
    check("=PERCENTRANK.EXC(C1:C9,7)", "0.7");
    check("=PERCENTRANK.EXC(C1:C9,5.43)", "0.381");
    check("=PERCENTRANK.EXC(C1:C9,5.43,1)", "0.3");
    check("=MODE.SNGL(5.6,4,4,3,2,4)", "4");
    check("=MODE(1,2,3)", "#N/A");
    // Means and moments.
    check("=GEOMEAN(4,5,8,7,11,4,3)", "5.476986969");
    check("=HARMEAN(4,5,8,7,11,4,3)", "5.028375962");
    check("=GEOMEAN(1,-1)", "#NUM!");
    check("=AVEDEV(4,5,6,7,5,4,3)", "1.020408163");
    check("=DEVSQ(4,5,8,7,11,4,3)", "48");
    check("=SKEW(A1:A10)", "0.359543071");
    check("=SKEW.P(A1:A10)", "0.303193339");
    check("=KURT(A1:A10)", "-0.151799637");
    check("=COVARIANCE.P({3,2,4,5,6},{9,7,12,15,17})", "5.2");
    check("=COVARIANCE.S({2,4,8},{5,11,12})", "9.666666667");
    check("=STANDARDIZE(42,40,1.5)", "1.333333333");
    check("=GAMMALN(4)", "1.791759469");
    check("=GAMMA(2.5)", "1.329340388");
    check("=GAMMA(-0.75)", "-4.834146544");
    check("=GAMMA(0)", "#NUM!");
    // Distributions.
    check("=NORM.DIST(42,40,1.5,TRUE)", "0.908788780");
    check("=NORM.DIST(42,40,1.5,FALSE)", "0.109340050");
    check("=NORM.S.DIST(1.333333,TRUE)", "0.908788726");
    check("=NORMSDIST(1.333333)", "0.908788726");
    check("=NORM.INV(0.908789,40,1.5)", "42.00000201");
    check("=NORM.S.INV(0.908789)", "1.333334673");
    check("=NORM.INV(1,0,1)", "#NUM!");
    check("=CONFIDENCE.NORM(0.05,2.5,50)", "0.692951912");
    check("=CONFIDENCE.T(0.05,1,50)", "0.284196855");
    check("=T.DIST(60,1,TRUE)", "0.99469533");
    check("=T.DIST(8,3,FALSE)", "0.00073691");
    check("=T.DIST.2T(1.959999998,60)", "0.054644930");
    check("=T.DIST.RT(1.959999998,60)", "0.027322465");
    check("=TDIST(1.959999998,60,2)", "0.054644930");
    check("=T.INV(0.75,2)", "0.816496581");
    check("=T.INV.2T(0.546449,60)", "0.606533076");
    check("=T.TEST(D1:D9,E1:E9,2,1)", "0.196015785");
    check("=CHISQ.DIST(0.5,1,TRUE)", "0.520499878");
    check("=CHISQ.DIST(2,3,FALSE)", "0.207553749");
    check("=CHISQ.DIST.RT(18.307,10)", "0.050000589");
    check("=CHISQ.INV(0.93,1)", "3.283020287");
    check("=CHISQ.INV(0.6,2)", "1.832581464");
    check("=CHISQ.INV.RT(0.050001,10)", "18.30697346");
    check("=BINOM.DIST(6,10,0.5,FALSE)", "0.205078125");
    check("=BINOM.DIST(6,10,0.5,TRUE)", "0.828125");
    check("=BINOM.INV(6,0.5,0.75)", "4");
    check("=BINOM.DIST(11,10,0.5,FALSE)", "#NUM!");
    check("=POISSON.DIST(2,5,TRUE)", "0.124652019");
    check("=POISSON.DIST(2,5,FALSE)", "0.084224337");
    check("=EXPON.DIST(0.2,10,TRUE)", "0.864664717");
    check("=EXPON.DIST(0.2,10,FALSE)", "1.353352832");
    // Finance.
    check("=IPMT(0.1/12,1,3*12,8000)", "-66.66666667");
    check("=IPMT(0.1,3,3,8000)", "-292.4471299");
    check("=PPMT(0.1/12,1,24,2000)", "-75.62318601");
    check("=PPMT(0.08,10,10,200000)", "-27598.05346");
    check("=IPMT(0.1,4,3,8000)", "#NUM!");
    check("=CUMIPMT(0.09/12,360,125000,13,24,0)", "-11135.23213");
    check("=CUMIPMT(0.09/12,360,125000,1,1,0)", "-937.5");
    check("=CUMPRINC(0.09/12,360,125000,13,24,0)", "-934.1071234");
    check("=CUMPRINC(0.09/12,360,125000,1,1,0)", "-68.27827118");
    check("=SLN(30000,7500,10)", "2250");
    check("=SYD(30000,7500,10,1)", "4090.909091");
    check("=SYD(30000,7500,10,10)", "409.0909091");
    check("=DB(1000000,100000,6,1,7)", "186083.3333");
    check("=DB(1000000,100000,6,2,7)", "259639.4167");
    check("=DB(1000000,100000,6,7,7)", "15845.0984");
    check("=DDB(2400,300,10*365,1)", "1.315068493");
    check("=DDB(2400,300,10*12,1,2)", "40");
    check("=DDB(2400,300,10,1,2)", "480");
    check("=DDB(2400,300,10,2,1.5)", "306");
    check("=DDB(2400,300,10,10)", "22.1225472");
    check("=XIRR(F1:F5,G1:G5)", "0.373362535");
    check(
      "=MIRR({-120000,39000,30000,21000,37000,46000},0.1,0.12)",
      "0.126094",
    );
    check(
      "=MIRR({-120000,39000,30000,21000},0.1,0.12)",
      "-0.048044655",
    );
    check("=EFFECT(0.0525,4)", "0.053542667");
    check("=NOMINAL(0.053543,4)", "0.052500319");
    check("=RRI(96,10000,11000)", "0.000993307");
    check("=PDURATION(0.025,2000,2200)", "3.859866163");
    check("=FVSCHEDULE(1,{0.09,0.11,0.1})", "1.33089");
  }

  #[test]
  fn subtotal_skips_hidden_rows_and_subtotals() {
    let mut wb = Workbook::new();
    for (i, v) in ["1", "2", "4", "8"].iter().enumerate() {
      wb.set_cell(0, CellAddr::new(0, i as u32), v);
    }
    wb.set_cell(0, CellAddr::new(0, 4), "=SUBTOTAL(9,A1:A4)");
    wb.set_cell(0, CellAddr::new(0, 5), "16");
    let show = |wb: &mut Workbook, f: &str| {
      wb.set_cell(0, CellAddr::new(2, 0), f);
      wb.value(0, CellAddr::new(2, 0)).display()
    };
    assert_eq!(
      show(&mut wb, "=SUBTOTAL(9,A1:A6)"),
      "31",
      "A5 is a subtotal: skipped"
    );
    assert_eq!(show(&mut wb, "=SUM(A1:A6)"), "46");
    // Hidden by hand: only 101..111 leave the row out.
    wb.sheets[0].hidden_rows.insert(1);
    wb.rebuild();
    assert_eq!(show(&mut wb, "=SUBTOTAL(9,A1:A4)"), "15");
    assert_eq!(show(&mut wb, "=SUBTOTAL(109,A1:A4)"), "13");
    // A collapsed group counts as hidden.
    wb.sheets[0].hidden_rows.clear();
    wb.sheets[0].row_groups.push(Group {
      lo: 2,
      hi: 3,
      collapsed: true,
    });
    wb.rebuild();
    assert_eq!(show(&mut wb, "=SUBTOTAL(109,A1:A4)"), "3");
    assert_eq!(show(&mut wb, "=SUBTOTAL(102,A1:A4)"), "2");
    assert_eq!(show(&mut wb, "=SUBTOTAL(1,A1:A4)"), "3.75");
    assert_eq!(show(&mut wb, "=SUBTOTAL(12,A1:A4)"), "#VALUE!");
    assert_eq!(show(&mut wb, "=SUBTOTAL(9)"), "#VALUE!");
  }

  #[test]
  fn dynamic_arrays_spill() {
    let mut wb = book(&[("A1", "1"), ("A2", "2"), ("A3", "3")]);
    let v = |wb: &Workbook, a: &str| val(wb, a);
    let col = |wb: &Workbook, c: &str, n: u32| -> Vec<String> {
      (1..=n).map(|r| val(wb, &format!("{c}{r}"))).collect()
    };
    // A range expression spills down from its cell.
    wb.set_cell(0, a("C1"), "=A1:A3*10");
    assert_eq!(col(&wb, "C", 4), ["10", "20", "30", ""]);
    assert!(wb.is_spilled(0, a("C2")));
    assert_eq!(wb.raw(0, a("C2")), "", "spilled cells have no content");
    // Formulas reading spilled cells and the whole area (C1#) follow changes.
    wb.set_cell(0, a("E1"), "=SUM(C1#)");
    wb.set_cell(0, a("F1"), "=C3+1");
    assert_eq!((v(&wb, "E1"), v(&wb, "F1")), ("60".into(), "31".into()));
    wb.set_cell(0, a("A3"), "5");
    assert_eq!((v(&wb, "E1"), v(&wb, "F1")), ("80".into(), "51".into()));
    // Content in the way blocks it (#SPILL!); clearing it lets it spill again.
    wb.set_cell(0, a("C2"), "x");
    assert_eq!(col(&wb, "C", 3), ["#SPILL!", "x", ""]);
    assert_eq!(v(&wb, "F1"), "1", "C3 is empty now");
    wb.set_cell(0, a("C2"), "");
    assert_eq!(col(&wb, "C", 3), ["10", "20", "50"]);
    assert_eq!(v(&wb, "F1"), "51");
    // Another array in the way.
    wb.set_cell(0, a("D1"), "=SEQUENCE(1,1)");
    wb.set_cell(0, a("B2"), "=SEQUENCE(1,3)");
    assert_eq!(v(&wb, "B2"), "#SPILL!", "C2 holds a spilled value");
    wb.set_cell(0, a("B2"), "");
    // Replacing an array formula gives its cells back.
    wb.set_cell(0, a("C1"), "7");
    assert_eq!(col(&wb, "C", 3), ["7", "", ""]);
    assert_eq!(v(&wb, "E1"), "7");
    // An array constant, rows and columns.
    wb.set_cell(0, a("H1"), "={1,2;3,4}");
    assert_eq!(
      [v(&wb, "H1"), v(&wb, "I1"), v(&wb, "H2"), v(&wb, "I2")],
      ["1", "2", "3", "4"]
    );
    // Rebuilding (load) recomputes spills.
    wb.rebuild();
    assert_eq!(v(&wb, "I2"), "4");
    // Spilled cells are shown like their formula's result (inferred kinds).
    wb.set_cell(0, a("K1"), "=DATE(2026,1,2)");
    wb.set_cell(0, a("K2"), "=DATE(2026,1,1)");
    wb.set_cell(0, a("L1"), "=SORT(K1:K2)");
    assert_eq!(
      wb.effective_format(0, a("L2")).number,
      Some(NumberKind::Date)
    );
    assert_eq!(wb.spill_anchor(0, a("L2")), Some(a("L1")));
  }

  #[test]
  fn array_functions_let_and_lambda() {
    let wb = book(&[
      ("A1", "pear"),
      ("A2", "apple"),
      ("A3", "Pear"),
      ("A4", "fig"),
      ("B1", "3"),
      ("B2", "1"),
      ("B3", "2"),
      ("B4", "5"),
    ]);
    // The cells an array formula in Z1 fills (row-major), as text.
    let spill = |f: &str| -> Vec<String> {
      let mut w = Workbook::from_sheets(vec![wb.sheet_data(0)]);
      w.set_cell(0, a("Z1"), f);
      let (rows, cols) = w.spill_area(w.sheets[0].id, a("Z1")).unwrap_or((1, 1));
      let mut out = Vec::new();
      for r in 0..rows {
        for c in 0..cols {
          out.push(w.value(0, CellAddr::new(25 + c, r)).display());
        }
      }
      out
    };
    for (f, want) in [
      (
        "=SEQUENCE(2,3,10,5)",
        vec!["10", "15", "20", "25", "30", "35"],
      ),
      ("=TRANSPOSE(B1:B3)", vec!["3", "1", "2"]),
      ("=UNIQUE(A1:A4)", vec!["pear", "apple", "fig"]),
      ("=UNIQUE(A1:A4,,TRUE)", vec!["apple", "fig"]),
      ("=SORT(B1:B4)", vec!["1", "2", "3", "5"]),
      ("=SORT(B1:B4,1,-1)", vec!["5", "3", "2", "1"]),
      (
        "=SORT(A1:B4,2)",
        vec!["apple", "1", "Pear", "2", "pear", "3", "fig", "5"],
      ),
      (
        "=SORTBY(A1:A4,B1:B4,-1)",
        vec!["fig", "pear", "Pear", "apple"],
      ),
      ("=FILTER(A1:A4,B1:B4>2)", vec!["pear", "fig"]),
      ("=FILTER(A1:A4,B1:B4>9,\"none\")", vec!["none"]),
      ("=FILTER(A1:A4,B1:B4>9)", vec!["#CALC!"]),
      ("=VSTACK({1,2},{3})", vec!["1", "2", "3", "#N/A"]),
      ("=HSTACK(B1:B2,{7;8})", vec!["3", "7", "1", "8"]),
      ("=TAKE(B1:B4,2)", vec!["3", "1"]),
      ("=TAKE(B1:B4,-1)", vec!["5"]),
      ("=DROP(B1:B4,3)", vec!["5"]),
      ("=CHOOSEROWS(A1:B4,-1,1)", vec!["fig", "5", "pear", "3"]),
      ("=CHOOSECOLS(A1:B2,2)", vec!["3", "1"]),
      ("=TOROW({1,2;3,4})", vec!["1", "2", "3", "4"]),
      // Single-value functions on arrays.
      ("=ROUND({1.25,2.75},1)", vec!["1.3", "2.8"]),
      (
        "=IF(B1:B4>2,\"big\",\"small\")",
        vec!["big", "small", "small", "big"],
      ),
      ("=LEN(A1:A2)", vec!["4", "5"]),
      ("=UPPER(UNIQUE(A1:A4))", vec!["PEAR", "APPLE", "FIG"]),
      ("={1;2}*{10,20}", vec!["10", "20", "20", "40"]),
      // Aggregates take arrays.
      ("=SUM(B1:B4*2)", vec!["22"]),
      ("=SUM(FILTER(B1:B4,B1:B4>1))", vec!["10"]),
      ("=ROWS(UNIQUE(A1:A4))", vec!["3"]),
      // LET
      ("=LET(x,2,y,x*3,x+y)", vec!["8"]),
      ("=LET(r,B1:B4,SUM(r))", vec!["11"]),
      ("=LET(r,B1:B2,r*2)", vec!["6", "2"]),
      ("=LET(x,1)", vec!["#VALUE!"]),
      // LAMBDA
      ("=LAMBDA(x,x*2)(5)", vec!["10"]),
      ("=LET(f,LAMBDA(a,b,a+b),f(2,3))", vec!["5"]),
      ("=LET(k,10,f,LAMBDA(x,x*k),f(2))", vec!["20"]),
      ("=LAMBDA(x,x)", vec!["#CALC!"]),
      ("=LAMBDA(x,x)(1,2)", vec!["#VALUE!"]),
      ("=MAP(B1:B3,LAMBDA(v,v*v))", vec!["9", "1", "4"]),
      ("=REDUCE(0,B1:B4,LAMBDA(acc,v,acc+v))", vec!["11"]),
      (
        "=SCAN(0,B1:B4,LAMBDA(acc,v,acc+v))",
        vec!["3", "4", "6", "11"],
      ),
      ("=BYROW({1,2;3,4},LAMBDA(r,SUM(r)))", vec!["3", "7"]),
      ("=BYCOL({1,2;3,4},LAMBDA(c,MAX(c)))", vec!["3", "4"]),
      (
        "=MAKEARRAY(2,2,LAMBDA(r,c,r*10+c))",
        vec!["11", "12", "21", "22"],
      ),
    ] {
      assert_eq!(spill(f), want, "{f}");
    }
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
      ("=OFFSET(B1,0,0,2,1)", "1"),
      ("=1+OFFSET(B1,0,0,2,1)", "2"),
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
      // A range as the result spills (Z1 shows the first value).
      ("=A1:A3", "1"),
      ("=A1:A3+0", "1"),
      ("=-(A1:A3)", "-1"),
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
