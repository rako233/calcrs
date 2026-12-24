//! Statistics functions (fifth set): percentiles, moments, covariance, distributions and
//! their inverses, confidence intervals, `T.TEST`.

use super::eval::Ctx;
use super::functions::{bool_arg, num, numbers, pairs, sorted_numbers};
use super::parser::Expr;
use crate::value::{ErrorKind, Value};

type R = Result<Value, ErrorKind>;

// ---- numeric building blocks

const TINY: f64 = 1e-300;

/// ln Γ(x) (Lanczos, g = 7), with the reflection formula below 0.5.
pub fn ln_gamma(x: f64) -> f64 {
  const C: [f64; 9] = [
    0.999_999_999_999_809_9,
    676.520_368_121_885_1,
    -1_259.139_216_722_402_8,
    771.323_428_777_653_1,
    -176.615_029_162_140_6,
    12.507_343_278_686_905,
    -0.138_571_095_265_720_12,
    9.984_369_578_019_572e-6,
    1.505_632_735_149_311_6e-7,
  ];
  if x < 0.5 {
    let s = (std::f64::consts::PI * x).sin().abs();
    return (std::f64::consts::PI / s).ln() - ln_gamma(1.0 - x);
  }
  let x = x - 1.0;
  let mut a = C[0];
  for (i, c) in C.iter().enumerate().skip(1) {
    a += c / (x + i as f64);
  }
  let t = x + 7.5;
  0.5 * (2.0 * std::f64::consts::PI).ln() + (x + 0.5) * t.ln() - t + a.ln()
}

/// Regularized lower incomplete gamma P(a, x).
pub(super) fn gamma_p(a: f64, x: f64) -> f64 {
  if x <= 0.0 {
    return 0.0;
  }
  if x < a + 1.0 {
    let (mut ap, mut sum) = (a, 1.0 / a);
    let mut del = sum;
    for _ in 0..10_000 {
      ap += 1.0;
      del *= x / ap;
      sum += del;
      if del.abs() < sum.abs() * 1e-17 {
        break;
      }
    }
    (sum.ln() - x + a * x.ln() - ln_gamma(a)).exp()
  } else {
    1.0 - gamma_q_cf(a, x)
  }
}

/// Regularized upper incomplete gamma Q(a, x) = 1 - P(a, x).
pub(super) fn gamma_q(a: f64, x: f64) -> f64 {
  if x <= 0.0 {
    1.0
  } else if x < a + 1.0 {
    1.0 - gamma_p(a, x)
  } else {
    gamma_q_cf(a, x)
  }
}

/// Q(a, x) by its continued fraction (Lentz), for x >= a + 1.
fn gamma_q_cf(a: f64, x: f64) -> f64 {
  let mut b = x + 1.0 - a;
  let mut c = 1.0 / TINY;
  let mut d = 1.0 / b;
  let mut h = d;
  for i in 1..10_000 {
    let an = -(i as f64) * (i as f64 - a);
    b += 2.0;
    d = an * d + b;
    if d.abs() < TINY {
      d = TINY;
    }
    c = b + an / c;
    if c.abs() < TINY {
      c = TINY;
    }
    d = 1.0 / d;
    let del = d * c;
    h *= del;
    if (del - 1.0).abs() < 1e-16 {
      break;
    }
  }
  (-x + a * x.ln() - ln_gamma(a)).exp() * h
}

/// Regularized incomplete beta I_x(a, b).
fn beta_i(a: f64, b: f64, x: f64) -> f64 {
  if x <= 0.0 {
    return 0.0;
  }
  if x >= 1.0 {
    return 1.0;
  }
  let bt = (ln_gamma(a + b) - ln_gamma(a) - ln_gamma(b) + a * x.ln() + b * (1.0 - x).ln()).exp();
  if x < (a + 1.0) / (a + b + 2.0) {
    bt * beta_cf(a, b, x) / a
  } else {
    1.0 - bt * beta_cf(b, a, 1.0 - x) / b
  }
}

fn beta_cf(a: f64, b: f64, x: f64) -> f64 {
  let (qab, qap, qam) = (a + b, a + 1.0, a - 1.0);
  let fix = |v: f64| if v.abs() < TINY { TINY } else { v };
  let mut c = 1.0;
  let mut d = 1.0 / fix(1.0 - qab * x / qap);
  let mut h = d;
  for m in 1..10_000 {
    let m = m as f64;
    let m2 = 2.0 * m;
    let aa = m * (b - m) * x / ((qam + m2) * (a + m2));
    d = 1.0 / fix(1.0 + aa * d);
    c = fix(1.0 + aa / c);
    h *= d * c;
    let aa = -(a + m) * (qab + m) * x / ((a + m2) * (qap + m2));
    d = 1.0 / fix(1.0 + aa * d);
    c = fix(1.0 + aa / c);
    let del = d * c;
    h *= del;
    if (del - 1.0).abs() < 1e-16 {
      break;
    }
  }
  h
}

