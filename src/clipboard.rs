//! System clipboard exchange through the terminal (see CLAUDE.md "Copy and paste"): copying
//! writes an OSC 52 sequence, pasting arrives as bracketed paste. Cells are exchanged as
//! tab-separated values like common spreadsheets: fields with tab, newline or `"` are quoted, `""` escapes.

/// Rows of fields as tab-separated text (rows end with `\n`).
pub fn to_tsv(rows: &[Vec<String>]) -> String {
  let mut out = String::new();
  for row in rows {
    let fields: Vec<String> = row.iter().map(|f| quote(f)).collect();
    out.push_str(&fields.join("\t"));
    out.push('\n');
  }
  out
}

fn quote(f: &str) -> String {
  if f.contains(['\t', '\n', '\r', '"']) {
    format!("\"{}\"", f.replace('"', "\"\""))
  } else {
    f.to_string()
  }
}

/// Parse tab-separated text into rows of fields (`\r\n`, `\n` or `\r` line ends, a final line end
/// is optional; quoted fields may contain tabs, newlines and `""`).
pub fn parse_tsv(text: &str) -> Vec<Vec<String>> {
  let mut rows = Vec::new();
  let mut row = Vec::new();
  let mut field = String::new();
  let mut chars = text.chars().peekable();
  let mut at_field_start = true;
  while let Some(c) = chars.next() {
    match c {
      '"' if at_field_start => {
        // Quoted field up to the closing quote.
        while let Some(q) = chars.next() {
          if q == '"' {
            if chars.peek() == Some(&'"') {
              chars.next();
              field.push('"');
            } else {
              break;
            }
          } else {
            field.push(q);
          }
        }
        at_field_start = false;
      }
      '\t' => {
        row.push(std::mem::take(&mut field));
        at_field_start = true;
      }
      // `\r\n`, `\n` or a lone `\r` (terminals often send that for pasted line ends).
      '\r' if chars.peek() == Some(&'\n') => {}
      '\n' | '\r' => {
        row.push(std::mem::take(&mut field));
        rows.push(std::mem::take(&mut row));
        at_field_start = true;
      }
      c => {
        field.push(c);
        at_field_start = false;
      }
    }
  }
  if !field.is_empty() || !row.is_empty() {
    row.push(field);
    rows.push(row);
  }
  rows
}

/// OSC 52 sequence that puts `text` on the system clipboard.
pub fn osc52(text: &str) -> String {
  format!("\x1b]52;c;{}\x07", base64(text.as_bytes()))
}

pub fn base64(bytes: &[u8]) -> String {
  const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
  let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
  for chunk in bytes.chunks(3) {
    let b = [
      chunk[0],
      *chunk.get(1).unwrap_or(&0),
      *chunk.get(2).unwrap_or(&0),
    ];
    let n = (b[0] as u32) << 16 | (b[1] as u32) << 8 | b[2] as u32;
    for i in 0..4 {
      if i <= chunk.len() {
        out.push(ALPHABET[(n >> (18 - 6 * i) & 63) as usize] as char);
      } else {
        out.push('=');
      }
    }
  }
  out
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn base64_encoding() {
    assert_eq!(base64(b""), "");
    assert_eq!(base64(b"f"), "Zg==");
    assert_eq!(base64(b"fo"), "Zm8=");
    assert_eq!(base64(b"foo"), "Zm9v");
    assert_eq!(base64("Grüße".as_bytes()), "R3LDvMOfZQ==");
    assert_eq!(osc52("hi"), "\x1b]52;c;aGk=\x07");
  }

  #[test]
  fn tsv_roundtrip() {
    let rows = vec![
      vec!["Name".to_string(), "Note".to_string()],
      vec!["a\tb".to_string(), "say \"hi\"\nbye".to_string()],
      vec!["".to_string(), "1.5".to_string()],
    ];
    let text = to_tsv(&rows);
    assert_eq!(
      text,
      "Name\tNote\n\"a\tb\"\t\"say \"\"hi\"\"\nbye\"\n\t1.5\n"
    );
    assert_eq!(parse_tsv(&text), rows);
  }

  #[test]
  fn tsv_parsing() {
    assert_eq!(parse_tsv("a\tb\r\nc\td"), [["a", "b"], ["c", "d"]]);
    assert_eq!(parse_tsv("single"), [["single"]]);
    assert_eq!(parse_tsv("x\n"), [["x"]]);
    assert_eq!(
      parse_tsv("a\rb\r"),
      [["a"], ["b"]],
      "lone CR from terminal paste"
    );
    assert_eq!(parse_tsv("a\t\n"), [["a", ""]]);
    assert!(parse_tsv("").is_empty());
  }
}
