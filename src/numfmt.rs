//! Excel number format codes (`0.00`, `#,##0;[Red]-#,##0`, `0.0 "kg"`, `dd.mm.yyyy`, `@`):
//! the cell format attribute `code` and the `TEXT` function (see CLAUDE.md "Number format
//! codes").

use std::sync::{Arc, Mutex, OnceLock};

use crate::date;
use crate::format::{Color, NumberSettings};
use crate::value::Value;

/// A format code, interned so `Format` stays `Copy` (the id is valid for the process).
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Code(u32);

fn codes() -> &'static Mutex<Vec<Arc<str>>> {
  static CODES: OnceLock<Mutex<Vec<Arc<str>>>> = OnceLock::new();
  CODES.get_or_init(|| Mutex::new(Vec::new()))
}

impl Code {
  pub fn new(text: &str) -> Self {
    let mut list = codes().lock().expect("code table");
    let i = match list.iter().position(|c| &**c == text) {
      Some(i) => i,
      None => {
        list.push(Arc::from(text));
        list.len() - 1
      }
    };
    Code(i as u32)
  }

  pub fn text(self) -> Arc<str> {
    codes().lock().expect("code table")[self.0 as usize].clone()
  }
}

impl std::fmt::Debug for Code {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(f, "Code({:?})", &*self.text())
  }
}

/// Split a code into its sections at `;` (not inside quotes, brackets or after `\`).
fn sections(code: &str) -> Vec<&str> {
  let mut out = Vec::new();
  let (mut quoted, mut bracket, mut escape) = (false, false, false);
  let mut start = 0;
  for (i, c) in code.char_indices() {
    match c {
      _ if escape => escape = false,
      '\\' if !quoted => escape = true,
      '"' if !bracket => quoted = !quoted,
      '[' if !quoted => bracket = true,
      ']' if !quoted => bracket = false,
      ';' if !quoted && !bracket => {
        out.push(&code[start..i]);
        start = i + 1;
      }
      _ => {}
    }
  }
  out.push(&code[start..]);
  out
}

/// A section's condition: `[>=100]`.
#[derive(Clone, Copy)]
struct Cond {
  op: &'static str,
  value: f64,
}

impl Cond {
  fn holds(self, n: f64) -> bool {
    match self.op {
      ">" => n > self.value,
      ">=" => n >= self.value,
      "<" => n < self.value,
      "<=" => n <= self.value,
      "<>" => n != self.value,
      _ => n == self.value,
    }
  }
}

/// One section: color, condition, and its body with escapes turned into quoted text
/// (`\x` and `[$€-407]` become `"x"` / `"€"`, `_x` a space, `*x` is dropped).
struct Section {
  color: Option<Color>,
  cond: Option<Cond>,
  body: String,
}

fn color_name(s: &str) -> Option<Color> {
  let i = [
    "black", "red", "green", "yellow", "blue", "magenta", "cyan", "white",
  ]
  .iter()
  .position(|n| n.eq_ignore_ascii_case(s))?;
  Some(Color::Ansi(i as u8))
}

fn section(s: &str) -> Result<Section, String> {
  let mut out = Section {
    color: None,
    cond: None,
    body: String::new(),
  };
  let chars: Vec<char> = s.chars().collect();
  let mut i = 0;
  let quote = |out: &mut Section, t: &str| {
    out.body.push('"');
    out.body.push_str(t);
    out.body.push('"');
  };
  while i < chars.len() {
    match chars[i] {
      '"' => {
        let end = chars[i + 1..]
          .iter()
          .position(|c| *c == '"')
          .ok_or("A quote is not closed")?;
        out.body.extend(&chars[i..=i + 1 + end]);
        i += end + 2;
      }
      '\\' if i + 1 < chars.len() => {
        quote(&mut out, &chars[i + 1].to_string());
        i += 2;
      }
      '_' if i + 1 < chars.len() => {
        out.body.push_str("\" \"");
        i += 2;
      }
      '*' if i + 1 < chars.len() => i += 2,
      '[' => {
        let end = chars[i + 1..]
          .iter()
          .position(|c| *c == ']')
          .ok_or("A [ is not closed")?;
        let inner: String = chars[i + 1..i + 1 + end].iter().collect();
        i += end + 2;
        if let Some(c) = color_name(&inner) {
          out.color = Some(c);
        } else if let Some(cur) = inner.strip_prefix('$') {
          // [$€-407]: a currency symbol with a locale.
          quote(&mut out, cur.split('-').next().unwrap_or(""));
        } else if let Some(op) = [">=", "<=", "<>", ">", "<", "="]
          .into_iter()
          .find(|op| inner.starts_with(op))
        {
          let value = inner[op.len()..]
            .trim()
            .parse()
            .map_err(|_| format!("Bad condition [{inner}]"))?;
          out.cond = Some(Cond { op, value });
        } else if inner
          .chars()
          .all(|c| matches!(c.to_ascii_lowercase(), 'h' | 'm' | 's'))
        {
          // Elapsed time [h]: shown like h.
          out.body.push_str(&inner);
        } else {
          return Err(format!("Unknown [{inner}]"));
        }
      }
      c => {
        out.body.push(c);
        i += 1;
      }
    }
  }
  Ok(out)
}

