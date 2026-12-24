//! Finance functions (fifth set): interest and principal parts, depreciation, XIRR, MIRR,
//! interest rate conversions. The usual sign convention: money paid out is negative.

use super::eval::Ctx;
use super::functions::{num, numbers};
use super::parser::Expr;
use crate::value::{ErrorKind, Value};

type R = Result<Value, ErrorKind>;

fn ok(x: f64) -> R {
  Ok(Value::number(x))
}

fn need(cond: bool) -> Result<(), ErrorKind> {
  if cond { Ok(()) } else { Err(ErrorKind::Num) }
}

fn opt(ctx: &Ctx, args: &[Expr], i: usize, default: f64) -> Result<f64, ErrorKind> {
  match args.get(i) {
    Some(Expr::Lit(Value::Empty)) | None => Ok(default),
    Some(e) => num(ctx, e),
  }
}

/// The payment per period (`PMT`).
fn payment(r: f64, n: f64, pv: f64, fv: f64, t: f64) -> f64 {
  if r == 0.0 {
    return -(pv + fv) / n;
  }
  let f = (1.0 + r).powf(n);
  -(r * (pv * f + fv)) / ((1.0 + r * t) * (f - 1.0))
}

/// The future value (`FV`) after `n` periods.
fn future(r: f64, n: f64, p: f64, pv: f64, t: f64) -> f64 {
  if r == 0.0 {
    return -(pv + p * n);
  }
  let f = (1.0 + r).powf(n);
  -(pv * f + p * (1.0 + r * t) * (f - 1.0) / r)
}

/// The interest part of payment `per` (like numpy-financial's `ipmt`, which matches common spreadsheets).
fn interest(r: f64, per: f64, n: f64, pv: f64, fv: f64, t: f64) -> f64 {
  let p = payment(r, n, pv, fv, t);
  if t == 1.0 && per == 1.0 {
    return 0.0;
  }
  let i = future(r, per - 1.0, p, pv, t) * r;
  if t == 1.0 { i / (1.0 + r) } else { i }
}

/// (rate, period, periods, pv, fv, type) of IPMT/PPMT, checked.
fn part_args(ctx: &Ctx, args: &[Expr]) -> Result<(f64, f64, f64, f64, f64, f64), ErrorKind> {
  let (r, per, n, pv) = (
    num(ctx, &args[0])?,
    num(ctx, &args[1])?,
    num(ctx, &args[2])?,
    num(ctx, &args[3])?,
  );
  let fv = opt(ctx, args, 4, 0.0)?;
  let t = if opt(ctx, args, 5, 0.0)? != 0.0 {
    1.0
  } else {
    0.0
  };
  need(n > 0.0 && per >= 1.0 && per <= n)?;
  Ok((r, per, n, pv, fv, t))
}

/// IPMT(rate, per, nper, pv, [fv], [type]): the interest part of a payment.
pub fn ipmt(ctx: &Ctx, args: &[Expr]) -> R {
  let (r, per, n, pv, fv, t) = part_args(ctx, args)?;
  ok(interest(r, per, n, pv, fv, t))
}

/// PPMT(rate, per, nper, pv, [fv], [type]): the principal part of a payment.
pub fn ppmt(ctx: &Ctx, args: &[Expr]) -> R {
  let (r, per, n, pv, fv, t) = part_args(ctx, args)?;
  ok(payment(r, n, pv, fv, t) - interest(r, per, n, pv, fv, t))
}

/// CUMIPMT / CUMPRINC(rate, nper, pv, start, end, type): summed interest / principal parts.
/// The most periods added up one by one (`#NUM!` beyond).
const MAX_PERIODS: f64 = 1e6;

fn cumulative(ctx: &Ctx, args: &[Expr], principal: bool) -> R {
  let v: Vec<f64> = args.iter().map(|e| num(ctx, e)).collect::<Result<_, _>>()?;
  let (r, n, pv, start, end, t) = (v[0], v[1], v[2], v[3].trunc(), v[4].trunc(), v[5]);
  need(r > 0.0 && n > 0.0 && pv > 0.0 && start >= 1.0 && end >= start && end <= n)?;
  need(t == 0.0 || t == 1.0)?;
  need(end - start <= MAX_PERIODS)?;
  let p = payment(r, n, pv, 0.0, t);
  let mut total = 0.0;
  for per in start as u64..=end as u64 {
    let i = interest(r, per as f64, n, pv, 0.0, t);
    total += if principal { p - i } else { i };
  }
  ok(total)
}

