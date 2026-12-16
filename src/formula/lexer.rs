//! Formula tokenizer. Input is the formula source without the leading `=`.

#[derive(Debug, Clone, PartialEq)]
pub enum Token {
  Number(f64),
  /// `"text"`, `""` inside is an escaped quote.
  Text(String),
  /// Function names, cell references (`A1`, `$B$2`), unquoted sheet names, `TRUE`/`FALSE`.
  Ident(String),
  /// `'My Sheet'`, `''` inside is an escaped quote.
  QuotedName(String),
  /// `#REF!`: a reference that was moved outside the sheet (by paste).
  RefError,
  LParen,
  RParen,
  /// `{` `}` of an array constant, `;` between its rows.
  LBrace,
  RBrace,
  Semicolon,
  /// `#` after a cell: the whole spill area (`A1#`).
  Hash,
  /// `[...]` (nested brackets kept): a linked workbook (`[book.sheet.yaml]Sheet1!A1`) or a
  /// table column (`Table1[Sales]`).
  Bracket(String),
  Comma,
  Colon,
  Bang,
  Plus,
  Minus,
  Star,
  Slash,
  Caret,
  Amp,
  Percent,
  Eq,
  Ne,
  Lt,
  Le,
  Gt,
  Ge,
}

pub fn tokenize(src: &str) -> Result<Vec<Token>, String> {
  let chars: Vec<char> = src.chars().collect();
  let mut out = Vec::new();
  let mut i = 0;
  while i < chars.len() {
    let c = chars[i];
    let next = chars.get(i + 1).copied();
    i += 1;
    let tok = match c {
      c if c.is_whitespace() => continue,
      '(' => Token::LParen,
      ')' => Token::RParen,
      '{' => Token::LBrace,
      '}' => Token::RBrace,
      ';' => Token::Semicolon,
      ',' => Token::Comma,
      ':' => Token::Colon,
      '!' => Token::Bang,
      '+' => Token::Plus,
      '-' => Token::Minus,
      '*' => Token::Star,
      '/' => Token::Slash,
      '^' => Token::Caret,
      '&' => Token::Amp,
      '%' => Token::Percent,
      '#'
        if chars[i..]
          .iter()
          .take(4)
          .collect::<String>()
          .eq_ignore_ascii_case("REF!") =>
      {
        i += 4;
        Token::RefError
      }
      '#' => Token::Hash,
      '[' => {
        let start = i;
        let mut depth = 1;
        while i < chars.len() && depth > 0 {
          match chars[i] {
            '[' => depth += 1,
            ']' => depth -= 1,
            _ => {}
          }
          i += 1;
        }
        if depth > 0 {
          return Err("unclosed '['".into());
        }
        Token::Bracket(chars[start..i - 1].iter().collect())
      }
      '=' => Token::Eq,
      '<' if next == Some('>') => {
        i += 1;
        Token::Ne
      }
      '<' if next == Some('=') => {
        i += 1;
        Token::Le
      }
      '<' => Token::Lt,
      '>' if next == Some('=') => {
        i += 1;
        Token::Ge
      }
      '>' => Token::Gt,
      '"' | '\'' => {
        let s = quoted(&chars, &mut i, c).ok_or("unterminated quote")?;
        if c == '"' {
          Token::Text(s)
        } else {
          Token::QuotedName(s)
        }
      }
      c if c.is_ascii_digit() || (c == '.' && next.is_some_and(|n| n.is_ascii_digit())) => {
        let start = i - 1;
        while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
          i += 1;
        }
        // Exponent only if followed by digits, e.g. `1e5`, `2E-3`.
        if i < chars.len() && matches!(chars[i], 'e' | 'E') {
          let mut j = i + 1;
          if j < chars.len() && matches!(chars[j], '+' | '-') {
            j += 1;
          }
          if j < chars.len() && chars[j].is_ascii_digit() {
            i = j;
            while i < chars.len() && chars[i].is_ascii_digit() {
              i += 1;
            }
          }
        }
        let s: String = chars[start..i].iter().collect();
        Token::Number(s.parse().map_err(|_| format!("invalid number '{s}'"))?)
      }
      c if c.is_alphabetic() || c == '_' || c == '$' => {
        let start = i - 1;
        while i < chars.len() && (chars[i].is_alphanumeric() || matches!(chars[i], '_' | '$' | '.'))
        {
          i += 1;
        }
        Token::Ident(chars[start..i].iter().collect())
      }
      c => return Err(format!("unexpected character '{c}'")),
    };
    out.push(tok);
  }
  Ok(out)
}

/// Read until the closing `q`; a doubled `q` is an escaped quote. `i` points after the opening quote.
fn quoted(chars: &[char], i: &mut usize, q: char) -> Option<String> {
  let mut s = String::new();
  while *i < chars.len() {
    let c = chars[*i];
    *i += 1;
    if c == q {
      if chars.get(*i) == Some(&q) {
        s.push(q);
        *i += 1;
      } else {
        return Some(s);
      }
    } else {
      s.push(c);
    }
  }
  None
}

#[cfg(test)]
mod tests {
  use super::Token::*;
  use super::*;

  #[test]
  fn tokens() {
    assert_eq!(
      tokenize("SUM($A$1:B2) <> 1.5e3 & \"a\"\"b\"").unwrap(),
      vec![
        Ident("SUM".into()),
        LParen,
        Ident("$A$1".into()),
        Colon,
        Ident("B2".into()),
        RParen,
        Ne,
        Number(1500.0),
        Amp,
        Text("a\"b".into()),
      ]
    );
    assert_eq!(
      tokenize("'My Sheet'!A1").unwrap(),
      vec![QuotedName("My Sheet".into()), Bang, Ident("A1".into())]
    );
  }

  #[test]
  fn errors() {
    assert!(tokenize("\"open").is_err());
    assert!(tokenize("1 ~ 2").is_err());
  }
}
