//! Built-in functions. To add one: write `fn name(ctx, args) -> R` and add a row to `FUNCTIONS`.

use std::cmp::Ordering;

use super::eval::{Arg, Ctx, Grid};
use super::parser::Expr;
use crate::address::CellAddr;
use crate::date;
use crate::value::{ErrorKind, Value, compare};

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
  // Conditional aggregates
  def("SUMIF",     2, Some(3), sumif),
  def("COUNTIF",   2, Some(2), countif),
  def("AVERAGEIF", 2, Some(3), averageif),
  def("COUNTA",    1, N,       counta),
  // Lookup
  def("VLOOKUP", 3, Some(4), vlookup),
  def("HLOOKUP", 3, Some(4), hlookup),
  def("XLOOKUP", 3, Some(4), xlookup),
  def("MATCH",   2, Some(3), match_),
  def("INDEX",   2, Some(3), index),
  def("IFERROR", 2, Some(2), iferror),
  def("NA",      0, Some(0), na),
  // Information
  def("ROW",      0, Some(1), row),
  def("COLUMN",   0, Some(1), column),
  def("ISEVEN",   1, Some(1), iseven),
  def("ISODD",    1, Some(1), isodd),
  def("ISBLANK",  1, Some(1), isblank),
  def("ISERROR",  1, Some(1), iserror),
  def("ISNUMBER", 1, Some(1), isnumber),
  def("ISTEXT",   1, Some(1), istext),
  // Date and time (serial numbers, see `date`)
  def("DATE",    3, Some(3), date_),
  def("TODAY",   0, Some(0), today),
  def("NOW",     0, Some(0), now),
  def("YEAR",    1, Some(1), year),
  def("MONTH",   1, Some(1), month),
  def("DAY",     1, Some(1), day),
  def("WEEKDAY", 1, Some(2), weekday),
  def("HOUR",    1, Some(1), hour),
  def("MINUTE",  1, Some(1), minute),
  def("SECOND",  1, Some(1), second),
];

/// Argument lists shown while typing a formula (`[x]` optional, `...` repeats).
#[rustfmt::skip]
static SIGNATURES: &[(&str, &str)] = &[
  ("SUM", "number1, [number2], ..."),
  ("AVERAGE", "number1, [number2], ..."),
  ("MIN", "number1, [number2], ..."),
  ("MAX", "number1, [number2], ..."),
  ("COUNT", "value1, [value2], ..."),
  ("ABS", "number"),
  ("ROUND", "number, [digits]"),
  ("INT", "number"),
  ("MOD", "number, divisor"),
  ("SQRT", "number"),
  ("POWER", "number, power"),
  ("IF", "condition, if_true, [if_false]"),
  ("AND", "logical1, [logical2], ..."),
  ("OR", "logical1, [logical2], ..."),
  ("NOT", "logical"),
  ("CONCAT", "text1, [text2], ..."),
  ("LEN", "text"),
  ("UPPER", "text"),
  ("LOWER", "text"),
  ("TRIM", "text"),
  ("LEFT", "text, [count]"),
  ("RIGHT", "text, [count]"),
  ("MID", "text, start, count"),
  ("SUMIF", "range, criteria, [sum_range]"),
  ("COUNTIF", "range, criteria"),
  ("AVERAGEIF", "range, criteria, [average_range]"),
  ("COUNTA", "value1, [value2], ..."),
  ("VLOOKUP", "value, table, column, [approximate]"),
  ("HLOOKUP", "value, table, row, [approximate]"),
  ("XLOOKUP", "value, lookup_range, return_range, [if_not_found]"),
  ("MATCH", "value, range, [match_type]"),
  ("INDEX", "range, row, [column]"),
  ("IFERROR", "value, value_if_error"),
  ("NA", ""),
  ("ROW", "[reference]"),
  ("COLUMN", "[reference]"),
  ("ISEVEN", "number"),
  ("ISODD", "number"),
  ("ISBLANK", "value"),
  ("ISERROR", "value"),
  ("ISNUMBER", "value"),
  ("ISTEXT", "value"),
  ("DATE", "year, month, day"),
  ("TODAY", ""),
  ("NOW", ""),
  ("YEAR", "date"),
  ("MONTH", "date"),
  ("DAY", "date"),
  ("WEEKDAY", "date, [type]"),
  ("HOUR", "time"),
  ("MINUTE", "time"),
  ("SECOND", "time"),
];

/// Names of all functions, in table order.
pub fn names() -> impl Iterator<Item = &'static str> {
  FUNCTIONS.iter().map(|d| d.name)
}