/// Whether a code is usable: quotes and brackets closed, at most four sections.
pub fn check(code: &str) -> Result<(), String> {
  let secs = sections(code);
  if secs.len() > 4 {
    return Err("A format code has at most four sections".into());
  }
  for s in secs {
    section(s)?;
  }
  Ok(())
}

/// The body without quoted text, lower case (for telling date codes from number codes).
fn codes_only(body: &str) -> String {
  body
    .split('"')
    .step_by(2)
    .collect::<String>()
    .to_lowercase()
}

fn is_general(body: &str) -> bool {
  codes_only(body).trim() == "general"
}

fn is_date(body: &str) -> bool {
  let c = codes_only(body);
  !is_general(body)
    && (c.chars().any(|ch| matches!(ch, 'y' | 'd' | 'h' | 's'))
      || (c.contains('m') && !c.contains('0') && !c.contains('#')))
}

/// Show a value with a format code: the text and the section's color. `None` when the code
/// has nothing to say about the value (booleans, errors, empty; text without a text
/// section), so it is shown as usual.
pub fn render(code: &str, v: &Value, nums: &NumberSettings) -> Option<(String, Option<Color>)> {
  let secs: Vec<Section> = sections(code)
    .into_iter()
    .map(section)
    .collect::<Result<_, _>>()
    .ok()?;
  match v {
    Value::Number(n) => {
      let n = *n;
      let has_cond = secs.iter().any(|s| s.cond.is_some());
      let (i, signed) = if has_cond {
        let i = secs
          .iter()
          .take(2)
          .position(|s| s.cond.is_some_and(|c| c.holds(n)))
          .unwrap_or_else(|| {
            // The first section without a condition (after the conditional ones).
            secs
              .iter()
              .position(|s| s.cond.is_none())
              .unwrap_or(secs.len().saturating_sub(1))
          });
        (i.min(2), true)
      } else if n < 0.0 && secs.len() >= 2 {
        (1, false)
      } else if n == 0.0 && secs.len() >= 3 {
        (2, true)
      } else {
        (0, true)
      };
      let s = secs.get(i)?;
      let x = if signed { n } else { n.abs() };
      let text = if is_general(&s.body) {
        let t = nums.format_number(x, None, false);
        let lit = s.body.replace('"', "");
        lit.replacen("General", &t, 1).replacen("general", &t, 1)
      } else if is_date(&s.body) {
        date_text(x, &s.body).unwrap_or_else(|| "#####".into())
      } else {
        number_text(x, &s.body, nums)
      };
      Some((text, s.color))
    }
    Value::Text(t) => {
      let s = secs
        .get(3)
        .or_else(|| secs.iter().find(|s| codes_only(&s.body).contains('@')))?;
      let mut out = String::new();
      for (k, part) in s.body.split('"').enumerate() {
        if k % 2 == 1 {
          out.push_str(part);
        } else {
          out.push_str(&part.replace('@', t));
        }
      }
      Some((out, s.color))
    }
    _ => None,
  }
}

/// `TEXT(value, format)`: like a cell format, with `.` and `,` as separators.
pub fn text_function(n: f64, code: &str) -> Option<String> {
  render(code, &Value::Number(n), &NumberSettings::default()).map(|r| r.0)
}

