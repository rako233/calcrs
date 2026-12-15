//! Expression evaluation.

use std::cmp::Ordering;

use super::functions;
use super::parser::{BinOp, CellRef, Expr, UnOp};
use crate::address::CellAddr;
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
}

/// A function argument: a single value, or the values of a reference/range. Functions like SUM
/// treat values from references differently than direct values (text in a range is ignored).
pub enum Arg {
  Scalar(Value),
  Refs(Vec<Value>),
}

/// A rectangle of values (row-major), for lookup functions.
pub struct Grid {
  pub rows: usize,
  pub cols: usize,
  pub values: Vec<Value>,
}

impl Grid {
  pub fn get(&self, row: usize, col: usize) -> &Value {
    &self.values[row * self.cols + col]
  }

  /// A single row or column as a list; `None` for a 2-D rectangle.
  pub fn vector(&self) -> Option<&[Value]> {
    (self.rows == 1 || self.cols == 1).then_some(&self.values[..])
  }
}

/// Functions that return a reference (usable as ranges, see `Ctx::reference`).
pub const REF_FUNCTIONS: &[&str] = &["OFFSET", "INDIRECT", "CHOOSE"];

/// Largest 0-based row/column index a computed reference may reach.
const MAX_INDEX: i64 = 1_048_575;

