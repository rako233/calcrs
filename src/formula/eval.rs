//! Expression evaluation: single values (`eval`), arrays (`eval_array`, dynamic arrays that
//! spill), arguments of range-taking functions (`eval_arg`, `grid`), references
//! (`reference`), and LET/LAMBDA scopes (see CLAUDE.md "Dynamic arrays", "LET and LAMBDA").

use std::cmp::Ordering;
use std::rc::Rc;

use super::functions;
use super::parser::{BinOp, CellRef, Expr, UnOp};
use crate::address::{CellAddr, MAX_COLS, MAX_ROWS};
use crate::value::{ErrorKind, Value, compare};
use crate::workbook::SheetId;

/// What the evaluator needs from the workbook.
pub trait Lookup {
  fn sheet_by_name(&self, name: &str) -> Option<SheetId>;
  fn value(&self, sheet: SheetId, addr: CellAddr) -> Value;
  /// A named range: its sheet and corners; `None` for an unknown name, `Some(None)` when
  /// its sheet was deleted (`#REF!`).
  fn name(&self, _name: &str) -> Option<Option<(SheetId, CellAddr, CellAddr)>> {
    None
  }
  /// The size (rows, columns) of the array a formula cell spills, if it spills.
  fn spill_area(&self, _sheet: SheetId, _anchor: CellAddr) -> Option<(u32, u32)> {
    None
  }
  /// The cells of a table reference (`spec` inside the brackets; `row` for `@`): `None` for
  /// an unknown table, `Some(None)` for an unknown column or part.
  fn table_ref(
    &self,
    _table: &str,
    _spec: &str,
    _row: u32,
  ) -> Option<Option<(SheetId, CellAddr, CellAddr)>> {
    None
  }
  /// Whether a row is hidden (by hand, grouped or filtered) / filtered out (for SUBTOTAL).
  fn row_hidden(&self, _sheet: SheetId, _row: u32) -> bool {
    false
  }
  fn row_filtered(&self, _sheet: SheetId, _row: u32) -> bool {
    false
  }
  /// The last used column and row of a sheet; `None` when it is empty.
  fn last_used(&self, sheet: SheetId) -> Option<CellAddr>;
  /// Whether the cell's formula uses `SUBTOTAL` (`SUBTOTAL` skips such cells).
  fn is_subtotal(&self, _sheet: SheetId, _addr: CellAddr) -> bool {
    false
  }
}

/// A function argument: a single value, or the values of a reference/range. Functions like SUM
/// treat values from references differently than direct values (text in a range is ignored).
pub enum Arg {
  Scalar(Value),
  Refs(Vec<Value>),
}

/// A rectangle of values (row-major): range contents and array results.
#[derive(Debug, Clone, PartialEq)]
pub struct Grid {
  pub rows: usize,
  pub cols: usize,
  pub values: Vec<Value>,
}

impl Grid {
  pub fn scalar(v: Value) -> Self {
    Self {
      rows: 1,
      cols: 1,
      values: vec![v],
    }
  }

  pub fn error(e: ErrorKind) -> Self {
    Self::scalar(Value::Error(e))
  }

  pub fn is_scalar(&self) -> bool {
    self.rows == 1 && self.cols == 1
  }

  /// The top-left value (`Empty` for an empty grid).
  pub fn first(&self) -> Value {
    self.values.first().cloned().unwrap_or_default()
  }

  pub fn get(&self, row: usize, col: usize) -> &Value {
    &self.values[row * self.cols + col]
  }

  /// The value at (row, col) when broadcast to a bigger shape: a single value everywhere, a
  /// single row down, a single column across; `#N/A` outside.
  pub fn at_b(&self, row: usize, col: usize) -> Value {
    let r = if self.rows == 1 { 0 } else { row };
    let c = if self.cols == 1 { 0 } else { col };
    if r < self.rows && c < self.cols {
      self.get(r, c).clone()
    } else {
      Value::Error(ErrorKind::NA)
    }
  }

  /// A single row or column as a list; `None` for a 2-D rectangle.
  pub fn vector(&self) -> Option<&[Value]> {
    (self.rows == 1 || self.cols == 1).then_some(&self.values[..])
  }

  pub fn map(&self, f: impl Fn(&Value) -> Value) -> Grid {
    Grid {
      rows: self.rows,
      cols: self.cols,
      values: self.values.iter().map(f).collect(),
    }
  }
}

/// The shape of several grids broadcast together.
fn cells_in(lo: CellAddr, hi: CellAddr) -> u64 {
  (u64::from(hi.row - lo.row) + 1) * (u64::from(hi.col - lo.col) + 1)
}

/// `broadcast_shape`, or `None` when the result has more than `MAX_CELLS`.
fn checked_shape(grids: &[&Grid]) -> Option<(usize, usize)> {
  let (rows, cols) = broadcast_shape(grids);
  (rows.checked_mul(cols)? <= MAX_CELLS).then_some((rows, cols))
}

pub fn broadcast_shape(grids: &[&Grid]) -> (usize, usize) {
  let rows = grids.iter().map(|g| g.rows).max().unwrap_or(1);
  let cols = grids.iter().map(|g| g.cols).max().unwrap_or(1);
  (rows, cols)
}

/// A value bound to a name by LET or a LAMBDA parameter.
#[derive(Clone)]
pub enum Bound {
  Val(Rc<Grid>),
  Ref(SheetId, CellAddr, CellAddr),
  Lambda(Rc<Lambda>),
}