#[derive(Debug, PartialEq)]
enum Tok {
  Digit(char),
  Dot,
  Comma,
  Percent,
  /// `E+`/`E-` with the exponent's digit placeholders.
  Exp(char, usize),
  Lit(String),
}

fn tokens(body: &str) -> Vec<Tok> {
  let chars: Vec<char> = body.chars().collect();
  let mut out = Vec::new();
  let mut i = 0;
  while i < chars.len() {
    let c = chars[i];
    match c {
      '"' => {
        let end = chars[i + 1..]
          .iter()
          .position(|x| *x == '"')
          .map_or(chars.len(), |p| i + 1 + p);
        out.push(Tok::Lit(chars[i + 1..end].iter().collect()));
        i = end + 1;
        continue;
      }
      '0' | '#' | '?' => out.push(Tok::Digit(c)),
      '.' => out.push(Tok::Dot),
      ',' => out.push(Tok::Comma),
      '%' => out.push(Tok::Percent),
      'E' | 'e' if matches!(chars.get(i + 1), Some('+' | '-')) => {
        let sign = chars[i + 1];
        let digits = chars[i + 2..]
          .iter()
          .take_while(|x| matches!(x, '0' | '#' | '?'))
          .count();
        out.push(Tok::Exp(sign, digits.max(1)));
        i += 2 + digits;
        continue;
      }
      c => out.push(Tok::Lit(c.to_string())),
    }
    i += 1;
  }
  out
}