/// Standard normal distribution function Φ(z).
pub fn norm_cdf(z: f64) -> f64 {
  let q = 0.5 * gamma_q(0.5, z * z / 2.0);
  if z < 0.0 { q } else { 1.0 - q }
}

fn norm_pdf(z: f64) -> f64 {
  (-z * z / 2.0).exp() / (2.0 * std::f64::consts::PI).sqrt()
}

/// Φ⁻¹(p) for 0 < p < 1: Acklam's approximation, refined by Halley steps.
pub fn norm_inv(p: f64) -> f64 {
  const A: [f64; 6] = [
    -3.969_683_028_665_376e1,
    2.209_460_984_245_205e2,
    -2.759_285_104_469_687e2,
    1.383_577_518_672_69e2,
    -3.066_479_806_614_716e1,
    2.506_628_277_459_239,
  ];
  const B: [f64; 5] = [
    -5.447_609_879_822_406e1,
    1.615_858_368_580_409e2,
    -1.556_989_798_598_866e2,
    6.680_131_188_771_972e1,
    -1.328_068_155_288_572e1,
  ];
  const C: [f64; 6] = [
    -7.784_894_002_430_293e-3,
    -3.223_964_580_411_365e-1,
    -2.400_758_277_161_838,
    -2.549_732_539_343_734,
    4.374_664_141_464_968,
    2.938_163_982_698_783,
  ];
  const D: [f64; 4] = [
    7.784_695_709_041_462e-3,
    3.224_671_290_700_398e-1,
    2.445_134_137_142_996,
    3.754_408_661_907_416,
  ];
  let tail = |q: f64| {
    (((((C[0] * q + C[1]) * q + C[2]) * q + C[3]) * q + C[4]) * q + C[5])
      / ((((D[0] * q + D[1]) * q + D[2]) * q + D[3]) * q + 1.0)
  };
  let mut x = if p < 0.02425 {
    tail((-2.0 * p.ln()).sqrt())
  } else if p > 1.0 - 0.02425 {
    -tail((-2.0 * (1.0 - p).ln()).sqrt())
  } else {
    let q = p - 0.5;
    let r = q * q;
    (((((A[0] * r + A[1]) * r + A[2]) * r + A[3]) * r + A[4]) * r + A[5]) * q
      / (((((B[0] * r + B[1]) * r + B[2]) * r + B[3]) * r + B[4]) * r + 1.0)
  };
  for _ in 0..2 {
    let e = norm_cdf(x) - p;
    let u = e * (2.0 * std::f64::consts::PI).sqrt() * (x * x / 2.0).exp();
    x -= u / (1.0 + x * u / 2.0);
  }
  x
}

/// Student's t distribution function.
fn t_cdf(t: f64, df: f64) -> f64 {
  let tail = 0.5 * beta_i(df / 2.0, 0.5, df / (df + t * t));
  if t > 0.0 { 1.0 - tail } else { tail }
}

fn t_pdf(t: f64, df: f64) -> f64 {
  (ln_gamma((df + 1.0) / 2.0)
    - ln_gamma(df / 2.0)
    - 0.5 * (df * std::f64::consts::PI).ln()
    - (df + 1.0) / 2.0 * (1.0 + t * t / df).ln())
  .exp()
}

fn chisq_cdf(x: f64, df: f64) -> f64 {
  gamma_p(df / 2.0, x / 2.0)
}

fn chisq_pdf(x: f64, df: f64) -> f64 {
  if x == 0.0 {
    return match df {
      d if d < 2.0 => f64::INFINITY,
      2.0 => 0.5,
      _ => 0.0,
    };
  }
  ((df / 2.0 - 1.0) * x.ln() - x / 2.0 - df / 2.0 * 2f64.ln() - ln_gamma(df / 2.0)).exp()
}

/// The x where the increasing function `f` reaches `p`: bracket from `lo..hi` outwards
/// (`lo` stays when `floor` is set), then bisection.
fn invert(f: impl Fn(f64) -> f64, p: f64, mut lo: f64, mut hi: f64, floor: bool) -> f64 {
  for _ in 0..2000 {
    if f(hi) >= p {
      break;
    }
    hi = hi * 2.0 + 1.0;
  }
  if !floor {
    for _ in 0..2000 {
      if f(lo) <= p {
        break;
      }
      lo = lo * 2.0 - 1.0;
    }
  }
  for _ in 0..400 {
    let mid = (lo + hi) / 2.0;
    if mid == lo || mid == hi {
      break;
    }
    if f(mid) < p {
      lo = mid;
    } else {
      hi = mid;
    }
  }
  (lo + hi) / 2.0
}

fn ln_choose(n: f64, k: f64) -> f64 {
  ln_gamma(n + 1.0) - ln_gamma(k + 1.0) - ln_gamma(n - k + 1.0)
}

