//! Import and export of ranges and sheets as CSV, YAML or JSON (see CLAUDE.md "Import and
//! export"). This module only converts between text and a grid of values; the app reads the
//! cells for an export and stores an imported grid.

use anyhow::{Context, bail};
use serde_json::Value as Json;
use serde_norway::Value as Yaml;

/// File formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataFormat {
  Csv,
  Yaml,
  Json,
}

impl DataFormat {
  pub const ALL: [DataFormat; 3] = [DataFormat::Csv, DataFormat::Yaml, DataFormat::Json];

  pub fn name(self) -> &'static str {
    match self {
      DataFormat::Csv => "csv",
      DataFormat::Yaml => "yaml",
      DataFormat::Json => "json",
    }
  }

  /// File extension (with the dot).
  pub fn ext(self) -> &'static str {
    match self {
      DataFormat::Csv => ".csv",
      DataFormat::Yaml => ".yaml",
      DataFormat::Json => ".json",
    }
  }

  /// The format of a file name by its extension (`.yml` too), case-insensitive.
  pub fn of_path(name: &str) -> Option<Self> {
    let lower = name.trim().to_ascii_lowercase();
    let ext = lower.rsplit_once('.').map(|(_, e)| e)?;
    match ext {
      "csv" => Some(DataFormat::Csv),
      "yaml" | "yml" => Some(DataFormat::Yaml),
      "json" => Some(DataFormat::Json),
      _ => None,
    }
  }
}

/// One cell of an export or import.
#[derive(Debug, Clone, PartialEq)]
pub enum Item {
  Empty,
  Number(f64),
  Bool(bool),
  /// Export: text as it is. Import: read like typed input (dates, percentages, formulas).
  Text(String),
}

/// How YAML and JSON lay out the rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
  /// A list of rows, each a list of values.
  Rows,
  /// The first row holds the keys; a list of objects for the other rows.
  Records,
}

/// Write a grid as text.
pub fn export(grid: &[Vec<Item>], format: DataFormat, layout: Layout) -> String {
  match format {
    DataFormat::Csv => to_csv(grid),
    DataFormat::Json => {
      let v = to_json(grid, layout);
      let mut s = serde_json::to_string_pretty(&v).expect("JSON values serialize");
      s.push('\n');
      s
    }
    DataFormat::Yaml => {
      // Through JSON values, which serde_norway writes as YAML (key order kept).
      serde_norway::to_string(&to_json(grid, layout)).expect("YAML values serialize")
    }
  }
}

/// CSV: `,` between fields, quoted when needed (`""` escapes a quote), `\n` line ends.
/// Numbers in general form with `.`, booleans `TRUE`/`FALSE`.
pub fn to_csv(grid: &[Vec<Item>]) -> String {
  let mut out = String::new();
  for row in grid {
    for (i, item) in row.iter().enumerate() {
      if i > 0 {
        out.push(',');
      }
      let field = match item {
        Item::Empty => String::new(),
        Item::Number(n) => number_text(*n),
        Item::Bool(b) => if *b { "TRUE" } else { "FALSE" }.into(),
        Item::Text(t) => t.clone(),
      };
      let quote = field.contains([',', '"', '\n', '\r'])
        || field.starts_with(char::is_whitespace)
        || field.ends_with(char::is_whitespace);
      if quote {
        out.push('"');
        out.push_str(&field.replace('"', "\"\""));
        out.push('"');
      } else {
        out.push_str(&field);
      }
    }
    out.push('\n');
  }
  out
}

/// A number in its shortest exact form (`1.5`, `42`, `0.1`).
pub fn number_text(n: f64) -> String {
  if n.fract() == 0.0 && n.abs() < 1e15 {
    format!("{}", n as i64)
  } else {
    format!("{n}")
  }
}

fn json_item(item: &Item) -> Json {
  match item {
    Item::Empty => Json::Null,
    Item::Number(n) if n.fract() == 0.0 && n.abs() < 1e15 => Json::from(*n as i64),
    Item::Number(n) => serde_json::Number::from_f64(*n).map_or(Json::Null, Json::Number),
    Item::Bool(b) => Json::Bool(*b),
    Item::Text(t) => Json::String(t.clone()),
  }
}

/// Keys of a records layout: the first row's texts; empty ones become `Column N`, repeated
/// ones get ` 2`, ` 3`, ...
pub fn record_keys(first: &[Item]) -> Vec<String> {
  let mut keys: Vec<String> = Vec::new();
  for (i, item) in first.iter().enumerate() {
    let base = match item {
      Item::Empty => format!("Column {}", i + 1),
      Item::Number(n) => number_text(*n),
      Item::Bool(b) => if *b { "TRUE" } else { "FALSE" }.into(),
      Item::Text(t) if t.trim().is_empty() => format!("Column {}", i + 1),
      Item::Text(t) => t.clone(),
    };
    let mut key = base.clone();
    let mut k = 2;
    while keys.iter().any(|x| x == &key) {
      key = format!("{base} {k}");
      k += 1;
    }
    keys.push(key);
  }
  keys
}

