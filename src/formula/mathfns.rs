//! Math functions (seventh set): trigonometry, hyperbolic functions, combinatorics,
//! rounding to multiples, and the rest of Python's `math` module (`CBRT`, `EXP2`, `LOG2`,
//! `HYPOT`, `FSUM`, `ISQRT`, ...). Spreadsheet names where one exists (`ATAN2` takes `x`
//! first, like spreadsheets, not `y` like Python).

use std::f64::consts::{FRAC_PI_2, PI, TAU};

use super::eval::{Ctx, Grid};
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

fn x(ctx: &Ctx, args: &[Expr]) -> Result<f64, ErrorKind> {
  num(ctx, &args[0])
}

fn opt(ctx: &Ctx, args: &[Expr], i: usize) -> Result<Option<f64>, ErrorKind> {
  match args.get(i).map(|e| ctx.eval(e)) {
    None | Some(Value::Empty) => Ok(None),
    Some(v) => v.as_number().map(Some),
  }
}

/// A non-zero divisor, else `#DIV/0!`.
fn nonzero(v: f64) -> Result<f64, ErrorKind> {
  if v == 0.0 {
    Err(ErrorKind::Div0)
  } else {
    Ok(v)
  }
}

// ---- trigonometry

pub fn sin(ctx: &Ctx, a: &[Expr]) -> R {
  ok(x(ctx, a)?.sin())
}
pub fn cos(ctx: &Ctx, a: &[Expr]) -> R {
  ok(x(ctx, a)?.cos())
}
pub fn tan(ctx: &Ctx, a: &[Expr]) -> R {
  ok(x(ctx, a)?.tan())
}
pub fn asin(ctx: &Ctx, a: &[Expr]) -> R {
  let v = x(ctx, a)?;
  need((-1.0..=1.0).contains(&v))?;
  ok(v.asin())
}
pub fn acos(ctx: &Ctx, a: &[Expr]) -> R {
  let v = x(ctx, a)?;
  need((-1.0..=1.0).contains(&v))?;
  ok(v.acos())
}
pub fn atan(ctx: &Ctx, a: &[Expr]) -> R {
  ok(x(ctx, a)?.atan())
}
/// ATAN2(x, y): the angle of the point (x, y), -pi..pi (`x` first, like spreadsheets).
pub fn atan2(ctx: &Ctx, a: &[Expr]) -> R {
  let (xv, yv) = (num(ctx, &a[0])?, num(ctx, &a[1])?);
  if xv == 0.0 && yv == 0.0 {
    return Err(ErrorKind::Div0);
  }
  ok(yv.atan2(xv))
}
pub fn sec(ctx: &Ctx, a: &[Expr]) -> R {
  ok(1.0 / nonzero(x(ctx, a)?.cos())?)
}
pub fn csc(ctx: &Ctx, a: &[Expr]) -> R {
  ok(1.0 / nonzero(x(ctx, a)?.sin())?)
}
pub fn cot(ctx: &Ctx, a: &[Expr]) -> R {
  let v = nonzero(x(ctx, a)?)?;
  ok(v.cos() / v.sin())
}
/// ACOT: the arc cotangent, 0..pi.
pub fn acot(ctx: &Ctx, a: &[Expr]) -> R {
  ok(FRAC_PI_2 - x(ctx, a)?.atan())
}
pub fn degrees(ctx: &Ctx, a: &[Expr]) -> R {
  ok(x(ctx, a)?.to_degrees())
}
pub fn radians(ctx: &Ctx, a: &[Expr]) -> R {
  ok(x(ctx, a)?.to_radians())
}

// ---- hyperbolic