fn binom_pmf(k: f64, n: f64, p: f64) -> f64 {
  if p == 0.0 {
    return if k == 0.0 { 1.0 } else { 0.0 };
  }
  if p == 1.0 {
    return if k == n { 1.0 } else { 0.0 };
  }
  (ln_choose(n, k) + k * p.ln() + (n - k) * (1.0 - p).ln()).exp()
}

fn binom_cdf(k: f64, n: f64, p: f64) -> f64 {
  if p == 0.0 || k >= n {
    return 1.0;
  }
  if p == 1.0 {
    return 0.0;
  }
  // Sum the smaller side, from its largest term outwards until the terms no longer count
  // (about ten standard deviations, however large n is).
  let odds = p / (1.0 - p);
  if k <= n * p {
    let (mut i, mut term, mut total) = (k, binom_pmf(k, n, p), 0.0);
    while term > total * 1e-17 {
      total += term;
      term *= i / ((n - i + 1.0) * odds);
      i -= 1.0;
    }
    total.min(1.0)
  } else {
    let (mut i, mut total) = (k + 1.0, 0.0);
    let mut term = binom_pmf(i, n, p);
    while term > total * 1e-17 {
      total += term;
      term *= (n - i) * odds / (i + 1.0);
      i += 1.0;
    }
    (1.0 - total).max(0.0)
  }
}

/// Above this many trials ln Γ is too inexact for binomial probabilities (`#NUM!`).
const MAX_TRIALS: f64 = 1e10;

// ---- argument helpers

fn int(ctx: &Ctx, e: &Expr) -> Result<f64, ErrorKind> {
  Ok(num(ctx, e)?.trunc())
}

fn ok(x: f64) -> R {
  Ok(Value::number(x))
}

fn need(cond: bool) -> Result<(), ErrorKind> {
  if cond { Ok(()) } else { Err(ErrorKind::Num) }
}

/// Degrees of freedom: truncated, at least 1.
fn df_arg(ctx: &Ctx, e: &Expr) -> Result<f64, ErrorKind> {
  let df = int(ctx, e)?;
  need((1.0..=1e10).contains(&df))?;
  Ok(df)
}

fn mean(v: &[f64]) -> f64 {
  v.iter().sum::<f64>() / v.len() as f64
}

/// Sum of squared deviations from the mean.
fn devsq_of(v: &[f64]) -> f64 {
  let m = mean(v);
  v.iter().map(|x| (x - m).powi(2)).sum()
}

// ---- percentiles, ranks, mode

/// Linear interpolation at 0-based position `h` of sorted values.
fn at_position(v: &[f64], h: f64) -> f64 {
  let i = h.floor() as usize;
  if i + 1 >= v.len() {
    return v[v.len() - 1];
  }
  v[i] + (h - i as f64) * (v[i + 1] - v[i])
}

fn percentile_inc(v: &[f64], k: f64) -> R {
  need(!v.is_empty() && (0.0..=1.0).contains(&k))?;
  ok(at_position(v, (v.len() - 1) as f64 * k))
}

fn percentile_exc(v: &[f64], k: f64) -> R {
  let n = v.len() as f64;
  let h = (n + 1.0) * k - 1.0;
  need(!v.is_empty() && k > 0.0 && k < 1.0 && h >= 0.0 && h <= n - 1.0)?;
  ok(at_position(v, h))
}

pub fn percentile(ctx: &Ctx, args: &[Expr]) -> R {
  let v = sorted_numbers(ctx, &args[..1])?;
  percentile_inc(&v, num(ctx, &args[1])?)
}

pub fn percentile_x(ctx: &Ctx, args: &[Expr]) -> R {
  let v = sorted_numbers(ctx, &args[..1])?;
  percentile_exc(&v, num(ctx, &args[1])?)
}

pub fn quartile(ctx: &Ctx, args: &[Expr]) -> R {
  let v = sorted_numbers(ctx, &args[..1])?;
  let q = int(ctx, &args[1])?;
  need((0.0..=4.0).contains(&q))?;
  percentile_inc(&v, q / 4.0)
}

pub fn quartile_x(ctx: &Ctx, args: &[Expr]) -> R {
  let v = sorted_numbers(ctx, &args[..1])?;
  let q = int(ctx, &args[1])?;
  need((1.0..=3.0).contains(&q))?;
  percentile_exc(&v, q / 4.0)
}