fn to_json(grid: &[Vec<Item>], layout: Layout) -> Json {
  match layout {
    Layout::Rows => Json::Array(
      grid
        .iter()
        .map(|r| Json::Array(r.iter().map(json_item).collect()))
        .collect(),
    ),
    Layout::Records => {
      let Some((first, rest)) = grid.split_first() else {
        return Json::Array(Vec::new());
      };
      let keys = record_keys(first);
      Json::Array(
        rest
          .iter()
          .map(|r| {
            let mut m = serde_json::Map::new();
            for (k, key) in keys.iter().enumerate() {
              m.insert(key.clone(), r.get(k).map_or(Json::Null, json_item));
            }
            Json::Object(m)
          })
          .collect(),
      )
    }
  }
}

/// Read a file's text as a grid. CSV: `delimiter` or detected from the first line (`,`,
/// `;` or tab, the most frequent outside quotes). YAML/JSON: a list of lists (rows), or a
/// list of objects (records: a header row of the keys, in order of first appearance, then
/// the values); a single list of scalars is one column.
pub fn import(
  text: &str,
  format: DataFormat,
  delimiter: Option<char>,
) -> anyhow::Result<Vec<Vec<Item>>> {
  match format {
    DataFormat::Csv => Ok(parse_csv(
      text,
      delimiter.unwrap_or_else(|| detect_delimiter(text)),
    )),
    DataFormat::Json => {
      let v: Json = serde_json::from_str(text).context("not valid JSON")?;
      from_json(v)
    }
    DataFormat::Yaml => {
      let v: Yaml = serde_norway::from_str(text).context("not valid YAML")?;
      let v: Json = serde_json::to_value(v).context("YAML that is not plain data")?;
      from_json(v)
    }
  }
}

/// The delimiter used in the first line: `,`, `;` or tab, whichever occurs most outside
/// quotes (`,` when none does).
pub fn detect_delimiter(text: &str) -> char {
  let mut counts = [0usize; 3];
  let mut quoted = false;
  for c in text.chars() {
    match c {
      '"' => quoted = !quoted,
      '\n' | '\r' if !quoted => break,
      ',' if !quoted => counts[0] += 1,
      ';' if !quoted => counts[1] += 1,
      '\t' if !quoted => counts[2] += 1,
      _ => {}
    }
  }
  let best = (0..3).max_by_key(|&i| (counts[i], 3 - i)).unwrap_or(0);
  if counts[best] == 0 {
    ','
  } else {
    [',', ';', '\t'][best]
  }
}

/// RFC 4180 CSV: fields in `"` may hold delimiters, line ends and `""`; `\r\n`, `\n` and a
/// lone `\r` end rows; a trailing line end adds no row; a BOM is skipped. Fields are text
/// (read like typed input later).
pub fn parse_csv(text: &str, delim: char) -> Vec<Vec<Item>> {
  let text = text.strip_prefix('\u{feff}').unwrap_or(text);
  let mut rows: Vec<Vec<Item>> = Vec::new();
  let mut row: Vec<Item> = Vec::new();
  let mut field = String::new();
  let mut quoted = false;
  let mut chars = text.chars().peekable();
  let field_item = |f: &mut String| {
    let t = std::mem::take(f);
    if t.is_empty() {
      Item::Empty
    } else {
      Item::Text(t)
    }
  };
  while let Some(c) = chars.next() {
    if quoted {
      match c {
        '"' if chars.peek() == Some(&'"') => {
          chars.next();
          field.push('"');
        }
        '"' => quoted = false,
        c => field.push(c),
      }
      continue;
    }
    match c {
      '"' if field.is_empty() => quoted = true,
      c if c == delim => row.push(field_item(&mut field)),
      '\r' | '\n' => {
        if c == '\r' && chars.peek() == Some(&'\n') {
          chars.next();
        }
        row.push(field_item(&mut field));
        rows.push(std::mem::take(&mut row));
      }
      c => field.push(c),
    }
  }
  if !field.is_empty() || !row.is_empty() {
    row.push(field_item(&mut field));
    rows.push(row);
  }
  rows
}

fn item_of(v: &Json) -> Item {
  match v {
    Json::Null => Item::Empty,
    Json::Bool(b) => Item::Bool(*b),
    Json::Number(n) => n.as_f64().map_or(Item::Empty, Item::Number),
    Json::String(s) => Item::Text(s.clone()),
    // Nested data is kept as its JSON text.
    other => Item::Text(other.to_string()),
  }
}

fn from_json(v: Json) -> anyhow::Result<Vec<Vec<Item>>> {
  let Json::Array(rows) = v else {
    bail!("expected a list of rows or of records");
  };
  if rows.iter().all(|r| r.is_object()) && !rows.is_empty() {
    // Records: keys in order of first appearance.
    let mut keys: Vec<String> = Vec::new();
    for r in &rows {
      for k in r.as_object().expect("checked").keys() {
        if !keys.contains(k) {
          keys.push(k.clone());
        }
      }
    }
    let mut grid = vec![
      keys
        .iter()
        .map(|k| Item::Text(k.clone()))
        .collect::<Vec<_>>(),
    ];
    for r in &rows {
      let m = r.as_object().expect("checked");
      grid.push(
        keys
          .iter()
          .map(|k| m.get(k).map_or(Item::Empty, item_of))
          .collect(),
      );
    }
    return Ok(grid);
  }
  Ok(
    rows
      .iter()
      .map(|r| match r {
        Json::Array(cells) => cells.iter().map(item_of).collect(),
        // A list of scalars: one column.
        scalar => vec![item_of(scalar)],
      })
      .collect(),
  )
}

