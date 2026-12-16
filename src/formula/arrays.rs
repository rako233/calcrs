//! Array functions (dynamic arrays): `SEQUENCE`, `TRANSPOSE`, `UNIQUE`, `SORT`, `SORTBY`,
//! `FILTER`, `VSTACK`, `HSTACK`, `TAKE`, `DROP`, `CHOOSECOLS`, `CHOOSEROWS`, `TOCOL`, `TOROW`.
//! Arguments are evaluated with `Ctx::eval_array`; results are grids that spill.

use std::cmp::Ordering;

use super::eval::{Ctx, Grid};
use super::parser::Expr;
use crate::value::{ErrorKind, Value, compare};

/// Most cells an array function may produce.
const MAX_CELLS: f64 = 1_000_000.0;

pub fn call(ctx: &Ctx, name: &str, args: &[Expr]) -> Grid {
  let r = match name {
    "SEQUENCE" => sequence(ctx, args),
    "TRANSPOSE" => Ok(transpose(&ctx.eval_array(&args[0]))),
    "UNIQUE" => unique(ctx, args),
    "SORT" => sort(ctx, args),
    "SORTBY" => sortby(ctx, args),
    "FILTER" => filter(ctx, args),
    "VSTACK" => Ok(stack(ctx, args, true)),
    "HSTACK" => Ok(stack(ctx, args, false)),
    "TAKE" => take_drop(ctx, args, true),
    "DROP" => take_drop(ctx, args, false),
    "CHOOSECOLS" => choose(ctx, args, false),
    "CHOOSEROWS" => choose(ctx, args, true),
    "TOCOL" => to_line(ctx, args, true),
    "TOROW" => to_line(ctx, args, false),
    _ => Err(ErrorKind::Name),
  };
  r.unwrap_or_else(Grid::error)
}

fn num(ctx: &Ctx, e: &Expr) -> Result<f64, ErrorKind> {
  ctx.eval(e).as_number()
}

/// An optional number: missing or omitted (`F(a,,c)`) gives the default.
fn opt_num(ctx: &Ctx, args: &[Expr], i: usize, default: f64) -> Result<f64, ErrorKind> {
  match args.get(i).map(|e| ctx.eval(e)) {
    None | Some(Value::Empty) => Ok(default),
    Some(v) => v.as_number(),
  }
}

fn opt_bool(ctx: &Ctx, args: &[Expr], i: usize) -> Result<bool, ErrorKind> {
  match args.get(i) {
    Some(e) => ctx.eval(e).as_bool(),
    None => Ok(false),
  }
}

/// A grid's rows as vectors.
fn rows_of(g: &Grid) -> Vec<Vec<Value>> {
  (0..g.rows)
    .map(|r| (0..g.cols).map(|c| g.get(r, c).clone()).collect())
    .collect()
}

fn from_rows(rows: Vec<Vec<Value>>) -> Result<Grid, ErrorKind> {
  if rows.is_empty() {
    return Err(ErrorKind::Calc);
  }
  let cols = rows[0].len();
  Ok(Grid {
    rows: rows.len(),
    cols,
    values: rows.into_iter().flatten().collect(),
  })
}

fn transpose(g: &Grid) -> Grid {
  let mut values = Vec::with_capacity(g.values.len());
  for c in 0..g.cols {
    for r in 0..g.rows {
      values.push(g.get(r, c).clone());
    }
  }
  Grid {
    rows: g.cols,
    cols: g.rows,
    values,
  }
}

/// `SEQUENCE(rows, [columns], [start], [step])`.
fn sequence(ctx: &Ctx, args: &[Expr]) -> Result<Grid, ErrorKind> {
  let rows = num(ctx, &args[0])?.trunc();
  let cols = opt_num(ctx, args, 1, 1.0)?.trunc();
  let start = opt_num(ctx, args, 2, 1.0)?;
  let step = opt_num(ctx, args, 3, 1.0)?;
  if rows < 1.0 || cols < 1.0 {
    return Err(ErrorKind::Calc);
  }
  if rows * cols > MAX_CELLS {
    return Err(ErrorKind::Num);
  }
  let n = (rows * cols) as usize;
  Ok(Grid {
    rows: rows as usize,
    cols: cols as usize,
    values: (0..n)
      .map(|i| Value::number(start + step * i as f64))
      .collect(),
  })
}

/// A key comparing values like the usual duplicates: text without case.
fn key(v: &Value) -> String {
  match v {
    Value::Text(t) => format!("t{}", t.to_lowercase()),
    Value::Number(n) => format!("n{n}"),
    Value::Bool(b) => format!("b{b}"),
    Value::Empty => "e".into(),
    Value::Error(e) => format!("x{}", e.as_str()),
  }
}

