//! Cell values, type coercion and display formatting.

use std::cmp::Ordering;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
  Div0,
  Value,
  Ref,
  Name,
  Num,
  Circ,
  Parse,
  /// Value not available (a lookup found nothing).
  NA,
  /// An array result cannot spill: the cells it needs are not empty.
  Spill,
  /// A calculation that cannot give a value (an empty FILTER, a LAMBDA left uncalled).
  Calc,
}

impl ErrorKind {
  pub fn as_str(self) -> &'static str {
    match self {
      ErrorKind::Div0 => "#DIV/0!",
      ErrorKind::Value => "#VALUE!",
      ErrorKind::Ref => "#REF!",
      ErrorKind::Name => "#NAME?",
      ErrorKind::Num => "#NUM!",
      ErrorKind::Circ => "#CIRC!",
      ErrorKind::Parse => "#PARSE!",
      ErrorKind::NA => "#N/A",
      ErrorKind::Spill => "#SPILL!",
      ErrorKind::Calc => "#CALC!",
    }
  }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub enum Value {
  #[default]
  Empty,
  Number(f64),
  Text(String),
  Bool(bool),
  Error(ErrorKind),
}

impl Value {
  /// Interpret non-formula cell content: number, boolean or text. A leading `'` forces text.
  pub fn from_literal(raw: &str) -> Value {
    if let Some(rest) = raw.strip_prefix('\'') {
      return Value::Text(rest.to_string());
    }
    let t = raw.trim();
    if raw.is_empty() {
      Value::Empty
    } else if let Some(n) = parse_number(t) {
      Value::Number(n)
    } else if let Some((n, _)) = crate::date::parse_literal(t) {
      // Dates, times and percentages are numbers (see `date`).
      Value::Number(n)
    } else if t.eq_ignore_ascii_case("TRUE") {
      Value::Bool(true)
    } else if t.eq_ignore_ascii_case("FALSE") {
      Value::Bool(false)
    } else {
      Value::Text(raw.to_string())
    }
  }

  /// A number result; NaN and infinity become `#NUM!`.
  pub fn number(n: f64) -> Value {
    if n.is_finite() {
      Value::Number(n)
    } else {
      Value::Error(ErrorKind::Num)
    }
  }

  pub fn as_number(&self) -> Result<f64, ErrorKind> {
    match self {
      Value::Empty => Ok(0.0),
      Value::Number(n) => Ok(*n),
      Value::Bool(b) => Ok(if *b { 1.0 } else { 0.0 }),
      // Text that is a number, date, time or percentage converts ("2026-12-09" + 1).
      Value::Text(s) => parse_number(s.trim())
        .or_else(|| crate::date::parse_literal(s).map(|(n, _)| n))
        .ok_or(ErrorKind::Value),
      Value::Error(e) => Err(*e),
    }
  }

  pub fn as_text(&self) -> Result<String, ErrorKind> {
    match self {
      Value::Error(e) => Err(*e),
      v => Ok(v.display()),
    }
  }

  pub fn as_bool(&self) -> Result<bool, ErrorKind> {
    match self {
      Value::Empty => Ok(false),
      Value::Number(n) => Ok(*n != 0.0),
      Value::Bool(b) => Ok(*b),
      Value::Text(s) if s.trim().eq_ignore_ascii_case("TRUE") => Ok(true),
      Value::Text(s) if s.trim().eq_ignore_ascii_case("FALSE") => Ok(false),
      Value::Text(_) => Err(ErrorKind::Value),
      Value::Error(e) => Err(*e),
    }
  }

  pub fn display(&self) -> String {
    match self {
      Value::Empty => String::new(),
      Value::Number(n) => format_number(*n),
      Value::Text(s) => s.clone(),
      Value::Bool(true) => "TRUE".into(),
      Value::Bool(false) => "FALSE".into(),
      Value::Error(e) => e.as_str().into(),
    }
  }
}

/// Compare like common spreadsheets: numbers < text < booleans; text case-insensitive. Empty takes the type of
/// the other side (0, "" or FALSE).
pub fn compare(a: &Value, b: &Value) -> Result<Ordering, ErrorKind> {
  fn rank(v: &Value) -> u8 {
    match v {
      Value::Number(_) | Value::Empty => 0,
      Value::Text(_) => 1,
      _ => 2,
    }
  }
  let empty_as = |other: &Value| match other {
    Value::Text(_) => Value::Text(String::new()),
    Value::Bool(_) => Value::Bool(false),
    _ => Value::Number(0.0),
  };
  let a = if *a == Value::Empty {
    empty_as(b)
  } else {
    a.clone()
  };
  let b = if b == &Value::Empty {
    empty_as(&a)
  } else {
    b.clone()
  };
  Ok(match (&a, &b) {
    (Value::Error(e), _) | (_, Value::Error(e)) => return Err(*e),
    (Value::Number(x), Value::Number(y)) => x.partial_cmp(y).unwrap_or(Ordering::Equal),
    (Value::Text(x), Value::Text(y)) => x.to_lowercase().cmp(&y.to_lowercase()),
    (Value::Bool(x), Value::Bool(y)) => x.cmp(y),
    _ => rank(&a).cmp(&rank(&b)),
  })
}

/// Strict number parsing: digits, one optional decimal point and exponent. Rejects `inf`, `NaN`.
pub fn parse_number(s: &str) -> Option<f64> {
  if !s.bytes().any(|b| b.is_ascii_digit())
    || !s
      .bytes()
      .all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'e' | b'E' | b'+' | b'-'))
  {
    return None;
  }
  s.parse::<f64>().ok().filter(|n| n.is_finite())
}

pub fn format_number(n: f64) -> String {
  if n == 0.0 {
    return "0".into();
  }
  let a = n.abs();
  if !(1e-9..1e15).contains(&a) {
    return format!("{n:e}");
  }
  let s = format!("{n:.10}");
  let s = s.trim_end_matches('0').trim_end_matches('.');
  s.to_string()
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn literals() {
    assert_eq!(Value::from_literal("42"), Value::Number(42.0));
    assert_eq!(Value::from_literal(" -1.5e2 "), Value::Number(-150.0));
    assert_eq!(Value::from_literal("true"), Value::Bool(true));
    assert_eq!(Value::from_literal("'42"), Value::Text("42".into()));
    assert_eq!(Value::from_literal("inf"), Value::Text("inf".into()));
    assert_eq!(Value::from_literal("abc"), Value::Text("abc".into()));
    assert_eq!(Value::from_literal(""), Value::Empty);
  }

  #[test]
  fn number_format() {
    assert_eq!(format_number(3.0), "3");
    assert_eq!(format_number(0.1 + 0.2), "0.3");
    assert_eq!(format_number(-2.5), "-2.5");
    assert_eq!(format_number(1e20), "1e20");
  }

  #[test]
  fn comparison() {
    use Ordering::*;
    let n = Value::Number;
    let t = |s: &str| Value::Text(s.into());
    assert_eq!(compare(&n(1.0), &n(2.0)), Ok(Less));
    assert_eq!(compare(&t("abc"), &t("ABC")), Ok(Equal));
    assert_eq!(compare(&n(99.0), &t("a")), Ok(Less));
    assert_eq!(compare(&Value::Empty, &n(0.0)), Ok(Equal));
    assert_eq!(compare(&Value::Empty, &t("")), Ok(Equal));
  }
}