/// A LAMBDA: parameter names, body, and the names it saw where it was made.
pub struct Lambda {
  pub params: Vec<String>,
  pub body: Expr,
  /// Visible bindings at creation, innermost first.
  pub captured: Vec<(String, Bound)>,
  /// Levels a call adds to the evaluation (see `MAX_DEPTH`).
  depth: usize,
}

/// A chain of LET/LAMBDA bindings (innermost first).
pub struct Scope<'a> {
  pub name: String,
  pub value: Bound,
  pub parent: Option<&'a Scope<'a>>,
}

/// Functions that return a reference (usable as ranges, see `Ctx::reference`).
pub const REF_FUNCTIONS: &[&str] = &["OFFSET", "INDIRECT", "CHOOSE"];

/// Functions that give arrays (computed by `Ctx::call_array`).
pub const ARRAY_FUNCTIONS: &[&str] = &[
  "TREND",
  "GROWTH",
  "MODF",
  "FREXP",
  "XLOOKUP",
  "TEXTSPLIT",
  "TEXTBEFORE",
  "TEXTAFTER",
  "REGEXEXTRACT",
  "SEQUENCE",
  "TRANSPOSE",
  "UNIQUE",
  "SORT",
  "SORTBY",
  "FILTER",
  "VSTACK",
  "HSTACK",
  "TAKE",
  "DROP",
  "CHOOSECOLS",
  "CHOOSEROWS",
  "TOCOL",
  "TOROW",
  "MAP",
  "REDUCE",
  "SCAN",
  "BYROW",
  "BYCOL",
  "MAKEARRAY",
];

/// The most cells of a range or array held at once (larger ones are `#NUM!`).
pub const MAX_CELLS: usize = 1 << 25;

/// How deep LAMBDA calls may nest, in levels of the expression trees being evaluated
/// (`Lambda::depth` added up over the active calls); beyond it the result is `#NUM!`.
pub const MAX_DEPTH: usize = 10_000;

/// The most LAMBDA calls made by one outermost call (a LAMBDA calling itself twice would
/// otherwise run forever within `MAX_DEPTH`).
const MAX_CALLS: usize = 5_000_000;

/// The active LAMBDA calls of this thread.
#[derive(Clone, Copy, Default)]
struct Calls {
  depth: usize,
  count: usize,
  /// A limit was reached: every further call fails until the outermost one has returned.
  failed: bool,
}

thread_local! {
  static CALLS: std::cell::Cell<Calls> = const {
    std::cell::Cell::new(Calls { depth: 0, count: 0, failed: false })
  };
}

/// One active LAMBDA call; leaving it (drop) frees its levels.
struct ActiveCall(usize);

impl ActiveCall {
  /// `None` when a limit is reached.
  fn enter(levels: usize) -> Option<Self> {
    let mut c = CALLS.get();
    c.count += 1;
    c.failed |= c.depth + levels > MAX_DEPTH || c.count > MAX_CALLS;
    if !c.failed {
      c.depth += levels;
    }
    // A refused outermost call leaves nothing behind.
    CALLS.set(if c.depth == 0 { Calls::default() } else { c });
    // Not `then_some`: it would build (and drop) the guard in either case.
    (!c.failed).then(|| Self(levels))
  }
}

impl Drop for ActiveCall {
  fn drop(&mut self) {
    let mut c = CALLS.get();
    c.depth -= self.0;
    CALLS.set(if c.depth == 0 { Calls::default() } else { c });
  }
}

/// The number of levels of an expression tree.
fn depth_of(e: &Expr) -> usize {
  let most = |es: &[Expr]| es.iter().map(depth_of).max().unwrap_or(0);
  1 + match e {
    Expr::Unary(_, x) | Expr::Percent(x) => depth_of(x),
    Expr::Binary(_, a, b) => depth_of(a).max(depth_of(b)),
    // Every LET name is a level of its own.
    Expr::Call(_, args) => most(args) + args.len(),
    Expr::Invoke(f, args) => depth_of(f).max(most(args)) + args.len(),
    Expr::Array(rows) => rows.iter().map(|r| most(r)).max().unwrap_or(0),
    _ => 0,
  }
}

/// A single value from an array result: `#VALUE!` for more than one cell (no implicit
/// intersection).
fn scalar_of(g: &Grid) -> Value {
  if g.is_scalar() {
    g.first()
  } else {
    Value::Error(ErrorKind::Value)
  }
}

pub struct Ctx<'a> {
  pub book: &'a dyn Lookup,
  /// The sheet the formula lives on; references without sheet name point here.
  pub sheet: SheetId,
  /// The cell being computed (`ROW()`, `COLUMN()`).
  pub cell: CellAddr,
  /// Added to the relative parts of references: a conditional format rule's formula is
  /// written for the top-left cell of its range and evaluated for every cell of it.
  pub offset: (i64, i64),
  /// LET/LAMBDA names in scope.
  pub vars: Option<&'a Scope<'a>>,
}

