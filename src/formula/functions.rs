//! Built-in functions. To add one: write `fn name(ctx, args) -> R` and add a row to `FUNCTIONS`.

use super::eval::{Arg, Ctx};
use super::parser::Expr;
use crate::value::{ErrorKind, Value};

type R = Result<Value, ErrorKind>;
type Func = fn(&Ctx, &[Expr]) -> R;

struct Def {
  name: &'static str,
  min_args: usize,
  /// `None` = unlimited.
  max_args: Option<usize>,
  f: Func,
}

const fn def(name: &'static str, min_args: usize, max_args: Option<usize>, f: Func) -> Def {
  Def {
    name,
    min_args,
    max_args,
    f,
  }
}

const N: Option<usize> = None;

#[rustfmt::skip]
static FUNCTIONS: &[Def] = &[
  // Math
  def("SUM",     1, N,       sum),
  def("AVERAGE", 1, N,       average),
  def("MIN",     1, N,       min),
  def("MAX",     1, N,       max),
  def("COUNT",   1, N,       count),
  def("ABS",     1, Some(1), abs),
  def("ROUND",   1, Some(2), round),
  def("INT",     1, Some(1), int),
  def("MOD",     2, Some(2), modulo),
  def("SQRT",    1, Some(1), sqrt),
  def("POWER",   2, Some(2), power),
  // Logic
  def("IF",      2, Some(3), if_),
  def("AND",     1, N,       and),
  def("OR",      1, N,       or),
  def("NOT",     1, Some(1), not),
  // Text
  def("CONCAT",  1, N,       concat),
  def("LEN",     1, Some(1), len),
  def("UPPER",   1, Some(1), upper),
  def("LOWER",   1, Some(1), lower),
  def("TRIM",    1, Some(1), trim),
  def("LEFT",    1, Some(2), left),
  def("RIGHT",   1, Some(2), right),
  def("MID",     3, Some(3), mid),
];

pub fn call(ctx: &Ctx, name: &str, args: &[Expr]) -> Value {
  let Some(d) = FUNCTIONS.iter().find(|d| d.name == name) else {
    return Value::Error(ErrorKind::Name);
  };
  if args.len() < d.min_args || d.max_args.is_some_and(|m| args.len() > m) {
    return Value::Error(ErrorKind::Value);
  }
  (d.f)(ctx, args).unwrap_or_else(Value::Error)
}

// ---- helpers

fn num(ctx: &Ctx, e: &Expr) -> Result<f64, ErrorKind> {
  ctx.eval(e).as_number()
}

fn text(ctx: &Ctx, e: &Expr) -> Result<String, ErrorKind> {
  ctx.eval(e).as_text()
}

/// Optional non-negative integer argument (character counts).
fn count_arg(ctx: &Ctx, args: &[Expr], i: usize, default: usize) -> Result<usize, ErrorKind> {
  match args.get(i) {
    None => Ok(default),
    Some(e) => {
      let n = num(ctx, e)?.trunc();
      if n < 0.0 {
        Err(ErrorKind::Value)
      } else {
        Ok(n as usize)
      }
    }
  }
}

/// Numbers for aggregate functions: values from references count only if they are numbers
/// (text, booleans, empty are skipped); direct values are converted. Errors propagate.
fn numbers(ctx: &Ctx, args: &[Expr]) -> Result<Vec<f64>, ErrorKind> {
  let mut out = Vec::new();
  for a in args {
    match ctx.eval_arg(a) {
      Arg::Scalar(v) => out.push(v.as_number()?),
      Arg::Refs(vals) => {
        for v in vals {
          match v {
            Value::Number(n) => out.push(n),
            Value::Error(e) => return Err(e),
            _ => {}
          }
        }
      }
    }
  }
  Ok(out)
}

/// Booleans for AND/OR: from references only booleans and numbers count.
fn bools(ctx: &Ctx, args: &[Expr]) -> Result<Vec<bool>, ErrorKind> {
  let mut out = Vec::new();
  for a in args {
    match ctx.eval_arg(a) {
      Arg::Scalar(v) => out.push(v.as_bool()?),
      Arg::Refs(vals) => {
        for v in vals {
          match v {
            Value::Bool(b) => out.push(b),
            Value::Number(n) => out.push(n != 0.0),
            Value::Error(e) => return Err(e),
            _ => {}
          }
        }
      }
    }
  }
  if out.is_empty() {
    Err(ErrorKind::Value)
  } else {
    Ok(out)
  }
}

fn map_text(ctx: &Ctx, args: &[Expr], f: impl Fn(&str) -> String) -> R {
  Ok(Value::Text(f(&text(ctx, &args[0])?)))
}

// ---- math

fn sum(ctx: &Ctx, args: &[Expr]) -> R {
  Ok(Value::number(numbers(ctx, args)?.iter().sum()))
}

fn average(ctx: &Ctx, args: &[Expr]) -> R {
  let n = numbers(ctx, args)?;
  if n.is_empty() {
    return Err(ErrorKind::Div0);
  }
  Ok(Value::number(n.iter().sum::<f64>() / n.len() as f64))
}

fn min(ctx: &Ctx, args: &[Expr]) -> R {
  let n = numbers(ctx, args)?;
  Ok(Value::number(n.into_iter().reduce(f64::min).unwrap_or(0.0)))
}

