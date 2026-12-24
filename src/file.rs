//! Workbook file format: YAML, see CLAUDE.md "File format".

use crate::pdf::{Orientation, Paper, PrintSettings};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::Write;
use std::path::Path;

use anyhow::{Context, bail};
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::address::{CellAddr, MAX_ROWS, col_from_letters, col_to_letters};
use crate::chart::{self, Chart, ChartKind};
use crate::conditional::{CondFormat, RuleKind};
use crate::format::{
  Align, Color, Format, MAX_DECIMALS, NumberKind, NumberSettings, RangeFormat, display_value,
};
use crate::value::Value;
use crate::workbook::{self, DEFAULT_COL_WIDTH, MAX_COL_WIDTH, MIN_COL_WIDTH, Workbook};

pub const FORMAT_VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct FileData {
  format_version: u32,
  /// Named cell styles, referenced by `style:` in cells.
  #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
  styles: BTreeMap<String, StyleData>,
  /// Named ranges: name -> `Sheet1!$B$2:$B$13`.
  #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
  names: BTreeMap<String, String>,
  /// Iterative calculation (only when switched on or changed).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  calculation: Option<CalcFile>,
  sheets: Vec<SheetData>,
}

/// A named style: any subset of format attributes. Unset attributes are not written; an explicit
/// `false` is (it overrides inherited values).
#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
struct StyleData {
  #[serde(skip_serializing_if = "Option::is_none")]
  fg: Option<String>,
  #[serde(skip_serializing_if = "Option::is_none")]
  bg: Option<String>,
  #[serde(skip_serializing_if = "Option::is_none")]
  bold: Option<bool>,
  #[serde(skip_serializing_if = "Option::is_none")]
  italic: Option<bool>,
  #[serde(skip_serializing_if = "Option::is_none")]
  underline: Option<bool>,
  #[serde(skip_serializing_if = "Option::is_none")]
  strikethrough: Option<bool>,
  #[serde(skip_serializing_if = "Option::is_none")]
  align: Option<String>,
  #[serde(skip_serializing_if = "Option::is_none")]
  decimals: Option<u8>,
  #[serde(skip_serializing_if = "Option::is_none")]
  thousands: Option<bool>,
  /// `general`, `percent`, `date`, `time`, `datetime`.
  #[serde(skip_serializing_if = "Option::is_none")]
  number: Option<String>,
  /// A number format code (`'#,##0.00;[Red]-#,##0.00'`).
  #[serde(skip_serializing_if = "Option::is_none")]
  format: Option<String>,
  /// Border sides: `all`, `none`, `top+bottom`, ...
  #[serde(skip_serializing_if = "Option::is_none")]
  border: Option<String>,
  #[serde(skip_serializing_if = "Option::is_none")]
  wrap: Option<bool>,
}

impl From<&Format> for StyleData {
  fn from(f: &Format) -> Self {
    Self {
      fg: f.fg.map(|c| c.name()),
      bg: f.bg.map(|c| c.name()),
      bold: f.bold,
      italic: f.italic,
      underline: f.underline,
      strikethrough: f.strikethrough,
      align: f.align.map(|a| a.name().to_string()),
      decimals: f.decimals,
      thousands: f.thousands,
      number: f.number.map(|k| k.name().to_string()),
      format: f.code.map(|c| c.text().to_string()),
      border: f.border.map(crate::format::border::name),
      wrap: f.wrap,
    }
  }
}

impl StyleData {
  fn to_format(&self, name: &str) -> anyhow::Result<Format> {
    let color = |c: &Option<String>| -> anyhow::Result<Option<Color>> {
      c.as_deref()
        .map(|c| Color::parse(c).with_context(|| format!("style '{name}': invalid color '{c}'")))
        .transpose()
    };
    let align = self
      .align
      .as_deref()
      .map(|a| Align::parse(a).with_context(|| format!("style '{name}': invalid align '{a}'")))
      .transpose()?;
    let number = self
      .number
      .as_deref()
      .map(|n| {
        NumberKind::parse(n).with_context(|| format!("style '{name}': invalid number format '{n}'"))
      })
      .transpose()?;
    if self.decimals.is_some_and(|d| d > MAX_DECIMALS) {
      bail!("style '{name}': decimals must be 0..={MAX_DECIMALS}");
    }
    let code = match &self.format {
      None => None,
      Some(c) => {
        crate::numfmt::check(c)
          .map_err(|e| anyhow::anyhow!("style '{name}': format '{c}': {e}"))?;
        Some(crate::numfmt::Code::new(c))
      }
    };
    let border = self
      .border
      .as_deref()
      .map(|b| {
        crate::format::border::parse(b)
          .with_context(|| format!("style '{name}': invalid border '{b}'"))
      })
      .transpose()?;
    Ok(Format {
      fg: color(&self.fg)?,
      bg: color(&self.bg)?,
      bold: self.bold,
      italic: self.italic,
      underline: self.underline,
      strikethrough: self.strikethrough,
      align,
      decimals: self.decimals,
      thousands: self.thousands,
      number,
      code,
      border,
      wrap: self.wrap,
    })
  }
}

/// Style names are generated from the attributes on save (`bold`, `bold_fg-red_dec2`, ...), so
/// files stay readable; hand-written files may use any name.
pub fn style_name(f: &Format) -> String {
  let flag =
    |v: Option<bool>, n: &str| v.map(|on| if on { n.to_string() } else { format!("no-{n}") });
  let color =
    |c: Option<Color>, n: &str| c.map(|c| format!("{n}-{}", c.name().trim_start_matches('#')));
  let parts: Vec<String> = [
    flag(f.bold, "bold"),
    flag(f.italic, "italic"),
    flag(f.underline, "underline"),
    flag(f.strikethrough, "strike"),
    color(f.fg, "fg"),
    color(f.bg, "bg"),
    f.align.map(|a| a.name().to_string()),
    f.decimals.map(|d| format!("dec{d}")),
    flag(f.thousands, "thousands"),
    f.number.map(|k| k.name().to_string()),
    f.code.map(|c| code_name(&c.text())),
    f.border.map(|b| {
      format!(
        "border-{}",
        crate::format::border::name(b).replace('+', "-")
      )
    }),
    flag(f.wrap, "wrap"),
  ]
  .into_iter()
  .flatten()
  .collect();
  if parts.is_empty() {
    "plain".into()
  } else {
    parts.join("_")
  }
}

/// `fmt-0-00-kg-1f3a`: the code's letters and digits plus a hash of it (codes that differ
/// only in punctuation get different names).
fn code_name(code: &str) -> String {
  let mut h: u32 = 0x811c_9dc5;
  for b in code.bytes() {
    h = (h ^ u32::from(b)).wrapping_mul(0x0100_0193);
  }
  let words: Vec<String> = code
    .split(|c: char| !c.is_alphanumeric())
    .filter(|w| !w.is_empty())
    .map(str::to_lowercase)
    .collect();
  let mut base = words.join("-");
  base.truncate(24);
  format!("fmt-{base}-{:04x}", h & 0xffff)
}

/// Register a format in the style table and return its name.
fn style_ref(styles: &mut BTreeMap<String, StyleData>, f: &Format) -> String {
  let name = style_name(f);
  styles
    .entry(name.clone())
    .or_insert_with(|| StyleData::from(f));
  name
}

/// A conditional format rule.
#[derive(Serialize, Deserialize)]
struct CondData {
  range: String,
  /// `greater_than`, `between`, `text_contains`, `even_rows`, `formula`, ...
  rule: String,
  #[serde(default, skip_serializing_if = "String::is_empty")]
  value: String,
  #[serde(default, skip_serializing_if = "String::is_empty")]
  value2: String,
  /// Empty for rules without a format (color scale, data bar, icon set).
  #[serde(default, skip_serializing_if = "String::is_empty")]
  style: String,
}

/// How one series of a combo chart is drawn.
#[derive(Serialize, Deserialize)]
struct SeriesFile {
  /// `column` or `line`.
  #[serde(rename = "type")]
  kind: String,
  /// `left` or `right`.
  axis: String,
}

/// A table: name, range (header row first), totals row, banded rows.
#[derive(Serialize, Deserialize)]
struct TableFile {
  name: String,
  range: String,
  #[serde(default, skip_serializing_if = "std::ops::Not::not")]
  totals: bool,
  #[serde(default = "yes", skip_serializing_if = "Clone::clone")]
  banded: bool,
}

/// A pivot table: source (with sheet), fields as column letters of the source sheet.
#[derive(Serialize, Deserialize)]
struct PivotFile {
  source: String,
  rows: String,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  columns: Option<String>,
  values: Vec<PivotValueFile>,
  anchor: String,
  output: String,
}

#[derive(Serialize, Deserialize)]
struct PivotValueFile {
  field: String,
  /// `sum`, `count`, `average`, `min`, `max`.
  function: String,
}