/// The argument list of a function (`number, [digits]`), by its upper case name.
pub fn signature(name: &str) -> Option<&'static str> {
  SIGNATURES.iter().find(|(n, _)| *n == name).map(|(_, s)| *s)
}

/// Functions whose result changes without any input changing; their cells are recalculated
/// on every change.
pub const VOLATILE: &[&str] = &["TODAY", "NOW"];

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

// ---- conditional aggregates

/// A spreadsheet criterion: `5`, `"apple"`, `">=10"`, `"<>x"`, `"a*"` (wildcards `*`, `?`, `~`
/// escapes), `"="` (empty cells).
struct Criterion {
  op: Ordering2,
  target: Value,
}

#[derive(Clone, Copy, PartialEq)]
enum Ordering2 {
  Eq,
  Ne,
  Lt,
  Le,
  Gt,
  Ge,
}

impl Criterion {
  fn new(v: Value) -> Self {
    let Value::Text(s) = &v else {
      return Self {
        op: Ordering2::Eq,
        target: v,
      };
    };
    let ops = [
      (">=", Ordering2::Ge),
      ("<=", Ordering2::Le),
      ("<>", Ordering2::Ne),
      (">", Ordering2::Gt),
      ("<", Ordering2::Lt),
      ("=", Ordering2::Eq),
    ];
    let (op, rest) = ops
      .iter()
      .find_map(|(p, op)| s.strip_prefix(p).map(|r| (*op, r)))
      .unwrap_or((Ordering2::Eq, s.as_str()));
    let target = match Value::from_literal(rest) {
      Value::Empty => Value::Empty,
      Value::Text(_) => Value::Text(rest.to_string()),
      other => other,
    };
    Self { op, target }
  }

  fn matches(&self, v: &Value) -> bool {
    let eq = || match (&self.target, v) {
      (Value::Empty, v) => matches!(v, Value::Empty) || *v == Value::Text(String::new()),
      (Value::Text(p), Value::Text(t)) => wildcard(p, t),
      (Value::Number(a), Value::Number(b)) => a == b,
      (Value::Bool(a), Value::Bool(b)) => a == b,
      _ => false,
    };
    let ord = || match (&self.target, v) {
      (Value::Number(_), Value::Number(_)) | (Value::Text(_), Value::Text(_)) => {
        compare(v, &self.target).ok()
      }
      _ => None,
    };
    match self.op {
      Ordering2::Eq => eq(),
      Ordering2::Ne => !eq(),
      Ordering2::Lt => ord().is_some_and(|o| o.is_lt()),
      Ordering2::Le => ord().is_some_and(|o| o.is_le()),
      Ordering2::Gt => ord().is_some_and(|o| o.is_gt()),
      Ordering2::Ge => ord().is_some_and(|o| o.is_ge()),
    }
  }
}

/// Case-insensitive match with `*` (any text), `?` (one character), `~` (escape).
fn wildcard(pattern: &str, text: &str) -> bool {
  #[derive(Clone, Copy, PartialEq)]
  enum P {
    Any,
    One,
    Ch(char),
  }
  let mut pat = Vec::new();
  let mut it = pattern.chars().flat_map(char::to_lowercase);
  while let Some(c) = it.next() {
    pat.push(match c {
      '*' => P::Any,
      '?' => P::One,
      '~' => P::Ch(it.next().unwrap_or('~')),
      c => P::Ch(c),
    });
  }
  let text: Vec<char> = text.chars().flat_map(char::to_lowercase).collect();
  // Classic backtracking over the last `*`.
  let (mut p, mut t) = (0, 0);
  let mut star: Option<(usize, usize)> = None;
  while t < text.len() {
    match pat.get(p) {
      Some(P::Any) => {
        star = Some((p, t));
        p += 1;
      }
      Some(P::One) => {
        p += 1;
        t += 1;
      }
      Some(P::Ch(c)) if *c == text[t] => {
        p += 1;
        t += 1;
      }
      _ => match star {
        Some((sp, st)) => {
          p = sp + 1;
          t = st + 1;
          star = Some((sp, st + 1));
        }
        None => return false,
      },
    }
  }
  pat[p..].iter().all(|x| *x == P::Any)
}