/// A number with a number section (digit placeholders, grouping, scaling, `%`, `E+00`).
fn number_text(n: f64, body: &str, nums: &NumberSettings) -> String {
  let toks = tokens(body);
  let digit_at = |i: usize| matches!(toks.get(i), Some(Tok::Digit(_)));
  let dot = toks.iter().position(|t| *t == Tok::Dot);
  let exp = toks.iter().position(|t| matches!(t, Tok::Exp(..)));
  let int_end = dot.or(exp).unwrap_or(toks.len());
  let first_digit = toks.iter().position(|t| matches!(t, Tok::Digit(_)));
  let last_int_digit = toks[..int_end]
    .iter()
    .rposition(|t| matches!(t, Tok::Digit(_)));
  // Commas between integer digits group; commas right after the last digit scale by 1000.
  let mut grouping = false;
  let mut scale = 1.0;
  for (i, t) in toks.iter().enumerate() {
    if *t == Tok::Comma {
      let between = first_digit.is_some_and(|f| i > f) && last_int_digit.is_some_and(|l| i < l);
      // The next token that is not a comma.
      let next = toks[i + 1..].iter().find(|t| **t != Tok::Comma);
      if between && digit_at(i + 1) {
        grouping = true;
      } else if first_digit.is_some_and(|f| i > f) && !matches!(next, Some(Tok::Digit(_))) {
        scale *= 1000.0;
      }
    }
  }
  let percents = toks.iter().filter(|t| **t == Tok::Percent).count();
  let mut x = n / scale * 100f64.powi(percents as i32);
  let frac_slots: Vec<char> = match dot {
    Some(d) => toks[d + 1..exp.unwrap_or(toks.len())]
      .iter()
      .filter_map(|t| match t {
        Tok::Digit(c) => Some(*c),
        _ => None,
      })
      .collect(),
    None => Vec::new(),
  };
  let int_slots: Vec<char> = toks[..int_end]
    .iter()
    .filter_map(|t| match t {
      Tok::Digit(c) => Some(*c),
      _ => None,
    })
    .collect();
  // Scientific: mantissa with as many integer digits as placeholders (at least 1).
  let mut exponent = 0i32;
  if exp.is_some() && x != 0.0 {
    let int_digits = int_slots.len().max(1) as i32;
    let mag = x.abs().log10().floor() as i32;
    // With `#` placeholders (`##0.0E+0`) the exponent is a multiple of their count
    // (engineering notation); otherwise the mantissa fills all integer placeholders.
    exponent = if int_slots.contains(&'#') {
      mag.div_euclid(int_digits) * int_digits
    } else {
      mag - (int_digits - 1)
    };
    x /= 10f64.powi(exponent);
    // Rounding may carry into another digit (9.99 -> 10.0).
    let rounded: f64 = crate::format::fixed(x.abs(), frac_slots.len())
      .parse()
      .unwrap_or(x);
    if rounded >= 10f64.powi(int_digits) && !int_slots.contains(&'#') {
      x /= 10.0;
      exponent += 1;
    }
  }
  let s = crate::format::fixed(x.abs(), frac_slots.len());
  let (int_digits, frac_digits) = s.split_once('.').unwrap_or((&s, ""));
  let int_digits = int_digits.trim_start_matches('0');
  let negative = x < 0.0 && s.chars().any(|c| c.is_ascii_digit() && c != '0');
  // The integer part: digits right to left into the placeholders; '0' pads with 0, '?'
  // with a space, '#' with nothing; extra digits go before the first placeholder.
  let mut int_text = String::new();
  let slot_texts: Vec<String>;
  // Text between the integer placeholders (`000-000`): each digit goes to its own slot.
  let positional = match (first_digit, last_int_digit) {
    (Some(f), Some(l)) => toks[f..l].iter().any(|t| matches!(t, Tok::Lit(_))),
    _ => false,
  };
  {
    let digits: Vec<char> = int_digits.chars().collect();
    let mut k = digits.len();
    let mut parts: Vec<String> = Vec::new();
    for slot in int_slots.iter().rev() {
      let d = if k > 0 {
        k -= 1;
        digits[k].to_string()
      } else {
        match slot {
          '0' => "0".into(),
          '?' => " ".into(),
          _ => String::new(),
        }
      };
      parts.push(d);
    }
    let extra: String = digits[..k].iter().collect();
    parts.reverse();
    if let Some(first) = parts.first_mut() {
      first.insert_str(0, &extra);
    } else {
      parts.push(extra);
    }
    slot_texts = parts.clone();
    let all: String = parts.concat();
    if grouping && let Some(sep) = nums.thousands {
      let chars: Vec<char> = all.chars().collect();
      let digits_only = chars.iter().filter(|c| c.is_ascii_digit()).count();
      let mut seen = 0;
      for c in chars {
        if c.is_ascii_digit() {
          if seen > 0 && (digits_only - seen).is_multiple_of(3) {
            int_text.push(sep);
          }
          seen += 1;
        }
        int_text.push(c);
      }
    } else {
      int_text = all;
    }
  }
  // The decimals: '#' at the end drops trailing zeros, '?' turns them into spaces.
  let mut frac: Vec<String> = frac_digits.chars().map(|c| c.to_string()).collect();
  for i in (0..frac.len()).rev() {
    if frac[i] != "0" {
      break;
    }
    match frac_slots[i] {
      '#' => frac[i].clear(),
      '?' => frac[i] = " ".into(),
      _ => break,
    }
  }
  let frac_text = frac.concat();
  let mut out = String::new();
  if negative {
    out.push('-');
  }
  let mut int_done = false;
  let mut frac_done = false;
  let mut slot = 0;
  for (i, t) in toks.iter().enumerate() {
    match t {
      Tok::Digit(_) if i < int_end && positional => {
        out.push_str(slot_texts.get(slot).map_or("", |s| s.as_str()));
        slot += 1;
        int_done = true;
      }
      Tok::Digit(_) if i < int_end => {
        if !int_done {
          out.push_str(&int_text);
          int_done = true;
        }
      }
      Tok::Digit(_) => {
        if !frac_done {
          out.push_str(&frac_text);
          frac_done = true;
        }
      }
      Tok::Dot => {
        if !int_done {
          out.push_str(&int_text);
          int_done = true;
        }
        out.push(nums.decimal);
      }
      Tok::Comma => {}
      Tok::Percent => out.push('%'),
      Tok::Exp(sign, digits) => {
        let e = exponent.abs();
        let s = if exponent < 0 {
          "-"
        } else if *sign == '+' {
          "+"
        } else {
          ""
        };
        out.push_str(&format!("E{s}{e:0digits$}"));
      }
      Tok::Lit(l) => out.push_str(l),
    }
  }
  out
}

