//! Dates and times as spreadsheet serial numbers: days since 1899-12-30, the fraction is the time of
//! day. Like common spreadsheets, serial 1 is 1900-01-01 and serial 60 the fictitious 1900-02-29, so serials
//! match common spreadsheets everywhere; dates before 1900 (not possible in common spreadsheets) continue below 1.

use chrono::{Datelike, Local, NaiveDate, NaiveDateTime, NaiveTime, Timelike};

/// Kind of a typed literal that is not a plain number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiteralKind {
  Date,
  Time,
  DateTime,
  Percent,
}

/// How dates are shown and typed (global setting `number.date_format`). ISO input is always
/// accepted too.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DateStyle {
  Iso,
  DayDot,
  DaySlash,
  MonthSlash,
}

impl DateStyle {
  pub const ALL: [DateStyle; 4] = [
    DateStyle::Iso,
    DateStyle::DayDot,
    DateStyle::DaySlash,
    DateStyle::MonthSlash,
  ];

  /// Name in the config.
  pub fn name(self) -> &'static str {
    match self {
      DateStyle::Iso => "yyyy-mm-dd",
      DateStyle::DayDot => "dd.mm.yyyy",
      DateStyle::DaySlash => "dd/mm/yyyy",
      DateStyle::MonthSlash => "mm/dd/yyyy",
    }
  }

  pub fn parse(s: &str) -> Option<Self> {
    Self::ALL
      .into_iter()
      .find(|k| k.name().eq_ignore_ascii_case(s.trim()))
  }

  fn chrono(self) -> &'static str {
    match self {
      DateStyle::Iso => "%Y-%m-%d",
      DateStyle::DayDot => "%d.%m.%Y",
      DateStyle::DaySlash => "%d/%m/%Y",
      DateStyle::MonthSlash => "%m/%d/%Y",
    }
  }

  /// Show a calendar date in this style.
  pub fn show(self, (y, m, d): (i32, u32, u32)) -> String {
    match self {
      DateStyle::Iso => format!("{y:04}-{m:02}-{d:02}"),
      DateStyle::DayDot => format!("{d:02}.{m:02}.{y:04}"),
      DateStyle::DaySlash => format!("{d:02}/{m:02}/{y:04}"),
      DateStyle::MonthSlash => format!("{m:02}/{d:02}/{y:04}"),
    }
  }
}

/// Calendar date and time of a serial number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Parts {
  pub ymd: (i32, u32, u32),
  pub hms: (u32, u32, u32),
}

fn epoch() -> NaiveDate {
  NaiveDate::from_ymd_opt(1899, 12, 30).expect("valid")
}

/// Before 1900-03-01 common spreadsheets count from 1899-12-31 (serial 60 is its 1900-02-29).
fn early_epoch() -> NaiveDate {
  NaiveDate::from_ymd_opt(1899, 12, 31).expect("valid")
}

fn march_1900() -> NaiveDate {
  NaiveDate::from_ymd_opt(1900, 3, 1).expect("valid")
}

/// Serial number of a date (no time).
pub fn from_date(d: NaiveDate) -> f64 {
  let base = if d >= march_1900() {
    epoch()
  } else {
    early_epoch()
  };
  (d - base).num_days() as f64
}

pub fn from_datetime(dt: NaiveDateTime) -> f64 {
  from_date(dt.date()) + dt.time().num_seconds_from_midnight() as f64 / 86400.0
}