/// Values of `range` matching the criterion, paired with the value at the same position in
/// `values` (same shape, from its top-left; missing cells count as empty).
fn matching(ctx: &Ctx, args: &[Expr]) -> Result<Vec<Value>, ErrorKind> {
  let range = ctx.grid(&args[0])?;
  let crit = Criterion::new(ctx.eval(&args[1]));
  if let Value::Error(e) = crit.target {
    return Err(e);
  }
  let values = match args.get(2) {
    Some(e) => ctx.grid(e)?,
    None => Grid {
      rows: range.rows,
      cols: range.cols,
      values: range.values.clone(),
    },
  };
  let mut out = Vec::new();
  for r in 0..range.rows {
    for c in 0..range.cols {
      if crit.matches(range.get(r, c)) {
        let v = if r < values.rows && c < values.cols {
          values.get(r, c).clone()
        } else {
          Value::Empty
        };
        out.push(v);
      }
    }
  }
  Ok(out)
}

/// Numbers among matched values; errors propagate.
fn matched_numbers(vals: Vec<Value>) -> Result<Vec<f64>, ErrorKind> {
  let mut out = Vec::new();
  for v in vals {
    match v {
      Value::Number(n) => out.push(n),
      Value::Error(e) => return Err(e),
      _ => {}
    }
  }
  Ok(out)
}

fn sumif(ctx: &Ctx, args: &[Expr]) -> R {
  let ns = matched_numbers(matching(ctx, args)?)?;
  Ok(Value::number(ns.iter().sum()))
}

fn countif(ctx: &Ctx, args: &[Expr]) -> R {
  Ok(Value::Number(matching(ctx, args)?.len() as f64))
}

fn averageif(ctx: &Ctx, args: &[Expr]) -> R {
  let ns = matched_numbers(matching(ctx, args)?)?;
  if ns.is_empty() {
    return Err(ErrorKind::Div0);
  }
  Ok(Value::number(ns.iter().sum::<f64>() / ns.len() as f64))
}

fn counta(ctx: &Ctx, args: &[Expr]) -> R {
  let mut n = 0;
  for a in args {
    match ctx.eval_arg(a) {
      Arg::Scalar(_) => n += 1,
      Arg::Refs(vs) => n += vs.iter().filter(|v| !matches!(v, Value::Empty)).count(),
    }
  }
  Ok(Value::Number(n as f64))
}

// ---- lookup

/// Equality for exact lookups: numbers, booleans, text case-insensitively with wildcards.
fn lookup_eq(needle: &Value, v: &Value) -> bool {
  match (needle, v) {
    (Value::Text(p), Value::Text(t)) => wildcard(p, t),
    (Value::Number(a), Value::Number(b)) => a == b,
    (Value::Bool(a), Value::Bool(b)) => a == b,
    _ => false,
  }
}

/// Same type and ordering for approximate lookups.
fn lookup_cmp(needle: &Value, v: &Value) -> Option<Ordering> {
  match (needle, v) {
    (Value::Number(_), Value::Number(_))
    | (Value::Text(_), Value::Text(_))
    | (Value::Bool(_), Value::Bool(_)) => compare(v, needle).ok(),
    _ => None,
  }
}

/// Position of `needle` in `list`: exact (`0`), largest value <= needle in an ascending list
/// (`1`), or smallest value >= needle in a descending list (`-1`).
fn find(needle: &Value, list: &[Value], mode: i64) -> Option<usize> {
  match mode {
    0 => list.iter().position(|v| lookup_eq(needle, v)),
    1 => {
      let mut found = None;
      for (i, v) in list.iter().enumerate() {
        match lookup_cmp(needle, v) {
          Some(Ordering::Greater) => break,
          Some(_) => found = Some(i),
          None => {}
        }
      }
      found
    }
    _ => {
      let mut found = None;
      for (i, v) in list.iter().enumerate() {
        match lookup_cmp(needle, v) {
          Some(Ordering::Less) => break,
          Some(_) => found = Some(i),
          None => {}
        }
      }
      found
    }
  }
}

/// The lookup value; an error in it propagates.
fn needle(ctx: &Ctx, e: &Expr) -> Result<Value, ErrorKind> {
  match ctx.eval(e) {
    Value::Error(err) => Err(err),
    v => Ok(v),
  }
}

fn bool_arg(ctx: &Ctx, args: &[Expr], i: usize, default: bool) -> Result<bool, ErrorKind> {
  match args.get(i) {
    Some(e) => ctx.eval(e).as_bool(),
    None => Ok(default),
  }
}