/// A date/time with date codes (`yyyy mm dd ddd mmmm h mm ss AM/PM`, quoted text).
fn date_text(n: f64, fmt: &str) -> Option<String> {
  const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
  ];
  const DAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
  ];
  let p = date::parts(n)?;
  let (y, mo, d) = p.ymd;
  let (h, mi, s) = p.hms;
  let wd = date::weekday_from_monday(n)? as usize;
  let ampm = fmt.to_lowercase().contains("am/pm");
  let chars: Vec<char> = fmt.chars().collect();
  let mut out = String::new();
  let mut i = 0;
  let mut last_was_hour = false;
  while i < chars.len() {
    let c = chars[i];
    let lc = c.to_ascii_lowercase();
    let run = chars[i..]
      .iter()
      .take_while(|x| x.to_ascii_lowercase() == lc)
      .count();
    match lc {
      '"' => {
        let close = chars[i + 1..]
          .iter()
          .position(|x| *x == '"')
          .map_or(chars.len(), |p| i + 1 + p);
        out.extend(&chars[i + 1..close]);
        i = close + 1;
        continue;
      }
      'y' => out.push_str(&if run <= 2 {
        format!("{:02}", y % 100)
      } else {
        format!("{y:04}")
      }),
      'd' => out.push_str(&match run {
        1 => d.to_string(),
        2 => format!("{d:02}"),
        3 => DAYS[wd][..3].to_string(),
        _ => DAYS[wd].to_string(),
      }),
      'h' => {
        let hh = if ampm { (h + 11) % 12 + 1 } else { h };
        out.push_str(&if run >= 2 {
          format!("{hh:02}")
        } else {
          hh.to_string()
        });
        last_was_hour = true;
        i += run;
        continue;
      }
      'm' => {
        // Minutes right after hours or right before seconds; months otherwise.
        let next_s = chars[i + run..]
          .iter()
          .find(|x| x.is_ascii_alphabetic())
          .is_some_and(|x| x.eq_ignore_ascii_case(&'s'));
        if last_was_hour || next_s {
          out.push_str(&if run >= 2 {
            format!("{mi:02}")
          } else {
            mi.to_string()
          });
        } else {
          let m = mo as usize - 1;
          out.push_str(&match run {
            1 => mo.to_string(),
            2 => format!("{mo:02}"),
            3 => MONTHS[m][..3].to_string(),
            _ => MONTHS[m].to_string(),
          });
        }
      }
      's' => out.push_str(&if run >= 2 {
        format!("{s:02}")
      } else {
        s.to_string()
      }),
      'a'
        if chars[i..]
          .iter()
          .take(5)
          .collect::<String>()
          .eq_ignore_ascii_case("am/pm") =>
      {
        out.push_str(if h < 12 { "AM" } else { "PM" });
        i += 5;
        continue;
      }
      _ => {
        out.push(c);
        i += 1;
        continue;
      }
    }
    if lc.is_ascii_alphabetic() {
      last_was_hour = false;
    }
    i += run;
  }
  Some(out)
}

#[cfg(test)]
mod tests {
  use super::*;

  fn show(code: &str, v: f64) -> String {
    render(code, &Value::Number(v), &NumberSettings::default())
      .unwrap()
      .0
  }

  #[test]
  fn number_codes() {
    assert_eq!(show("0.00", 4.56789), "4.57");
    assert_eq!(show("#,##0", 1234567.8), "1,234,568");
    assert_eq!(show("#,##0.00", -1234.5), "-1,234.50");
    assert_eq!(show("0.0 \"kg\"", 2.25), "2.3 kg");
    assert_eq!(show("0 \"pcs.\"", 3.0), "3 pcs.");
    assert_eq!(show("0%", 0.125), "13%");
    assert_eq!(show("0.0%", 0.125), "12.5%");
    assert_eq!(show("#.##", 1.5), "1.5");
    assert_eq!(show("0.0#", 1.5), "1.5");
    assert_eq!(show("0.0#", 1.234), "1.23");
    assert_eq!(show("#,##0,", 1234567.0), "1,235");
    assert_eq!(show("0.0,,\" M\"", 2500000.0), "2.5 M");
    assert_eq!(show("000-000", 12345.0), "012-345");
    assert_eq!(show("00000", 42.0), "00042");
    assert_eq!(show("0.00E+00", 12345.0), "1.23E+04");
    assert_eq!(show("0.00E+00", 0.00012), "1.20E-04");
    assert_eq!(show("##0.0E+0", 12345.0), "12.3E+3");
    assert_eq!(show("00.00E+00", 12345.0), "12.35E+03");
    assert_eq!(show("\\$#,##0.00", 5.0), "$5.00");
    assert_eq!(show("[$€-407] #,##0.00", 5.0), "€ 5.00");
    assert_eq!(show("0_);(0)", -5.0), "(5)");
    assert_eq!(show("0_);(0)", 5.0), "5 ");
    assert_eq!(show("General", 0.5), "0.5");
    assert_eq!(show("General \"pcs\"", 3.0), "3 pcs");
  }