impl Ctx<'_> {
  /// The cell a reference points to (relative parts moved by `offset`); `None` off the sheet.
  pub fn at(&self, r: &CellRef) -> Option<CellAddr> {
    let (dc, dr) = self.offset;
    let col = if r.col_abs {
      r.addr.col as i64
    } else {
      r.addr.col as i64 + dc
    };
    let row = if r.row_abs {
      r.addr.row as i64
    } else {
      r.addr.row as i64 + dr
    };
    let a = CellAddr::new(u32::try_from(col).ok()?, u32::try_from(row).ok()?);
    a.has_room(1, 1).then_some(a)
  }

  // ---- scopes

  /// The binding of a LET/LAMBDA name (case-insensitive), innermost first.
  pub fn var(&self, name: &str) -> Option<&Bound> {
    let mut s = self.vars;
    while let Some(scope) = s {
      if scope.name.eq_ignore_ascii_case(name) {
        return Some(&scope.value);
      }
      s = scope.parent;
    }
    None
  }

  fn with_scope<'b>(&'b self, scope: &'b Scope<'b>) -> Ctx<'b> {
    Ctx {
      book: self.book,
      sheet: self.sheet,
      cell: self.cell,
      offset: self.offset,
      vars: Some(scope),
    }
  }

  /// Run `f` with the bindings added in order (the last is the innermost).
  fn with_bindings<R>(
    &self,
    mut binds: std::vec::IntoIter<(String, Bound)>,
    f: &mut dyn FnMut(&Ctx) -> R,
  ) -> R {
    match binds.next() {
      None => f(self),
      Some((name, value)) => {
        let scope = Scope {
          name,
          value,
          parent: self.vars,
        };
        self.with_scope(&scope).with_bindings(binds, f)
      }
    }
  }

  /// `LET(name1, value1, ..., calculation)`: each value is computed with the names before
  /// it in scope; `f` evaluates the calculation.
  fn let_in<R>(&self, args: &[Expr], f: &mut dyn FnMut(&Ctx, &Expr) -> R) -> Result<R, ErrorKind> {
    if args.len() < 3 || args.len().is_multiple_of(2) {
      return Err(ErrorKind::Value);
    }
    self.let_step(args, f)
  }

  fn let_step<R>(
    &self,
    args: &[Expr],
    f: &mut dyn FnMut(&Ctx, &Expr) -> R,
  ) -> Result<R, ErrorKind> {
    if args.len() == 1 {
      return Ok(f(self, &args[0]));
    }
    let Expr::Name(name) = &args[0] else {
      return Err(ErrorKind::Value);
    };
    let scope = Scope {
      name: name.clone(),
      value: self.bind(&args[1]),
      parent: self.vars,
    };
    self.with_scope(&scope).let_step(&args[2..], f)
  }

  /// What a name gets bound to: a LAMBDA, another name's binding, a reference (kept as one,
  /// so `SUM(r)` sees a range), or an array/value.
  fn bind(&self, e: &Expr) -> Bound {
    if let Expr::Call(n, args) = e
      && n == "LAMBDA"
    {
      return match self.make_lambda(args) {
        Ok(l) => Bound::Lambda(Rc::new(l)),
        Err(k) => Bound::Val(Rc::new(Grid::error(k))),
      };
    }
    if let Expr::Name(n) = e
      && let Some(b) = self.var(n)
    {
      return b.clone();
    }
    match self.reference(e) {
      Some(Ok((id, lo, hi))) => Bound::Ref(id, lo, hi),
      Some(Err(k)) => Bound::Val(Rc::new(Grid::error(k))),
      None => Bound::Val(Rc::new(self.eval_array(e))),
    }
  }

  /// `LAMBDA(param1, ..., body)`: parameters must be distinct names.
  fn make_lambda(&self, args: &[Expr]) -> Result<Lambda, ErrorKind> {
    let (body, params) = args.split_last().ok_or(ErrorKind::Value)?;
    let mut names: Vec<String> = Vec::new();
    for p in params {
      match p {
        Expr::Name(n) if !names.iter().any(|m| m.eq_ignore_ascii_case(n)) => names.push(n.clone()),
        _ => return Err(ErrorKind::Value),
      }
    }
    let mut captured = Vec::new();
    let mut s = self.vars;
    while let Some(scope) = s {
      captured.push((scope.name.clone(), scope.value.clone()));
      s = scope.parent;
    }
    Ok(Lambda {
      depth: depth_of(body) + names.len() + captured.len() + 1,
      params: names,
      body: body.clone(),
      captured,
    })
  }

  /// A LAMBDA bound to this (function) name.
  fn lambda_named(&self, name: &str) -> Option<Rc<Lambda>> {
    match self.var(name)? {
      Bound::Lambda(l) => Some(l.clone()),
      _ => None,
    }
  }

  /// The LAMBDA an expression gives (an inline `LAMBDA(...)` or a name bound to one).
  fn lambda_of(&self, e: &Expr) -> Result<Rc<Lambda>, ErrorKind> {
    match e {
      Expr::Call(n, args) if n == "LAMBDA" => Ok(Rc::new(self.make_lambda(args)?)),
      Expr::Name(n) => self.lambda_named(n).ok_or(ErrorKind::Value),
      _ => Err(ErrorKind::Value),
    }
  }

  /// Call a LAMBDA with argument expressions (bound like LET values).
  fn invoke(&self, l: &Lambda, args: &[Expr]) -> Grid {
    if args.len() != l.params.len() {
      return Grid::error(ErrorKind::Value);
    }
    let values = args.iter().map(|a| self.bind(a)).collect();
    self.call_lambda(l, values)
  }

  /// Evaluate a LAMBDA's body with its captured names and the parameters bound (not the
  /// caller's names: scoping is lexical).
  fn call_lambda(&self, l: &Lambda, values: Vec<Bound>) -> Grid {
    if values.len() != l.params.len() {
      return Grid::error(ErrorKind::Value);
    }
    let Some(_active) = ActiveCall::enter(l.depth) else {
      return Grid::error(ErrorKind::Num);
    };
    let mut binds: Vec<(String, Bound)> = l.captured.iter().rev().cloned().collect();
    binds.extend(l.params.iter().cloned().zip(values));
    let base = Ctx {
      book: self.book,
      sheet: self.sheet,
      cell: self.cell,
      offset: self.offset,
      vars: None,
    };
    base.with_bindings(binds.into_iter(), &mut |c| c.eval_array(&l.body))
  }

  // ---- values

  pub fn eval(&self, e: &Expr) -> Value {
    match e {
      Expr::Number(n) => Value::number(*n),
      Expr::Text(s) => Value::Text(s.clone()),
      Expr::Bool(b) => Value::Bool(*b),
      Expr::Lit(v) => v.clone(),
      // A LET name; a named cell gives its value; a named range where a single value is
      // expected is `#VALUE!`; an unknown name `#NAME?`.
      Expr::Name(n) => {
        if let Some(b) = self.var(n) {
          return match b {
            Bound::Val(g) => scalar_of(g),
            Bound::Ref(id, lo, hi) if lo == hi => self.book.value(*id, *lo),
            Bound::Ref(..) => Value::Error(ErrorKind::Value),
            Bound::Lambda(_) => Value::Error(ErrorKind::Calc),
          };
        }
        match self.book.name(n) {
          Some(Some((id, lo, hi))) if lo == hi => self.book.value(id, lo),
          Some(Some(_)) => Value::Error(ErrorKind::Value),
          Some(None) => Value::Error(ErrorKind::Ref),
          None => Value::Error(ErrorKind::Name),
        }
      }
      Expr::RefError => Value::Error(ErrorKind::Ref),
      Expr::Ref { sheet, cell } => match (self.resolve(sheet), self.at(cell)) {
        (Some(id), Some(a)) => self.book.value(id, a),
        _ => Value::Error(ErrorKind::Ref),
      },
      // A range where a single value is expected.
      Expr::Range { .. } => Value::Error(ErrorKind::Value),
      Expr::Array(_) | Expr::SpillRef { .. } | Expr::Invoke(..) | Expr::Structured { .. } => {
        scalar_of(&self.eval_array(e))
      }
      Expr::Unary(..) | Expr::Percent(_) | Expr::Binary(..) if self.could_be_array(e) => {
        scalar_of(&self.eval_array(e))
      }
      Expr::Unary(op, x) => unary(*op, &self.eval(x)),
      Expr::Percent(x) => percent(&self.eval(x)),
      Expr::Binary(op, a, b) => binary_values(*op, &self.eval(a), &self.eval(b)),
      Expr::Call(name, args) => {
        if let Some(l) = self.lambda_named(name) {
          return scalar_of(&self.invoke(&l, args));
        }
        match name.as_str() {
          "LET" => self
            .let_in(args, &mut |c, b| c.eval(b))
            .unwrap_or_else(Value::Error),
          "LAMBDA" => Value::Error(ErrorKind::Calc),
          n if ARRAY_FUNCTIONS.contains(&n) => scalar_of(&self.call_array(n, args)),
          _ => functions::call(self, name, args),
        }
      }
    }
  }

  /// Whether an expression may give more than one value (it reads ranges, makes arrays,
  /// calls array functions, LET or a LAMBDA). Single-value expressions skip `eval_array`.
  pub fn could_be_array(&self, e: &Expr) -> bool {
    match e {
      Expr::Range { .. }
      | Expr::SpillRef { .. }
      | Expr::Array(_)
      | Expr::Invoke(..)
      | Expr::Structured { .. } => true,
      Expr::Name(_) => true,
      Expr::Unary(_, x) | Expr::Percent(x) => self.could_be_array(x),
      Expr::Binary(_, a, b) => self.could_be_array(a) || self.could_be_array(b),
      Expr::Call(name, args) => {
        ARRAY_FUNCTIONS.contains(&name.as_str())
          || REF_FUNCTIONS.contains(&name.as_str())
          || name == "LET"
          || self.lambda_named(name).is_some()
          || (functions::liftable(name) && args.iter().any(|a| self.could_be_array(a)))
      }
      _ => false,
    }
  }

  /// The value(s) of an expression as an array: ranges keep their shape, operators work
  /// element by element (broadcasting single values, rows and columns), single-value
  /// functions are applied to each element of array arguments, array functions give their
  /// result. A top-level array result spills.
  pub fn eval_array(&self, e: &Expr) -> Grid {
    match e {
      Expr::Range { .. } | Expr::SpillRef { .. } | Expr::Structured { .. } => {
        match self.reference(e) {
          Some(Ok((id, lo, hi))) => self.grid_of(id, lo, hi),
          Some(Err(k)) => Grid::error(k),
          None => Grid::error(ErrorKind::Ref),
        }
      }
      Expr::Name(n) => {
        if let Some(b) = self.var(n) {
          return match b {
            Bound::Val(g) => (**g).clone(),
            Bound::Ref(id, lo, hi) => self.grid_of(*id, *lo, *hi),
            Bound::Lambda(_) => Grid::error(ErrorKind::Calc),
          };
        }
        match self.reference(e) {
          Some(Ok((id, lo, hi))) => self.grid_of(id, lo, hi),
          Some(Err(k)) => Grid::error(k),
          None => Grid::error(ErrorKind::Name),
        }
      }
      Expr::Array(rows) => Grid {
        rows: rows.len(),
        cols: rows.first().map_or(0, Vec::len),
        values: rows.iter().flatten().map(|x| self.eval(x)).collect(),
      },
      Expr::Unary(op, x) => self.eval_array(x).map(|v| unary(*op, v)),
      Expr::Percent(x) => self.eval_array(x).map(percent),
      Expr::Binary(op, a, b) => {
        let (ga, gb) = (self.eval_array(a), self.eval_array(b));
        if ga.is_scalar() && gb.is_scalar() {
          return Grid::scalar(binary_values(*op, &ga.first(), &gb.first()));
        }
        let Some((rows, cols)) = checked_shape(&[&ga, &gb]) else {
          return Grid::error(ErrorKind::Num);
        };
        let mut values = Vec::with_capacity(rows * cols);
        for r in 0..rows {
          for c in 0..cols {
            values.push(binary_values(*op, &ga.at_b(r, c), &gb.at_b(r, c)));
          }
        }
        Grid { rows, cols, values }
      }
      Expr::Invoke(f, args) => match self.lambda_of(f) {
        Ok(l) => self.invoke(&l, args),
        Err(k) => Grid::error(k),
      },
      Expr::Call(name, args) => {
        if let Some(l) = self.lambda_named(name) {
          return self.invoke(&l, args);
        }
        let n = name.as_str();
        if n == "LET" {
          return self
            .let_in(args, &mut |c, b| c.eval_array(b))
            .unwrap_or_else(Grid::error);
        }
        if n == "LAMBDA" {
          return Grid::error(ErrorKind::Calc);
        }
        if REF_FUNCTIONS.contains(&n)
          && let Some(r) = self.reference(e)
        {
          return match r {
            Ok((id, lo, hi)) => self.grid_of(id, lo, hi),
            Err(k) => Grid::error(k),
          };
        }
        if ARRAY_FUNCTIONS.contains(&n) {
          return self.call_array(n, args);
        }
        // A single condition: only the chosen branch is evaluated (a recursive LAMBDA ends
        // here), and its array is the result.
        if n == "IF" && (2..=3).contains(&args.len()) {
          let cond = self.eval_array(&args[0]);
          if cond.is_scalar() {
            return match (cond.first().as_bool(), args.get(2)) {
              (Ok(true), _) => self.eval_array(&args[1]),
              (Ok(false), Some(other)) => self.eval_array(other),
              (Ok(false), None) => Grid::scalar(Value::Bool(false)),
              (Err(k), _) => Grid::error(k),
            };
          }
        }
        if functions::liftable(n) {
          return self.lift(n, args, e);
        }
        Grid::scalar(self.eval(e))
      }
      _ => Grid::scalar(self.eval(e)),
    }
  }

  /// A single-value function applied to each element of its array arguments (`ROUND`,
  /// `IF`, `LEN`, ...); arguments that are no arrays are evaluated for each element (so
  /// `IF` still evaluates only the chosen branch).
  fn lift(&self, name: &str, args: &[Expr], whole: &Expr) -> Grid {
    let grids: Vec<Option<Grid>> = args
      .iter()
      .map(|a| self.could_be_array(a).then(|| self.eval_array(a)))
      .collect();
    let multi: Vec<&Grid> = grids.iter().flatten().filter(|g| !g.is_scalar()).collect();
    if grids.iter().all(Option::is_none) {
      return Grid::scalar(self.eval(whole));
    }
    // Without a larger array this is one call with the values found: evaluating the arguments
    // again would double the work at every level of nesting.
    let shape = if multi.is_empty() {
      Some((1, 1))
    } else {
      checked_shape(&multi)
    };
    let Some((rows, cols)) = shape else {
      return Grid::error(ErrorKind::Num);
    };
    let mut values = Vec::with_capacity(rows * cols);
    for r in 0..rows {
      for c in 0..cols {
        let call: Vec<Expr> = args
          .iter()
          .zip(&grids)
          .map(|(a, g)| match g {
            Some(g) => Expr::Lit(g.at_b(r, c)),
            None => a.clone(),
          })
          .collect();
        values.push(functions::call(self, name, &call));
      }
    }
    Grid { rows, cols, values }
  }

  /// An array function (`ARRAY_FUNCTIONS`): wrong argument counts are `#VALUE!`.
  pub fn call_array(&self, name: &str, args: &[Expr]) -> Grid {
    if !functions::arity_ok(name, args.len()) {
      return Grid::error(ErrorKind::Value);
    }
    match name {
      "MAP" | "REDUCE" | "SCAN" | "BYROW" | "BYCOL" | "MAKEARRAY" => self.lambda_helper(name, args),
      _ => super::arrays::call(self, name, args),
    }
  }

  /// The LAMBDA helpers: their last argument is a LAMBDA.
  fn lambda_helper(&self, name: &str, args: &[Expr]) -> Grid {
    let (last, rest) = args.split_last().expect("arity checked");
    let l = match self.lambda_of(last) {
      Ok(l) => l,
      Err(k) => return Grid::error(k),
    };
    let val = |v: Value| Bound::Val(Rc::new(Grid::scalar(v)));
    match name {
      // MAP(array1, ..., lambda): the LAMBDA on each element (one parameter per array).
      "MAP" => {
        let grids: Vec<Grid> = rest.iter().map(|a| self.eval_array(a)).collect();
        let refs: Vec<&Grid> = grids.iter().collect();
        let Some((rows, cols)) = checked_shape(&refs) else {
          return Grid::error(ErrorKind::Num);
        };
        let mut values = Vec::with_capacity(rows * cols);
        for r in 0..rows {
          for c in 0..cols {
            let binds = grids.iter().map(|g| val(g.at_b(r, c))).collect();
            values.push(self.call_lambda(&l, binds).first());
          }
        }
        Grid { rows, cols, values }
      }
      // REDUCE([initial], array, lambda(acc, value)) / SCAN: accumulate over the elements.
      "REDUCE" | "SCAN" => {
        let (init, array) = match rest {
          [a] => (Grid::scalar(Value::Empty), self.eval_array(a)),
          [i, a] => (self.eval_array(i), self.eval_array(a)),
          _ => return Grid::error(ErrorKind::Value),
        };
        let mut acc = init;
        let mut steps = Vec::with_capacity(array.values.len());
        for v in &array.values {
          acc = self.call_lambda(&l, vec![Bound::Val(Rc::new(acc)), val(v.clone())]);
          steps.push(acc.first());
        }
        if name == "REDUCE" {
          acc
        } else {
          Grid {
            rows: array.rows,
            cols: array.cols,
            values: steps,
          }
        }
      }
      // BYROW / BYCOL(array, lambda(row)): one value per row / column.
      "BYROW" | "BYCOL" => {
        let g = self.eval_array(&rest[0]);
        let by_row = name == "BYROW";
        let n = if by_row { g.rows } else { g.cols };
        let values = (0..n)
          .map(|i| {
            let part = if by_row {
              Grid {
                rows: 1,
                cols: g.cols,
                values: (0..g.cols).map(|c| g.get(i, c).clone()).collect(),
              }
            } else {
              Grid {
                rows: g.rows,
                cols: 1,
                values: (0..g.rows).map(|r| g.get(r, i).clone()).collect(),
              }
            };
            scalar_of(&self.call_lambda(&l, vec![Bound::Val(Rc::new(part))]))
          })
          .collect();
        if by_row {
          Grid {
            rows: n,
            cols: 1,
            values,
          }
        } else {
          Grid {
            rows: 1,
            cols: n,
            values,
          }
        }
      }
      // MAKEARRAY(rows, cols, lambda(r, c)), r and c from 1.
      _ => {
        let size = |e: &Expr| self.eval(e).as_number().map(|n| n.trunc());
        let (rows, cols) = match (size(&rest[0]), size(&rest[1])) {
          (Ok(r), Ok(c)) if r >= 1.0 && c >= 1.0 && r * c <= 1_000_000.0 => {
            (r as usize, c as usize)
          }
          (Err(k), _) | (_, Err(k)) => return Grid::error(k),
          _ => return Grid::error(ErrorKind::Value),
        };
        let mut values = Vec::with_capacity(rows * cols);
        for r in 0..rows {
          for c in 0..cols {
            let binds = vec![
              val(Value::Number(r as f64 + 1.0)),
              val(Value::Number(c as f64 + 1.0)),
            ];
            values.push(self.call_lambda(&l, binds).first());
          }
        }
        Grid { rows, cols, values }
      }
    }
  }

  // ---- arguments of range-taking functions

  pub fn eval_arg(&self, e: &Expr) -> Arg {
    if let Expr::Call(f, args) = e {
      if f == "LET" {
        return self
          .let_in(args, &mut |c, b| c.eval_arg(b))
          .unwrap_or_else(|k| Arg::Scalar(Value::Error(k)));
      }
      if REF_FUNCTIONS.contains(&f.as_str()) {
        return match self.reference(e) {
          Some(Ok((id, lo, hi))) => self.refs(id, lo, hi),
          Some(Err(err)) => Arg::Scalar(Value::Error(err)),
          None => Arg::Scalar(self.eval(e)),
        };
      }
    }
    if let Expr::Name(n) = e
      && let Some(b) = self.var(n)
    {
      return match b {
        Bound::Val(g) if g.is_scalar() => Arg::Scalar(g.first()),
        Bound::Val(g) => Arg::Refs(g.values.clone()),
        Bound::Ref(id, lo, hi) => self.refs(*id, *lo, *hi),
        Bound::Lambda(_) => Arg::Scalar(Value::Error(ErrorKind::Calc)),
      };
    }
    match e {
      Expr::Ref { .. } => Arg::Refs(vec![self.eval(e)]),
      Expr::Range { .. } => match self.reference(e) {
        Some(Ok((id, lo, hi))) => self.refs(id, lo, hi),
        Some(Err(err)) => Arg::Scalar(Value::Error(err)),
        None => Arg::Scalar(Value::Error(ErrorKind::Ref)),
      },
      Expr::Name(n) => match self.book.name(n) {
        Some(Some((id, lo, hi))) => self.refs(id, lo, hi),
        Some(None) => Arg::Scalar(Value::Error(ErrorKind::Ref)),
        None => Arg::Scalar(Value::Error(ErrorKind::Name)),
      },
      _ if self.could_be_array(e) => {
        let g = self.eval_array(e);
        if g.is_scalar() {
          Arg::Scalar(g.first())
        } else {
          Arg::Refs(g.values)
        }
      }
      _ => Arg::Scalar(self.eval(e)),
    }
  }

  /// An argument as a rectangle: a range keeps its shape; arrays keep theirs; a reference
  /// or a value is 1x1.
  pub fn grid(&self, e: &Expr) -> Result<Grid, ErrorKind> {
    if let Expr::Call(f, args) = e {
      if f == "LET" {
        return self.let_in(args, &mut |c, b| c.grid(b))?;
      }
      if REF_FUNCTIONS.contains(&f.as_str())
        && let Some(r) = self.reference(e)
      {
        let (id, lo, hi) = r?;
        return self.checked_grid(id, lo, hi);
      }
    }
    if let Expr::Name(n) = e
      && self.var(n).is_some()
    {
      return Ok(self.eval_array(e));
    }
    match e {
      Expr::Range { .. } => {
        let (id, lo, hi) = self.reference(e).ok_or(ErrorKind::Ref)??;
        self.checked_grid(id, lo, hi)
      }
      Expr::Name(n) => {
        let (id, lo, hi) = self
          .book
          .name(n)
          .ok_or(ErrorKind::Name)?
          .ok_or(ErrorKind::Ref)?;
        self.checked_grid(id, lo, hi)
      }
      _ => Ok(self.eval_array(e)),
    }
  }

  /// The cells an expression refers to (sheet, top-left, bottom-right): a reference, a
  /// range, a name, a spill area (`A1#`), or what `OFFSET`, `INDIRECT`, `CHOOSE` and `LET`
  /// return. `None` when it is not a reference at all.
  pub fn reference(&self, e: &Expr) -> Option<Result<(SheetId, CellAddr, CellAddr), ErrorKind>> {
    use ErrorKind::{Name, Ref, Value as Val};
    Some(match e {
      Expr::Ref { sheet, cell } => (|| {
        let a = self.at(cell).ok_or(Ref)?;
        Ok((self.resolve(sheet).ok_or(Ref)?, a, a))
      })(),
      Expr::Range { sheet, start, end } => (|| {
        let (a, b) = (self.at(start).ok_or(Ref)?, self.at(end).ok_or(Ref)?);
        let lo = CellAddr::new(a.col.min(b.col), a.row.min(b.row));
        let hi = CellAddr::new(a.col.max(b.col), a.row.max(b.row));
        Ok((self.resolve(sheet).ok_or(Ref)?, lo, hi))
      })(),
      // The spill area of the formula in the cell (just the cell when it does not spill).
      Expr::SpillRef { sheet, cell } => (|| {
        let a = self.at(cell).ok_or(Ref)?;
        let id = self.resolve(sheet).ok_or(Ref)?;
        let hi = match self.book.spill_area(id, a) {
          Some((rows, cols)) => CellAddr::new(a.col + cols - 1, a.row + rows - 1),
          None => a,
        };
        Ok((id, a, hi))
      })(),
      Expr::Name(n) => {
        if let Some(b) = self.var(n) {
          return match b {
            Bound::Ref(id, lo, hi) => Some(Ok((*id, *lo, *hi))),
            _ => None,
          };
        }
        match self.book.name(n) {
          Some(Some(t)) => Ok(t),
          Some(None) => Err(Ref),
          None => Err(Name),
        }
      }
      Expr::RefError => Err(Ref),
      // A table reference; `@` means the formula's own row.
      Expr::Structured { table, spec } => {
        let row = (i64::from(self.cell.row) + self.offset.1).max(0) as u32;
        match self.book.table_ref(table, spec, row) {
          Some(Some(t)) => Ok(t),
          Some(None) => Err(Ref),
          None => Err(Name),
        }
      }
      Expr::Call(f, args) => match f.as_str() {
        "OFFSET" if (3..=5).contains(&args.len()) => self.offset_ref(args),
        "INDIRECT" if (1..=2).contains(&args.len()) => self.indirect_ref(args),
        "CHOOSE" if args.len() >= 2 => match self.eval(&args[0]).as_number() {
          Ok(i) if i >= 1.0 && (i as usize) < args.len() => {
            return self.reference(&args[i as usize]);
          }
          Ok(_) => Err(Val),
          Err(e) => Err(e),
        },
        "LET" => match self.let_in(args, &mut |c, b| c.reference(b)) {
          Ok(r) => return r,
          Err(k) => Err(k),
        },
        _ => return None,
      },
      _ => return None,
    })
  }

  /// `OFFSET(reference, rows, cols, [height], [width])`.
  fn offset_ref(&self, args: &[Expr]) -> Result<(SheetId, CellAddr, CellAddr), ErrorKind> {
    let (id, lo, hi) = self.reference(&args[0]).ok_or(ErrorKind::Value)??;
    let int = |i: usize, default: f64| -> Result<i64, ErrorKind> {
      match args.get(i) {
        Some(e) => Ok(self.eval(e).as_number()?.trunc() as i64),
        None => Ok(default as i64),
      }
    };
    let (dr, dc) = (int(1, 0.0)?, int(2, 0.0)?);
    let h = int(3, f64::from(hi.row - lo.row + 1))?;
    let w = int(4, f64::from(hi.col - lo.col + 1))?;
    if h < 1 || w < 1 {
      return Err(ErrorKind::Ref);
    }
    let (r, c) = (
      i64::from(lo.row).saturating_add(dr),
      i64::from(lo.col).saturating_add(dc),
    );
    let (r2, c2) = (r.saturating_add(h - 1), c.saturating_add(w - 1));
    if r < 0 || c < 0 || r2 >= i64::from(MAX_ROWS) || c2 >= i64::from(MAX_COLS) {
      return Err(ErrorKind::Ref);
    }
    Ok((
      id,
      CellAddr::new(c as u32, r as u32),
      CellAddr::new(c2 as u32, r2 as u32),
    ))
  }

  /// `INDIRECT(text, [a1])`: a reference, range or name given as text (A1 style only).
  fn indirect_ref(&self, args: &[Expr]) -> Result<(SheetId, CellAddr, CellAddr), ErrorKind> {
    if let Some(e) = args.get(1)
      && !self.eval(e).as_bool()?
    {
      return Err(ErrorKind::Ref);
    }
    let text = self.eval(&args[0]).as_text()?;
    let e = crate::formula::parse(text.trim()).map_err(|_| ErrorKind::Ref)?;
    // References in the text are taken as written (no shifting).
    let ctx = Ctx {
      book: self.book,
      sheet: self.sheet,
      cell: self.cell,
      offset: (0, 0),
      vars: None,
    };
    match &e {
      Expr::Ref { .. } | Expr::Range { .. } | Expr::Name(_) | Expr::SpillRef { .. } => {
        ctx.reference(&e).ok_or(ErrorKind::Ref)?
      }
      _ => Err(ErrorKind::Ref),
    }
  }

  /// Values of a rectangle (row-major).
  fn block(&self, id: SheetId, lo: CellAddr, hi: CellAddr) -> Vec<Value> {
    let mut out = Vec::new();
    for row in lo.row..=hi.row {
      for col in lo.col..=hi.col {
        out.push(self.book.value(id, CellAddr::new(col, row)));
      }
    }
    out
  }

  fn grid_of(&self, id: SheetId, lo: CellAddr, hi: CellAddr) -> Grid {
    self.checked_grid(id, lo, hi).unwrap_or_else(Grid::error)
  }

  /// The values of a rectangle with its shape; `#NUM!` above `MAX_CELLS`.
  fn checked_grid(&self, id: SheetId, lo: CellAddr, hi: CellAddr) -> Result<Grid, ErrorKind> {
    if cells_in(lo, hi) > MAX_CELLS as u64 {
      return Err(ErrorKind::Num);
    }
    Ok(Grid {
      rows: (hi.row - lo.row + 1) as usize,
      cols: (hi.col - lo.col + 1) as usize,
      values: self.block(id, lo, hi),
    })
  }

  /// The values of a rectangle for functions that skip empty cells (`used_part`).
  fn refs(&self, id: SheetId, lo: CellAddr, hi: CellAddr) -> Arg {
    match self.used_part(id, lo, hi) {
      Ok(Some((lo, hi))) => Arg::Refs(self.block(id, lo, hi)),
      Ok(None) => Arg::Refs(Vec::new()),
      Err(k) => Arg::Scalar(Value::Error(k)),
    }
  }

  /// A rectangle above `MAX_CELLS` cut to the used part of its sheet (`None`: nothing in
  /// it), smaller ones as they are; `#NUM!` when even the used part is too large.
  pub fn used_part(
    &self,
    id: SheetId,
    lo: CellAddr,
    hi: CellAddr,
  ) -> Result<Option<(CellAddr, CellAddr)>, ErrorKind> {
    if cells_in(lo, hi) <= MAX_CELLS as u64 {
      return Ok(Some((lo, hi)));
    }
    let Some(last) = self.book.last_used(id) else {
      return Ok(None);
    };
    let hi = CellAddr::new(hi.col.min(last.col), hi.row.min(last.row));
    if hi.col < lo.col || hi.row < lo.row {
      Ok(None)
    } else if cells_in(lo, hi) > MAX_CELLS as u64 {
      Err(ErrorKind::Num)
    } else {
      Ok(Some((lo, hi)))
    }
  }

  fn resolve(&self, sheet: &Option<String>) -> Option<SheetId> {
    match sheet {
      None => Some(self.sheet),
      Some(name) => self.book.sheet_by_name(name),
    }
  }
}