pub fn cumipmt(ctx: &Ctx, args: &[Expr]) -> R {
  cumulative(ctx, args, false)
}

pub fn cumprinc(ctx: &Ctx, args: &[Expr]) -> R {
  cumulative(ctx, args, true)
}

/// SLN(cost, salvage, life): straight-line depreciation per period.
pub fn sln(ctx: &Ctx, args: &[Expr]) -> R {
  let (c, s, l) = (
    num(ctx, &args[0])?,
    num(ctx, &args[1])?,
    num(ctx, &args[2])?,
  );
  if l == 0.0 {
    return Err(ErrorKind::Div0);
  }
  ok((c - s) / l)
}

/// SYD(cost, salvage, life, per): sum-of-years' digits depreciation.
pub fn syd(ctx: &Ctx, args: &[Expr]) -> R {
  let (c, s, l, p) = (
    num(ctx, &args[0])?,
    num(ctx, &args[1])?,
    num(ctx, &args[2])?,
    num(ctx, &args[3])?,
  );
  need(l > 0.0 && p > 0.0 && p <= l)?;
  ok((c - s) * (l - p + 1.0) * 2.0 / (l * (l + 1.0)))
}

/// DB(cost, salvage, life, period, [month]): fixed-declining balance with the rate rounded
/// to three decimals, the first year prorated by `month`, like common spreadsheets.
pub fn db(ctx: &Ctx, args: &[Expr]) -> R {
  let (c, s, l, p) = (
    num(ctx, &args[0])?,
    num(ctx, &args[1])?,
    num(ctx, &args[2])?.trunc(),
    num(ctx, &args[3])?.trunc(),
  );
  let m = opt(ctx, args, 4, 12.0)?.trunc();
  need(c >= 0.0 && s >= 0.0 && l > 0.0 && p > 0.0 && (1.0..=12.0).contains(&m))?;
  need(p <= MAX_PERIODS)?;
  need(p <= l + if m < 12.0 { 1.0 } else { 0.0 })?;
  if c == 0.0 {
    return ok(0.0);
  }
  let rate = ((1.0 - (s / c).powf(1.0 / l)) * 1000.0).round() / 1000.0;
  let mut total = 0.0;
  let mut dep = 0.0;
  for k in 1..=p as u64 {
    dep = if k == 1 {
      c * rate * m / 12.0
    } else if k as f64 == l + 1.0 {
      (c - total) * rate * (12.0 - m) / 12.0
    } else {
      (c - total) * rate
    };
    total += dep;
  }
  ok(dep)
}

/// DDB(cost, salvage, life, period, [factor]): double-declining (or `factor`) balance,
/// never below the salvage value.
pub fn ddb(ctx: &Ctx, args: &[Expr]) -> R {
  let (c, s, l, p) = (
    num(ctx, &args[0])?,
    num(ctx, &args[1])?,
    num(ctx, &args[2])?,
    num(ctx, &args[3])?,
  );
  let f = opt(ctx, args, 4, 2.0)?;
  need(c >= 0.0 && s >= 0.0 && l > 0.0 && p > 0.0 && p <= l && f > 0.0)?;
  let r = (f / l).min(1.0);
  let before = c * (1.0 - (1.0 - r).powf(p - 1.0));
  let dep = c * (1.0 - r).powf(p - 1.0) * r;
  ok(dep.min(c - s - before).max(0.0))
}

/// The rate where `f` (net present value) is 0: Newton from `guess`, else bisection over a
/// sign change in (-0.99..10).
fn solve_rate(f: impl Fn(f64) -> f64, guess: f64) -> Result<f64, ErrorKind> {
  let mut r = guess;
  for _ in 0..100 {
    let y = f(r);
    let h = 1e-6 * r.abs().max(1e-3);
    let d = (f(r + h) - f(r - h)) / (2.0 * h);
    if d == 0.0 || !d.is_finite() {
      break;
    }
    let next = r - y / d;
    if !next.is_finite() || next <= -1.0 {
      break;
    }
    if (next - r).abs() < 1e-12 {
      return Ok(next);
    }
    r = next;
  }
  // Bisection over the first sign change on a grid.
  let grid: Vec<f64> = (0..=400).map(|i| -0.99 + i as f64 * 0.0275).collect();
  for w in grid.windows(2) {
    let (mut lo, mut hi) = (w[0], w[1]);
    let (flo, fhi) = (f(lo), f(hi));
    if !flo.is_finite() || !fhi.is_finite() || flo.signum() == fhi.signum() {
      continue;
    }
    let sign = flo.signum();
    for _ in 0..200 {
      let mid = (lo + hi) / 2.0;
      if f(mid).signum() == sign {
        lo = mid;
      } else {
        hi = mid;
      }
    }
    return Ok((lo + hi) / 2.0);
  }
  Err(ErrorKind::Num)
}