pub fn sinh(ctx: &Ctx, a: &[Expr]) -> R {
  ok(x(ctx, a)?.sinh())
}
pub fn cosh(ctx: &Ctx, a: &[Expr]) -> R {
  ok(x(ctx, a)?.cosh())
}
pub fn tanh(ctx: &Ctx, a: &[Expr]) -> R {
  ok(x(ctx, a)?.tanh())
}
pub fn asinh(ctx: &Ctx, a: &[Expr]) -> R {
  ok(x(ctx, a)?.asinh())
}
pub fn acosh(ctx: &Ctx, a: &[Expr]) -> R {
  let v = x(ctx, a)?;
  need(v >= 1.0)?;
  ok(v.acosh())
}
pub fn atanh(ctx: &Ctx, a: &[Expr]) -> R {
  let v = x(ctx, a)?;
  need(v > -1.0 && v < 1.0)?;
  ok(v.atanh())
}
pub fn sech(ctx: &Ctx, a: &[Expr]) -> R {
  ok(1.0 / x(ctx, a)?.cosh())
}
pub fn csch(ctx: &Ctx, a: &[Expr]) -> R {
  ok(1.0 / nonzero(x(ctx, a)?.sinh())?)
}
pub fn coth(ctx: &Ctx, a: &[Expr]) -> R {
  ok(1.0 / nonzero(x(ctx, a)?.tanh())?)
}
pub fn acoth(ctx: &Ctx, a: &[Expr]) -> R {
  let v = x(ctx, a)?;
  need(v.abs() > 1.0)?;
  ok(0.5 * ((v + 1.0) / (v - 1.0)).ln())
}

// ---- powers, roots, logarithms

pub fn cbrt(ctx: &Ctx, a: &[Expr]) -> R {
  ok(x(ctx, a)?.cbrt())
}
pub fn exp2(ctx: &Ctx, a: &[Expr]) -> R {
  ok(x(ctx, a)?.exp2())
}
pub fn expm1(ctx: &Ctx, a: &[Expr]) -> R {
  ok(x(ctx, a)?.exp_m1())
}
pub fn log1p(ctx: &Ctx, a: &[Expr]) -> R {
  let v = x(ctx, a)?;
  need(v > -1.0)?;
  ok(v.ln_1p())
}
pub fn log2(ctx: &Ctx, a: &[Expr]) -> R {
  let v = x(ctx, a)?;
  need(v > 0.0)?;
  ok(v.log2())
}
pub fn sqrtpi(ctx: &Ctx, a: &[Expr]) -> R {
  let v = x(ctx, a)?;
  need(v >= 0.0)?;
  ok((v * PI).sqrt())
}
/// ISQRT(n): the integer square root of n >= 0 (rounded down, exact).
pub fn isqrt(ctx: &Ctx, a: &[Expr]) -> R {
  let v = x(ctx, a)?.trunc();
  need((0.0..9.007_199_254_740_992e15).contains(&v))?;
  let n = v as u64;
  let mut r = (v.sqrt() as u64).saturating_sub(1);
  while (r + 1) * (r + 1) <= n {
    r += 1;
  }
  ok(r as f64)
}
/// FMA(x, y, z): x * y + z with one rounding.
pub fn fma(ctx: &Ctx, a: &[Expr]) -> R {
  ok(num(ctx, &a[0])?.mul_add(num(ctx, &a[1])?, num(ctx, &a[2])?))
}
pub fn ldexp(ctx: &Ctx, a: &[Expr]) -> R {
  let i = num(ctx, &a[1])?.trunc();
  need(i.abs() <= 2200.0)?;
  ok(num(ctx, &a[0])? * 2f64.powi(i as i32 / 2) * 2f64.powi(i as i32 - i as i32 / 2))
}

// ---- sums and distances

/// HYPOT(x1, ...): the length of a vector, sqrt(x1² + x2² + ...), without overflow.
pub fn hypot(ctx: &Ctx, a: &[Expr]) -> R {
  ok(
    numbers(ctx, a)?
      .iter()
      .fold(0.0, |acc: f64, v| acc.hypot(*v)),
  )
}

