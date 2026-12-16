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
    "XLOOKUP" => xlookup(ctx, args),
    "TREND" => trend(ctx, args, false),
    "GROWTH" => trend(ctx, args, true),
    "MODF" => super::mathfns::modf(ctx, args),
    "FREXP" => super::mathfns::frexp(ctx, args),
    "TEXTSPLIT" => textsplit(ctx, args),
    "TEXTBEFORE" => text_around(ctx, args, true),
    "TEXTAFTER" => text_around(ctx, args, false),
    "REGEXEXTRACT" => regexextract(ctx, args),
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
// ---- extrapolation

/// The numbers of a grid (anything else is `#VALUE!`, errors propagate).
fn grid_numbers(g: &Grid) -> Result<Vec<f64>, ErrorKind> {
  g.values
    .iter()
    .map(|v| match v {
      Value::Number(n) => Ok(*n),
      Value::Error(e) => Err(*e),
      _ => Err(ErrorKind::Value),
    })
    .collect()
}

/// TREND / GROWTH(known_ys, [known_xs], [new_xs], [const]): the least squares line
/// y = m·x + b (GROWTH: the curve y = b·m^x, fitted to ln y) through the known points,
/// evaluated at `new_xs` (default: the known x values), in the shape of `new_xs`. Known x
/// values default to 1, 2, 3, ...; `const` FALSE forces b = 0 (GROWTH: b = 1).
fn trend(ctx: &Ctx, args: &[Expr], growth: bool) -> Result<Grid, ErrorKind> {
  let ys_grid = ctx.grid(&args[0])?;
  let mut ys = grid_numbers(&ys_grid)?;
  let xs_grid = match given(args, 1) {
    Some(e) => ctx.grid(e)?,
    None => Grid {
      rows: ys_grid.rows,
      cols: ys_grid.cols,
      values: (1..=ys.len()).map(|i| Value::Number(i as f64)).collect(),
    },
  };
  let xs = grid_numbers(&xs_grid)?;
  if xs.len() != ys.len() || ys.is_empty() {
    return Err(ErrorKind::Ref);
  }
  if growth {
    if ys.iter().any(|y| *y <= 0.0) {
      return Err(ErrorKind::Num);
    }
    ys = ys.iter().map(|y| y.ln()).collect();
  }
  let with_const = match given(args, 3) {
    Some(e) => ctx.eval(e).as_bool()?,
    None => true,
  };
  let n = ys.len() as f64;
  let (m, b) = if with_const {
    let (mx, my) = (xs.iter().sum::<f64>() / n, ys.iter().sum::<f64>() / n);
    let sxx: f64 = xs.iter().map(|x| (x - mx).powi(2)).sum();
    let sxy: f64 = xs.iter().zip(&ys).map(|(x, y)| (x - mx) * (y - my)).sum();
    if sxx == 0.0 {
      (0.0, my)
    } else {
      (sxy / sxx, my - sxy / sxx * mx)
    }
  } else {
    let sxx: f64 = xs.iter().map(|x| x * x).sum();
    if sxx == 0.0 {
      return Err(ErrorKind::Div0);
    }
    (
      xs.iter().zip(&ys).map(|(x, y)| x * y).sum::<f64>() / sxx,
      0.0,
    )
  };
  let new = match given(args, 2) {
    Some(e) => ctx.grid(e)?,
    None => xs_grid,
  };
  let values = grid_numbers(&new)?
    .iter()
    .map(|x| {
      let y = m * x + b;
      Value::number(if growth { y.exp() } else { y })
    })
    .collect();
  Ok(Grid {
    rows: new.rows,
    cols: new.cols,
    values,
  })
}

// ---- lookup and text (sixth set)

/// An optional argument: missing or omitted (`F(a,,c)`) is `None`.
fn given(args: &[Expr], i: usize) -> Option<&Expr> {
  args
    .get(i)
    .filter(|e| !matches!(e, Expr::Lit(Value::Empty)))
}

