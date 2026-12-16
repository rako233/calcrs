//! Help while typing a formula in the edit line: function name completion and the argument
//! list of the call the cursor is in (see CLAUDE.md "Formula help").

use super::functions;

/// The function name being typed before `cursor` in formula `text` (starts with `=`): where
/// the word starts and the functions starting with it (case-insensitive), in table order
/// (so a complete name comes before longer ones: `SUM`, `SUMIF`).
/// Nothing inside a string, after a sheet name (`!`), `$` or a digit-only word.
pub fn completions(text: &[char], cursor: usize) -> Option<(usize, Vec<&'static str>)> {
  if text.first() != Some(&'=') || cursor > text.len() {
    return None;
  }
  let before = &text[..cursor];
  if before.iter().filter(|c| **c == '"').count() % 2 == 1 {
    return None;
  }
  let is_word = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '.';
  let mut start = cursor;
  while start > 1 && is_word(before[start - 1]) {
    start -= 1;
  }
  if start == cursor || !before[start].is_ascii_alphabetic() {
    return None;
  }
  if start > 1 && matches!(before[start - 1], '!' | '$' | '\'') {
    return None;
  }
  // A function name already followed by its parenthesis is complete.
  if text.get(cursor) == Some(&'(') {
    return None;
  }
  let word: String = before[start..]
    .iter()
    .collect::<String>()
    .to_ascii_uppercase();
  let names: Vec<&'static str> = functions::names()
    .filter(|n| n.starts_with(&word))
    .collect();
  (!names.is_empty()).then_some((start, names))
}

/// The innermost function call around `cursor`: its name and the index of the argument the
/// cursor is in.
pub fn current_call(text: &[char], cursor: usize) -> Option<(&'static str, usize)> {
  if text.first() != Some(&'=') {
    return None;
  }
  let mut stack: Vec<(Option<&'static str>, usize)> = Vec::new();
  let mut in_string = false;
  let mut word = String::new();
  for &c in &text[1..cursor.min(text.len())] {
    if in_string {
      in_string = c != '"';
      continue;
    }
    match c {
      '"' => in_string = true,
      '(' => {
        let upper = word.to_ascii_uppercase();
        stack.push((functions::names().find(|n| *n == upper), 0));
      }
      ')' => {
        stack.pop();
      }
      ',' => {
        if let Some(top) = stack.last_mut() {
          top.1 += 1;
        }
      }
      _ => {}
    }
    if c.is_ascii_alphanumeric() || c == '_' || c == '.' {
      word.push(c);
    } else {
      word.clear();
    }
  }
  let (name, arg) = stack.last()?;
  Some(((*name)?, *arg))
}

/// The parts of a call hint: `NAME(`, the arguments, `)`, and which argument is current
/// (the last named one for further repeated arguments).
pub fn call_hint(name: &'static str, arg: usize) -> Option<(Vec<&'static str>, usize)> {
  let sig = functions::signature(name)?;
  let params: Vec<&'static str> = if sig.is_empty() {
    Vec::new()
  } else {
    sig.split(", ").collect()
  };
  let repeats = params.last() == Some(&"...");
  let current = if repeats && arg >= params.len() - 1 {
    params.len() - 2
  } else {
    arg
  };
  Some((params, current))
}

#[cfg(test)]
mod tests {
  use super::*;

  fn chars(s: &str) -> Vec<char> {
    s.chars().collect()
  }

  fn comp(s: &str) -> Option<(usize, Vec<&'static str>)> {
    let t = chars(s);
    completions(&t, t.len())
  }

  #[test]
  fn completing_names() {
    assert_eq!(
      comp("=su"),
      Some((
        1,
        vec![
          "SUM",
          "SUMPRODUCT",
          "SUBSTITUTE",
          "SUMIF",
          "SUMIFS",
          "SUMPROD",
          "SUMSQ",
          "SUBTOTAL"
        ]
      ))
    );
    assert_eq!(
      comp("=1+cou"),
      Some((
        3,
        vec!["COUNT", "COUNTIF", "COUNTA", "COUNTIFS", "COUNTBLANK"]
      ))
    );
    assert_eq!(
      comp("=SUM"),
      Some((
        1,
        vec!["SUM", "SUMPRODUCT", "SUMIF", "SUMIFS", "SUMPROD", "SUMSQ"]
      ))
    );
    assert_eq!(comp("=sumifs"), Some((1, vec!["SUMIFS"])));
    assert_eq!(comp("su"), None, "not a formula");
    assert_eq!(comp("=\"su"), None, "inside a string");
    assert_eq!(comp("=Sheet1!su"), None);
    assert_eq!(comp("=A1"), None);
    assert_eq!(comp("=12"), None);
    let t = chars("=su(1)");
    assert_eq!(completions(&t, 3), None, "parenthesis follows");
  }

  #[test]
  fn current_call_and_argument() {
    let at = |s: &str| current_call(&chars(s), s.chars().count());
    assert_eq!(at("=SUM("), Some(("SUM", 0)));
    assert_eq!(at("=sum(A1, "), Some(("SUM", 1)));
    assert_eq!(at("=IF(A1>1, ROUND(B1, "), Some(("ROUND", 1)));
    assert_eq!(at("=IF(A1>1, ROUND(B1, 2), "), Some(("IF", 2)));
    assert_eq!(at("=IF(\"a,(b\", "), Some(("IF", 1)), "strings skipped");
    assert_eq!(at("=SUM(1)"), None);
    assert_eq!(at("=(1, "), None, "no function");
    assert_eq!(at("=FOO("), None);
    assert_eq!(call_hint("ROUND", 1), Some((vec!["number", "[digits]"], 1)));
    let (params, cur) = call_hint("SUM", 5).unwrap();
    assert_eq!((params[cur], params.len()), ("[number2]", 3));
    assert_eq!(call_hint("TODAY", 0), Some((vec![], 0)));
  }
}
