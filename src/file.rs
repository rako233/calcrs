//! Workbook file format: YAML, see CLAUDE.md "File format".

use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::Path;

use anyhow::{Context, bail};
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::address::CellAddr;
use crate::workbook::Workbook;

pub const FORMAT_VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct FileData {
  format_version: u32,
  sheets: Vec<SheetData>,
}

#[derive(Serialize, Deserialize)]
struct SheetData {
  name: String,
  #[serde(default)]
  cells: Cells,
}

/// Cells keyed by address. Written in row-major order (A1, B1, A2, ...) for stable, readable
/// diffs; read in any order.
#[derive(Default)]
struct Cells(Vec<(CellAddr, CellData)>);

#[derive(Serialize, Deserialize)]
struct CellData {
  #[serde(deserialize_with = "scalar_as_string")]
  value: String,
}

impl Serialize for Cells {
  fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
    let mut sorted: Vec<_> = self.0.iter().collect();
    sorted.sort_by_key(|(a, _)| (a.row, a.col));
    let mut m = s.serialize_map(Some(sorted.len()))?;
    for (addr, cell) in sorted {
      m.serialize_entry(&addr.to_string(), cell)?;
    }
    m.end()
  }
}

impl<'de> Deserialize<'de> for Cells {
  fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
    let map = Option::<HashMap<String, CellData>>::deserialize(d)?.unwrap_or_default();
    let mut out = Vec::with_capacity(map.len());
    for (k, v) in map {
      let addr = CellAddr::parse(&k)
        .ok_or_else(|| serde::de::Error::custom(format!("invalid cell address '{k}'")))?;
      out.push((addr, v));
    }
    Ok(Cells(out))
  }
}

/// Accept hand-written unquoted scalars (`value: 42`, `value: true`) as their text form.
fn scalar_as_string<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
  use serde_norway::Value as Y;
  Ok(match Y::deserialize(d)? {
    Y::String(s) => s,
    Y::Number(n) => n.to_string(),
    Y::Bool(b) => if b { "TRUE" } else { "FALSE" }.to_string(),
    Y::Null => String::new(),
    _ => return Err(serde::de::Error::custom("cell value must be a scalar")),
  })
}

pub fn to_yaml(wb: &Workbook) -> anyhow::Result<String> {
  let data = FileData {
    format_version: FORMAT_VERSION,
    sheets: wb
      .sheets
      .iter()
      .map(|s| SheetData {
        name: s.name.clone(),
        cells: Cells(
          s.cells
            .iter()
            .map(|(a, c)| {
              (
                *a,
                CellData {
                  value: c.raw.clone(),
                },
              )
            })
            .collect(),
        ),
      })
      .collect(),
  };
  Ok(serde_norway::to_string(&data)?)
}

pub fn from_yaml(text: &str) -> anyhow::Result<Workbook> {
  // Read the version first, so a newer file gives a clear message instead of a schema error.
  let raw: serde_norway::Value = serde_norway::from_str(text).context("not valid YAML")?;
  let version = raw
    .get("format_version")
    .and_then(|v| v.as_u64())
    .context("missing or invalid 'format_version'")?;
  if version > FORMAT_VERSION as u64 {
    bail!("file format version {version} is newer than supported ({FORMAT_VERSION})");
  }
  let data: FileData = serde_norway::from_value(raw).context("invalid workbook file")?;
  if data.sheets.is_empty() {
    bail!("workbook has no sheets");
  }
  let mut seen = Vec::<String>::new();
  for s in &data.sheets {
    if s.name.trim().is_empty() {
      bail!("sheet with empty name");
    }
    if seen.iter().any(|n| n.eq_ignore_ascii_case(&s.name)) {
      bail!("duplicate sheet name '{}'", s.name);
    }
    seen.push(s.name.clone());
  }
  Ok(Workbook::from_sheets(
    data
      .sheets
      .into_iter()
      .map(|s| {
        (
          s.name,
          s.cells.0.into_iter().map(|(a, c)| (a, c.value)).collect(),
        )
      })
      .collect(),
  ))
}

pub fn load(path: &Path) -> anyhow::Result<Workbook> {
  let text = fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))?;
  from_yaml(&text).with_context(|| format!("cannot load {}", path.display()))
}