/// PERCENTRANK(.INC/.EXC)(array, x, [significance]): the rank of x as a fraction, between
/// data values interpolated, truncated to `significance` digits (default 3).
fn percentrank_of(ctx: &Ctx, args: &[Expr], exclusive: bool) -> R {
  let v = sorted_numbers(ctx, &args[..1])?;
  let x = num(ctx, &args[1])?;
  let digits = match args.get(2) {
    Some(e) => int(ctx, e)?,
    None => 3.0,
  };
  need(digits >= 1.0 && !v.is_empty())?;
  if x < v[0] || x > v[v.len() - 1] {
    return Err(ErrorKind::NA);
  }
  let n = v.len() as f64;
  let rank = |a: f64| {
    let below = v.iter().filter(|y| **y < a).count() as f64;
    if exclusive {
      (below + 1.0) / (n + 1.0)
    } else if v.len() == 1 {
      1.0
    } else {
      below / (n - 1.0)
    }
  };
  let r = match v.iter().position(|y| *y >= x) {
    Some(i) if v[i] == x => rank(x),
    Some(i) => {
      let (a, b) = (v[i - 1], v[i]);
      rank(a) + (x - a) / (b - a) * (rank(b) - rank(a))
    }
    None => rank(x),
  };
  let scale = 10f64.powi(digits as i32);
  ok(((r * scale) + 1e-9).floor() / scale)
}

pub fn percentrank(ctx: &Ctx, args: &[Expr]) -> R {
  percentrank_of(ctx, args, false)
}

pub fn percentrank_x(ctx: &Ctx, args: &[Expr]) -> R {
  percentrank_of(ctx, args, true)
}

/// MODE(.SNGL): the most frequent number (the first one on ties); `#N/A` when none repeats.
pub fn mode(ctx: &Ctx, args: &[Expr]) -> R {
  let v = numbers(ctx, args)?;
  let mut best: Option<(f64, usize)> = None;
  for (i, x) in v.iter().enumerate() {
    if v[..i].contains(x) {
      continue;
    }
    let c = v.iter().filter(|y| *y == x).count();
    if c > 1 && best.is_none_or(|(_, b)| c > b) {
      best = Some((*x, c));
    }
  }
  best.map(|(x, _)| Value::Number(x)).ok_or(ErrorKind::NA)
}

// ---- means and moments

pub fn geomean(ctx: &Ctx, args: &[Expr]) -> R {
  let v = numbers(ctx, args)?;
  need(!v.is_empty() && v.iter().all(|x| *x > 0.0))?;
  ok((v.iter().map(|x| x.ln()).sum::<f64>() / v.len() as f64).exp())
}

pub fn harmean(ctx: &Ctx, args: &[Expr]) -> R {
  let v = numbers(ctx, args)?;
  need(!v.is_empty() && v.iter().all(|x| *x > 0.0))?;
  ok(v.len() as f64 / v.iter().map(|x| 1.0 / x).sum::<f64>())
}

pub fn avedev(ctx: &Ctx, args: &[Expr]) -> R {
  let v = numbers(ctx, args)?;
  need(!v.is_empty())?;
  let m = mean(&v);
  ok(v.iter().map(|x| (x - m).abs()).sum::<f64>() / v.len() as f64)
}

pub fn devsq(ctx: &Ctx, args: &[Expr]) -> R {
  let v = numbers(ctx, args)?;
  need(!v.is_empty())?;
  ok(devsq_of(&v))
}

/// Σ((x - mean) / sd)^k with the sample (or population) standard deviation.
fn moment(v: &[f64], k: i32, sample: bool) -> Result<f64, ErrorKind> {
  let n = v.len() as f64;
  let var = devsq_of(v) / if sample { n - 1.0 } else { n };
  if var == 0.0 {
    return Err(ErrorKind::Div0);
  }
  let (m, sd) = (mean(v), var.sqrt());
  Ok(v.iter().map(|x| ((x - m) / sd).powi(k)).sum())
}

pub fn skew(ctx: &Ctx, args: &[Expr]) -> R {
  let v = numbers(ctx, args)?;
  let n = v.len() as f64;
  if n < 3.0 {
    return Err(ErrorKind::Div0);
  }
  ok(n / ((n - 1.0) * (n - 2.0)) * moment(&v, 3, true)?)
}

pub fn skew_p(ctx: &Ctx, args: &[Expr]) -> R {
  let v = numbers(ctx, args)?;
  if v.is_empty() {
    return Err(ErrorKind::Div0);
  }
  ok(moment(&v, 3, false)? / v.len() as f64)
}

pub fn kurt(ctx: &Ctx, args: &[Expr]) -> R {
  let v = numbers(ctx, args)?;
  let n = v.len() as f64;
  if n < 4.0 {
    return Err(ErrorKind::Div0);
  }
  ok(
    n * (n + 1.0) / ((n - 1.0) * (n - 2.0) * (n - 3.0)) * moment(&v, 4, true)?
      - 3.0 * (n - 1.0).powi(2) / ((n - 2.0) * (n - 3.0)),
  )
}