/// FSUM(numbers...): the exactly rounded sum (Shewchuk's partials, like Python's `fsum`).
pub fn fsum(ctx: &Ctx, a: &[Expr]) -> R {
  let mut partials: Vec<f64> = Vec::new();
  for mut v in numbers(ctx, a)? {
    let mut i = 0;
    for j in 0..partials.len() {
      let mut y = partials[j];
      if v.abs() < y.abs() {
        std::mem::swap(&mut v, &mut y);
      }
      let hi = v + y;
      let lo = y - (hi - v);
      if lo != 0.0 {
        partials[i] = lo;
        i += 1;
      }
      v = hi;
    }
    partials.truncate(i);
    partials.push(v);
  }
  ok(partials.iter().rev().fold(0.0, |acc, v| acc + v))
}

/// DIST(p, q): the Euclidean distance between two points given as equal-sized ranges.
pub fn dist(ctx: &Ctx, a: &[Expr]) -> R {
  let (p, q) = (ctx.grid(&a[0])?, ctx.grid(&a[1])?);
  if p.values.len() != q.values.len() || p.values.is_empty() {
    return Err(ErrorKind::Value);
  }
  let mut acc = 0.0f64;
  for (u, v) in p.values.iter().zip(&q.values) {
    acc = acc.hypot(u.as_number()? - v.as_number()?);
  }
  ok(acc)
}

// ---- combinatorics and integers

fn count(v: f64) -> Result<f64, ErrorKind> {
  let v = v.trunc();
  need(v >= 0.0)?;
  Ok(v)
}

/// n! as a float (`#NUM!` above 170!).
fn factorial(n: f64) -> f64 {
  (2..=n as u64).fold(1.0, |acc, i| acc * i as f64)
}

pub fn fact(ctx: &Ctx, a: &[Expr]) -> R {
  let n = count(x(ctx, a)?)?;
  need(n <= 170.0)?;
  ok(factorial(n))
}

/// FACTDOUBLE(n): n!! = n (n-2) (n-4) ...
pub fn factdouble(ctx: &Ctx, a: &[Expr]) -> R {
  let n = x(ctx, a)?.trunc();
  need((-1.0..=300.0).contains(&n))?;
  let mut acc = 1.0;
  let mut k = n;
  while k > 1.0 {
    acc *= k;
    k -= 2.0;
  }
  ok(acc)
}

/// The product of factors >= 1, given as (numerator, denominator). It stops when the result
/// is infinite, so huge arguments end quickly.
fn product(factors: impl Iterator<Item = (f64, f64)>) -> f64 {
  let mut acc: f64 = 1.0;
  for (a, b) in factors {
    acc = acc * a / b;
    if acc.is_infinite() {
      break;
    }
  }
  acc
}

/// The number of k-combinations of n (`n >= k >= 0`).
fn choose(n: f64, k: f64) -> f64 {
  let k = k.min(n - k);
  product((1..=k as u64).map(|i| (n - k + i as f64, i as f64))).round()
}

/// COMBIN(n, k) and COMB: combinations without repetition.
pub fn combin(ctx: &Ctx, a: &[Expr]) -> R {
  let (n, k) = (count(num(ctx, &a[0])?)?, count(num(ctx, &a[1])?)?);
  if k > n {
    // Python's comb gives 0; spreadsheets #NUM!.
    return Err(ErrorKind::Num);
  }
  ok(choose(n, k))
}

/// COMBINA(n, k): combinations with repetition.
pub fn combina(ctx: &Ctx, a: &[Expr]) -> R {
  let (n, k) = (count(num(ctx, &a[0])?)?, count(num(ctx, &a[1])?)?);
  if n == 0.0 && k == 0.0 {
    return ok(1.0);
  }
  need(n > 0.0)?;
  ok(choose(n + k - 1.0, k))
}

/// PERMUT(n, k) and PERM(n, [k]): k-permutations of n (PERM without k: n!).
pub fn permut(ctx: &Ctx, a: &[Expr]) -> R {
  let n = count(num(ctx, &a[0])?)?;
  let k = match opt(ctx, a, 1)? {
    Some(k) => count(k)?,
    None => n,
  };
  need(k <= n)?;
  ok(product(
    ((n - k + 1.0) as u64..=n as u64).map(|i| (i as f64, 1.0)),
  ))
}