pub struct Ctx<'a> {
  pub book: &'a dyn Lookup,
  /// The sheet the formula lives on; references without sheet name point here.
  pub sheet: SheetId,
  /// The cell being computed (`ROW()`, `COLUMN()`).
  pub cell: CellAddr,
  /// Added to the relative parts of references: a conditional format rule's formula is
  /// written for the top-left cell of its range and evaluated for every cell of it.
  pub offset: (i64, i64),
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
    Some(CellAddr::new(
      u32::try_from(col).ok()?,
      u32::try_from(row).ok()?,
    ))
  }

  pub fn eval(&self, e: &Expr) -> Value {
    match e {
      Expr::Number(n) => Value::number(*n),
      Expr::Text(s) => Value::Text(s.clone()),
      Expr::Bool(b) => Value::Bool(*b),
      // A named cell gives its value; a named range where a single value is expected
      // is `#VALUE!`; an unknown name `#NAME?`.
      Expr::Name(n) => match self.book.name(n) {
        Some(Some((id, lo, hi))) if lo == hi => self.book.value(id, lo),
        Some(Some(_)) => Value::Error(ErrorKind::Value),
        Some(None) => Value::Error(ErrorKind::Ref),
        None => Value::Error(ErrorKind::Name),
      },
      Expr::RefError => Value::Error(ErrorKind::Ref),
      Expr::Ref { sheet, cell } => match (self.resolve(sheet), self.at(cell)) {
        (Some(id), Some(a)) => self.book.value(id, a),
        _ => Value::Error(ErrorKind::Ref),
      },
      // A range where a single value is expected.
      Expr::Range { .. } => Value::Error(ErrorKind::Value),
      Expr::Unary(op, x) => match self.eval(x).as_number() {
        Ok(n) => Value::number(if *op == UnOp::Neg { -n } else { n }),
        Err(e) => Value::Error(e),
      },
      Expr::Percent(x) => match self.eval(x).as_number() {
        Ok(n) => Value::number(n / 100.0),
        Err(e) => Value::Error(e),
      },
      Expr::Binary(op, a, b) => self.binary(*op, a, b).unwrap_or_else(Value::Error),
      Expr::Call(name, args) => functions::call(self, name, args),
    }
  }

  pub fn eval_arg(&self, e: &Expr) -> Arg {
    if let Expr::Call(f, _) = e
      && REF_FUNCTIONS.contains(&f.as_str())
    {
      return match self.reference(e) {
        Some(Ok((id, lo, hi))) => Arg::Refs(self.block(id, lo, hi)),
        Some(Err(err)) => Arg::Scalar(Value::Error(err)),
        None => Arg::Scalar(self.eval(e)),
      };
    }
    match e {
      Expr::Ref { .. } => Arg::Refs(vec![self.eval(e)]),
      Expr::Range { sheet, start, end } => match self.range(sheet, start, end) {
        Ok(vals) => Arg::Refs(vals),
        Err(err) => Arg::Scalar(Value::Error(err)),
      },
      Expr::Name(n) => match self.book.name(n) {
        Some(Some((id, lo, hi))) => Arg::Refs(self.block(id, lo, hi)),
        Some(None) => Arg::Scalar(Value::Error(ErrorKind::Ref)),
        None => Arg::Scalar(Value::Error(ErrorKind::Name)),
      },
      _ => Arg::Scalar(self.eval(e)),
    }
  }

  /// An argument as a rectangle: a range keeps its shape; a reference or a value is 1x1.
  pub fn grid(&self, e: &Expr) -> Result<Grid, ErrorKind> {
    if let Expr::Call(f, _) = e
      && REF_FUNCTIONS.contains(&f.as_str())
      && let Some(r) = self.reference(e)
    {
      let (id, lo, hi) = r?;
      return Ok(Grid {
        rows: (hi.row - lo.row + 1) as usize,
        cols: (hi.col - lo.col + 1) as usize,
        values: self.block(id, lo, hi),
      });
    }
    match e {
      Expr::Range { sheet, start, end } => {
        let (a, b) = (
          self.at(start).ok_or(ErrorKind::Ref)?,
          self.at(end).ok_or(ErrorKind::Ref)?,
        );
        Ok(Grid {
          rows: (a.row.abs_diff(b.row) + 1) as usize,
          cols: (a.col.abs_diff(b.col) + 1) as usize,
          values: self.range(sheet, start, end)?,
        })
      }
      Expr::Name(n) => {
        let (id, lo, hi) = self
          .book
          .name(n)
          .ok_or(ErrorKind::Name)?
          .ok_or(ErrorKind::Ref)?;
        Ok(Grid {
          rows: (hi.row - lo.row + 1) as usize,
          cols: (hi.col - lo.col + 1) as usize,
          values: self.block(id, lo, hi),
        })
      }
      _ => Ok(Grid {
        rows: 1,
        cols: 1,
        values: vec![self.eval(e)],
      }),
    }
  }

  /// The cells an expression refers to (sheet, top-left, bottom-right): a reference, a
  /// range, a name, or what `OFFSET`, `INDIRECT` and `CHOOSE` return. `None` when it is not a
  /// reference at all.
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
      Expr::Name(n) => match self.book.name(n) {
        Some(Some(t)) => Ok(t),
        Some(None) => Err(Ref),
        None => Err(Name),
      },
      Expr::RefError => Err(Ref),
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
    let (r, c) = (i64::from(lo.row) + dr, i64::from(lo.col) + dc);
    let (r2, c2) = (r + h - 1, c + w - 1);
    if r < 0 || c < 0 || r2 > MAX_INDEX || c2 > MAX_INDEX {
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
    };
    match &e {
      Expr::Ref { .. } | Expr::Range { .. } | Expr::Name(_) => {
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

  fn resolve(&self, sheet: &Option<String>) -> Option<SheetId> {
    match sheet {
      None => Some(self.sheet),
      Some(name) => self.book.sheet_by_name(name),
    }
  }

  fn range(
    &self,
    sheet: &Option<String>,
    start: &CellRef,
    end: &CellRef,
  ) -> Result<Vec<Value>, ErrorKind> {
    let id = self.resolve(sheet).ok_or(ErrorKind::Ref)?;
    let (a, b) = (
      self.at(start).ok_or(ErrorKind::Ref)?,
      self.at(end).ok_or(ErrorKind::Ref)?,
    );
    let mut out = Vec::new();
    for row in a.row.min(b.row)..=a.row.max(b.row) {
      for col in a.col.min(b.col)..=a.col.max(b.col) {
        out.push(self.book.value(id, CellAddr::new(col, row)));
      }
    }
    Ok(out)
  }

  fn binary(&self, op: BinOp, a: &Expr, b: &Expr) -> Result<Value, ErrorKind> {
    let (a, b) = (self.eval(a), self.eval(b));
    let cmp = |f: fn(Ordering) -> bool| compare(&a, &b).map(|o| Value::Bool(f(o)));
    match op {
      BinOp::Concat => Ok(Value::Text(a.as_text()? + &b.as_text()?)),
      BinOp::Eq => cmp(|o| o.is_eq()),
      BinOp::Ne => cmp(|o| o.is_ne()),
      BinOp::Lt => cmp(|o| o.is_lt()),
      BinOp::Le => cmp(|o| o.is_le()),
      BinOp::Gt => cmp(|o| o.is_gt()),
      BinOp::Ge => cmp(|o| o.is_ge()),
      _ => {
        let (x, y) = (a.as_number()?, b.as_number()?);
        Ok(Value::number(match op {
          BinOp::Add => x + y,
          BinOp::Sub => x - y,
          BinOp::Mul => x * y,
          BinOp::Div if y == 0.0 => return Err(ErrorKind::Div0),
          BinOp::Div => x / y,
          BinOp::Pow => x.powf(y),
          _ => unreachable!(),
        }))
      }
    }
  }
}