impl PivotFile {
  fn from_pivot(p: &crate::pivot::Pivot) -> Self {
    let letters = |off: u32| col_to_letters(p.src_lo.col + off);
    let source = format!("{}:{}", p.src_lo, p.src_hi);
    Self {
      source: if p.src_sheet.is_empty() {
        format!("#REF!{source}")
      } else {
        format!(
          "{}!{source}",
          crate::formula::quote_sheet_name(&p.src_sheet)
        )
      },
      rows: letters(p.rows),
      columns: p.cols.map(letters),
      values: p
        .values
        .iter()
        .map(|(off, agg)| PivotValueFile {
          field: letters(*off),
          function: agg.name().into(),
        })
        .collect(),
      anchor: p.anchor.to_string(),
      output: format!("{}:{}", p.anchor, p.out_hi),
    }
  }

  fn to_pivot(&self, sheet: &str) -> anyhow::Result<crate::pivot::Pivot> {
    let what = || format!("sheet '{sheet}': pivot table at {}", self.anchor);
    let (src_sheet, src_lo, src_hi) = crate::chart::parse_data_range(&self.source)
      .with_context(|| format!("{}: invalid source '{}'", what(), self.source))?;
    let field = |letters: &str| -> anyhow::Result<u32> {
      let col = CellAddr::parse(&format!("{}1", letters.trim().to_ascii_uppercase()))
        .map(|a| a.col)
        .filter(|c| (src_lo.col..=src_hi.col).contains(c))
        .with_context(|| format!("{}: field '{letters}' is not in the source", what()))?;
      Ok(col - src_lo.col)
    };
    let values = self
      .values
      .iter()
      .map(|v| {
        let agg = crate::pivot::Agg::parse(&v.function)
          .with_context(|| format!("{}: unknown function '{}'", what(), v.function))?;
        Ok((field(&v.field)?, agg))
      })
      .collect::<anyhow::Result<Vec<_>>>()?;
    if values.is_empty() {
      bail!("{}: no value field", what());
    }
    let anchor = CellAddr::parse(&self.anchor.to_ascii_uppercase())
      .with_context(|| format!("{}: invalid anchor", what()))?;
    let (_, out_hi) = parse_range(&self.output.to_ascii_uppercase())
      .with_context(|| format!("{}: invalid output '{}'", what(), self.output))?;
    Ok(crate::pivot::Pivot {
      src_sheet: src_sheet.unwrap_or_else(|| sheet.to_string()),
      src_lo,
      src_hi,
      rows: field(&self.rows)?,
      cols: self.columns.as_deref().map(field).transpose()?,
      values,
      anchor,
      out_hi,
    })
  }
}

#[derive(Serialize, Deserialize)]
struct CalcFile {
  #[serde(default)]
  iterative: bool,
  #[serde(default = "default_iterations")]
  max_iterations: u32,
  #[serde(default = "default_change")]
  max_change: f64,
}

fn default_iterations() -> u32 {
  100
}

fn default_change() -> f64 {
  0.001
}

/// Page setup of a sheet; only values that differ from the defaults are written.
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct PrintFile {
  #[serde(skip_serializing_if = "Option::is_none")]
  paper: Option<String>,
  #[serde(skip_serializing_if = "Option::is_none")]
  orientation: Option<String>,
  #[serde(skip_serializing_if = "std::ops::Not::not")]
  fit_width: bool,
  /// `1` or `1:2` (row numbers).
  #[serde(skip_serializing_if = "Option::is_none")]
  repeat_rows: Option<String>,
  #[serde(skip_serializing_if = "std::ops::Not::not")]
  headings: bool,
  #[serde(skip_serializing_if = "Option::is_none")]
  gridlines: Option<bool>,
  #[serde(skip_serializing_if = "Option::is_none")]
  area: Option<String>,
}

impl PrintFile {
  fn from_settings(p: &PrintSettings) -> Option<Self> {
    if *p == PrintSettings::default() {
      return None;
    }
    Some(Self {
      paper: (p.paper != Paper::A4).then(|| p.paper.name().into()),
      orientation: (p.orientation != Orientation::Auto).then(|| p.orientation.name().into()),
      fit_width: p.fit_width,
      repeat_rows: p.repeat_rows.map(|(a, b)| {
        if a == b {
          format!("{}", a + 1)
        } else {
          format!("{}:{}", a + 1, b + 1)
        }
      }),
      headings: p.headings,
      gridlines: (!p.gridlines).then_some(false),
      area: p.area.map(|(lo, hi)| format!("{lo}:{hi}")),
    })
  }

  fn to_settings(&self, sheet: &str) -> anyhow::Result<PrintSettings> {
    let what = |k: &str, v: &str| format!("sheet '{sheet}': invalid print {k} '{v}'");
    Ok(PrintSettings {
      paper: match &self.paper {
        None => Paper::A4,
        Some(p) => Paper::parse(p).with_context(|| what("paper", p))?,
      },
      orientation: match &self.orientation {
        None => Orientation::Auto,
        Some(o) => Orientation::parse(o).with_context(|| what("orientation", o))?,
      },
      fit_width: self.fit_width,
      repeat_rows: match &self.repeat_rows {
        None => None,
        Some(r) => Some(parse_rows(r).with_context(|| what("repeat_rows", r))?),
      },
      headings: self.headings,
      gridlines: self.gridlines.unwrap_or(true),
      area: match &self.area {
        None => None,
        Some(a) => Some(parse_range(&a.to_ascii_uppercase()).with_context(|| what("area", a))?),
      },
    })
  }
}

/// `3:5` (rows from 1) or `B:D`, with a trailing `-` when collapsed.
fn parse_group(s: &str, rows: bool) -> Option<workbook::Group> {
  let s = s.trim();
  let (s, collapsed) = match s.strip_suffix('-') {
    Some(r) => (r, true),
    None => (s, false),
  };
  let (a, b) = s.split_once(':')?;
  let one = |t: &str| -> Option<u32> {
    if rows {
      t.trim()
        .parse::<u32>()
        .ok()
        .filter(|n| (1..=MAX_ROWS).contains(n))
        .map(|n| n - 1)
    } else {
      CellAddr::parse(&format!("{}1", t.trim().to_ascii_uppercase())).map(|a| a.col)
    }
  };
  let (a, b) = (one(a)?, one(b)?);
  Some(workbook::Group {
    lo: a.min(b),
    hi: a.max(b),
    collapsed,
  })
}

/// `3` or `1:2` (row numbers from 1) -> 0-based first and last row.
pub fn parse_rows(s: &str) -> Option<(u32, u32)> {
  let num = |t: &str| {
    t.trim()
      .parse::<u32>()
      .ok()
      .filter(|n| (1..=MAX_ROWS).contains(n))
      .map(|n| n - 1)
  };
  match s.split_once(':') {
    Some((a, b)) => {
      let (a, b) = (num(a)?, num(b)?);
      Some((a.min(b), a.max(b)))
    }
    None => num(s).map(|n| (n, n)),
  }
}

/// A data validation rule.
#[derive(Serialize, Deserialize)]
struct ValidationFile {
  range: String,
  /// `list`, `whole`, `decimal`, `date`, `text_length`, `custom`.
  #[serde(rename = "type")]
  kind: String,
  #[serde(default, skip_serializing_if = "String::is_empty")]
  value: String,
  #[serde(default, skip_serializing_if = "String::is_empty")]
  value2: String,
  /// `stop` (default) or `warning`.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  error: Option<String>,
}

/// An AutoFilter: range (first row = header) and the filters by column letters.
#[derive(Serialize, Deserialize)]
struct FilterFile {
  range: String,
  #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
  columns: BTreeMap<String, ColumnFilterFile>,
}

#[derive(Serialize, Deserialize)]
struct ColumnFilterFile {
  /// Allowed values as shown (omitted = all).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  values: Option<Vec<String>>,
  #[serde(default, skip_serializing_if = "String::is_empty")]
  condition: String,
}