/// PERMUTATIONA(n, k): permutations with repetition, n^k.
pub fn permutationa(ctx: &Ctx, a: &[Expr]) -> R {
  let (n, k) = (count(num(ctx, &a[0])?)?, count(num(ctx, &a[1])?)?);
  ok(n.powf(k))
}

fn gcd2(mut a: u64, mut b: u64) -> u64 {
  while b != 0 {
    (a, b) = (b, a % b);
  }
  a
}

fn integers(ctx: &Ctx, a: &[Expr]) -> Result<Vec<u64>, ErrorKind> {
  numbers(ctx, a)?
    .into_iter()
    .map(|v| {
      let v = v.trunc();
      need((0.0..9.007_199_254_740_992e15).contains(&v))?;
      Ok(v as u64)
    })
    .collect()
}

pub fn gcd(ctx: &Ctx, a: &[Expr]) -> R {
  ok(integers(ctx, a)?.into_iter().fold(0, gcd2) as f64)
}

pub fn lcm(ctx: &Ctx, a: &[Expr]) -> R {
  let mut acc: f64 = 1.0;
  for v in integers(ctx, a)? {
    if v == 0 {
      return ok(0.0);
    }
    let g = gcd2(acc as u64, v) as f64;
    acc = acc / g * v as f64;
    need(acc < 9.007_199_254_740_992e15)?;
  }
  ok(acc)
}

// ---- rounding and remainders

/// TRUNC(number, [digits]): cut towards zero after `digits` decimals (default 0).
pub fn trunc(ctx: &Ctx, a: &[Expr]) -> R {
  let v = x(ctx, a)?;
  let d = opt(ctx, a, 1)?.unwrap_or(0.0).trunc();
  let f = 10f64.powi(d as i32);
  ok((v * f).trunc() / f)
}

/// QUOTIENT(numerator, denominator): the integer part of the division.
pub fn quotient(ctx: &Ctx, a: &[Expr]) -> R {
  ok((num(ctx, &a[0])? / nonzero(num(ctx, &a[1])?)?).trunc())
}

/// MROUND(number, multiple): rounded to the nearest multiple (halves away from zero);
/// both must have the same sign.
pub fn mround(ctx: &Ctx, a: &[Expr]) -> R {
  let (v, m) = (num(ctx, &a[0])?, num(ctx, &a[1])?);
  if m == 0.0 {
    return ok(0.0);
  }
  need(v == 0.0 || v.signum() == m.signum())?;
  ok((v / m).round() * m)
}

/// EVEN / ODD: rounded away from zero to the next even / odd integer.
pub fn even(ctx: &Ctx, a: &[Expr]) -> R {
  let v = x(ctx, a)?;
  let r = (v.abs() / 2.0).ceil() * 2.0;
  ok(r.copysign(v))
}
pub fn odd(ctx: &Ctx, a: &[Expr]) -> R {
  let v = x(ctx, a)?;
  let r = ((v.abs() + 1.0) / 2.0).ceil() * 2.0 - 1.0;
  ok(r.max(1.0).copysign(if v == 0.0 { 1.0 } else { v }))
}

/// FMOD(x, y): the remainder with the sign of x (unlike MOD, which takes y's).
pub fn fmod(ctx: &Ctx, a: &[Expr]) -> R {
  ok(num(ctx, &a[0])? % nonzero(num(ctx, &a[1])?)?)
}

/// REMAINDER(x, y): IEEE remainder, x - n·y with n the nearest integer (ties to even).
pub fn remainder(ctx: &Ctx, a: &[Expr]) -> R {
  let (v, y) = (num(ctx, &a[0])?, nonzero(num(ctx, &a[1])?)?);
  ok(v - (v / y).round_ties_even() * y)
}

pub fn copysign(ctx: &Ctx, a: &[Expr]) -> R {
  ok(num(ctx, &a[0])?.copysign(num(ctx, &a[1])?))
}

