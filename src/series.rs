//! Fill series (see CLAUDE.md "Go to, Find, Fill"): continue start values like the usual ones
//! autofill. Numbers, dates, times and percentages continue linearly (dates by months when
//! the start values are whole months apart), weekday and month names cycle, text with a
//! trailing number counts on; anything else repeats.

use chrono::NaiveDate;

use crate::date::{self, LiteralKind};
use crate::value::{self, format_number};

const DAYS: [&str; 7] = [
  "monday",
  "tuesday",
  "wednesday",
  "thursday",
  "friday",
  "saturday",
  "sunday",
];
const MONTHS: [&str; 12] = [
  "january",
  "february",
  "march",
  "april",
  "may",
  "june",
  "july",
  "august",
  "september",
  "october",
  "november",
  "december",
];

/// The next `count` values after the literal start values `seeds` (cell contents, no
/// formulas), or `None` when they form no series (the caller repeats them).
pub fn extend(seeds: &[&str], count: usize) -> Option<Vec<String>> {
  if seeds.is_empty() {
    return None;
  }
  numbers(seeds, count)
    .or_else(|| literals(seeds, count))
    .or_else(|| names(seeds, count))
    .or_else(|| numbered_text(seeds, count))
}

/// Linear continuation (least squares like the usual trend; one value counts up by `single`).
fn linear(ys: &[f64], count: usize, single: f64) -> Vec<f64> {
  let n = ys.len();
  if n == 1 {
    return (1..=count).map(|k| ys[0] + k as f64 * single).collect();
  }
  let mean_x = (n - 1) as f64 / 2.0;
  let mean_y = ys.iter().sum::<f64>() / n as f64;
  let (mut sxy, mut sxx) = (0.0, 0.0);
  for (i, y) in ys.iter().enumerate() {
    let dx = i as f64 - mean_x;
    sxy += dx * (y - mean_y);
    sxx += dx * dx;
  }
  let slope = sxy / sxx;
  (n..n + count)
    .map(|x| {
      let v = mean_y + slope * (x as f64 - mean_x);
      // Drop floating point noise (0.1 + 0.2 steps).
      (v * 1e10).round() / 1e10
    })
    .collect()
}

fn numbers(seeds: &[&str], count: usize) -> Option<Vec<String>> {
  let ys: Option<Vec<f64>> = seeds
    .iter()
    .map(|s| value::parse_number(s.trim()))
    .collect();
  Some(
    linear(&ys?, count, 1.0)
      .into_iter()
      .map(format_number)
      .collect(),
  )
}

/// Dates, times, date and times, percentages, all of the same kind.
fn literals(seeds: &[&str], count: usize) -> Option<Vec<String>> {
  let parsed: Option<Vec<(f64, LiteralKind)>> =
    seeds.iter().map(|s| date::parse_literal(s)).collect();
  let parsed = parsed?;
  let kind = parsed[0].1;
  if parsed.iter().any(|(_, k)| *k != kind) {
    return None;
  }
  let ys: Vec<f64> = parsed.iter().map(|(n, _)| *n).collect();
  if kind == LiteralKind::Date
    && let Some(out) = month_steps(&ys, count)
  {
    return Some(out);
  }
  let with_seconds = seeds.iter().any(|s| s.trim().matches(':').count() == 2);
  // A single value: a day, an hour, a percentage point.
  let single = match kind {
    LiteralKind::Time => 1.0 / 24.0,
    LiteralKind::Percent => 0.01,
    _ => 1.0,
  };
  linear(&ys, count, single)
    .into_iter()
    .map(|n| match kind {
      LiteralKind::Percent => Some(format!("{}%", format_number(n * 100.0))),
      _ => {
        let p = date::parts(n)?;
        let (y, mo, d) = p.ymd;
        let (h, mi, s) = p.hms;
        let time = if with_seconds {
          format!("{h:02}:{mi:02}:{s:02}")
        } else {
          format!("{h:02}:{mi:02}")
        };
        let day = format!("{y:04}-{mo:02}-{d:02}");
        Some(match kind {
          LiteralKind::Date => day,
          LiteralKind::Time => time,
          _ => format!("{day} {time}"),
        })
      }
    })
    .collect()
}