/// A chart: type, data range and where it floats over the sheet.
#[derive(Serialize, Deserialize)]
struct ChartFile {
  /// `line`, `column`, `bar`, `scatter`.
  #[serde(rename = "type")]
  kind: String,
  /// Data range, e.g. `A1:C13`.
  data: String,
  /// Top-left cell the chart covers.
  anchor: String,
  /// Size in screen columns x rows, e.g. `60x18`.
  size: String,
  /// `columns` (default) or `rows`: how the series run.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  series_in: Option<String>,
  /// The first row (column with series in rows) holds the series names.
  #[serde(default, skip_serializing_if = "is_false")]
  header: bool,
  /// The first column (row) holds the category labels / x values.
  #[serde(default, skip_serializing_if = "is_false")]
  labels: bool,
  #[serde(default, skip_serializing_if = "String::is_empty")]
  title: String,
  /// Axis titles (horizontal, vertical).
  #[serde(default, skip_serializing_if = "String::is_empty")]
  x_title: String,
  #[serde(default, skip_serializing_if = "String::is_empty")]
  y_title: String,
  /// Title of the right value axis (combo charts).
  #[serde(default, skip_serializing_if = "String::is_empty")]
  y2_title: String,
  /// Combo charts: type and axis of each series, in order.
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  series: Vec<SeriesFile>,
  #[serde(default = "yes", skip_serializing_if = "is_true")]
  legend: bool,
  /// Gridlines: `value` or `both` (omitted = none).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  grid: Option<String>,
  /// `stacked` or `percent` (column, bar, area); omitted = side by side.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  stacking: Option<String>,
  /// Line charts: dots at the data points.
  #[serde(default, skip_serializing_if = "is_false")]
  markers: bool,
  /// Scatter charts: `linear`, `exponential`, `logarithmic`, `power` or `polynomial`.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  trendline: Option<String>,
  /// Show the trendline's equation and R² in the legend.
  #[serde(default, skip_serializing_if = "is_false")]
  trend_equation: bool,
  /// Values written at the bars, points and areas.
  #[serde(default, skip_serializing_if = "is_false")]
  data_labels: bool,
  /// Logarithmic value axis (both value axes of a combo chart).
  #[serde(default, skip_serializing_if = "is_false")]
  log_scale: bool,
  /// Scatter charts: logarithmic x axis; lines connecting the points.
  #[serde(default, skip_serializing_if = "is_false")]
  x_log: bool,
  #[serde(default, skip_serializing_if = "is_false")]
  lines: bool,
  /// Histograms: bin width (omitted = automatic).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  bin_width: Option<f64>,
  /// Line charts: steps instead of slopes.
  #[serde(default, skip_serializing_if = "is_false")]
  steps: bool,
  /// `fixed`, `percent`, `stddev` or `stderr`, and the amount (omitted = default).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  error_bars: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  error_amount: Option<f64>,
  /// Moving average trendline: points per average (omitted = 2).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  period: Option<u16>,
  /// `upper_right`, `upper_left`, `lower_right`, `lower_left`, `right`, `bottom` (omitted =
  /// automatic).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  legend_position: Option<String>,
  /// Series colors in order: a color name or `auto`.
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  colors: Vec<String>,
  /// Manual axis bounds (omitted = automatic); `x_*` for scatter charts.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  value_min: Option<f64>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  value_max: Option<f64>,
  /// Bounds of the right value axis (combo charts).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  value2_min: Option<f64>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  value2_max: Option<f64>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  x_min: Option<f64>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  x_max: Option<f64>,
}

fn is_false(b: &bool) -> bool {
  !*b
}

fn is_true(b: &bool) -> bool {
  *b
}

fn yes() -> bool {
  true
}

impl ChartFile {
  fn from(c: &Chart) -> Self {
    Self {
      kind: c.kind.name().to_string(),
      data: c.data_range_text(),
      anchor: c.anchor.to_string(),
      size: format!("{}x{}", c.width, c.height),
      series_in: c.by_rows.then(|| "rows".to_string()),
      header: c.header,
      labels: c.labels,
      title: c.title.clone(),
      x_title: c.x_title.clone(),
      y_title: c.y_title.clone(),
      y2_title: c.y2_title.clone(),
      series: c
        .combo
        .iter()
        .map(|s| SeriesFile {
          kind: if s.line { "line" } else { "column" }.into(),
          axis: if s.right { "right" } else { "left" }.into(),
        })
        .collect(),
      legend: c.legend,
      grid: (c.grid != chart::Grid::None).then(|| c.grid.name().to_string()),
      stacking: (c.stacking != chart::Stacking::None).then(|| c.stacking.name().to_string()),
      markers: c.markers,
      trendline: (c.trend != chart::Trend::None).then(|| c.trend.name().to_string()),
      trend_equation: c.trend_equation,
      data_labels: c.data_labels,
      log_scale: c.log_scale,
      x_log: c.x_log,
      lines: c.lines,
      bin_width: c.scale.bin_width,
      steps: c.steps,
      error_bars: (c.error_bars != chart::ErrorBars::None).then(|| c.error_bars.name().to_string()),
      error_amount: c.scale.error_amount,
      period: (c.period != 2).then_some(c.period),
      legend_position: (c.legend_pos != chart::LegendPos::Auto)
        .then(|| c.legend_pos.name().to_string()),
      colors: {
        // Trailing automatic colors are left out.
        let n = c
          .series_colors
          .iter()
          .rposition(Option::is_some)
          .map_or(0, |i| i + 1);
        c.series_colors[..n]
          .iter()
          .map(|o| {
            o.map_or("auto", |i| chart::COLOR_NAMES[i as usize % 10])
              .to_string()
          })
          .collect()
      },
      value_min: c.scale.value_min,
      value_max: c.scale.value_max,
      value2_min: c.scale.value2_min,
      value2_max: c.scale.value2_max,
      x_min: c.scale.x_min,
      x_max: c.scale.x_max,
    }
  }

  fn to_chart(&self, sheet: &str) -> anyhow::Result<Chart> {
    let what = || format!("chart {} in sheet '{sheet}'", self.data);
    let kind = ChartKind::parse(&self.kind)
      .with_context(|| format!("{}: unknown type '{}'", what(), self.kind))?;
    let (data_sheet, lo, hi) = chart::parse_data_range(&self.data)
      .with_context(|| format!("{}: invalid data range", what()))?;
    let anchor = CellAddr::parse(&self.anchor.trim().to_ascii_uppercase())
      .with_context(|| format!("{}: invalid anchor '{}'", what(), self.anchor))?;
    let size = |t: &str, lo: u16| {
      t.trim()
        .parse::<u16>()
        .ok()
        .filter(|n| (lo..=chart::MAX_SIZE).contains(n))
    };
    let (width, height) = self
      .size
      .split_once(['x', 'X'])
      .and_then(|(w, h)| Some((size(w, chart::MIN_WIDTH)?, size(h, chart::MIN_HEIGHT)?)))
      .with_context(|| {
        format!(
          "{}: invalid size '{}' (columns x rows, {}..{} x {}..{})",
          what(),
          self.size,
          chart::MIN_WIDTH,
          chart::MAX_SIZE,
          chart::MIN_HEIGHT,
          chart::MAX_SIZE
        )
      })?;
    let by_rows = match self.series_in.as_deref().map(str::trim) {
      None | Some("columns") => false,
      Some("rows") => true,
      Some(o) => bail!("{}: series_in must be columns or rows, not '{o}'", what()),
    };
    let scale = chart::Scale {
      value_min: self.value_min,
      value_max: self.value_max,
      value2_min: self.value2_min,
      value2_max: self.value2_max,
      x_min: self.x_min,
      x_max: self.x_max,
      bin_width: self.bin_width,
      error_amount: self.error_amount,
    };
    scale
      .check_with(self.log_scale, self.x_log)
      .map_err(|e| anyhow::anyhow!("{}: {e}", what()))?;
    let stacking = match &self.stacking {
      None => chart::Stacking::None,
      Some(s) => chart::Stacking::parse(s).with_context(|| {
        format!(
          "{}: stacking must be none, stacked or percent, not '{s}'",
          what()
        )
      })?,
    };
    let combo = self
      .series
      .iter()
      .enumerate()
      .map(|(i, s)| {
        let line = match s.kind.trim() {
          "column" => false,
          "line" => true,
          o => bail!(
            "{}: series {}: type must be column or line, not '{o}'",
            what(),
            i + 1
          ),
        };
        let right = match s.axis.trim() {
          "left" => false,
          "right" => true,
          o => bail!(
            "{}: series {}: axis must be left or right, not '{o}'",
            what(),
            i + 1
          ),
        };
        Ok(chart::SeriesStyle { line, right })
      })
      .collect::<anyhow::Result<Vec<_>>>()?;
    let trend = match &self.trendline {
      None => chart::Trend::None,
      Some(t) => chart::Trend::parse(t).with_context(|| {
        format!(
          "{}: trendline must be linear, exponential, logarithmic, power or polynomial, not '{t}'",
          what()
        )
      })?,
    };
    let grid = match &self.grid {
      None => chart::Grid::None,
      Some(g) => chart::Grid::parse(g)
        .with_context(|| format!("{}: grid must be none, value or both, not '{g}'", what()))?,
    };
    let error_bars = match &self.error_bars {
      None => chart::ErrorBars::None,
      Some(e) => chart::ErrorBars::parse(e).with_context(|| {
        format!(
          "{}: error_bars must be fixed, percent, stddev or stderr, not '{e}'",
          what()
        )
      })?,
    };
    let legend_pos = match &self.legend_position {
      None => chart::LegendPos::Auto,
      Some(p) => chart::LegendPos::parse(p)
        .with_context(|| format!("{}: unknown legend_position '{p}'", what()))?,
    };
    let series_colors = self
      .colors
      .iter()
      .map(|c| match c.trim() {
        "auto" => Ok(None),
        name => chart::COLOR_NAMES
          .iter()
          .position(|n| n.eq_ignore_ascii_case(name))
          .map(|i| Some(i as u8))
          .with_context(|| format!("{}: unknown color '{name}'", what())),
      })
      .collect::<anyhow::Result<Vec<_>>>()?;
    let period = self.period.unwrap_or(2);
    if period < 2 {
      bail!("{}: period must be 2 or more", what());
    }
    Ok(Chart {
      kind,
      scale,
      combo,
      data_sheet,
      steps: self.steps,
      error_bars,
      period,
      legend_pos,
      series_colors,
      grid,
      trend,
      trend_equation: self.trend_equation,
      data_labels: self.data_labels,
      log_scale: self.log_scale,
      x_log: self.x_log,
      lines: self.lines,
      y2_title: self.y2_title.clone(),
      stacking,
      markers: self.markers,
      x_title: self.x_title.clone(),
      y_title: self.y_title.clone(),
      lo,
      hi,
      by_rows,
      header: self.header,
      labels: self.labels,
      title: self.title.clone(),
      legend: self.legend,
      anchor,
      width,
      height,
    })
  }
}