/// `UNIQUE(array, [by_col], [exactly_once])`: distinct rows (or columns) in order of first
/// appearance; with `exactly_once` only those that occur once.
fn unique(ctx: &Ctx, args: &[Expr]) -> Result<Grid, ErrorKind> {
  let g = ctx.eval_array(&args[0]);
  let by_col = opt_bool(ctx, args, 1)?;
  let once = opt_bool(ctx, args, 2)?;
  let g = if by_col { transpose(&g) } else { g };
  let rows = rows_of(&g);
  let keys: Vec<Vec<String>> = rows.iter().map(|r| r.iter().map(key).collect()).collect();
  let mut out = Vec::new();
  for (i, k) in keys.iter().enumerate() {
    let first = keys.iter().position(|o| o == k) == Some(i);
    let count = keys.iter().filter(|o| *o == k).count();
    if (once && count == 1) || (!once && first) {
      out.push(rows[i].clone());
    }
  }
  let r = from_rows(out)?;
  Ok(if by_col { transpose(&r) } else { r })
}

/// Sort order like `SORT`: numbers < text (no case) < booleans < errors, empty last.
fn order(a: &Value, b: &Value) -> Ordering {
  let rank = |v: &Value| match v {
    Value::Number(_) => 0,
    Value::Text(_) => 1,
    Value::Bool(_) => 2,
    Value::Error(_) => 3,
    Value::Empty => 4,
  };
  match (rank(a), rank(b)) {
    (x, y) if x != y => x.cmp(&y),
    (0..=2, _) => compare(a, b).unwrap_or(Ordering::Equal),
    _ => Ordering::Equal,
  }
}

/// `SORT(array, [sort_index], [sort_order], [by_col])`.
fn sort(ctx: &Ctx, args: &[Expr]) -> Result<Grid, ErrorKind> {
  let g = ctx.eval_array(&args[0]);
  let index = opt_num(ctx, args, 1, 1.0)?.trunc() as usize;
  let descending = opt_num(ctx, args, 2, 1.0)? < 0.0;
  let by_col = opt_bool(ctx, args, 3)?;
  let g = if by_col { transpose(&g) } else { g };
  if index < 1 || index > g.cols {
    return Err(ErrorKind::Value);
  }
  let mut rows = rows_of(&g);
  rows.sort_by(|a, b| {
    let o = order(&a[index - 1], &b[index - 1]);
    if descending { o.reverse() } else { o }
  });
  let r = from_rows(rows)?;
  Ok(if by_col { transpose(&r) } else { r })
}

/// `SORTBY(array, by_array1, [order1], ...)`: rows sorted by other columns of the same
/// length.
fn sortby(ctx: &Ctx, args: &[Expr]) -> Result<Grid, ErrorKind> {
  let g = ctx.eval_array(&args[0]);
  let mut keys: Vec<(Vec<Value>, bool)> = Vec::new();
  let mut i = 1;
  while i < args.len() {
    let by = ctx.eval_array(&args[i]);
    let col = by.vector().ok_or(ErrorKind::Value)?.to_vec();
    if col.len() != g.rows {
      return Err(ErrorKind::Value);
    }
    let desc = match args.get(i + 1) {
      Some(e) => num(ctx, e)? < 0.0,
      None => false,
    };
    keys.push((col, desc));
    i += 2;
  }
  let rows = rows_of(&g);
  let mut idx: Vec<usize> = (0..rows.len()).collect();
  idx.sort_by(|&a, &b| {
    keys
      .iter()
      .map(|(k, desc)| {
        let o = order(&k[a], &k[b]);
        if *desc { o.reverse() } else { o }
      })
      .find(|o| o.is_ne())
      .unwrap_or(Ordering::Equal)
  });
  from_rows(idx.into_iter().map(|i| rows[i].clone()).collect())
}

/// `FILTER(array, include, [if_empty])`: rows (or columns, when `include` is one row as
/// wide as the array) whose include value is TRUE / non-zero.
fn filter(ctx: &Ctx, args: &[Expr]) -> Result<Grid, ErrorKind> {
  let g = ctx.eval_array(&args[0]);
  let inc = ctx.eval_array(&args[1]);
  let by_col = inc.rows == 1 && inc.cols == g.cols && g.rows != 1;
  let flags = inc.vector().ok_or(ErrorKind::Value)?;
  let n = if by_col { g.cols } else { g.rows };
  if flags.len() != n {
    return Err(ErrorKind::Value);
  }
  let mut keep = Vec::new();
  for (i, f) in flags.iter().enumerate() {
    let on = match f {
      Value::Error(e) => return Err(*e),
      Value::Bool(b) => *b,
      Value::Number(x) => *x != 0.0,
      Value::Empty => false,
      Value::Text(_) => return Err(ErrorKind::Value),
    };
    if on {
      keep.push(i);
    }
  }
  if keep.is_empty() {
    return match args.get(2) {
      Some(e) => Ok(ctx.eval_array(e)),
      None => Err(ErrorKind::Calc),
    };
  }
  let src = if by_col { transpose(&g) } else { g };
  let rows = rows_of(&src);
  let r = from_rows(keep.into_iter().map(|i| rows[i].clone()).collect())?;
  Ok(if by_col { transpose(&r) } else { r })
}