fn max(ctx: &Ctx, args: &[Expr]) -> R {
  let n = numbers(ctx, args)?;
  Ok(Value::number(n.into_iter().reduce(f64::max).unwrap_or(0.0)))
}

/// Counts numbers; never fails (errors and text are just not counted).
fn count(ctx: &Ctx, args: &[Expr]) -> R {
  let mut n = 0;
  for a in args {
    match ctx.eval_arg(a) {
      Arg::Scalar(v) => n += v.as_number().is_ok() as usize,
      Arg::Refs(vals) => {
        n += vals
          .iter()
          .filter(|v| matches!(v, Value::Number(_)))
          .count()
      }
    }
  }
  Ok(Value::Number(n as f64))
}

fn abs(ctx: &Ctx, args: &[Expr]) -> R {
  Ok(Value::number(num(ctx, &args[0])?.abs()))
}

/// ROUND(x, [digits]): half away from zero; negative digits round left of the point.
fn round(ctx: &Ctx, args: &[Expr]) -> R {
  let x = num(ctx, &args[0])?;
  let d = match args.get(1) {
    Some(e) => num(ctx, e)?.trunc() as i32,
    None => 0,
  };
  if d >= 0 {
    // Decimal rounding on 15 significant digits, so ROUND(2.675, 2) = 2.68 like common spreadsheets.
    let s = crate::format::fixed(x, d.min(15) as usize);
    return Ok(Value::number(s.parse().map_err(|_| ErrorKind::Num)?));
  }
  let f = 10f64.powi(d);
  Ok(Value::number((x * f).round() / f))
}

fn int(ctx: &Ctx, args: &[Expr]) -> R {
  Ok(Value::number(num(ctx, &args[0])?.floor()))
}

/// Result has the sign of the divisor, like common spreadsheets.
fn modulo(ctx: &Ctx, args: &[Expr]) -> R {
  let (a, b) = (num(ctx, &args[0])?, num(ctx, &args[1])?);
  if b == 0.0 {
    return Err(ErrorKind::Div0);
  }
  Ok(Value::number(a - b * (a / b).floor()))
}

fn sqrt(ctx: &Ctx, args: &[Expr]) -> R {
  let x = num(ctx, &args[0])?;
  if x < 0.0 {
    return Err(ErrorKind::Num);
  }
  Ok(Value::number(x.sqrt()))
}

fn power(ctx: &Ctx, args: &[Expr]) -> R {
  Ok(Value::number(num(ctx, &args[0])?.powf(num(ctx, &args[1])?)))
}

// ---- logic

/// Only the chosen branch is evaluated.
fn if_(ctx: &Ctx, args: &[Expr]) -> R {
  if ctx.eval(&args[0]).as_bool()? {
    Ok(ctx.eval(&args[1]))
  } else {
    Ok(args.get(2).map_or(Value::Bool(false), |e| ctx.eval(e)))
  }
}

fn and(ctx: &Ctx, args: &[Expr]) -> R {
  Ok(Value::Bool(bools(ctx, args)?.iter().all(|b| *b)))
}

fn or(ctx: &Ctx, args: &[Expr]) -> R {
  Ok(Value::Bool(bools(ctx, args)?.iter().any(|b| *b)))
}

fn not(ctx: &Ctx, args: &[Expr]) -> R {
  Ok(Value::Bool(!ctx.eval(&args[0]).as_bool()?))
}

// ---- text

fn concat(ctx: &Ctx, args: &[Expr]) -> R {
  let mut s = String::new();
  for a in args {
    match ctx.eval_arg(a) {
      Arg::Scalar(v) => s += &v.as_text()?,
      Arg::Refs(vals) => {
        for v in vals {
          s += &v.as_text()?;
        }
      }
    }
  }
  Ok(Value::Text(s))
}

fn len(ctx: &Ctx, args: &[Expr]) -> R {
  Ok(Value::Number(text(ctx, &args[0])?.chars().count() as f64))
}

fn upper(ctx: &Ctx, args: &[Expr]) -> R {
  map_text(ctx, args, str::to_uppercase)
}

fn lower(ctx: &Ctx, args: &[Expr]) -> R {
  map_text(ctx, args, str::to_lowercase)
}

/// Removes leading/trailing spaces and collapses inner runs to one space.
fn trim(ctx: &Ctx, args: &[Expr]) -> R {
  map_text(ctx, args, |s| {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
  })
}

fn left(ctx: &Ctx, args: &[Expr]) -> R {
  let n = count_arg(ctx, args, 1, 1)?;
  Ok(Value::Text(text(ctx, &args[0])?.chars().take(n).collect()))
}

fn right(ctx: &Ctx, args: &[Expr]) -> R {
  let n = count_arg(ctx, args, 1, 1)?;
  let s = text(ctx, &args[0])?;
  let skip = s.chars().count().saturating_sub(n);
  Ok(Value::Text(s.chars().skip(skip).collect()))
}

/// MID(text, start, count), start is 1-based.
fn mid(ctx: &Ctx, args: &[Expr]) -> R {
  let start = num(ctx, &args[1])?.trunc();
  if start < 1.0 {
    return Err(ErrorKind::Value);
  }
  let n = count_arg(ctx, args, 2, 0)?;
  let s = text(ctx, &args[0])?;
  Ok(Value::Text(
    s.chars().skip(start as usize - 1).take(n).collect(),
  ))
}