/// XLOOKUP(lookup_value, lookup_array, return_array, [if_not_found], [match_mode],
/// [search_mode]): the row (vertical lookup array) or column (horizontal) of the return
/// array where the value is found; several lookup values give one result each.
fn xlookup(ctx: &Ctx, args: &[Expr]) -> Result<Grid, ErrorKind> {
  let needles = ctx.eval_array(&args[0]);
  let keys = ctx.grid(&args[1])?;
  let results = ctx.grid(&args[2])?;
  let list = keys.vector().ok_or(ErrorKind::Value)?;
  let vertical = keys.cols == 1;
  if (vertical && results.rows != list.len()) || (!vertical && results.cols != list.len()) {
    return Err(ErrorKind::Value);
  }
  let (m, s) = super::functions::x_modes(opt_num(ctx, args, 4, 0.0)?, opt_num(ctx, args, 5, 1.0)?)?;
  let not_found = given(args, 3).map(|e| ctx.eval(e));
  let one = |v: &Value| -> Grid {
    if let Value::Error(e) = v {
      return Grid::error(*e);
    }
    match super::functions::xfind(v, list, m, s) {
      Some(i) if vertical => Grid {
        rows: 1,
        cols: results.cols,
        values: (0..results.cols)
          .map(|c| results.get(i, c).clone())
          .collect(),
      },
      Some(i) => Grid {
        rows: results.rows,
        cols: 1,
        values: (0..results.rows)
          .map(|r| results.get(r, i).clone())
          .collect(),
      },
      None => not_found
        .clone()
        .map_or(Grid::error(ErrorKind::NA), Grid::scalar),
    }
  };
  if needles.is_scalar() {
    return Ok(one(&needles.first()));
  }
  Ok(Grid {
    rows: needles.rows,
    cols: needles.cols,
    values: needles.values.iter().map(|v| one(v).first()).collect(),
  })
}

/// Delimiter texts of an argument (a text or an array of texts); omitted: none.
fn delimiters(ctx: &Ctx, e: Option<&Expr>) -> Result<Vec<Vec<char>>, ErrorKind> {
  let Some(e) = e else { return Ok(Vec::new()) };
  let g = ctx.eval_array(e);
  g.values
    .iter()
    .map(|v| match v {
      Value::Error(e) => Err(*e),
      v => Ok(v.as_text()?.chars().collect()),
    })
    .collect()
}

/// Whether two characters are equal (without case when `fold`).
fn same(a: char, b: char, fold: bool) -> bool {
  a == b || (fold && a.to_lowercase().eq(b.to_lowercase()))
}

/// The delimiter matches in `text`: leftmost, the longest delimiter at a place, not
/// overlapping; empty delimiters never match.
fn delimiter_matches(text: &[char], delims: &[Vec<char>], fold: bool) -> Vec<(usize, usize)> {
  let mut out = Vec::new();
  let mut i = 0;
  while i < text.len() {
    let hit = delims
      .iter()
      .filter(|d| !d.is_empty() && i + d.len() <= text.len())
      .filter(|d| d.iter().zip(&text[i..]).all(|(a, b)| same(*a, *b, fold)))
      .map(Vec::len)
      .max();
    match hit {
      Some(n) => {
        out.push((i, i + n));
        i += n;
      }
      None => i += 1,
    }
  }
  out
}

fn split_text(text: &[char], delims: &[Vec<char>], fold: bool) -> Vec<String> {
  let mut out = Vec::new();
  let mut start = 0;
  for (s, e) in delimiter_matches(text, delims, fold) {
    out.push(text[start..s].iter().collect());
    start = e;
  }
  out.push(text[start..].iter().collect());
  out
}

/// Match mode argument: 0 case-sensitive (default), 1 not.
fn fold_arg(ctx: &Ctx, args: &[Expr], i: usize) -> Result<bool, ErrorKind> {
  match opt_num(ctx, args, i, 0.0)?.trunc() {
    0.0 => Ok(false),
    1.0 => Ok(true),
    _ => Err(ErrorKind::Value),
  }
}

/// TEXTSPLIT(text, col_delimiter, [row_delimiter], [ignore_empty], [match_mode],
/// [pad_with]): the text split into rows and columns (texts); short rows padded with
/// `pad_with` (default `#N/A`).
fn textsplit(ctx: &Ctx, args: &[Expr]) -> Result<Grid, ErrorKind> {
  let t: Vec<char> = ctx.eval(&args[0]).as_text()?.chars().collect();
  let cols = delimiters(ctx, given(args, 1))?;
  let rows = delimiters(ctx, given(args, 2))?;
  if cols.iter().chain(&rows).all(Vec::is_empty) {
    return Err(ErrorKind::Value);
  }
  let ignore = match given(args, 3) {
    Some(e) => ctx.eval(e).as_bool()?,
    None => false,
  };
  let fold = fold_arg(ctx, args, 4)?;
  let pad = given(args, 5).map_or(Value::Error(ErrorKind::NA), |e| ctx.eval(e));
  let mut lines = split_text(&t, &rows, fold);
  if ignore {
    lines.retain(|l| !l.is_empty());
  }
  let table: Vec<Vec<String>> = lines
    .iter()
    .map(|l| {
      let mut parts = split_text(&l.chars().collect::<Vec<_>>(), &cols, fold);
      if ignore {
        parts.retain(|p| !p.is_empty());
      }
      parts
    })
    .collect();
  let width = table.iter().map(Vec::len).max().unwrap_or(0).max(1);
  if table.is_empty() {
    return Err(ErrorKind::Calc);
  }
  let mut values = Vec::with_capacity(table.len() * width);
  for row in &table {
    for c in 0..width {
      values.push(row.get(c).map_or(pad.clone(), |p| Value::Text(p.clone())));
    }
  }
  Ok(Grid {
    rows: table.len(),
    cols: width,
    values,
  })
}