#[cfg(test)]
mod tests {
  use super::*;

  fn t(s: &str) -> Item {
    Item::Text(s.into())
  }

  fn grid() -> Vec<Vec<Item>> {
    vec![
      vec![t("Name"), t("Amount"), t("Paid")],
      vec![t("Rent, flat"), Item::Number(1200.0), Item::Bool(true)],
      vec![t("Food"), Item::Number(310.5), Item::Empty],
    ]
  }

  #[test]
  fn formats_by_extension() {
    assert_eq!(DataFormat::of_path("a.CSV"), Some(DataFormat::Csv));
    assert_eq!(DataFormat::of_path("~/x/b.yml"), Some(DataFormat::Yaml));
    assert_eq!(DataFormat::of_path("c.json"), Some(DataFormat::Json));
    assert_eq!(DataFormat::of_path("d.txt"), None);
    assert_eq!(DataFormat::of_path("noext"), None);
  }

  #[test]
  fn export_formats() {
    let g = grid();
    assert_eq!(
      export(&g, DataFormat::Csv, Layout::Rows),
      "Name,Amount,Paid\n\"Rent, flat\",1200,TRUE\nFood,310.5,\n"
    );
    let json = export(&g, DataFormat::Json, Layout::Records);
    assert!(
      json.starts_with(
        "[\n  {\n    \"Name\": \"Rent, flat\",\n    \"Amount\": 1200,\n    \"Paid\": true\n  },"
      ),
      "{json}"
    );
    assert!(json.contains("\"Paid\": null"));
    let rows = export(&g, DataFormat::Json, Layout::Rows);
    assert!(rows.contains("\"Food\",\n    310.5,\n    null"), "{rows}");
    let yaml = export(&g, DataFormat::Yaml, Layout::Records);
    assert_eq!(
      yaml,
      "- Name: Rent, flat\n  Amount: 1200\n  Paid: true\n- Name: Food\n  Amount: 310.5\n  Paid: null\n"
    );
  }

  #[test]
  fn record_keys_are_unique() {
    let keys = record_keys(&[t("A"), Item::Empty, t("A"), Item::Number(3.0), t("A")]);
    assert_eq!(keys, ["A", "Column 2", "A 2", "3", "A 3"]);
  }

  #[test]
  fn import_roundtrips() {
    let g = grid();
    for f in DataFormat::ALL {
      for layout in [Layout::Rows, Layout::Records] {
        let text = export(&g, f, layout);
        let back = import(&text, f, None).unwrap();
        if f == DataFormat::Csv {
          // CSV fields come back as text (read like typed input by the app).
          assert_eq!(back[1][0], t("Rent, flat"));
          assert_eq!(back[1][1], t("1200"));
          assert_eq!(back[2][2], Item::Empty);
          continue;
        }
        assert_eq!(back, g, "{f:?} {layout:?}");
      }
    }
  }

  #[test]
  fn csv_parsing() {
    assert_eq!(detect_delimiter("a;b;c\n1,5;2;3"), ';');
    assert_eq!(detect_delimiter("a\tb\n"), '\t');
    assert_eq!(detect_delimiter("\"x;y\",b\n"), ',');
    assert_eq!(detect_delimiter("single"), ',');
    let rows = parse_csv("\u{feff}a,\"b \"\"q\"\"\nc\",\r\nx,y\rz", ',');
    assert_eq!(
      rows,
      [
        vec![t("a"), t("b \"q\"\nc"), Item::Empty],
        vec![t("x"), t("y")],
        vec![t("z")]
      ]
    );
    assert_eq!(
      parse_csv("a\n", ',').len(),
      1,
      "trailing line end adds no row"
    );
  }

  #[test]
  fn import_shapes() {
    // Records with differing keys: header of all keys in order of appearance.
    let g = import(
      r#"[{"a": 1, "b": "x"}, {"b": "y", "c": [1, 2]}]"#,
      DataFormat::Json,
      None,
    )
    .unwrap();
    assert_eq!(g[0], [t("a"), t("b"), t("c")]);
    assert_eq!(g[2], [Item::Empty, t("y"), t("[1,2]")]);
    // A list of scalars is one column.
    let g = import("- 1\n- two\n- true\n", DataFormat::Yaml, None).unwrap();
    assert_eq!(
      g,
      [
        vec![Item::Number(1.0)],
        vec![t("two")],
        vec![Item::Bool(true)]
      ]
    );
    assert!(import("{\"a\": 1}", DataFormat::Json, None).is_err());
    assert!(import("[1,", DataFormat::Json, None).is_err());
  }
}