/// NEXTAFTER(x, y, [steps]): the next floating point number after x towards y.
pub fn nextafter(ctx: &Ctx, a: &[Expr]) -> R {
  let (mut v, y) = (num(ctx, &a[0])?, num(ctx, &a[1])?);
  let steps = opt(ctx, a, 2)?.unwrap_or(1.0).trunc();
  need((0.0..=1e6).contains(&steps))?;
  for _ in 0..steps as u64 {
    if v == y {
      break;
    }
    v = if y > v { v.next_up() } else { v.next_down() };
  }
  ok(v)
}

/// ULP(x): the gap from |x| to the next larger floating point number.
pub fn ulp(ctx: &Ctx, a: &[Expr]) -> R {
  let v = x(ctx, a)?.abs();
  ok(v.next_up() - v)
}

/// ISCLOSE(a, b, [rel_tol], [abs_tol]): like Python's (defaults 1e-9 and 0).
pub fn isclose(ctx: &Ctx, a: &[Expr]) -> R {
  let (u, v) = (num(ctx, &a[0])?, num(ctx, &a[1])?);
  let rel = opt(ctx, a, 2)?.unwrap_or(1e-9);
  let abs = opt(ctx, a, 3)?.unwrap_or(0.0);
  need(rel >= 0.0 && abs >= 0.0)?;
  Ok(Value::Bool(
    u == v || (u - v).abs() <= (rel * u.abs().max(v.abs())).max(abs),
  ))
}

/// MODF(x): the fractional and the integer part, side by side (spills).
pub fn modf(ctx: &Ctx, a: &[Expr]) -> Result<Grid, ErrorKind> {
  let v = x(ctx, a)?;
  let i = v.trunc();
  Ok(Grid {
    rows: 1,
    cols: 2,
    values: vec![Value::number(v - i), Value::number(i)],
  })
}

/// FREXP(x): mantissa m (0.5 <= |m| < 1, or 0) and exponent e with x = m · 2^e (spills).
pub fn frexp(ctx: &Ctx, a: &[Expr]) -> Result<Grid, ErrorKind> {
  let v = x(ctx, a)?;
  let (m, e) = if v == 0.0 {
    (0.0, 0)
  } else {
    let e = v.abs().log2().floor() as i32 + 1;
    let mut m = v / 2f64.powi(e);
    let mut e = e;
    // Correct rounding of log2 at powers of two.
    if m.abs() >= 1.0 {
      m /= 2.0;
      e += 1;
    } else if m.abs() < 0.5 {
      m *= 2.0;
      e -= 1;
    }
    (m, e)
  };
  Ok(Grid {
    rows: 1,
    cols: 2,
    values: vec![Value::number(m), Value::Number(e as f64)],
  })
}

// ---- error function, constants

/// erf(x) by the regularized incomplete gamma function: erf(x) = P(1/2, x²).
fn erf_of(v: f64) -> f64 {
  super::stats::gamma_p(0.5, v * v).copysign(v)
}

fn erfc_of(v: f64) -> f64 {
  if v >= 0.0 {
    super::stats::gamma_q(0.5, v * v)
  } else {
    1.0 + erf_of(-v)
  }
}

/// ERF(lower, [upper]): erf(lower), or erf(upper) - erf(lower).
pub fn erf(ctx: &Ctx, a: &[Expr]) -> R {
  let lo = x(ctx, a)?;
  match opt(ctx, a, 1)? {
    Some(hi) => ok(erf_of(hi) - erf_of(lo)),
    None => ok(erf_of(lo)),
  }
}

pub fn erfc(ctx: &Ctx, a: &[Expr]) -> R {
  ok(erfc_of(x(ctx, a)?))
}

/// E(): Euler's number.
pub fn e(_: &Ctx, _: &[Expr]) -> R {
  ok(std::f64::consts::E)
}

/// TAU(): 2 pi.
pub fn tau(_: &Ctx, _: &[Expr]) -> R {
  ok(TAU)
}