#[derive(Serialize, Deserialize)]
struct RangeData {
  /// `A1:C10` (or a single cell `B2`).
  range: String,
  style: String,
}

#[derive(Serialize, Deserialize)]
struct SheetData {
  name: String,
  /// Sheet-level format.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  style: Option<String>,
  /// Range formats in priority order (later wins).
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  ranges: Vec<RangeData>,
  /// Conditional formats in priority order (first wins).
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  conditional: Vec<CondData>,
  /// Column letters -> width; only columns that differ from the default.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  column_widths: Option<ColumnWidths>,
  /// Frozen panes: the first cell that scrolls (`B2` freezes row 1 and column A).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  freeze: Option<String>,
  /// Charts floating over the sheet (later ones on top).
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  charts: Vec<ChartFile>,
  /// Hidden rows (numbers from 1) and columns (letters).
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  hidden_rows: Vec<u32>,
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  hidden_columns: Vec<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  filter: Option<FilterFile>,
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  validation: Vec<ValidationFile>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  print: Option<PrintFile>,
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pivots: Vec<PivotFile>,
  /// Merged areas: `A1:C1`.
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  merges: Vec<String>,
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  tables: Vec<TableFile>,
  /// Outline groups: `3:5` (rows from 1) / `B:D`, a trailing `-` when collapsed.
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  row_groups: Vec<String>,
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  column_groups: Vec<String>,
  /// Row heights set by hand, in screen lines, by row number (from 1).
  #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
  row_heights: BTreeMap<u32, u16>,
  #[serde(default)]
  cells: Cells,
}

/// Column widths keyed by column letters, written in column order (A, B, ..., Z, AA).
struct ColumnWidths(Vec<(u32, u16)>);

impl Serialize for ColumnWidths {
  fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
    let mut m = s.serialize_map(Some(self.0.len()))?;
    for (col, w) in &self.0 {
      m.serialize_entry(&col_to_letters(*col), w)?;
    }
    m.end()
  }
}

impl<'de> Deserialize<'de> for ColumnWidths {
  fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
    use serde::de::Error;
    let raw = BTreeMap::<String, u16>::deserialize(d)?;
    let mut out = Vec::new();
    for (letters, w) in raw {
      let col = col_from_letters(&letters.to_ascii_uppercase())
        .ok_or_else(|| D::Error::custom(format!("invalid column '{letters}' in column_widths")))?;
      if !(MIN_COL_WIDTH..=MAX_COL_WIDTH).contains(&w) {
        return Err(D::Error::custom(format!(
          "width of column {letters} must be {MIN_COL_WIDTH}..={MAX_COL_WIDTH}"
        )));
      }
      out.push((col, w));
    }
    Ok(Self(out))
  }
}

/// Cells keyed by address. Written in row-major order (A1, B1, A2, ...) for stable, readable
/// diffs; read in any order.
#[derive(Default)]
struct Cells(Vec<(CellAddr, CellData)>);

