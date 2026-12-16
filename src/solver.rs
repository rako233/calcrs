//! Goal seek and solver (see CLAUDE.md "Goal seek and solver"): numeric methods on a
//! function the app builds from cells (set the changing cells, read the result).

/// Find `x` with `f(x) ≈ 0`, starting at `x0`: secant steps; if they fail, search outward
/// for a sign change and bisect. `scale` sets the tolerance (|f| < 1e-9 · max(1, scale)).
pub fn goal_seek(f: &mut dyn FnMut(f64) -> f64, x0: f64, scale: f64) -> Option<f64> {
  // Aim for nearly full precision; accept 1e-9 (relative) when that cannot be reached.
  let tol = 1e-13 * scale.abs().max(1.0);
  let loose = 1e-9 * scale.abs().max(1.0);
  let good = |y: f64| y.is_finite() && y.abs() < tol;
  let mut best: Option<(f64, f64)> = None;
  let mut note = |x: f64, y: f64| {
    if y.is_finite() && best.is_none_or(|(_, b)| y.abs() < b.abs()) {
      best = Some((x, y));
    }
  };
  let (mut xa, mut fa) = (x0, f(x0));
  note(xa, fa);
  if good(fa) {
    return Some(xa);
  }
  let mut xb = if x0 == 0.0 { 1.0 } else { x0 * 1.01 };
  let mut fb = f(xb);
  for _ in 0..100 {
    note(xb, fb);
    if good(fb) {
      return Some(xb);
    }
    if !fa.is_finite() || !fb.is_finite() || fb == fa {
      break;
    }
    let xc = xb - fb * (xb - xa) / (fb - fa);
    if !xc.is_finite() {
      break;
    }
    (xa, fa) = (xb, fb);
    xb = xc;
    fb = f(xb);
  }
  if let Some((x, y)) = best
    && y.abs() < loose
  {
    return Some(x);
  }
  // A sign change around x0 (steps growing to both sides), then bisection.
  let f0 = f(x0);
  if !f0.is_finite() {
    return None;
  }
  let mut step = if x0 == 0.0 { 1.0 } else { x0.abs() * 0.01 };
  let mut bracket = None;
  'search: for _ in 0..80 {
    for x in [x0 + step, x0 - step] {
      let y = f(x);
      if y.is_finite() && y.signum() != f0.signum() {
        bracket = Some(if x > x0 {
          (x0, f0, x, y)
        } else {
          (x, y, x0, f0)
        });
        break 'search;
      }
    }
    step *= 2.0;
  }
  let (mut lo, mut flo, mut hi, _) = bracket?;
  for _ in 0..200 {
    let mid = (lo + hi) / 2.0;
    let fm = f(mid);
    if good(fm) {
      return Some(mid);
    }
    if fm.signum() == flo.signum() {
      (lo, flo) = (mid, fm);
    } else {
      hi = mid;
    }
  }
  let mid = (lo + hi) / 2.0;
  let y = f(mid);
  (y.is_finite() && y.abs() < loose).then_some(mid)
}