/// XIRR(values, dates, [guess]): the rate at which payments on given dates (days / 365
/// from the first) have a net present value of 0.
pub fn xirr(ctx: &Ctx, args: &[Expr]) -> R {
  let (v, d) = (ctx.grid(&args[0])?, ctx.grid(&args[1])?);
  need(v.values.len() == d.values.len() && v.values.len() >= 2)?;
  let mut flows = Vec::new();
  for (x, day) in v.values.iter().zip(&d.values) {
    flows.push((x.as_number()?, day.as_number()?.trunc()));
  }
  let d0 = flows[0].1;
  need(flows.iter().all(|(_, day)| *day >= d0))?;
  need(flows.iter().any(|(x, _)| *x > 0.0) && flows.iter().any(|(x, _)| *x < 0.0))?;
  let guess = opt(ctx, args, 2, 0.1)?;
  let npv = |r: f64| {
    flows
      .iter()
      .map(|(x, day)| x / (1.0 + r).powf((day - d0) / 365.0))
      .sum::<f64>()
  };
  ok(solve_rate(npv, guess)?)
}

/// MIRR(values, finance_rate, reinvest_rate): modified internal rate of return.
pub fn mirr(ctx: &Ctx, args: &[Expr]) -> R {
  let v = numbers(ctx, &args[..1])?;
  let (fr, rr) = (num(ctx, &args[1])?, num(ctx, &args[2])?);
  let n = v.len() as f64;
  let (mut pos, mut neg) = (0.0, 0.0);
  for (i, x) in v.iter().enumerate() {
    if *x > 0.0 {
      pos += x / (1.0 + rr).powi(i as i32);
    } else {
      neg += x / (1.0 + fr).powi(i as i32);
    }
  }
  if pos == 0.0 || neg == 0.0 || n < 2.0 {
    return Err(ErrorKind::Div0);
  }
  ok((-pos * (1.0 + rr).powf(n - 1.0) / neg).powf(1.0 / (n - 1.0)) - 1.0)
}

/// EFFECT(nominal_rate, npery): the effective annual rate.
pub fn effect(ctx: &Ctx, args: &[Expr]) -> R {
  let (r, p) = (num(ctx, &args[0])?, num(ctx, &args[1])?.trunc());
  need(r > 0.0 && p >= 1.0)?;
  ok((1.0 + r / p).powf(p) - 1.0)
}

/// NOMINAL(effect_rate, npery): the nominal annual rate.
pub fn nominal(ctx: &Ctx, args: &[Expr]) -> R {
  let (r, p) = (num(ctx, &args[0])?, num(ctx, &args[1])?.trunc());
  need(r > 0.0 && p >= 1.0)?;
  ok(p * ((1.0 + r).powf(1.0 / p) - 1.0))
}

/// RRI(nper, pv, fv): the equivalent interest rate for growth from pv to fv.
pub fn rri(ctx: &Ctx, args: &[Expr]) -> R {
  let (n, pv, fv) = (
    num(ctx, &args[0])?,
    num(ctx, &args[1])?,
    num(ctx, &args[2])?,
  );
  need(n > 0.0 && pv != 0.0 && fv / pv >= 0.0)?;
  ok((fv / pv).powf(1.0 / n) - 1.0)
}

/// PDURATION(rate, pv, fv): the periods an investment needs to reach fv.
pub fn pduration(ctx: &Ctx, args: &[Expr]) -> R {
  let (r, pv, fv) = (
    num(ctx, &args[0])?,
    num(ctx, &args[1])?,
    num(ctx, &args[2])?,
  );
  need(r > 0.0 && pv > 0.0 && fv > 0.0)?;
  ok((fv.ln() - pv.ln()) / (1.0 + r).ln())
}

/// FVSCHEDULE(principal, schedule): the principal grown by a series of rates.
pub fn fvschedule(ctx: &Ctx, args: &[Expr]) -> R {
  let p = num(ctx, &args[0])?;
  let rates = ctx.grid(&args[1])?;
  let mut total = p;
  for r in &rates.values {
    total *= 1.0 + r.as_number()?;
  }
  ok(total)
}