#[derive(Serialize, Deserialize)]
struct CellData {
  /// Raw content; empty for a cell that only has a style.
  #[serde(
    default,
    deserialize_with = "scalar_as_string",
    skip_serializing_if = "String::is_empty"
  )]
  value: String,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  style: Option<String>,
  /// The cell's note (comment).
  #[serde(default, skip_serializing_if = "Option::is_none")]
  note: Option<String>,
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
      let addr = CellAddr::parse(&k).ok_or_else(|| {
        serde::de::Error::custom(format!(
          "invalid cell address '{k}' (a sheet ends at XFD{MAX_ROWS})"
        ))
      })?;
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
  let mut styles = BTreeMap::new();
  let sheets = wb
    .sheets
    .iter()
    .map(|s| {
      // Union of cells with content and cells with a format.
      let mut cells: BTreeMap<CellAddr, CellData> = s
        .cells
        .iter()
        .map(|(a, c)| {
          (
            *a,
            CellData {
              value: c.raw.clone(),
              style: None,
              note: None,
            },
          )
        })
        .collect();
      for (a, f) in &s.formats {
        let name = style_ref(&mut styles, f);
        cells
          .entry(*a)
          .or_insert(CellData {
            value: String::new(),
            style: None,
            note: None,
          })
          .style = Some(name);
      }
      for (a, n) in &s.notes {
        cells
          .entry(*a)
          .or_insert(CellData {
            value: String::new(),
            style: None,
            note: None,
          })
          .note = Some(n.clone());
      }
      let style = (!s.format.is_empty()).then(|| style_ref(&mut styles, &s.format));
      let ranges = s
        .ranges
        .iter()
        .map(|r| RangeData {
          range: format!("{}:{}", r.lo, r.hi),
          style: style_ref(&mut styles, &r.format),
        })
        .collect();
      let widths: Vec<(u32, u16)> = s.col_widths.iter().map(|(c, w)| (*c, *w)).collect();
      SheetData {
        name: s.name.clone(),
        style,
        ranges,
        column_widths: (!widths.is_empty()).then_some(ColumnWidths(widths)),
        freeze: (s.freeze != CellAddr::default()).then(|| s.freeze.to_string()),
        conditional: s
          .conditional
          .iter()
          .map(|c| {
            let [value, value2] = c.values.clone();
            CondData {
              range: format!("{}:{}", c.lo, c.hi),
              rule: c.kind.name().to_string(),
              value,
              value2,
              style: if c.format.is_empty() {
                String::new()
              } else {
                style_ref(&mut styles, &c.format)
              },
            }
          })
          .collect(),
        charts: s.charts.iter().map(ChartFile::from).collect(),
        hidden_rows: s.hidden_rows.iter().map(|r| r + 1).collect(),
        hidden_columns: s.hidden_cols.iter().map(|c| col_to_letters(*c)).collect(),
        print: PrintFile::from_settings(&s.print),
        row_heights: s.row_heights.iter().map(|(r, h)| (r + 1, *h)).collect(),
        pivots: s.pivots.iter().map(PivotFile::from_pivot).collect(),
        merges: s
          .merges
          .iter()
          .map(|(lo, hi)| format!("{lo}:{hi}"))
          .collect(),
        row_groups: s
          .row_groups
          .iter()
          .map(|g| {
            format!(
              "{}:{}{}",
              g.lo + 1,
              g.hi + 1,
              if g.collapsed { "-" } else { "" }
            )
          })
          .collect(),
        column_groups: s
          .col_groups
          .iter()
          .map(|g| {
            format!(
              "{}:{}{}",
              col_to_letters(g.lo),
              col_to_letters(g.hi),
              if g.collapsed { "-" } else { "" }
            )
          })
          .collect(),
        tables: s
          .tables
          .iter()
          .map(|t| TableFile {
            name: t.name.clone(),
            range: format!("{}:{}", t.lo, t.hi),
            totals: t.totals,
            banded: t.banded,
          })
          .collect(),
        validation: s
          .validation
          .iter()
          .map(|v| ValidationFile {
            range: format!("{}:{}", v.lo, v.hi),
            kind: v.kind.name().into(),
            value: v.values[0].clone(),
            value2: v.values[1].clone(),
            error: (!v.stop).then(|| "warning".into()),
          })
          .collect(),
        filter: s.filter.as_ref().map(|f| FilterFile {
          range: format!("{}:{}", f.lo, f.hi),
          columns: f
            .columns
            .iter()
            .map(|(c, cf)| {
              (
                col_to_letters(*c),
                ColumnFilterFile {
                  values: cf.values.as_ref().map(|v| v.iter().cloned().collect()),
                  condition: cf.condition.clone(),
                },
              )
            })
            .collect(),
        }),
        cells: Cells(cells.into_iter().collect()),
      }
    })
    .collect();
  let data = FileData {
    format_version: FORMAT_VERSION,
    styles,
    names: wb
      .names
      .iter()
      .map(|n| (n.name.clone(), n.refers_to()))
      .collect(),
    calculation: (wb.calc != workbook::CalcSettings::default()).then_some(CalcFile {
      iterative: wb.calc.iterative,
      max_iterations: wb.calc.max_iterations,
      max_change: wb.calc.max_change,
    }),
    sheets,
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
  let mut styles = HashMap::new();
  for (name, st) in &data.styles {
    styles.insert(name.clone(), st.to_format(name)?);
  }
  let lookup = |name: &str, what: &dyn Fn() -> String| -> anyhow::Result<Format> {
    styles
      .get(name)
      .copied()
      .with_context(|| format!("{} uses unknown style '{name}'", what()))
  };
  let mut sheets = Vec::with_capacity(data.sheets.len());
  for s in data.sheets {
    let sheet_name = s.name.clone();
    let format = match &s.style {
      Some(n) => lookup(n, &|| format!("sheet '{sheet_name}'"))?,
      None => Format::default(),
    };
    let mut ranges = Vec::new();
    for r in &s.ranges {
      let (a, b) = parse_range(&r.range)
        .with_context(|| format!("sheet '{sheet_name}': invalid range '{}'", r.range))?;
      let f = lookup(&r.style, &|| {
        format!("range {} in sheet '{sheet_name}'", r.range)
      })?;
      ranges.push(RangeFormat::new(a, b, f));
    }
    let mut conditional = Vec::new();
    for c in &s.conditional {
      let what = || format!("conditional format {} in sheet '{sheet_name}'", c.range);
      let (a, b) = parse_range(&c.range).with_context(|| format!("{}: invalid range", what()))?;
      let kind = RuleKind::parse(&c.rule)
        .with_context(|| format!("{}: unknown rule '{}'", what(), c.rule))?;
      let f = match c.style.as_str() {
        "" => Format::default(),
        name => lookup(name, &what)?,
      };
      let values = [c.value.clone(), c.value2.clone()];
      let rule = CondFormat::new(a, b, kind, values, f);
      rule
        .check()
        .map_err(|e| anyhow::anyhow!("{}: {e}", what()))?;
      conditional.push(rule);
    }
    let freeze = match &s.freeze {
      Some(f) => CellAddr::parse(&f.to_ascii_uppercase())
        .with_context(|| format!("sheet '{sheet_name}': invalid freeze cell '{f}'"))?,
      None => CellAddr::default(),
    };
    let charts = s
      .charts
      .iter()
      .map(|c| c.to_chart(&sheet_name))
      .collect::<anyhow::Result<Vec<_>>>()?;
    let mut cells = Vec::new();
    let mut formats = Vec::new();
    let mut notes = BTreeMap::new();
    for (addr, c) in s.cells.0 {
      if let Some(n) = c.note.filter(|n| !n.is_empty()) {
        notes.insert(addr, n);
      }
      if let Some(name) = c.style {
        formats.push((
          addr,
          lookup(&name, &|| format!("cell {addr} in sheet '{sheet_name}'"))?,
        ));
      }
      cells.push((addr, c.value));
    }
    let hidden_rows = s
      .hidden_rows
      .iter()
      .map(|r| match r {
        0 => bail!("sheet '{sheet_name}': hidden row 0 (rows count from 1)"),
        r if *r > MAX_ROWS => bail!("sheet '{sheet_name}': hidden row {r} is beyond {MAX_ROWS}"),
        r => Ok(r - 1),
      })
      .collect::<anyhow::Result<_>>()?;
    let hidden_cols = s
      .hidden_columns
      .iter()
      .map(|c| {
        CellAddr::parse(&format!("{}1", c.trim().to_ascii_uppercase()))
          .map(|a| a.col)
          .with_context(|| format!("sheet '{sheet_name}': invalid hidden column '{c}'"))
      })
      .collect::<anyhow::Result<_>>()?;
    let filter = match &s.filter {
      None => None,
      Some(ff) => {
        let (lo, hi) = parse_range(&ff.range.to_ascii_uppercase())
          .with_context(|| format!("sheet '{sheet_name}': invalid filter range '{}'", ff.range))?;
        let mut f = crate::filter::AutoFilter::new(lo, hi);
        for (letters, cf) in &ff.columns {
          let col = CellAddr::parse(&format!("{}1", letters.trim().to_ascii_uppercase()))
            .map(|a| a.col)
            .filter(|c| f.has_column(*c))
            .with_context(|| {
              format!(
                "sheet '{sheet_name}': filter column '{letters}' is not in {}",
                ff.range
              )
            })?;
          f.columns.insert(
            col,
            crate::filter::ColumnFilter {
              values: cf.values.as_ref().map(|v| v.iter().cloned().collect()),
              condition: cf.condition.clone(),
            },
          );
        }
        Some(f)
      }
    };
    let mut validation = Vec::new();
    for v in &s.validation {
      let what = || format!("validation {} in sheet '{sheet_name}'", v.range);
      let (lo, hi) = parse_range(&v.range.to_ascii_uppercase())
        .with_context(|| format!("{}: invalid range", what()))?;
      let kind = crate::validation::ValidationKind::parse(&v.kind)
        .with_context(|| format!("{}: unknown type '{}'", what(), v.kind))?;
      let stop = match v.error.as_deref().map(str::trim) {
        None | Some("stop") => true,
        Some("warning") => false,
        Some(o) => bail!("{}: error must be stop or warning, not '{o}'", what()),
      };
      let rule = crate::validation::Validation {
        lo,
        hi,
        kind,
        values: [v.value.clone(), v.value2.clone()],
        stop,
      };
      rule
        .check()
        .map_err(|e| anyhow::anyhow!("{}: {e}", what()))?;
      validation.push(rule);
    }
    sheets.push(workbook::SheetData {
      hidden_rows,
      hidden_cols,
      filter,
      validation,
      notes,
      print: match &s.print {
        None => PrintSettings::default(),
        Some(p) => p.to_settings(&sheet_name)?,
      },
      pivots: s
        .pivots
        .iter()
        .map(|p| p.to_pivot(&sheet_name))
        .collect::<anyhow::Result<_>>()?,
      row_groups: s
        .row_groups
        .iter()
        .map(|g| {
          parse_group(g, true)
            .with_context(|| format!("sheet '{sheet_name}': invalid row group '{g}'"))
        })
        .collect::<anyhow::Result<_>>()?,
      col_groups: s
        .column_groups
        .iter()
        .map(|g| {
          parse_group(g, false)
            .with_context(|| format!("sheet '{sheet_name}': invalid column group '{g}'"))
        })
        .collect::<anyhow::Result<_>>()?,
      tables: s
        .tables
        .iter()
        .map(|t| {
          let what = || format!("sheet '{sheet_name}': table '{}'", t.name);
          if !crate::table::Table::valid_name(&t.name) {
            bail!("{}: invalid name", what());
          }
          let (lo, hi) = parse_range(&t.range.to_ascii_uppercase())
            .filter(|(lo, hi)| hi.row > lo.row)
            .with_context(|| format!("{}: invalid range '{}'", what(), t.range))?;
          if t.totals && hi.row < lo.row + 2 {
            bail!("{}: a totals row needs a data row above it", what());
          }
          Ok(crate::table::Table {
            name: t.name.clone(),
            lo,
            hi,
            totals: t.totals,
            banded: t.banded,
          })
        })
        .collect::<anyhow::Result<_>>()?,
      merges: {
        let mut list: Vec<(CellAddr, CellAddr)> = Vec::new();
        for m in &s.merges {
          let (lo, hi) = parse_range(&m.to_ascii_uppercase())
            .filter(|(lo, hi)| lo != hi)
            .with_context(|| format!("sheet '{sheet_name}': invalid merged area '{m}'"))?;
          if list
            .iter()
            .any(|(a, b)| a.col <= hi.col && b.col >= lo.col && a.row <= hi.row && b.row >= lo.row)
          {
            bail!("sheet '{sheet_name}': merged area {m} overlaps another one");
          }
          list.push((lo, hi));
        }
        list
      },
      row_heights: s
        .row_heights
        .iter()
        .map(|(r, h)| {
          if !(1..=MAX_ROWS).contains(r) || !(1..=workbook::MAX_ROW_HEIGHT).contains(h) {
            bail!(
              "sheet '{sheet_name}': row height {r}: {h} must be 1..={} lines (rows from 1)",
              workbook::MAX_ROW_HEIGHT
            );
          }
          Ok((r - 1, *h))
        })
        .collect::<anyhow::Result<_>>()?,
      name: s.name,
      cells,
      formats,
      ranges,
      format,
      freeze,
      conditional,
      charts,
      col_widths: s
        .column_widths
        .map(|w| {
          w.0
            .into_iter()
            .filter(|(_, w)| *w != DEFAULT_COL_WIDTH)
            .collect()
        })
        .unwrap_or_default(),
    });
  }
  // Table names are unique in the workbook.
  let mut seen: Vec<String> = Vec::new();
  for t in sheets.iter().flat_map(|s| &s.tables) {
    if seen.iter().any(|n| n.eq_ignore_ascii_case(&t.name)) {
      bail!("duplicate table name '{}'", t.name);
    }
    seen.push(t.name.clone());
  }
  let mut wb = Workbook::from_sheets(sheets);
  let mut names: Vec<workbook::NamedRange> = Vec::new();
  for (name, refers) in &data.names {
    if !workbook::NamedRange::valid_name(name) {
      bail!("invalid name '{name}'");
    }
    if names.iter().any(|n| n.name.eq_ignore_ascii_case(name)) {
      bail!("duplicate name '{name}'");
    }
    let (sheet, lo, hi) = chart::parse_data_range(refers)
      .with_context(|| format!("name '{name}': invalid range '{refers}'"))?;
    let sheet = sheet.with_context(|| format!("name '{name}': '{refers}' needs a sheet"))?;
    names.push(workbook::NamedRange {
      name: name.clone(),
      sheet,
      lo,
      hi,
    });
  }
  if !names.is_empty() {
    wb.set_names(names);
  }
  if let Some(c) = &data.calculation {
    if c.max_iterations == 0
      || c.max_iterations > 32_767
      || c.max_change.is_nan()
      || c.max_change <= 0.0
    {
      bail!("calculation: max_iterations must be 1..=32767 and max_change above 0");
    }
    wb.set_calc(workbook::CalcSettings {
      iterative: c.iterative,
      max_iterations: c.max_iterations,
      max_change: c.max_change,
    });
  }
  Ok(wb)
}