fn covariance(ctx: &Ctx, args: &[Expr], sample: bool) -> R {
  let p = pairs(ctx, &args[0], &args[1])?;
  let n = p.len() as f64;
  if n == 0.0 || (sample && n < 2.0) {
    return Err(ErrorKind::Div0);
  }
  let my = p.iter().map(|q| q.0).sum::<f64>() / n;
  let mx = p.iter().map(|q| q.1).sum::<f64>() / n;
  let s: f64 = p.iter().map(|(y, x)| (x - mx) * (y - my)).sum();
  ok(s / if sample { n - 1.0 } else { n })
}

pub fn covariance_p(ctx: &Ctx, args: &[Expr]) -> R {
  covariance(ctx, args, false)
}

pub fn covariance_s(ctx: &Ctx, args: &[Expr]) -> R {
  covariance(ctx, args, true)
}

pub fn standardize(ctx: &Ctx, args: &[Expr]) -> R {
  let (x, m, sd) = (
    num(ctx, &args[0])?,
    num(ctx, &args[1])?,
    num(ctx, &args[2])?,
  );
  need(sd > 0.0)?;
  ok((x - m) / sd)
}

// ---- gamma function

pub fn gammaln(ctx: &Ctx, args: &[Expr]) -> R {
  let x = num(ctx, &args[0])?;
  need(x > 0.0)?;
  ok(ln_gamma(x))
}

pub fn gamma(ctx: &Ctx, args: &[Expr]) -> R {
  let x = num(ctx, &args[0])?;
  need(!(x <= 0.0 && x == x.trunc()))?;
  if x > 0.0 {
    return ok(ln_gamma(x).exp());
  }
  let s = (std::f64::consts::PI * x).sin();
  ok(std::f64::consts::PI / (s * ln_gamma(1.0 - x).exp()))
}

// ---- normal distribution

fn sd_arg(ctx: &Ctx, e: &Expr) -> Result<f64, ErrorKind> {
  let sd = num(ctx, e)?;
  need(sd > 0.0)?;
  Ok(sd)
}

/// NORM.DIST(x, mean, sd, cumulative); NORMDIST the same.
pub fn norm_dist(ctx: &Ctx, args: &[Expr]) -> R {
  let (x, m, sd) = (
    num(ctx, &args[0])?,
    num(ctx, &args[1])?,
    sd_arg(ctx, &args[2])?,
  );
  let z = (x - m) / sd;
  ok(if bool_arg(ctx, args, 3, true)? {
    norm_cdf(z)
  } else {
    norm_pdf(z) / sd
  })
}

/// NORM.S.DIST(z, cumulative); NORMSDIST(z) is cumulative.
pub fn norm_s_dist(ctx: &Ctx, args: &[Expr]) -> R {
  let z = num(ctx, &args[0])?;
  ok(if bool_arg(ctx, args, 1, true)? {
    norm_cdf(z)
  } else {
    norm_pdf(z)
  })
}

fn prob_arg(ctx: &Ctx, e: &Expr) -> Result<f64, ErrorKind> {
  let p = num(ctx, e)?;
  need(p > 0.0 && p < 1.0)?;
  Ok(p)
}

pub fn norm_inv_fn(ctx: &Ctx, args: &[Expr]) -> R {
  let (p, m, sd) = (
    prob_arg(ctx, &args[0])?,
    num(ctx, &args[1])?,
    sd_arg(ctx, &args[2])?,
  );
  ok(m + sd * norm_inv(p))
}

pub fn norm_s_inv(ctx: &Ctx, args: &[Expr]) -> R {
  ok(norm_inv(prob_arg(ctx, &args[0])?))
}

pub fn confidence_norm(ctx: &Ctx, args: &[Expr]) -> R {
  let (a, sd, n) = (
    prob_arg(ctx, &args[0])?,
    sd_arg(ctx, &args[1])?,
    int(ctx, &args[2])?,
  );
  need(n >= 1.0)?;
  ok(norm_inv(1.0 - a / 2.0) * sd / n.sqrt())
}

pub fn confidence_t(ctx: &Ctx, args: &[Expr]) -> R {
  let (a, sd, n) = (
    prob_arg(ctx, &args[0])?,
    sd_arg(ctx, &args[1])?,
    int(ctx, &args[2])?,
  );
  need(n >= 1.0)?;
  if n == 1.0 {
    return Err(ErrorKind::Div0);
  }
  ok(t_inv_2t(a, n - 1.0) * sd / n.sqrt())
}

// ---- t distribution

fn t_inv_left(p: f64, df: f64) -> f64 {
  invert(|t| t_cdf(t, df), p, -1.0, 1.0, false)
}

fn t_inv_2t(p: f64, df: f64) -> f64 {
  t_inv_left(1.0 - p / 2.0, df)
}

/// T.DIST(x, df, cumulative): left-tailed.
pub fn t_dist(ctx: &Ctx, args: &[Expr]) -> R {
  let (x, df) = (num(ctx, &args[0])?, df_arg(ctx, &args[1])?);
  ok(if bool_arg(ctx, args, 2, true)? {
    t_cdf(x, df)
  } else {
    t_pdf(x, df)
  })
}