/// `VSTACK` / `HSTACK(array1, ...)`: arrays below / beside each other, gaps `#N/A`.
fn stack(ctx: &Ctx, args: &[Expr], vertical: bool) -> Grid {
  let grids: Vec<Grid> = args
    .iter()
    .map(|a| {
      let g = ctx.eval_array(a);
      if vertical { g } else { transpose(&g) }
    })
    .collect();
  let cols = grids.iter().map(|g| g.cols).max().unwrap_or(1);
  let mut rows = Vec::new();
  for g in &grids {
    for r in rows_of(g) {
      let mut r = r;
      r.resize(cols, Value::Error(ErrorKind::NA));
      rows.push(r);
    }
  }
  let out = from_rows(rows).unwrap_or_else(Grid::error);
  if vertical { out } else { transpose(&out) }
}

/// Indices kept by `TAKE` (`take`) or `DROP` of `n` items from `len` (negative: from the
/// end).
fn span(len: usize, n: f64, take: bool) -> Vec<usize> {
  let n = n.trunc() as i64;
  let len_i = len as i64;
  let (from, to) = match (take, n >= 0) {
    (true, true) => (0, n.min(len_i)),
    (true, false) => ((len_i + n).max(0), len_i),
    (false, true) => (n.min(len_i), len_i),
    (false, false) => (0, (len_i + n).max(0)),
  };
  (from as usize..to as usize).collect()
}

/// `TAKE` / `DROP(array, rows, [columns])`.
fn take_drop(ctx: &Ctx, args: &[Expr], take: bool) -> Result<Grid, ErrorKind> {
  let g = ctx.eval_array(&args[0]);
  let rows = match args.get(1) {
    Some(e) => span(g.rows, num(ctx, e)?, take),
    None => (0..g.rows).collect(),
  };
  let cols = match args.get(2) {
    Some(e) => span(g.cols, num(ctx, e)?, take),
    None => (0..g.cols).collect(),
  };
  if rows.is_empty() || cols.is_empty() {
    return Err(ErrorKind::Calc);
  }
  from_rows(
    rows
      .iter()
      .map(|&r| cols.iter().map(|&c| g.get(r, c).clone()).collect())
      .collect(),
  )
}

/// `CHOOSEROWS` / `CHOOSECOLS(array, n1, ...)`: the given rows / columns (from 1, negative
/// from the end).
fn choose(ctx: &Ctx, args: &[Expr], by_rows: bool) -> Result<Grid, ErrorKind> {
  let g = ctx.eval_array(&args[0]);
  let g = if by_rows { g } else { transpose(&g) };
  let rows = rows_of(&g);
  let mut out = Vec::new();
  for e in &args[1..] {
    for v in ctx.eval_array(e).values {
      let n = v.as_number()?.trunc() as i64;
      let i = if n > 0 { n - 1 } else { rows.len() as i64 + n };
      if n == 0 || i < 0 || i >= rows.len() as i64 {
        return Err(ErrorKind::Value);
      }
      out.push(rows[i as usize].clone());
    }
  }
  let r = from_rows(out)?;
  Ok(if by_rows { r } else { transpose(&r) })
}

/// `TOCOL` / `TOROW(array, [ignore])`: all values in one column / row (row by row); ignore 1
/// skips empty cells, 2 errors, 3 both.
fn to_line(ctx: &Ctx, args: &[Expr], column: bool) -> Result<Grid, ErrorKind> {
  let g = ctx.eval_array(&args[0]);
  let ignore = opt_num(ctx, args, 1, 0.0)? as i64;
  let values: Vec<Value> = g
    .values
    .into_iter()
    .filter(|v| match v {
      Value::Empty => ignore & 1 == 0,
      Value::Error(_) => ignore & 2 == 0,
      _ => true,
    })
    .collect();
  if values.is_empty() {
    return Err(ErrorKind::Calc);
  }
  let n = values.len();
  Ok(if column {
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
  })
}