/// Atomic save: write a temp file in the same directory, sync, then rename over the target.
pub fn save(wb: &Workbook, path: &Path) -> anyhow::Result<()> {
  let text = to_yaml(wb)?;
  let dir = path
    .parent()
    .filter(|p| !p.as_os_str().is_empty())
    .unwrap_or(Path::new("."));
  let name = path
    .file_name()
    .context("invalid file name")?
    .to_string_lossy();
  let tmp = dir.join(format!(".{name}.tmp"));
  let result = (|| {
    let mut f = fs::File::create(&tmp)?;
    f.write_all(text.as_bytes())?;
    f.sync_all()?;
    fs::rename(&tmp, path)
  })();
  if result.is_err() {
    let _ = fs::remove_file(&tmp);
  }
  result.with_context(|| format!("cannot save {}", path.display()))
}

#[cfg(test)]
mod tests {
  use super::*;

  fn a(s: &str) -> CellAddr {
    CellAddr::parse(s).unwrap()
  }

  #[test]
  fn roundtrip_preserves_raw_content() {
    let mut wb = Workbook::new();
    let tricky = [
      "42",
      "no",
      "1.10",
      "'007",
      "=SUM(A1:A2)",
      "a: b",
      "# not a comment",
      "",
      "~",
    ];
    for (i, raw) in tricky.iter().enumerate() {
      wb.set_cell(0, CellAddr::new(0, i as u32), raw);
    }
    let d = wb.add_sheet("My Data");
    wb.set_cell(d, a("B2"), "=Sheet1!A1*2");

    let yaml = to_yaml(&wb).unwrap();
    let wb2 = from_yaml(&yaml).unwrap();
    for (i, raw) in tricky.iter().enumerate() {
      assert_eq!(wb2.raw(0, CellAddr::new(0, i as u32)), *raw, "{yaml}");
    }
    assert_eq!(wb2.sheets[1].name, "My Data");
    assert_eq!(wb2.value(1, a("B2")).display(), "84");
    assert_eq!(to_yaml(&wb2).unwrap(), yaml);
  }

  #[test]
  fn cells_written_row_major() {
    let mut wb = Workbook::new();
    for addr in ["B2", "A10", "A2", "B1", "A1"] {
      wb.set_cell(0, a(addr), "1");
    }
    let yaml = to_yaml(&wb).unwrap();
    let order: Vec<_> = ["A1:", "B1:", "A2:", "B2:", "A10:"]
      .iter()
      .map(|k| yaml.find(k).unwrap())
      .collect();
    assert!(order.windows(2).all(|w| w[0] < w[1]), "{yaml}");
  }

  #[test]
  fn hand_written_file() {
    let text = r#"
format_version: 1
future_field: ignored
sheets:
  - name: S
    cells:
      a1: { value: 42 }
      A2: { value: true, style: bold }
      A3: { value: '=A1+1' }
  - name: Empty
"#;
    let wb = from_yaml(text).unwrap();
    assert_eq!(wb.raw(0, a("A1")), "42");
    assert_eq!(wb.raw(0, a("A2")), "TRUE");
    assert_eq!(wb.value(0, a("A3")).display(), "43");
    assert_eq!(wb.sheets.len(), 2);
  }

  #[test]
  fn rejects_bad_files() {
    for (text, msg) in [
      ("format_version: 2\nsheets: []", "newer"),
      ("sheets: []", "format_version"),
      ("format_version: 1\nsheets: []", "no sheets"),
      (
        "format_version: 1\nsheets: [{name: a}, {name: A}]",
        "duplicate",
      ),
      (
        "format_version: 1\nsheets: [{name: a, cells: {X0: {value: 1}}}]",
        "invalid",
      ),
      (
        "format_version: 1\nsheets: [{name: a, cells: {A1: {value: [1]}}}]",
        "invalid",
      ),
      ("{{", "YAML"),
    ] {
      let err = format!("{:#}", from_yaml(text).err().expect(text));
      assert!(err.contains(msg), "{text}: {err}");
    }
  }

  #[test]
  fn save_and_load_file() {
    let dir = std::env::temp_dir().join(format!("sheet-test-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("t.sheet.yaml");
    let mut wb = Workbook::new();
    wb.set_cell(0, a("C3"), "hello");
    save(&wb, &path).unwrap();
    assert!(!dir.join(".t.sheet.yaml.tmp").exists());
    assert_eq!(load(&path).unwrap().raw(0, a("C3")), "hello");
    fs::remove_dir_all(&dir).unwrap();
  }
}