pub fn t_dist_2t(ctx: &Ctx, args: &[Expr]) -> R {
  let (x, df) = (num(ctx, &args[0])?, df_arg(ctx, &args[1])?);
  need(x >= 0.0)?;
  ok(2.0 * (1.0 - t_cdf(x, df)))
}

pub fn t_dist_rt(ctx: &Ctx, args: &[Expr]) -> R {
  let (x, df) = (num(ctx, &args[0])?, df_arg(ctx, &args[1])?);
  ok(1.0 - t_cdf(x, df))
}

/// TDIST(x, df, tails): the old form (x >= 0, 1 or 2 tails).
pub fn tdist(ctx: &Ctx, args: &[Expr]) -> R {
  let (x, df, tails) = (
    num(ctx, &args[0])?,
    df_arg(ctx, &args[1])?,
    int(ctx, &args[2])?,
  );
  need(x >= 0.0 && (tails == 1.0 || tails == 2.0))?;
  ok(tails * (1.0 - t_cdf(x, df)))
}

pub fn t_inv(ctx: &Ctx, args: &[Expr]) -> R {
  let (p, df) = (prob_arg(ctx, &args[0])?, df_arg(ctx, &args[1])?);
  ok(t_inv_left(p, df))
}

/// T.INV.2T(p, df) and TINV: two-tailed, 0 < p <= 1.
pub fn t_inv_2t_fn(ctx: &Ctx, args: &[Expr]) -> R {
  let (p, df) = (num(ctx, &args[0])?, df_arg(ctx, &args[1])?);
  need(p > 0.0 && p <= 1.0)?;
  ok(t_inv_2t(p, df))
}

/// T.TEST(array1, array2, tails, type): type 1 paired, 2 equal variances, 3 unequal.
pub fn t_test(ctx: &Ctx, args: &[Expr]) -> R {
  let tails = int(ctx, &args[2])?;
  let kind = int(ctx, &args[3])?;
  need((tails == 1.0 || tails == 2.0) && (1.0..=3.0).contains(&kind))?;
  let (t, df) = if kind == 1.0 {
    let d: Vec<f64> = pairs(ctx, &args[0], &args[1])?
      .iter()
      .map(|(a, b)| a - b)
      .collect();
    let n = d.len() as f64;
    if n < 2.0 {
      return Err(ErrorKind::Div0);
    }
    let sd = (devsq_of(&d) / (n - 1.0)).sqrt();
    if sd == 0.0 {
      return Err(ErrorKind::Div0);
    }
    (mean(&d) / (sd / n.sqrt()), n - 1.0)
  } else {
    let a = numbers(ctx, &args[..1])?;
    let b = numbers(ctx, &args[1..2])?;
    let (n1, n2) = (a.len() as f64, b.len() as f64);
    if n1 < 2.0 || n2 < 2.0 {
      return Err(ErrorKind::Div0);
    }
    let (v1, v2) = (devsq_of(&a) / (n1 - 1.0), devsq_of(&b) / (n2 - 1.0));
    let diff = mean(&a) - mean(&b);
    if kind == 2.0 {
      let pooled = ((n1 - 1.0) * v1 + (n2 - 1.0) * v2) / (n1 + n2 - 2.0);
      let se = (pooled * (1.0 / n1 + 1.0 / n2)).sqrt();
      if se == 0.0 {
        return Err(ErrorKind::Div0);
      }
      (diff / se, n1 + n2 - 2.0)
    } else {
      let (s1, s2) = (v1 / n1, v2 / n2);
      if s1 + s2 == 0.0 {
        return Err(ErrorKind::Div0);
      }
      let df = (s1 + s2).powi(2) / (s1 * s1 / (n1 - 1.0) + s2 * s2 / (n2 - 1.0));
      (diff / (s1 + s2).sqrt(), df)
    }
  };
  ok(tails * (1.0 - t_cdf(t.abs(), df)))
}

// ---- chi-squared distribution

pub fn chisq_dist(ctx: &Ctx, args: &[Expr]) -> R {
  let (x, df) = (num(ctx, &args[0])?, df_arg(ctx, &args[1])?);
  need(x >= 0.0)?;
  ok(if bool_arg(ctx, args, 2, true)? {
    chisq_cdf(x, df)
  } else {
    chisq_pdf(x, df)
  })
}

/// CHISQ.DIST.RT and CHIDIST: the right tail.
pub fn chisq_dist_rt(ctx: &Ctx, args: &[Expr]) -> R {
  let (x, df) = (num(ctx, &args[0])?, df_arg(ctx, &args[1])?);
  need(x >= 0.0)?;
  ok(gamma_q(df / 2.0, x / 2.0))
}