  #[test]
  fn documented_examples() {
    // The table in doc/formatting.md.
    for (code, want) in [
      ("0.00", ["1234.50", "-3.00", "0.00"]),
      ("#,##0", ["1,235", "-3", "0"]),
      ("0.0 \"kg\"", ["1234.5 kg", "-3.0 kg", "0.0 kg"]),
      (
        "#,##0.00;[Red](#,##0.00);\"–\"",
        ["1,234.50", "(3.00)", "–"],
      ),
      ("0%", ["123450%", "-300%", "0%"]),
      ("0.00E+00", ["1.23E+03", "-3.00E+00", "0.00E+00"]),
      ("#,##0,\"k\"", ["1k", "0k", "0k"]),
      ("000-000", ["001-235", "-000-003", "000-000"]),
    ] {
      let got = [1234.5, -3.0, 0.0].map(|v| show(code, v));
      assert_eq!(got, want, "{code}");
    }
  }

  #[test]
  fn sections_colors_conditions() {
    let r =
      |code: &str, v: f64| render(code, &Value::Number(v), &NumberSettings::default()).unwrap();
    assert_eq!(r("0;[Red]-0", -3.0), ("-3".into(), Some(Color::Ansi(1))));
    assert_eq!(
      r("0;[Red]0", -3.0).0,
      "3",
      "the negative section gets the absolute value"
    );
    assert_eq!(r("0;-0;\"zero\"", 0.0).0, "zero");
    assert_eq!(r("[Blue]0", 7.0).1, Some(Color::Ansi(4)));
    assert_eq!(
      r("[>=100][Green]0;[<0][Red]0;0", 150.0),
      ("150".into(), Some(Color::Ansi(2)))
    );
    assert_eq!(
      r("[>=100][Green]0;[<0][Red]0;0", -5.0).1,
      Some(Color::Ansi(1))
    );
    assert_eq!(r("[>=100][Green]0;[<0][Red]0;0", 50.0), ("50".into(), None));
    let text = render(
      "0;-0;0;\"<\"@\">\"",
      &Value::Text("ab".into()),
      &NumberSettings::default(),
    );
    assert_eq!(text.unwrap().0, "<ab>");
    assert!(
      render(
        "0.00",
        &Value::Text("ab".into()),
        &NumberSettings::default()
      )
      .is_none()
    );
    assert!(check("0;0;0;0;0").is_err());
    assert!(check("0 \"open").is_err());
    assert!(check("[Purple]0").is_err());
    assert!(check("#,##0.00;[Red]-#,##0.00").is_ok());
  }

  #[test]
  fn configured_separators_and_dates() {
    let nums = NumberSettings {
      decimal: ',',
      thousands: Some('.'),
      ..NumberSettings::default()
    };
    let r = |code: &str, v: f64| render(code, &Value::Number(v), &nums).unwrap().0;
    assert_eq!(r("#,##0.00", 1234.5), "1.234,50");
    // 2026-12-09 14:30
    let serial = 46365.0 + 14.5 / 24.0;
    assert_eq!(r("dd.mm.yyyy", serial), "09.12.2026");
    assert_eq!(r("ddd d mmm yy h:mm AM/PM", serial), "Wed 9 Dec 26 2:30 PM");
    assert_eq!(r("mmmm", serial), "December");
    assert_eq!(r("[h]:mm", serial), "14:30");
    assert_eq!(text_function(46365.0, "yyyy-mm-dd").unwrap(), "2026-12-09");
  }

  #[test]
  fn interned_codes() {
    let a = Code::new("0.00");
    assert_eq!(a, Code::new("0.00"));
    assert_ne!(a, Code::new("0.0"));
    assert_eq!(&*a.text(), "0.00");
  }
}