/// Date and time of a serial number; `None` outside year 1..9999. Serial 60 is 1900-02-29.
pub fn parts(serial: f64) -> Option<Parts> {
  if !serial.is_finite() || serial.abs() > 1e7 {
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
  let ymd = if days == 60 {
    (1900, 2, 29)
  } else {
    let base = if days > 60 { epoch() } else { early_epoch() };
    let d = base.checked_add_signed(chrono::Duration::days(days))?;
    (d.year(), d.month(), d.day())
  };
  if !(1..=9999).contains(&ymd.0) {
    return None;
  }
  let secs = secs as u32;
  Some(Parts {
    ymd,
    hms: (secs / 3600, secs / 60 % 60, secs % 60),
  })
}

/// Serial number for a year/month/day like the usual DATE: months and days outside their range
/// roll over (`DATE(2026, 13, 1)` is 2027-01-01, day 0 is the last day of the previous month);
/// days count in serial numbers, so `DATE(1900, 2, 29)` is the usual serial 60.
pub fn from_ymd(y: i64, m: i64, d: i64) -> Option<f64> {
  let months = y.checked_mul(12)?.checked_add(m.checked_sub(1)?)?;
  let (y, m) = (months.div_euclid(12), months.rem_euclid(12) + 1);
  let first = NaiveDate::from_ymd_opt(i32::try_from(y).ok()?, m as u32, 1)?;
  let serial = from_date(first) + (d as f64 - 1.0);
  parts(serial).map(|_| serial)
}

pub fn now() -> f64 {
  from_datetime(Local::now().naive_local())
}

pub fn today() -> f64 {
  from_date(Local::now().date_naive())
}

/// Year, month, day of a serial number.
pub fn ymd(serial: f64) -> Option<(i32, u32, u32)> {
  Some(parts(serial)?.ymd)
}

/// Hour, minute, second of a serial number.
pub fn hms(serial: f64) -> Option<(u32, u32, u32)> {
  Some(parts(serial)?.hms)
}

/// Day of the week, Monday = 0 .. Sunday = 6. Counted on serials like common spreadsheets (so 1900-01-01,
/// serial 1, is a Sunday there and here).
pub fn weekday_from_monday(serial: f64) -> Option<u32> {
  parts(serial)?;
  let day = serial.floor() as i64;
  // Before serial 1 the real calendar (from 1899-12-31 backwards).
  let shift = if day < 1 { 6 } else { 5 };
  Some((day + shift).rem_euclid(7) as u32)
}

/// Typed dates, times and percentages: `2026-12-09`, `2026-12-09 14:30[:15]`, `14:30[:15]`,
/// `12.5%`. Returns the value and what kind of literal it was.
pub fn parse_literal(t: &str) -> Option<(f64, LiteralKind)> {
  let t = t.trim();
  if let Some(p) = t.strip_suffix('%') {
    let n = crate::value::parse_number(p.trim())?;
    return Some((n / 100.0, LiteralKind::Percent));
  }
  parse_date_time(t, DateStyle::Iso)
}

/// A date, date and time, or time in `style` (`09.12.2026 14:30`); `1900-02-29` is serial 60.
fn parse_date_time(t: &str, style: DateStyle) -> Option<(f64, LiteralKind)> {
  let date = |s: &str| {
    if s == style.show((1900, 2, 29)) {
      return Some(60.0);
    }
    NaiveDate::parse_from_str(s, style.chrono())
      .ok()
      .filter(|d| (1..=9999).contains(&d.year()))
      .map(from_date)
  };
  let time = |s: &str| {
    ["%H:%M:%S", "%H:%M"]
      .iter()
      .find_map(|f| NaiveTime::parse_from_str(s, f).ok())
      .map(|t| t.num_seconds_from_midnight() as f64 / 86400.0)
  };
  if let Some(d) = date(t) {
    return Some((d, LiteralKind::Date));
  }
  if let Some((d, tm)) = t.split_once([' ', 'T'])
    && let (Some(d), Some(tm)) = (date(d), time(tm.trim_start()))
  {
    return Some((d + tm, LiteralKind::DateTime));
  }
  time(t).map(|n| (n, LiteralKind::Time))
}

/// Typed input in the configured date style converted to ISO for storing (`09.12.2026 14:30`
/// -> `2026-12-09 14:30`); `None` when it is not a date in that style.
pub fn canonicalize(t: &str, style: DateStyle) -> Option<String> {
  if style == DateStyle::Iso {
    return None;
  }
  let t = t.trim();
  let (n, kind) = parse_date_time(t, style)?;
  let p = parts(n)?;
  let date = DateStyle::Iso.show(p.ymd);
  Some(match kind {
    LiteralKind::Date => date,
    // Keep the typed time as it was.
    LiteralKind::DateTime => {
      let (_, tm) = t.split_once([' ', 'T'])?;
      format!("{date} {}", tm.trim_start())
    }
    _ => return None,
  })
}

/// An ISO date literal shown in `style` for editing (`2026-12-09 14:30` -> `09.12.2026 14:30`);
/// anything else unchanged.
pub fn localize(raw: &str, style: DateStyle) -> String {
  if style == DateStyle::Iso {
    return raw.to_string();
  }
  match parse_date_time(raw.trim(), DateStyle::Iso) {
    Some((n, kind @ (LiteralKind::Date | LiteralKind::DateTime))) => {
      let Some(p) = parts(n) else {
        return raw.to_string();
      };
      let t = raw.trim();
      let rest = match (kind, t.find([' ', 'T'])) {
        (LiteralKind::DateTime, Some(i)) => &t[i..],
        _ => "",
      };
      format!("{}{rest}", style.show(p.ymd))
    }
    _ => raw.to_string(),
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn serials() {
    let d = |y, m, d| NaiveDate::from_ymd_opt(y, m, d).unwrap();
    assert_eq!(from_date(d(1900, 3, 1)), 61.0);
    assert_eq!(from_date(d(1900, 1, 1)), 1.0, "like common spreadsheets");
    assert_eq!(from_date(d(1900, 2, 28)), 59.0);
    assert_eq!(ymd(60.0), Some((1900, 2, 29)), "the usual fictitious day");
    assert_eq!(ymd(61.0), Some((1900, 3, 1)));
    assert_eq!(ymd(1.0), Some((1900, 1, 1)));
    assert_eq!(ymd(0.0), Some((1899, 12, 31)));
    assert_eq!(ymd(-1.0), Some((1899, 12, 30)));
    assert_eq!(from_date(d(1899, 12, 30)), -1.0);
    assert_eq!(from_date(d(2026, 12, 9)), 46365.0);
    assert_eq!(ymd(46365.75), Some((2026, 12, 9)));
    assert_eq!(hms(46365.75), Some((18, 0, 0)));
    assert_eq!(
      hms(0.999_999_9),
      Some((0, 0, 0)),
      "rounds into the next day"
    );
    assert_eq!(ymd(0.999_999_9), Some((1900, 1, 1)));
    assert_eq!(from_ymd(2026, 13, 1), from_ymd(2027, 1, 1));
    assert_eq!(from_ymd(2026, 3, 0), from_ymd(2026, 2, 28));
    assert_eq!(from_ymd(1900, 2, 29), Some(60.0));
    assert_eq!(from_ymd(1900, 3, 0), Some(60.0));
    assert_eq!(from_ymd(1900, 1, 1), Some(1.0));
    assert_eq!(from_ymd(10000, 1, 1), None);
    assert_eq!(ymd(1e9), None);
    assert_eq!(ymd(from_date(d(1, 1, 1))), Some((1, 1, 1)));
    assert_eq!(ymd(from_date(d(1, 1, 1)) - 1.0), None);
    // 2026-12-09 is a Wednesday; the usual 1900-01-01 a Sunday.
    assert_eq!(weekday_from_monday(46365.0), Some(2));
    assert_eq!(weekday_from_monday(1.0), Some(6));
    assert_eq!(
      weekday_from_monday(61.0),
      Some(3),
      "1900-03-01 was a Thursday"
    );
    assert_eq!(weekday_from_monday(0.0), Some(6), "1899-12-31 was a Sunday");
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
    assert_eq!(parse_literal("1900-02-29"), Some((60.0, LiteralKind::Date)));
    assert_eq!(parse_literal("06:00"), Some((0.25, LiteralKind::Time)));
    assert_eq!(parse_literal("12.5%"), Some((0.125, LiteralKind::Percent)));
    assert_eq!(parse_literal("2026-13-01"), None);
    assert_eq!(parse_literal("abc%"), None);
  }

  #[test]
  fn styles() {
    let dot = DateStyle::DayDot;
    assert_eq!(DateStyle::parse("DD.MM.YYYY"), Some(dot));
    assert_eq!(dot.show((2026, 12, 9)), "09.12.2026");
    assert_eq!(
      canonicalize("09.12.2026", dot).as_deref(),
      Some("2026-12-09")
    );
    assert_eq!(
      canonicalize(" 9.12.2026 14:30", dot).as_deref(),
      Some("2026-12-09 14:30")
    );
    assert_eq!(canonicalize("2026-12-09", dot), None, "ISO is stored as is");
    assert_eq!(canonicalize("1.5", dot), None);
    assert_eq!(
      canonicalize("12/09/2026", DateStyle::MonthSlash).as_deref(),
      Some("2026-12-09")
    );
    assert_eq!(localize("2026-12-09", dot), "09.12.2026");
    assert_eq!(localize("2026-12-09 14:30", dot), "09.12.2026 14:30");
    assert_eq!(localize("14:30", dot), "14:30");
    assert_eq!(localize("=A1", dot), "=A1");
    assert_eq!(localize("2026-12-09", DateStyle::Iso), "2026-12-09");
  }
}