/// `A1:C10` or a single cell `B2`.
pub fn parse_range(s: &str) -> Option<(CellAddr, CellAddr)> {
  match s.split_once(':') {
    Some((a, b)) => Some((CellAddr::parse(a.trim())?, CellAddr::parse(b.trim())?)),
    None => {
      let a = CellAddr::parse(s.trim())?;
      Some((a, a))
    }
  }
}

pub fn load(path: &Path) -> anyhow::Result<Workbook> {
  let text = fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))?;
  let mut wb = from_yaml(&text).with_context(|| format!("cannot load {}", path.display()))?;
  // Linked workbooks are found next to this one: calculate again now that it is known.
  wb.base_dir = path.parent().map(Path::to_path_buf);
  if text.contains('[') {
    wb.refresh_links();
  }
  Ok(wb)
}

pub fn save(wb: &Workbook, path: &Path) -> anyhow::Result<()> {
  write_atomic(path, &to_yaml(wb)?).with_context(|| format!("cannot save {}", path.display()))
}

/// Export the data of sheet `index` as CSV (see `to_csv`).
pub fn export_csv(wb: &Workbook, index: usize, path: &Path) -> anyhow::Result<()> {
  write_atomic(path, &to_csv(wb, index))
    .with_context(|| format!("cannot export {}", path.display()))
}