/// Dates on the same day of the month (or all month ends), a constant number of months
/// apart: continue by that many months (the day is clamped to the month's length).
fn month_steps(ys: &[f64], count: usize) -> Option<Vec<String>> {
  if ys.len() < 2 || ys.iter().any(|y| y.fract() != 0.0) {
    return None;
  }
  let ymds: Option<Vec<(i32, u32, u32)>> = ys.iter().map(|y| date::ymd(*y)).collect();
  let ymds = ymds?;
  let month_end = |(y, m, d): (i32, u32, u32)| d == days_in_month(y, m);
  let day = ymds[0].2;
  let all_ends = ymds.iter().all(|x| month_end(*x));
  if !all_ends && ymds.iter().any(|x| x.2 != day) {
    return None;
  }
  let index = |(y, m, _): (i32, u32, u32)| y as i64 * 12 + m as i64 - 1;
  let step = index(ymds[1]) - index(ymds[0]);
  if step == 0 || ymds.windows(2).any(|w| index(w[1]) - index(w[0]) != step) {
    return None;
  }
  let last = index(ymds[ymds.len() - 1]);
  (1..=count as i64)
    .map(|k| {
      let i = last + k * step;
      let (y, m) = (i.div_euclid(12) as i32, i.rem_euclid(12) as u32 + 1);
      if !(1..=9999).contains(&y) {
        return None;
      }
      let dim = days_in_month(y, m);
      let d = if all_ends { dim } else { day.min(dim) };
      Some(format!("{y:04}-{m:02}-{d:02}"))
    })
    .collect()
}

fn days_in_month(y: i32, m: u32) -> u32 {
  if (y, m) == (1900, 2) {
    return 29; // the usual 1900-02-29
  }
  let (ny, nm) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
  let first = |y, m| NaiveDate::from_ymd_opt(y, m, 1);
  match (first(y, m), first(ny, nm)) {
    (Some(a), Some(b)) => (b - a).num_days() as u32,
    _ => 31,
  }
}

/// Weekday or month names, full (`Monday`) or abbreviated to three letters (`Mon`), in the
/// letter case of the first value.
fn names(seeds: &[&str], count: usize) -> Option<Vec<String>> {
  let lower: Vec<String> = seeds.iter().map(|s| s.trim().to_lowercase()).collect();
  let first = seeds[0].trim();
  for list in [&DAYS[..], &MONTHS[..]] {
    for short in [false, true] {
      let name = |i: usize| {
        if short {
          list[i][..3].to_string()
        } else {
          list[i].to_string()
        }
      };
      let idx: Option<Vec<usize>> = lower
        .iter()
        .map(|s| (0..list.len()).find(|&i| name(i) == *s))
        .collect();
      let Some(idx) = idx else { continue };
      let n = list.len() as i64;
      let step = match idx.len() {
        1 => 1,
        _ => (idx[1] as i64 - idx[0] as i64).rem_euclid(n),
      };
      let last = idx[idx.len() - 1] as i64;
      let case = |s: String| {
        if first.chars().all(|c| c.is_uppercase()) {
          s.to_uppercase()
        } else if first.starts_with(char::is_uppercase) {
          let mut c = s.chars();
          c.next()
            .map(|f| f.to_uppercase().chain(c).collect())
            .unwrap_or_default()
        } else {
          s
        }
      };
      return Some(
        (1..=count as i64)
          .map(|k| case(name((last + k * step).rem_euclid(n) as usize)))
          .collect(),
      );
    }
  }
  None
}

