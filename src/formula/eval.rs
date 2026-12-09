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
}

/// A function argument: a single value, or the values of a reference/range. Functions like SUM
/// treat values from references differently than direct values (text in a range is ignored).
pub enum Arg {
  Scalar(Value),
  Refs(Vec<Value>),
}

pub struct Ctx<'a> {
  pub book: &'a dyn Lookup,
  /// The sheet the formula lives on; references without sheet name point here.
  pub sheet: SheetId,
}

impl Ctx<'_> {
  pub fn eval(&self, e: &Expr) -> Value {
    match e {
      Expr::Number(n) => Value::number(*n),
      Expr::Text(s) => Value::Text(s.clone()),
      Expr::Bool(b) => Value::Bool(*b),
      Expr::Name(_) => Value::Error(ErrorKind::Name),
      Expr::RefError => Value::Error(ErrorKind::Ref),
      Expr::Ref { sheet, cell } => match self.resolve(sheet) {
        Some(id) => self.book.value(id, cell.addr),
        None => Value::Error(ErrorKind::Ref),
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
    match e {
      Expr::Ref { .. } => Arg::Refs(vec![self.eval(e)]),
      Expr::Range { sheet, start, end } => match self.range(sheet, start, end) {
        Ok(vals) => Arg::Refs(vals),
        Err(err) => Arg::Scalar(Value::Error(err)),
      },
      _ => Arg::Scalar(self.eval(e)),
    }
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
    let (a, b) = (start.addr, end.addr);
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