/// The data of a sheet as CSV: computed values (no formulas, no formats) of the rectangle from
/// A1 to the last filled row and column. Numbers in general form with `.` as decimal point
/// (independent of the configured separators); cells shown as date/time get ISO text
/// (`2026-12-09`, `14:30:00`, `2026-12-09 14:30`); booleans `TRUE`/`FALSE`, errors as their
/// text. Fields with `,`, `"`, line ends or outer spaces are quoted (`""` escapes). Rows end
/// with `\n`.
pub fn to_csv(wb: &Workbook, index: usize) -> String {
  let sheet = &wb.sheets[index];
  let (mut rows, mut cols) = (0, 0);
  for a in sheet.cells.keys() {
    rows = rows.max(a.row + 1);
    cols = cols.max(a.col + 1);
  }
  let plain = NumberSettings::default();
  let mut out = String::new();
  for row in 0..rows {
    for col in 0..cols {
      if col > 0 {
        out.push(',');
      }
      let a = CellAddr::new(col, row);
      let v = wb.value(index, a);
      let field = match (v, wb.display_format(index, a).number) {
        (
          Value::Number(_),
          Some(k @ (NumberKind::Date | NumberKind::Time | NumberKind::DateTime)),
        ) => {
          let f = Format {
            number: Some(k),
            ..Default::default()
          };
          display_value(v, &f, &plain)
        }
        (v, _) => v.display(),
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

/// Atomic write: a temp file in the same directory, synced, then renamed over the target.
fn write_atomic(path: &Path, text: &str) -> anyhow::Result<()> {
  write_bytes_atomic(path, text.as_bytes())
}

/// The file a path leads to: symbolic links are followed (also to a file that does not exist
/// yet), so saving replaces the file behind a link and not the link.
fn link_target(path: &Path) -> std::path::PathBuf {
  let mut p = path.to_path_buf();
  // The kernel's limit for links in a path is 40, too.
  for _ in 0..40 {
    match fs::read_link(&p) {
      Ok(to) => p = p.parent().unwrap_or(Path::new("")).join(to),
      Err(_) => break,
    }
  }
  p
}

/// Write a file via a temp file in the same directory and a rename (no half-written file).
/// Symbolic links are followed and an existing file's permissions are kept.
pub fn write_bytes_atomic(path: &Path, bytes: &[u8]) -> anyhow::Result<()> {
  let path = &link_target(path);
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
    // An existing file keeps its permissions (set before the content is written).
    if let Ok(old) = fs::metadata(path) {
      f.set_permissions(old.permissions())?;
    }
    f.write_all(bytes)?;
    f.sync_all()?;
    fs::rename(&tmp, path)
  })();
  if result.is_err() {
    let _ = fs::remove_file(&tmp);
  }
  Ok(result?)
}

#[cfg(test)]
mod tests {
  use super::*;

  fn a(s: &str) -> CellAddr {
    CellAddr::parse(s).unwrap()
  }

  #[cfg(unix)]
  #[test]
  fn saving_keeps_links_and_permissions() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let dir = std::env::temp_dir().join(format!("calcrs-links-{}", std::process::id()));
    fs::create_dir_all(dir.join("sub")).unwrap();
    let real = dir.join("sub/real.yaml");
    fs::write(&real, "old").unwrap();
    fs::set_permissions(&real, fs::Permissions::from_mode(0o600)).unwrap();
    // A link to a link, both relative.
    symlink("real.yaml", dir.join("sub/inner.yaml")).unwrap();
    symlink("sub/inner.yaml", dir.join("link.yaml")).unwrap();
    write_atomic(&dir.join("link.yaml"), "new").unwrap();
    let is_link = |p: &str| fs::symlink_metadata(dir.join(p)).unwrap().is_symlink();
    assert!(is_link("link.yaml") && is_link("sub/inner.yaml"));
    assert_eq!(fs::read_to_string(&real).unwrap(), "new");
    assert_eq!(
      fs::metadata(&real).unwrap().permissions().mode() & 0o777,
      0o600
    );
    // A link to a file that does not exist yet creates that file.
    symlink("sub/later.yaml", dir.join("later.yaml")).unwrap();
    write_atomic(&dir.join("later.yaml"), "x").unwrap();
    assert!(is_link("later.yaml"));
    assert_eq!(fs::read_to_string(dir.join("sub/later.yaml")).unwrap(), "x");
    fs::remove_dir_all(&dir).unwrap();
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
  fn number_kind_roundtrip() {
    let mut wb = Workbook::new();
    let date = Format {
      number: Some(NumberKind::Date),
      ..Default::default()
    };
    wb.set_cell(0, a("A1"), "2026-12-09");
    wb.set_format(0, a("A1"), date);
    let yaml = to_yaml(&wb).unwrap();
    assert!(yaml.contains("  date:\n    number: date\n"), "{yaml}");
    let wb2 = from_yaml(&yaml).unwrap();
    assert_eq!(wb2.format(0, a("A1")), date);
    assert_eq!(wb2.raw(0, a("A1")), "2026-12-09");
    assert_eq!(*wb2.value(0, a("A1")), crate::value::Value::Number(46365.0));
    let bad = yaml.replace("number: date", "number: weekly");
    let Err(err) = from_yaml(&bad) else {
      panic!("invalid number format accepted")
    };
    let err = format!("{err:#}");
    assert!(err.contains("invalid number format 'weekly'"), "{err}");
  }

  #[test]
  fn styles_roundtrip() {
    let mut wb = Workbook::new();
    let bold = Format {
      bold: Some(true),
      ..Default::default()
    };
    let all = Format {
      bold: Some(true),
      italic: Some(true),
      underline: Some(true),
      ..Default::default()
    };
    wb.set_cell(0, a("A1"), "Title");
    wb.set_format(0, a("A1"), bold);
    wb.set_format(0, a("B1"), all); // formatted but empty
    wb.set_format(0, a("C1"), bold);
    let yaml = to_yaml(&wb).unwrap();
    assert!(
      yaml.contains("styles:\n  bold:\n    bold: true\n"),
      "{yaml}"
    );
    assert!(yaml.contains("bold_italic_underline:"), "{yaml}");
    assert!(
      !yaml.contains("italic: false"),
      "unset attributes are omitted:\n{yaml}"
    );
    let wb2 = from_yaml(&yaml).unwrap();
    assert_eq!(wb2.format(0, a("A1")), bold);
    assert_eq!(wb2.format(0, a("B1")), all);
    assert_eq!(wb2.raw(0, a("B1")), "");
    assert!(
      !wb2.sheets[0].cells.contains_key(&a("B1")),
      "style-only cell has no content"
    );
    assert_eq!(to_yaml(&wb2).unwrap(), yaml);
  }

  #[test]
  fn full_formats_roundtrip() {
    let mut wb = Workbook::new();
    let cell = Format {
      fg: Some(Color::Ansi(9)),
      bg: Some(Color::Rgb(0x10, 0x20, 0x30)),
      bold: Some(false),
      strikethrough: Some(true),
      align: Some(Align::Center),
      decimals: Some(2),
      thousands: Some(true),
      ..Default::default()
    };
    wb.set_cell(0, a("B2"), "1234.5");
    wb.set_format(0, a("B2"), cell);
    let header = Format {
      bold: Some(true),
      ..Default::default()
    };
    wb.sheets[0]
      .ranges
      .push(RangeFormat::new(a("C3"), a("A1"), header));
    wb.sheets[0].format = Format {
      fg: Some(Color::Ansi(4)),
      ..Default::default()
    };
    let yaml = to_yaml(&wb).unwrap();
    assert!(
      yaml.contains("bold: false"),
      "explicit false is written:\n{yaml}"
    );
    assert!(yaml.contains("range: A1:C3"), "{yaml}");
    assert!(yaml.contains("style: fg-blue"), "{yaml}");
    assert!(
      yaml.contains("no-bold_strike_fg-bright_red_bg-102030_center_dec2_thousands:"),
      "{yaml}"
    );
    let wb2 = from_yaml(&yaml).unwrap();
    assert_eq!(wb2.format(0, a("B2")), cell);
    assert_eq!(wb2.sheets[0].ranges, wb.sheets[0].ranges);
    assert_eq!(wb2.sheets[0].format, wb.sheets[0].format);
    assert_eq!(to_yaml(&wb2).unwrap(), yaml);
  }

  #[test]
  fn csv_export() {
    let mut wb = Workbook::new();
    for (c, raw) in [
      ("A1", "Item"),
      ("B1", "Price"),
      ("C1", "Date"),
      ("A2", "Tea, green"),
      ("B2", "1234.5"),
      ("C2", "2026-12-09"),
      ("A3", "say \"hi\""),
      ("B3", "=B2*2"),
      ("C3", "=C2+1"),
      ("D3", "=1/0"),
      ("A5", " x"),
      ("B5", "12.5%"),
      ("C5", "TRUE"),
    ] {
      wb.set_cell(0, a(c), raw);
    }
    let date = Format {
      number: Some(NumberKind::Date),
      ..Default::default()
    };
    wb.set_format(0, a("C2"), date);
    let money = Format {
      decimals: Some(2),
      thousands: Some(true),
      ..Default::default()
    };
    wb.set_format(0, a("B2"), money);
    wb.set_format(0, a("F9"), money); // format only: not part of the data
    assert_eq!(
      to_csv(&wb, 0),
      "Item,Price,Date,\n\
       \"Tea, green\",1234.5,2026-12-09,\n\
       \"say \"\"hi\"\"\",2469,2026-12-10,#DIV/0!\n\
       ,,,\n\
       \" x\",0.125,TRUE,\n"
    );
    assert_eq!(to_csv(&Workbook::new(), 0), "");
  }

  #[test]
  fn conditional_roundtrip() {
    let mut wb = Workbook::new();
    let bold = Format {
      bold: Some(true),
      ..Default::default()
    };
    wb.sheets[0].conditional = vec![
      CondFormat::new(
        a("A2"),
        a("D9"),
        RuleKind::EvenRows,
        Default::default(),
        bold,
      ),
      CondFormat::new(
        a("B2"),
        a("B9"),
        RuleKind::Between,
        ["1".into(), "=$F$1".into()],
        bold,
      ),
      CondFormat::new(
        a("C2"),
        a("C9"),
        RuleKind::ColorScale,
        ["red yellow green".into(), String::new()],
        Format::default(),
      ),
    ];
    let yaml = to_yaml(&wb).unwrap();
    assert!(
      yaml.contains("rule: color_scale\n    value: red yellow green\n  cells"),
      "no style: {yaml}"
    );
    assert!(
      yaml.contains("  conditional:\n  - range: A2:D9\n    rule: even_rows\n    style: bold\n"),
      "{yaml}"
    );
    assert!(yaml.contains("value: '1'\n    value2: =$F$1\n"), "{yaml}");
    let wb2 = from_yaml(&yaml).unwrap();
    assert_eq!(wb2.sheets[0].conditional, wb.sheets[0].conditional);
    let bad = yaml.replace("rule: even_rows", "rule: sometimes");
    let Err(e) = from_yaml(&bad) else {
      panic!("accepted")
    };
    assert!(
      format!("{e:#}").contains("unknown rule 'sometimes'"),
      "{e:#}"
    );
    let bad = yaml.replace("value: red yellow green", "value: red");
    let Err(e) = from_yaml(&bad) else {
      panic!("accepted")
    };
    assert!(format!("{e:#}").contains("Two or three colors"), "{e:#}");
  }

  #[test]
  fn names_roundtrip() {
    let mut wb = Workbook::new();
    wb.set_cell(0, a("A1"), "=SUM(Total)");
    wb.set_cell(0, a("B1"), "4");
    wb.set_names(vec![workbook::NamedRange {
      name: "Total".into(),
      sheet: "Sheet1".into(),
      lo: a("B1"),
      hi: a("B2"),
    }]);
    let yaml = to_yaml(&wb).unwrap();
    assert!(
      yaml.contains("names:\n  Total: Sheet1!$B$1:$B$2\n"),
      "{yaml}"
    );
    let back = from_yaml(&yaml).unwrap();
    assert_eq!(back.names, wb.names);
    assert_eq!(back.value(0, a("A1")).display(), "4");
    for (from, to) in [
      ("Total: Sheet1", "1x: Sheet1"),
      ("Sheet1!$B$1:$B$2", "$B$1:$B$2"),
      ("Sheet1!$B$1:$B$2", "Sheet1!B"),
    ] {
      assert!(from_yaml(&yaml.replace(from, to)).is_err(), "{to}");
    }
  }

  #[test]
  fn charts_roundtrip() {
    let mut wb = Workbook::new();
    let mut c = Chart::new(a("A1"), a("C10"), |_| chart::CellKind::Number);
    c.kind = ChartKind::Column;
    c.title = "Sales".into();
    c.header = true;
    wb.sheets[0].charts = vec![c.clone()];
    let yaml = to_yaml(&wb).unwrap();
    assert!(
      yaml.contains(
        "  charts:\n  - type: column\n    data: A1:C10\n    anchor: E1\n    size: 60x18\n    header: true\n    title: Sales\n"
      ),
      "{yaml}"
    );
    assert_eq!(from_yaml(&yaml).unwrap().sheets[0].charts, [c.clone()]);
    for (from, to) in [
      ("type: column", "type: spider"),
      ("size: 60x18", "size: 3x18"),
      ("anchor: E1", "anchor: E"),
      ("data: A1:C10", "data: A1:"),
    ] {
      let bad = yaml.replace(from, to);
      assert!(from_yaml(&bad).is_err(), "{to}");
    }
    let rows = yaml.replace("header: true", "series_in: rows\n    legend: false");
    let c2 = &from_yaml(&rows).unwrap().sheets[0].charts[0];
    assert!(c2.by_rows && !c2.legend && !c2.header);
    // Manual axis bounds.
    let mut wb = Workbook::new();
    c.scale.value_min = Some(0.0);
    c.scale.value_max = Some(2.5);
    wb.sheets[0].charts = vec![c.clone()];
    let yaml = to_yaml(&wb).unwrap();
    assert!(
      yaml.contains("    value_min: 0.0\n    value_max: 2.5\n"),
      "{yaml}"
    );
    assert!(!yaml.contains("x_min"));
    assert_eq!(from_yaml(&yaml).unwrap().sheets[0].charts, [c.clone()]);
    let bad = yaml.replace("value_max: 2.5", "value_max: -1");
    assert!(from_yaml(&bad).is_err(), "min above max");
    // Stacking, markers and axis titles.
    let mut wb = Workbook::new();
    c.stacking = chart::Stacking::Percent;
    c.markers = true;
    c.x_title = "Month".into();
    c.y_title = "Share".into();
    wb.sheets[0].charts = vec![c.clone()];
    let yaml = to_yaml(&wb).unwrap();
    assert!(
      yaml.contains(
        "    x_title: Month\n    y_title: Share\n    stacking: percent\n    markers: true\n"
      ),
      "{yaml}"
    );
    assert_eq!(from_yaml(&yaml).unwrap().sheets[0].charts, [c.clone()]);
    assert!(from_yaml(&yaml.replace("stacking: percent", "stacking: tall")).is_err());
    // Combo: series styles, right axis title and bounds.
    let mut wb = Workbook::new();
    c.kind = ChartKind::Combo;
    c.stacking = chart::Stacking::None;
    c.combo = vec![
      chart::SeriesStyle::default(),
      chart::SeriesStyle {
        line: true,
        right: true,
      },
    ];
    c.y2_title = "Margin".into();
    c.scale.value2_min = Some(0.0);
    wb.sheets[0].charts = vec![c.clone()];
    let combo = to_yaml(&wb).unwrap();
    assert!(
      combo.contains(
        "    y2_title: Margin\n    series:\n    - type: column\n      axis: left\n    - type: line\n      axis: right\n"
      ),
      "{combo}"
    );
    assert!(combo.contains("    value2_min: 0.0\n"), "{combo}");
    assert_eq!(from_yaml(&combo).unwrap().sheets[0].charts, [c.clone()]);
    assert!(from_yaml(&combo.replace("axis: right", "axis: up")).is_err());
    // Trendline of a scatter chart.
    let mut wb = Workbook::new();
    c.kind = ChartKind::Scatter;
    c.combo.clear();
    c.y2_title.clear();
    c.scale = chart::Scale::default();
    c.trend = chart::Trend::Power;
    c.trend_equation = true;
    wb.sheets[0].charts = vec![c.clone()];
    let scatter = to_yaml(&wb).unwrap();
    assert!(
      scatter.contains("    trendline: power\n    trend_equation: true\n"),
      "{scatter}"
    );
    assert_eq!(from_yaml(&scatter).unwrap().sheets[0].charts, [c.clone()]);
    assert!(from_yaml(&scatter.replace("trendline: power", "trendline: wavy")).is_err());
    // Data labels, log axes, scatter lines, histogram bin width.
    let mut wb = Workbook::new();
    c.data_labels = true;
    c.log_scale = true;
    c.x_log = true;
    c.lines = true;
    c.scale.bin_width = Some(2.5);
    wb.sheets[0].charts = vec![c.clone()];
    let opts = to_yaml(&wb).unwrap();
    assert!(
      opts.contains(
        "    data_labels: true\n    log_scale: true\n    x_log: true\n    lines: true\n    bin_width: 2.5\n"
      ),
      "{opts}"
    );
    assert_eq!(from_yaml(&opts).unwrap().sheets[0].charts, [c.clone()]);
    assert!(from_yaml(&opts.replace("bin_width: 2.5", "bin_width: -1")).is_err());
    let bad_log = opts.replace("x_log: true", "x_log: true\n    value_min: 0");
    assert!(from_yaml(&bad_log).is_err(), "log axis bound <= 0");
    c.data_labels = false;
    c.log_scale = false;
    c.x_log = false;
    c.lines = false;
    c.scale.bin_width = None;
    // Steps, error bars, period, legend position, colors, data on another sheet.
    let mut wb = Workbook::new();
    c.steps = true;
    c.error_bars = chart::ErrorBars::Percent;
    c.scale.error_amount = Some(10.0);
    c.period = 4;
    c.legend_pos = chart::LegendPos::Bottom;
    c.series_colors = vec![None, Some(3), None];
    c.data_sheet = Some("My Data".into());
    wb.sheets[0].charts = vec![c.clone()];
    let more = to_yaml(&wb).unwrap();
    assert!(more.contains("    data: '''My Data''!A1:C10'\n"), "{more}");
    assert!(
      more.contains(
        "    steps: true\n    error_bars: percent\n    error_amount: 10.0\n    period: 4\n    legend_position: bottom\n    colors:\n    - auto\n    - red\n"
      ),
      "{more}"
    );
    let back = &from_yaml(&more).unwrap().sheets[0].charts[0];
    assert_eq!(back.series_colors, [None, Some(3)], "trailing auto dropped");
    assert_eq!(back.data_sheet.as_deref(), Some("My Data"));
    assert_eq!(
      (back.period, back.legend_pos),
      (4, chart::LegendPos::Bottom)
    );
    for (from, to) in [
      ("error_bars: percent", "error_bars: wide"),
      ("legend_position: bottom", "legend_position: middle"),
      ("- red", "- mauve"),
      ("period: 4", "period: 1"),
    ] {
      assert!(from_yaml(&more.replace(from, to)).is_err(), "{to}");
    }
    c.steps = false;
    c.error_bars = chart::ErrorBars::None;
    c.scale.error_amount = None;
    c.period = 2;
    c.legend_pos = chart::LegendPos::Auto;
    c.series_colors.clear();
    c.data_sheet = None;
    // Gridlines.
    let mut wb = Workbook::new();
    c.grid = chart::Grid::Both;
    wb.sheets[0].charts = vec![c.clone()];
    let grid = to_yaml(&wb).unwrap();
    assert!(grid.contains("    grid: both\n"), "{grid}");
    assert_eq!(from_yaml(&grid).unwrap().sheets[0].charts, [c.clone()]);
    assert!(from_yaml(&grid.replace("grid: both", "grid: dense")).is_err());
    let pie = yaml.replace("type: column", "type: pie");
    assert_eq!(
      from_yaml(&pie).unwrap().sheets[0].charts[0].kind,
      ChartKind::Pie
    );
  }

  #[test]
  fn freeze_roundtrip() {
    let mut wb = Workbook::new();
    wb.sheets[0].freeze = a("B3");
    let yaml = to_yaml(&wb).unwrap();
    assert!(yaml.contains("  freeze: B3\n"), "{yaml}");
    assert_eq!(from_yaml(&yaml).unwrap().sheets[0].freeze, a("B3"));
    assert!(!to_yaml(&Workbook::new()).unwrap().contains("freeze"));
    let bad = yaml.replace("freeze: B3", "freeze: 3B");
    assert!(from_yaml(&bad).is_err());
  }

  #[test]
  fn column_widths_roundtrip() {
    let mut wb = Workbook::new();
    wb.set_col_width(0, 27, Some(5));
    wb.set_col_width(0, 0, Some(20));
    let yaml = to_yaml(&wb).unwrap();
    assert!(
      yaml.contains("column_widths:\n    A: 20\n    AB: 5\n"),
      "{yaml}"
    );
    let wb2 = from_yaml(&yaml).unwrap();
    assert_eq!(wb2.col_width(0, 27), 5);
    assert_eq!(wb2.col_width(0, 1), DEFAULT_COL_WIDTH);
    for (bad, msg) in [("{ A: 0 }", "must be"), ("{ A1: 5 }", "invalid column")] {
      let text = format!("format_version: 1\nsheets:\n  - name: S\n    column_widths: {bad}\n");
      let err = format!("{:#}", from_yaml(&text).err().expect(bad));
      assert!(err.contains(msg), "{bad}: {err}");
    }
  }

  #[test]
  fn invalid_style_attributes() {
    for (style, msg) in [
      ("{ fg: purple }", "invalid color"),
      ("{ align: middle }", "invalid align"),
      ("{ decimals: 16 }", "decimals"),
    ] {
      let text =
        format!("format_version: 1\nstyles:\n  s: {style}\nsheets:\n  - name: S\n    style: s\n");
      let err = format!("{:#}", from_yaml(&text).err().expect(style));
      assert!(err.contains(msg), "{style}: {err}");
    }
    let text =
      "format_version: 1\nsheets:\n  - name: S\n    ranges: [{ range: 'A1:B', style: x }]\n";
    let err = format!("{:#}", from_yaml(text).err().unwrap());
    assert!(err.contains("invalid range"), "{err}");
  }

  #[test]
  fn hand_written_style_names() {
    let text = r#"
format_version: 1
styles:
  header: { bold: true, underline: true }
sheets:
  - name: S
    cells:
      A1: { value: Name, style: header }
"#;
    let wb = from_yaml(text).unwrap();
    let f = wb.format(0, a("A1"));
    assert_eq!(
      (f.bold, f.underline, f.italic),
      (Some(true), Some(true), None)
    );
    let bad = text.replace("style: header", "style: nope");
    let err = format!("{:#}", from_yaml(&bad).err().unwrap());
    assert!(err.contains("unknown style 'nope'"), "{err}");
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
      A2: { value: true }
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
    let dir = std::env::temp_dir().join(format!("calcrs-test-{}", std::process::id()));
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