/// Text with the same prefix and a trailing number (`Item 1`, `Q01`): the number counts on
/// by the step of the start values (1 for a single one), keeping leading zeros.
fn numbered_text(seeds: &[&str], count: usize) -> Option<Vec<String>> {
  fn split(s: &str) -> Option<(&str, &str)> {
    let digits = s.len() - s.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    let (prefix, num) = s.split_at(s.len() - digits);
    (digits > 0 && !prefix.is_empty()).then_some((prefix, num))
  }
  let parts: Option<Vec<(&str, &str)>> = seeds.iter().map(|s| split(s)).collect();
  let parts = parts?;
  let prefix = parts[0].0;
  if parts.iter().any(|(p, _)| *p != prefix) {
    return None;
  }
  let nums: Option<Vec<i64>> = parts.iter().map(|(_, n)| n.parse().ok()).collect();
  let nums = nums?;
  let step = match nums.len() {
    1 => 1,
    n => {
      let total = nums[n - 1] - nums[0];
      if total % (n as i64 - 1) != 0 {
        return None;
      }
      total / (n as i64 - 1)
    }
  };
  let width = parts[0].1.len();
  let last = nums[nums.len() - 1];
  (1..=count as i64)
    .map(|k| {
      let v = last + k * step;
      (v >= 0).then(|| format!("{prefix}{v:0width$}"))
    })
    .collect()
}

#[cfg(test)]
mod tests {
  use super::*;

  fn ext(seeds: &[&str], n: usize) -> Option<Vec<String>> {
    extend(seeds, n)
  }

  fn v(xs: &[&str]) -> Option<Vec<String>> {
    Some(xs.iter().map(|s| s.to_string()).collect())
  }

  #[test]
  fn numbers_continue_linearly() {
    assert_eq!(ext(&["1"], 3), v(&["2", "3", "4"]));
    assert_eq!(ext(&["1", "3"], 2), v(&["5", "7"]));
    assert_eq!(ext(&["0.1", "0.2"], 2), v(&["0.3", "0.4"]));
    assert_eq!(ext(&["10", "8"], 2), v(&["6", "4"]));
    assert_eq!(ext(&["1", "2", "4"], 1), v(&["5.3333333333"]), "best fit");
  }

  #[test]
  fn dates_times_percent() {
    assert_eq!(
      ext(&["2026-12-30"], 3),
      v(&["2026-12-31", "2027-01-01", "2027-01-02"])
    );
    assert_eq!(
      ext(&["2026-01-31", "2026-02-28"], 2),
      v(&["2026-03-31", "2026-04-30"])
    );
    assert_eq!(
      ext(&["2026-01-15", "2026-04-15"], 1),
      v(&["2026-07-15"]),
      "quarters"
    );
    assert_eq!(
      ext(&["2026-01-01", "2026-01-08"], 1),
      v(&["2026-01-15"]),
      "weeks"
    );
    assert_eq!(ext(&["2026-01-31", "2026-03-31"], 1), v(&["2026-05-31"]));
    assert_eq!(
      ext(&["2024-02-29", "2025-02-28"], 1),
      v(&["2026-02-28"]),
      "years"
    );
    assert_eq!(ext(&["08:00", "08:30"], 2), v(&["09:00", "09:30"]));
    assert_eq!(
      ext(&["2026-12-09 23:00:00"], 1),
      v(&["2026-12-10 23:00:00"])
    );
    assert_eq!(ext(&["23:00"], 2), v(&["00:00", "01:00"]), "hours");
    assert_eq!(ext(&["10%", "20%"], 1), v(&["30%"]));
    assert_eq!(ext(&["10%"], 1), v(&["11%"]));
    assert_eq!(ext(&["2026-01-01", "10%"], 1), None, "mixed kinds repeat");
  }

  #[test]
  fn names_and_numbered_text() {
    assert_eq!(ext(&["Mon"], 2), v(&["Tue", "Wed"]));
    assert_eq!(ext(&["friday"], 3), v(&["saturday", "sunday", "monday"]));
    assert_eq!(ext(&["JAN", "MAR"], 2), v(&["MAY", "JUL"]));
    assert_eq!(ext(&["November"], 2), v(&["December", "January"]));
    assert_eq!(ext(&["Item 1"], 2), v(&["Item 2", "Item 3"]));
    assert_eq!(ext(&["Q01", "Q03"], 1), v(&["Q05"]));
    assert_eq!(ext(&["a"], 2), None);
    assert_eq!(ext(&["a1", "b2"], 1), None);
    assert_eq!(ext(&["x5", "x3"], 3), None, "below zero");
  }
}