/// VLOOKUP/HLOOKUP: search the first column (row) of the table, return from column (row)
/// `index`. Approximate (default) expects the first column sorted ascending.
fn table_lookup(ctx: &Ctx, args: &[Expr], vertical: bool) -> R {
  let v = needle(ctx, &args[0])?;
  let table = ctx.grid(&args[1])?;
  let idx = num(ctx, &args[2])?.trunc();
  let approx = bool_arg(ctx, args, 3, true)?;
  let (len, width) = if vertical {
    (table.rows, table.cols)
  } else {
    (table.cols, table.rows)
  };
  if idx < 1.0 {
    return Err(ErrorKind::Value);
  }
  let idx = idx as usize - 1;
  if idx >= width {
    return Err(ErrorKind::Ref);
  }
  let at = |i: usize, j: usize| {
    if vertical {
      table.get(i, j)
    } else {
      table.get(j, i)
    }
  };
  let keys: Vec<Value> = (0..len).map(|i| at(i, 0).clone()).collect();
  let i = find(&v, &keys, if approx { 1 } else { 0 }).ok_or(ErrorKind::NA)?;
  Ok(at(i, idx).clone())
}

fn vlookup(ctx: &Ctx, args: &[Expr]) -> R {
  table_lookup(ctx, args, true)
}

fn hlookup(ctx: &Ctx, args: &[Expr]) -> R {
  table_lookup(ctx, args, false)
}

/// XLOOKUP(value, lookup_range, return_range, [if_not_found]): exact match in a row or
/// column, the value at the same position of the return range.
fn xlookup(ctx: &Ctx, args: &[Expr]) -> R {
  let v = needle(ctx, &args[0])?;
  let keys = ctx.grid(&args[1])?;
  let results = ctx.grid(&args[2])?;
  let list = keys.vector().ok_or(ErrorKind::Value)?;
  let out = results.vector().ok_or(ErrorKind::Value)?;
  if out.len() != list.len() {
    return Err(ErrorKind::Value);
  }
  match find(&v, list, 0) {
    Some(i) => Ok(out[i].clone()),
    None => match args.get(3) {
      Some(e) => Ok(ctx.eval(e)),
      None => Err(ErrorKind::NA),
    },
  }
}

/// MATCH(value, range, [type]): 1-based position (type 1 default, 0 exact, -1 descending).
fn match_(ctx: &Ctx, args: &[Expr]) -> R {
  let v = needle(ctx, &args[0])?;
  let range = ctx.grid(&args[1])?;
  let list = range.vector().ok_or(ErrorKind::NA)?;
  let mode = match args.get(2) {
    // Not `signum`: that is 1 for 0.
    Some(e) => num(ctx, e)?.partial_cmp(&0.0).ok_or(ErrorKind::Value)? as i64,
    None => 1,
  };
  let i = find(&v, list, mode).ok_or(ErrorKind::NA)?;
  Ok(Value::Number(i as f64 + 1.0))
}

/// INDEX(range, row, [col]): the value at a 1-based position; for a single row or column one
/// index is enough.
fn index(ctx: &Ctx, args: &[Expr]) -> R {
  let g = ctx.grid(&args[0])?;
  let pos = |e: &Expr| -> Result<usize, ErrorKind> {
    let n = num(ctx, e)?.trunc();
    if n < 1.0 {
      Err(ErrorKind::Value)
    } else {
      Ok(n as usize - 1)
    }
  };
  let (r, c) = match args.get(2) {
    Some(col) => (pos(&args[1])?, pos(col)?),
    None if g.rows == 1 => (0, pos(&args[1])?),
    None if g.cols == 1 => (pos(&args[1])?, 0),
    None => return Err(ErrorKind::Value),
  };
  if r >= g.rows || c >= g.cols {
    return Err(ErrorKind::Ref);
  }
  Ok(g.get(r, c).clone())
}

/// IFERROR(value, fallback): the fallback is evaluated only for an error.
fn iferror(ctx: &Ctx, args: &[Expr]) -> R {
  match ctx.eval(&args[0]) {
    Value::Error(_) => Ok(ctx.eval(&args[1])),
    v => Ok(v),
  }
}

fn na(_: &Ctx, _: &[Expr]) -> R {
  Err(ErrorKind::NA)
}

// ---- date and time

fn date_(ctx: &Ctx, args: &[Expr]) -> R {
  let part = |i: usize| num(ctx, &args[i]).map(|n| n.trunc() as i64);
  let (y, m, d) = (part(0)?, part(1)?, part(2)?);
  // Like common spreadsheets, years 0..1899 mean 1900..3799.
  let y = if (0..1900).contains(&y) { y + 1900 } else { y };
  date::from_ymd(y, m, d)
    .filter(|n| *n >= 1.0)
    .map(Value::Number)
    .ok_or(ErrorKind::Num)
}

fn today(_: &Ctx, _: &[Expr]) -> R {
  Ok(Value::Number(date::today()))
}

fn now(_: &Ctx, _: &[Expr]) -> R {
  Ok(Value::Number(date::now()))
}