pub fn chisq_inv(ctx: &Ctx, args: &[Expr]) -> R {
  let (p, df) = (num(ctx, &args[0])?, df_arg(ctx, &args[1])?);
  need((0.0..1.0).contains(&p))?;
  if p == 0.0 {
    return ok(0.0);
  }
  ok(invert(|x| chisq_cdf(x, df), p, 0.0, df.max(1.0), true))
}

/// CHISQ.INV.RT and CHIINV: the inverse of the right tail.
pub fn chisq_inv_rt(ctx: &Ctx, args: &[Expr]) -> R {
  let (p, df) = (num(ctx, &args[0])?, df_arg(ctx, &args[1])?);
  need(p > 0.0 && p <= 1.0)?;
  if p == 1.0 {
    return ok(0.0);
  }
  // The upper tail falls: invert 1 - Q directly on Q's terms for small p.
  ok(invert(
    |x| -gamma_q(df / 2.0, x / 2.0),
    -p,
    0.0,
    df.max(1.0),
    true,
  ))
}

// ---- discrete and exponential distributions

/// BINOM.DIST(successes, trials, probability, cumulative); BINOMDIST the same.
pub fn binom_dist(ctx: &Ctx, args: &[Expr]) -> R {
  let (k, n, p) = (
    int(ctx, &args[0])?,
    int(ctx, &args[1])?,
    num(ctx, &args[2])?,
  );
  need(n <= MAX_TRIALS && k >= 0.0 && k <= n && (0.0..=1.0).contains(&p))?;
  ok(if bool_arg(ctx, args, 3, true)? {
    binom_cdf(k, n, p)
  } else {
    binom_pmf(k, n, p)
  })
}

/// BINOM.INV(trials, probability, alpha): the smallest k whose cumulative probability is
/// at least alpha; CRITBINOM the same.
pub fn binom_inv(ctx: &Ctx, args: &[Expr]) -> R {
  let (n, p, a) = (
    int(ctx, &args[0])?,
    num(ctx, &args[1])?,
    num(ctx, &args[2])?,
  );
  need((0.0..=MAX_TRIALS).contains(&n) && (0.0..=1.0).contains(&p) && a > 0.0 && a < 1.0)?;
  let (mut lo, mut hi) = (0, n as u64);
  while lo < hi {
    let mid = lo + (hi - lo) / 2;
    if binom_cdf(mid as f64, n, p) >= a - 1e-12 {
      hi = mid;
    } else {
      lo = mid + 1;
    }
  }
  ok(lo as f64)
}

/// POISSON.DIST(x, mean, cumulative); POISSON the same.
pub fn poisson_dist(ctx: &Ctx, args: &[Expr]) -> R {
  let (x, m) = (int(ctx, &args[0])?, num(ctx, &args[1])?);
  need(x >= 0.0 && m >= 0.0)?;
  if m == 0.0 {
    return ok(if bool_arg(ctx, args, 2, true)? || x == 0.0 {
      1.0
    } else {
      0.0
    });
  }
  ok(if bool_arg(ctx, args, 2, true)? {
    gamma_q(x + 1.0, m)
  } else {
    (-m + x * m.ln() - ln_gamma(x + 1.0)).exp()
  })
}

/// EXPON.DIST(x, lambda, cumulative); EXPONDIST the same.
pub fn expon_dist(ctx: &Ctx, args: &[Expr]) -> R {
  let (x, l) = (num(ctx, &args[0])?, num(ctx, &args[1])?);
  need(x >= 0.0 && l > 0.0)?;
  ok(if bool_arg(ctx, args, 2, true)? {
    1.0 - (-l * x).exp()
  } else {
    l * (-l * x).exp()
  })
}

// ---- AGGREGATE