/// TEXTBEFORE / TEXTAFTER(text, delimiter, [instance_num], [match_mode], [match_end],
/// [if_not_found]): the text before / after the n-th delimiter (negative n: counted from
/// the end); `match_end` treats the end (start) of the text as a delimiter. Element by
/// element over an array of texts.
fn text_around(ctx: &Ctx, args: &[Expr], before: bool) -> Result<Grid, ErrorKind> {
  let texts = ctx.eval_array(&args[0]);
  let delims = delimiters(ctx, Some(&args[1]))?;
  let n = opt_num(ctx, args, 2, 1.0)?.trunc() as i64;
  let fold = fold_arg(ctx, args, 3)?;
  let match_end = opt_num(ctx, args, 4, 0.0)? != 0.0;
  let not_found = given(args, 5).map(|e| ctx.eval(e));
  if n == 0 || delims.is_empty() {
    return Err(ErrorKind::Value);
  }
  let one = |v: &Value| -> Value {
    let t: Vec<char> = match v {
      Value::Error(e) => return Value::Error(*e),
      v => match v.as_text() {
        Ok(t) => t.chars().collect(),
        Err(e) => return Value::Error(e),
      },
    };
    if n.unsigned_abs() as usize > t.len().max(1) {
      return Value::Error(ErrorKind::Value);
    }
    let piece = |s: usize, e: usize| -> Value {
      Value::Text(if before {
        t[..s].iter().collect()
      } else {
        t[e..].iter().collect()
      })
    };
    // An empty delimiter matches right at the start (the end when counting back).
    if delims.iter().any(Vec::is_empty) {
      return if n > 0 {
        piece(0, 0)
      } else {
        piece(t.len(), t.len())
      };
    }
    let mut m = delimiter_matches(&t, &delims, fold);
    let k = if n > 0 {
      if match_end {
        m.push((t.len(), t.len()));
      }
      (n - 1) as usize
    } else {
      if match_end {
        m.insert(0, (0, 0));
      }
      match m.len().checked_sub(n.unsigned_abs() as usize) {
        Some(k) => k,
        None => usize::MAX,
      }
    };
    match m.get(k) {
      Some(&(s, e)) => piece(s, e),
      None => not_found.clone().unwrap_or(Value::Error(ErrorKind::NA)),
    }
  };
  Ok(texts.map(one))
}

/// REGEXEXTRACT(text, pattern, [return_mode], [case_sensitivity]): the first match (mode
/// 0), all matches in a column (1), or the capture groups of the first match in a row (2;
/// the whole match without groups); `#N/A` without a match.
fn regexextract(ctx: &Ctx, args: &[Expr]) -> Result<Grid, ErrorKind> {
  let t = ctx.eval(&args[0]).as_text()?;
  let re = super::functions::regex_arg(ctx, &args[1], args.get(3))?;
  let text = |s: &str| Value::Text(s.to_string());
  match opt_num(ctx, args, 2, 0.0)?.trunc() {
    0.0 => Ok(Grid::scalar(text(
      re.find(&t).ok_or(ErrorKind::NA)?.as_str(),
    ))),
    1.0 => {
      let all: Vec<Value> = re.find_iter(&t).map(|m| text(m.as_str())).collect();
      if all.is_empty() {
        return Err(ErrorKind::NA);
      }
      Ok(Grid {
        rows: all.len(),
        cols: 1,
        values: all,
      })
    }
    2.0 => {
      let c = re.captures(&t).ok_or(ErrorKind::NA)?;
      let groups: Vec<Value> = if c.len() > 1 {
        (1..c.len())
          .map(|i| text(c.get(i).map_or("", |m| m.as_str())))
          .collect()
      } else {
        vec![text(c.get(0).map_or("", |m| m.as_str()))]
      };
      Ok(Grid {
        rows: 1,
        cols: groups.len(),
        values: groups,
      })
    }
    _ => Err(ErrorKind::Value),
  }
}