/// Minimize `f` from `x0` (Nelder–Mead, no derivatives) with at most `max_evals` calls;
/// returns the best point and its value.
pub fn minimize(f: &mut dyn FnMut(&[f64]) -> f64, x0: &[f64], max_evals: usize) -> (Vec<f64>, f64) {
  let n = x0.len();
  let mut evals = 0usize;
  let mut eval = |x: &[f64], evals: &mut usize| {
    *evals += 1;
    let y = f(x);
    if y.is_nan() { f64::INFINITY } else { y }
  };
  let mut best = (x0.to_vec(), eval(x0, &mut evals));
  // Restarts from the best point with a fresh simplex.
  for round in 0..6 {
    let scale = 0.1 / (round as f64 + 1.0);
    let mut simplex: Vec<(Vec<f64>, f64)> = vec![best.clone()];
    for i in 0..n {
      let mut x = best.0.clone();
      x[i] += if x[i] != 0.0 {
        x[i].abs() * scale.max(0.05) * 2.0
      } else {
        1.0
      };
      let y = eval(&x, &mut evals);
      simplex.push((x, y));
    }
    while evals < max_evals {
      simplex.sort_by(|a, b| a.1.total_cmp(&b.1));
      let spread = (simplex[n].1 - simplex[0].1).abs();
      if spread < 1e-14 * (1.0 + simplex[0].1.abs()) {
        let size: f64 = simplex[1..]
          .iter()
          .map(|(x, _)| {
            x.iter()
              .zip(&simplex[0].0)
              .map(|(a, b)| (a - b).abs())
              .sum::<f64>()
          })
          .fold(0.0, f64::max);
        if size < 1e-10 * (1.0 + simplex[0].0.iter().map(|v| v.abs()).sum::<f64>()) {
          break;
        }
      }
      let centroid: Vec<f64> = (0..n)
        .map(|j| simplex[..n].iter().map(|(x, _)| x[j]).sum::<f64>() / n as f64)
        .collect();
      let worst = simplex[n].clone();
      let along = |t: f64| -> Vec<f64> {
        (0..n)
          .map(|j| centroid[j] + t * (worst.0[j] - centroid[j]))
          .collect()
      };
      let xr = along(-1.0);
      let fr = eval(&xr, &mut evals);
      if fr < simplex[0].1 {
        let xe = along(-2.0);
        let fe = eval(&xe, &mut evals);
        simplex[n] = if fe < fr { (xe, fe) } else { (xr, fr) };
      } else if fr < simplex[n - 1].1 {
        simplex[n] = (xr, fr);
      } else {
        let (xc, fc) = if fr < worst.1 {
          let x = along(-0.5);
          let y = eval(&x, &mut evals);
          (x, y)
        } else {
          let x = along(0.5);
          let y = eval(&x, &mut evals);
          (x, y)
        };
        if fc < worst.1.min(fr) {
          simplex[n] = (xc, fc);
        } else {
          // Shrink towards the best point.
          let b = simplex[0].0.clone();
          for item in simplex.iter_mut().skip(1) {
            let x: Vec<f64> = item
              .0
              .iter()
              .zip(&b)
              .map(|(v, bv)| bv + 0.5 * (v - bv))
              .collect();
            let y = eval(&x, &mut evals);
            *item = (x, y);
          }
        }
      }
    }
    simplex.sort_by(|a, b| a.1.total_cmp(&b.1));
    let improved = simplex[0].1 < best.1 - 1e-12 * (1.0 + best.1.abs());
    if simplex[0].1 < best.1 {
      best = simplex[0].clone();
    }
    if (!improved && round > 0) || evals >= max_evals {
      break;
    }
  }
  best
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn goal_seek_finds_roots() {
    let x = goal_seek(&mut |x| x * x - 2.0, 1.0, 1.0).unwrap();
    assert!((x - 2f64.sqrt()).abs() < 1e-8, "{x}");
    // A step function needs the bracket search.
    let x = goal_seek(
      &mut |x| if x > 3.0 { 1.0 } else { -1.0 } * (x - 3.0).abs().max(1e-12),
      0.0,
      1.0,
    );
    assert!(x.is_some_and(|x| (x - 3.0).abs() < 1e-6), "{x:?}");
    assert_eq!(goal_seek(&mut |x| x * x + 1.0, 0.0, 1.0), None, "no root");
  }

  #[test]
  fn minimize_finds_minima() {
    // Rosenbrock: minimum at (1, 1).
    let (x, y) = minimize(
      &mut |v| (1.0 - v[0]).powi(2) + 100.0 * (v[1] - v[0] * v[0]).powi(2),
      &[-1.2, 1.0],
      20_000,
    );
    assert!(
      y < 1e-8 && (x[0] - 1.0).abs() < 1e-3 && (x[1] - 1.0).abs() < 1e-3,
      "{x:?} {y}"
    );
  }
}