/// AGGREGATE(function, options, ref1, ...) / AGGREGATE(function, options, array, k):
/// functions 1..13 (`AVERAGE`, `COUNT`, `COUNTA`, `MAX`, `MIN`, `PRODUCT`, `STDEV.S`,
/// `STDEV.P`, `SUM`, `VAR.S`, `VAR.P`, `MEDIAN`, `MODE.SNGL`) over references, 14..19
/// (`LARGE`, `SMALL`, `PERCENTILE.INC`, `QUARTILE.INC`, `PERCENTILE.EXC`, `QUARTILE.EXC`)
/// over one array with k. Options: 0..3 skip nested `SUBTOTAL`/`AGGREGATE` cells, 1/3/5/7
/// hidden rows (by hand, filtered or in collapsed groups), 2/3/6/7 errors; 4 nothing.
pub fn aggregate(ctx: &Ctx, args: &[Expr]) -> R {
  let f = int(ctx, &args[0])?;
  let opt = match args.get(1).map(|e| ctx.eval(e)) {
    None | Some(Value::Empty) => 0.0,
    Some(v) => v.as_number()?.trunc(),
  };
  if !(1.0..=19.0).contains(&f) || !(0.0..=7.0).contains(&opt) {
    return Err(ErrorKind::Value);
  }
  let opt = opt as u8;
  let (skip_hidden, skip_errors, skip_nested) =
    (opt % 2 == 1, matches!(opt, 2 | 3 | 6 | 7), opt <= 3);
  let refs = if f >= 14.0 {
    if args.len() != 4 {
      return Err(ErrorKind::Value);
    }
    &args[2..3]
  } else {
    &args[2..]
  };
  let mut values = Vec::new();
  for a in refs {
    match ctx.reference(a) {
      Some(Ok((id, lo, hi))) => {
        let Some((lo, hi)) = ctx.used_part(id, lo, hi)? else {
          continue;
        };
        for row in lo.row..=hi.row {
          if skip_hidden && ctx.book.row_hidden(id, row) {
            continue;
          }
          for col in lo.col..=hi.col {
            let at = crate::address::CellAddr::new(col, row);
            if skip_nested && ctx.book.is_subtotal(id, at) {
              continue;
            }
            values.push(ctx.book.value(id, at));
          }
        }
      }
      Some(Err(e)) => return Err(e),
      None => values.extend(ctx.eval_array(a).values),
    }
  }
  if let Some(e) = values.iter().find_map(|v| match v {
    Value::Error(e) => Some(*e),
    _ => None,
  }) && !skip_errors
  {
    return Err(e);
  }
  let filled = values
    .iter()
    .filter(|v| !matches!(v, Value::Empty | Value::Error(_)))
    .count();
  let mut v: Vec<f64> = values
    .iter()
    .filter_map(|v| match v {
      Value::Number(n) => Some(*n),
      _ => None,
    })
    .collect();
  v.sort_by(f64::total_cmp);
  let n = v.len() as f64;
  let var = |sample: bool| -> Result<f64, ErrorKind> {
    let d = if sample { n - 1.0 } else { n };
    if d <= 0.0 {
      return Err(ErrorKind::Div0);
    }
    Ok(devsq_of(&v) / d)
  };
  let k = || match args.get(3) {
    Some(e) => num(ctx, e),
    None => Err(ErrorKind::Value),
  };
  match f as u8 {
    1 if v.is_empty() => Err(ErrorKind::Div0),
    1 => ok(mean(&v)),
    2 => ok(n),
    3 => ok(filled as f64),
    4 => ok(v.last().copied().unwrap_or(0.0)),
    5 => ok(v.first().copied().unwrap_or(0.0)),
    6 => ok(v.iter().product()),
    7 => ok(var(true)?.sqrt()),
    8 => ok(var(false)?.sqrt()),
    9 => ok(v.iter().sum()),
    10 => ok(var(true)?),
    11 => ok(var(false)?),
    12 if v.is_empty() => Err(ErrorKind::Num),
    12 => ok(at_position(&v, (n - 1.0) / 2.0)),
    13 => {
      let mut best: Option<(f64, usize)> = None;
      for x in values.iter().filter_map(|v| match v {
        Value::Number(n) => Some(*n),
        _ => None,
      }) {
        let c = v.iter().filter(|y| **y == x).count();
        if c > 1 && best.is_none_or(|(_, b)| c > b) {
          best = Some((x, c));
        }
      }
      best.map(|(x, _)| Value::Number(x)).ok_or(ErrorKind::NA)
    }
    14 | 15 => {
      let k = k()?.ceil();
      need(k >= 1.0 && k <= n)?;
      ok(if f == 14.0 {
        v[(n - k) as usize]
      } else {
        v[k as usize - 1]
      })
    }
    16 => percentile_inc(&v, k()?),
    17 => {
      let q = k()?.trunc();
      need((0.0..=4.0).contains(&q))?;
      percentile_inc(&v, q / 4.0)
    }
    18 => percentile_exc(&v, k()?),
    _ => {
      let q = k()?.trunc();
      need((1.0..=3.0).contains(&q))?;
      percentile_exc(&v, q / 4.0)
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn building_blocks() {
    assert!((ln_gamma(4.0) - 6f64.ln()).abs() < 1e-13);
    assert!((ln_gamma(0.5) - std::f64::consts::PI.sqrt().ln()).abs() < 1e-13);
    assert!((norm_cdf(1.96) - 0.975_002_104_851_780).abs() < 1e-14);
    assert!((norm_cdf(-5.0) - 2.866_515_718_791_939e-7).abs() < 1e-19);
    for p in [1e-10, 0.001, 0.3, 0.5, 0.9, 0.999_999] {
      assert!(
        (norm_cdf(norm_inv(p)) - p).abs() < 1e-14 * p.max(1e-3),
        "{p}"
      );
    }
    assert!((t_cdf(2.0, 5.0) - 0.949_030_260_585_070_9).abs() < 1e-13);
    assert!((chisq_cdf(3.0, 4.0) - 0.442_174_599_628_925_6).abs() < 1e-13);
  }
}
