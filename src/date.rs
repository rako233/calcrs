//! Dates and times as spreadsheet serial numbers: days since 1899-12-30, the fraction is the time of
//! day (serial 1 = 1900-01-01; the usual fictitious 1900-02-29 is not reproduced, so serials
//! before 1900-03-01 differ by one day from common spreadsheets).

use chrono::{Datelike, Local, NaiveDate, NaiveDateTime, NaiveTime, Timelike};

/// Kind of a typed literal that is not a plain number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiteralKind {
  Date,
  Time,
  DateTime,
  Percent,
}

fn epoch() -> NaiveDate {
  NaiveDate::from_ymd_opt(1899, 12, 30).expect("valid")
}

/// Serial number of a date (no time).
pub fn from_date(d: NaiveDate) -> f64 {
  (d - epoch()).num_days() as f64
}

pub fn from_datetime(dt: NaiveDateTime) -> f64 {
  from_date(dt.date()) + dt.time().num_seconds_from_midnight() as f64 / 86400.0
}

/// Date and time of a serial number; `None` outside year 1..9999.
pub fn to_datetime(serial: f64) -> Option<NaiveDateTime> {
  if !serial.is_finite() || !(-693_593.0..2_958_466.0).contains(&serial) {
    return None;
  }
  let days = serial.floor();
  // Round to whole seconds, carrying into the next day.
  let mut secs = ((serial - days) * 86400.0).round() as i64;
  let mut days = days as i64;
  if secs >= 86400 {
    secs -= 86400;
    days += 1;
  }
  let date = epoch().checked_add_signed(chrono::Duration::days(days))?;
  let time = NaiveTime::from_num_seconds_from_midnight_opt(secs as u32, 0)?;
  Some(date.and_time(time))
}

/// Serial number for a year/month/day like the usual DATE: months and days outside their range
/// roll over (`DATE(2026, 13, 1)` is 2027-01-01, day 0 is the last day of the previous month).
pub fn from_ymd(y: i64, m: i64, d: i64) -> Option<f64> {
  let months = y * 12 + (m - 1);
  let (y, m) = (months.div_euclid(12), months.rem_euclid(12) + 1);
  let first = NaiveDate::from_ymd_opt(i32::try_from(y).ok()?, m as u32, 1)?;
  let date = first.checked_add_signed(chrono::Duration::days(d - 1))?;
  Some(from_date(date))
}

pub fn now() -> f64 {
  from_datetime(Local::now().naive_local())
}

pub fn today() -> f64 {
  from_date(Local::now().date_naive())
}

/// Year, month, day of a serial number.
pub fn ymd(serial: f64) -> Option<(i32, u32, u32)> {
  let d = to_datetime(serial)?.date();
  Some((d.year(), d.month(), d.day()))
}

/// Hour, minute, second of a serial number.
pub fn hms(serial: f64) -> Option<(u32, u32, u32)> {
  let t = to_datetime(serial)?.time();
  Some((t.hour(), t.minute(), t.second()))
}

/// Day of the week, Monday = 0 .. Sunday = 6.
pub fn weekday_from_monday(serial: f64) -> Option<u32> {
  Some(to_datetime(serial)?.weekday().num_days_from_monday())
}

/// Typed dates, times and percentages: `2026-12-09`, `2026-12-09 14:30[:15]`, `14:30[:15]`,
/// `12.5%`. Returns the value and what kind of literal it was.
pub fn parse_literal(t: &str) -> Option<(f64, LiteralKind)> {
  let t = t.trim();
  if let Some(p) = t.strip_suffix('%') {
    let n = crate::value::parse_number(p.trim())?;
    return Some((n / 100.0, LiteralKind::Percent));
  }
  if let Ok(d) = NaiveDate::parse_from_str(t, "%Y-%m-%d") {
    return Some((from_date(d), LiteralKind::Date));
  }
  for f in [
    "%Y-%m-%d %H:%M:%S",
    "%Y-%m-%d %H:%M",
    "%Y-%m-%dT%H:%M:%S",
    "%Y-%m-%dT%H:%M",
  ] {
    if let Ok(dt) = NaiveDateTime::parse_from_str(t, f) {
      return Some((from_datetime(dt), LiteralKind::DateTime));
    }
  }
  for f in ["%H:%M:%S", "%H:%M"] {
    if let Ok(time) = NaiveTime::parse_from_str(t, f) {
      return Some((
        time.num_seconds_from_midnight() as f64 / 86400.0,
        LiteralKind::Time,
      ));
    }
  }
  None
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn serials() {
    let d = |y, m, d| NaiveDate::from_ymd_opt(y, m, d).unwrap();
    assert_eq!(
      from_date(d(1900, 3, 1)),
      61.0,
      "same as common spreadsheets from March 1900 on"
    );
    assert_eq!(from_date(d(2026, 12, 9)), 46365.0);
    assert_eq!(ymd(46365.75), Some((2026, 12, 9)));
    assert_eq!(hms(46365.75), Some((18, 0, 0)));
    assert_eq!(
      hms(0.999_999_9),
      Some((0, 0, 0)),
      "rounds into the next day"
    );
    assert_eq!(ymd(0.999_999_9), Some((1899, 12, 31)));
    assert_eq!(from_ymd(2026, 13, 1), from_ymd(2027, 1, 1));
    assert_eq!(from_ymd(2026, 3, 0), from_ymd(2026, 2, 28));
    assert_eq!(to_datetime(1e9), None);
  }

  #[test]
  fn literals() {
    assert_eq!(
      parse_literal("2026-12-09"),
      Some((46365.0, LiteralKind::Date))
    );
    assert_eq!(
      parse_literal("2026-12-09 18:00"),
      Some((46365.75, LiteralKind::DateTime))
    );
    assert_eq!(parse_literal("06:00"), Some((0.25, LiteralKind::Time)));
    assert_eq!(parse_literal("12.5%"), Some((0.125, LiteralKind::Percent)));
    assert_eq!(parse_literal("2026-13-01"), None);
    assert_eq!(parse_literal("abc%"), None);
  }
}