fn unary(op: UnOp, v: &Value) -> Value {
  match v.as_number() {
    Ok(n) => Value::number(if op == UnOp::Neg { -n } else { n }),
    Err(e) => Value::Error(e),
  }
}

fn percent(v: &Value) -> Value {
  match v.as_number() {
    Ok(n) => Value::number(n / 100.0),
    Err(e) => Value::Error(e),
  }
}

/// A binary operator on two values.
pub fn binary_values(op: BinOp, a: &Value, b: &Value) -> Value {
  let cmp = |f: fn(Ordering) -> bool| match compare(a, b) {
    Ok(o) => Value::Bool(f(o)),
    Err(e) => Value::Error(e),
  };
  match op {
    BinOp::Concat => match (a.as_text(), b.as_text()) {
      (Ok(x), Ok(y)) => Value::Text(x + &y),
      (Err(e), _) | (_, Err(e)) => Value::Error(e),
    },
    BinOp::Eq => cmp(|o| o.is_eq()),
    BinOp::Ne => cmp(|o| o.is_ne()),
    BinOp::Lt => cmp(|o| o.is_lt()),
    BinOp::Le => cmp(|o| o.is_le()),
    BinOp::Gt => cmp(|o| o.is_gt()),
    BinOp::Ge => cmp(|o| o.is_ge()),
    _ => {
      let (x, y) = match (a.as_number(), b.as_number()) {
        (Ok(x), Ok(y)) => (x, y),
        (Err(e), _) | (_, Err(e)) => return Value::Error(e),
      };
      Value::number(match op {
        BinOp::Add => x + y,
        BinOp::Sub => x - y,
        BinOp::Mul => x * y,
        BinOp::Div if y == 0.0 => return Value::Error(ErrorKind::Div0),
        BinOp::Div => x / y,
        BinOp::Pow => x.powf(y),
        _ => unreachable!(),
      })
    }
  }
}