fn date_part(ctx: &Ctx, args: &[Expr], f: impl Fn(f64) -> Option<u32>) -> R {
  let n = num(ctx, &args[0])?;
  f(n).map(|v| Value::Number(v as f64)).ok_or(ErrorKind::Num)
}

fn year(ctx: &Ctx, args: &[Expr]) -> R {
  date_part(ctx, args, |n| date::ymd(n).map(|(y, _, _)| y as u32))
}

fn month(ctx: &Ctx, args: &[Expr]) -> R {
  date_part(ctx, args, |n| date::ymd(n).map(|(_, m, _)| m))
}

fn day(ctx: &Ctx, args: &[Expr]) -> R {
  date_part(ctx, args, |n| date::ymd(n).map(|(_, _, d)| d))
}

fn hour(ctx: &Ctx, args: &[Expr]) -> R {
  date_part(ctx, args, |n| date::hms(n).map(|(h, _, _)| h))
}

fn minute(ctx: &Ctx, args: &[Expr]) -> R {
  date_part(ctx, args, |n| date::hms(n).map(|(_, m, _)| m))
}

fn second(ctx: &Ctx, args: &[Expr]) -> R {
  date_part(ctx, args, |n| date::hms(n).map(|(_, _, s)| s))
}

/// WEEKDAY(date, [type]): type 1 (default) Sunday = 1 .. Saturday = 7; type 2 Monday = 1 ..
/// Sunday = 7; type 3 Monday = 0 .. Sunday = 6.
fn weekday(ctx: &Ctx, args: &[Expr]) -> R {
  let n = num(ctx, &args[0])?;
  let kind = match args.get(1) {
    Some(e) => num(ctx, e)? as i64,
    None => 1,
  };
  let mon0 = date::weekday_from_monday(n).ok_or(ErrorKind::Num)? as i64;
  let v = match kind {
    1 => (mon0 + 1) % 7 + 1,
    2 => mon0 + 1,
    3 => mon0,
    _ => return Err(ErrorKind::Num),
  };
  Ok(Value::Number(v as f64))
}

// ---- information

/// Row (column) number, 1-based, of the reference's top-left cell or of the current cell.
fn position(ctx: &Ctx, args: &[Expr], f: fn(CellAddr) -> u32) -> R {
  let addr = match args.first() {
    None => ctx.cell,
    Some(Expr::Ref { cell, .. }) => ctx.at(cell).ok_or(ErrorKind::Ref)?,
    Some(Expr::Range { start, end, .. }) => {
      let (a, b) = (
        ctx.at(start).ok_or(ErrorKind::Ref)?,
        ctx.at(end).ok_or(ErrorKind::Ref)?,
      );
      CellAddr::new(a.col.min(b.col), a.row.min(b.row))
    }
    Some(_) => return Err(ErrorKind::Value),
  };
  Ok(Value::Number(f(addr) as f64 + 1.0))
}

fn row(ctx: &Ctx, args: &[Expr]) -> R {
  position(ctx, args, |a| a.row)
}

fn column(ctx: &Ctx, args: &[Expr]) -> R {
  position(ctx, args, |a| a.col)
}

fn parity(ctx: &Ctx, args: &[Expr], even: bool) -> R {
  let n = num(ctx, &args[0])?.trunc();
  Ok(Value::Bool((n % 2.0 == 0.0) == even))
}

fn iseven(ctx: &Ctx, args: &[Expr]) -> R {
  parity(ctx, args, true)
}

fn isodd(ctx: &Ctx, args: &[Expr]) -> R {
  parity(ctx, args, false)
}

fn isblank(ctx: &Ctx, args: &[Expr]) -> R {
  Ok(Value::Bool(matches!(ctx.eval(&args[0]), Value::Empty)))
}

fn iserror(ctx: &Ctx, args: &[Expr]) -> R {
  Ok(Value::Bool(matches!(ctx.eval(&args[0]), Value::Error(_))))
}

fn isnumber(ctx: &Ctx, args: &[Expr]) -> R {
  Ok(Value::Bool(matches!(ctx.eval(&args[0]), Value::Number(_))))
}

fn istext(ctx: &Ctx, args: &[Expr]) -> R {
  Ok(Value::Bool(matches!(ctx.eval(&args[0]), Value::Text(_))))
}

#[cfg(test)]
mod tests {
  #[test]
  fn every_function_has_a_signature() {
    for n in super::names() {
      assert!(super::signature(n).is_some(), "{n}");
    }
    assert_eq!(super::SIGNATURES.len(), super::FUNCTIONS.len());
  }
}
