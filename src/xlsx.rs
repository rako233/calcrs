//! Office spreadsheet workbooks: reading `.xlsx`/`.xlsm`/`.xls`/`.ods` with calamine and writing `.xlsx`
//! with rust_xlsxwriter (see CLAUDE.md ".xlsx"). What both sides support is converted:
//! contents and formulas, cell formats, names; writing adds column widths, frozen panes,
//! hidden rows/columns, notes, the AutoFilter and data validation.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::Context;
use calamine::{Data, Reader};
use rust_xlsxwriter as xw;

use crate::address::CellAddr;
use crate::format::{Align, Color, Format, NumberKind, NumberSettings};
use crate::transfer::number_text;
use crate::validation::ValidationKind;
use crate::value::Value;
use crate::workbook::{NamedRange, SheetData, Workbook};

/// Whether a path names a file this module reads (by extension).
pub fn is_office_file(path: &Path) -> bool {
  path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
    matches!(
      e.to_ascii_lowercase().as_str(),
      "xlsx" | "xlsm" | "xls" | "ods"
    )
  })
}

/// Whether a path names an `.xlsx` file (the format written).
pub fn is_xlsx(path: &Path) -> bool {
  path
    .extension()
    .and_then(|e| e.to_str())
    .is_some_and(|e| e.eq_ignore_ascii_case("xlsx"))
}

// ---- reading

pub fn load(path: &Path) -> anyhow::Result<Workbook> {
  let mut book = calamine::open_workbook_auto(path)
    .with_context(|| format!("cannot open {}", path.display()))?;
  let mut sheets = Vec::new();
  for name in book.sheet_names() {
    let values = book
      .worksheet_range(&name)
      .with_context(|| format!("cannot read sheet '{name}'"))?;
    let formulas = book.worksheet_formula(&name).unwrap_or_default();
    let styles = book
      .worksheet_style(&name)
      .unwrap_or_else(|_| calamine::StyleRange::empty());
    let mut cells: BTreeMap<CellAddr, String> = BTreeMap::new();
    if let Some((r0, c0)) = values.start() {
      for (r, c, v) in values.used_cells() {
        let a = CellAddr::new(c0 + c as u32, r0 + r as u32);
        if let Some(raw) = content(v) {
          cells.insert(a, raw);
        }
      }
    }
    if let Some((r0, c0)) = formulas.start() {
      for (r, c, f) in formulas.used_cells() {
        if !f.trim().is_empty() {
          let a = CellAddr::new(c0 + c as u32, r0 + r as u32);
          cells.insert(a, format!("={}", strip_prefixes(f.trim_start_matches('='))));
        }
      }
    }
    let mut formats = Vec::new();
    for (r, c, st) in styles.cells() {
      let f = format_of(st);
      if !f.is_empty() {
        formats.push((CellAddr::new(c, r), f));
      }
    }
    sheets.push(SheetData {
      name,
      cells: cells.into_iter().collect(),
      formats,
      ..SheetData::default()
    });
  }
  if sheets.is_empty() {
    anyhow::bail!("{} has no sheets", path.display());
  }
  let names = book
    .defined_names()
    .iter()
    .filter_map(|(n, r)| named_range(n, r))
    .collect::<Vec<_>>();
  let mut wb = Workbook::from_sheets(sheets);
  let names = names
    .into_iter()
    .filter(|n| {
      wb.sheets
        .iter()
        .any(|s| s.name.eq_ignore_ascii_case(&n.sheet))
    })
    .collect();
  wb.set_names(names);
  Ok(wb)
}

/// A cell value as content typed in calcrs (text that would read as something else gets `'`).
fn content(v: &Data) -> Option<String> {
  Some(match v {
    Data::Empty => return None,
    Data::Int(i) => i.to_string(),
    Data::Float(f) => number_text(*f),
    Data::Bool(b) => if *b { "TRUE" } else { "FALSE" }.into(),
    Data::DateTime(d) => number_text(d.as_f64()),
    Data::DateTimeIso(s) | Data::DurationIso(s) => s.clone(),
    Data::Error(e) => format!("'{e}"),
    Data::String(s) => {
      let plain = matches!(Value::from_literal(s), Value::Text(ref t) if t == s);
      if plain && !s.starts_with(['=', '\'']) {
        s.clone()
      } else {
        format!("'{s}")
      }
    }
  })
}

/// Common spreadsheets write newer functions as `_xlfn.CONCAT`, `_xlfn._xlws.SORT`.
fn strip_prefixes(f: &str) -> String {
  f.replace("_xlfn._xlws.", "")
    .replace("_xlfn.", "")
    .replace("_xlws.", "")
}

/// `Name`, `Sheet1!$A$1:$B$3` -> a named range (print areas and other forms are skipped).
fn named_range(name: &str, refers: &str) -> Option<NamedRange> {
  if name.starts_with("_xlnm") || !NamedRange::valid_name(name) {
    return None;
  }
  let refers = refers.trim_start_matches('=');
  let (sheet, range) = refers.rsplit_once('!')?;
  let sheet = sheet.trim_matches('\'').replace("''", "'");
  let range = range.replace('$', "");
  let (lo, hi) = match range.split_once(':') {
    Some((a, b)) => (CellAddr::parse(a)?, CellAddr::parse(b)?),
    None => {
      let a = CellAddr::parse(&range)?;
      (a, a)
    }
  };
  Some(NamedRange {
    name: name.to_string(),
    sheet,
    lo,
    hi,
  })
}

fn rgb(c: &calamine::Color) -> Color {
  Color::Rgb(c.red, c.green, c.blue)
}

/// The calcrs format of a spreadsheet cell style (only what differs from the usual default).
fn format_of(st: &calamine::Style) -> Format {
  let mut f = Format::default();
  if let Some(font) = &st.font {
    f.bold = font.is_bold().then_some(true);
    f.italic = font.is_italic().then_some(true);
    f.underline = font.has_underline().then_some(true);
    f.strikethrough = font.has_strikethrough().then_some(true);
    f.fg = font.color.as_ref().filter(|c| !c.is_black()).map(rgb);
  }
  if let Some(fill) = st.fill.as_ref().filter(|f| f.is_visible()) {
    f.bg = fill.get_color().map(|c| rgb(&c));
  }
  if let Some(al) = &st.alignment {
    use calamine::HorizontalAlignment as H;
    f.align = match al.horizontal {
      H::Left => Some(Align::Left),
      H::Center | H::CenterContinuous => Some(Align::Center),
      H::Right => Some(Align::Right),
      _ => None,
    };
  }
  if let Some(nf) = &st.number_format {
    number_format(&nf.format_code, &mut f);
  }
  if let Some(b) = &st.borders {
    use crate::format::border::*;
    let mask = [
      (&b.top, TOP),
      (&b.bottom, BOTTOM),
      (&b.left, LEFT),
      (&b.right, RIGHT),
    ]
    .iter()
    .filter(|(side, _)| side.is_visible())
    .fold(0, |m, (_, bit)| m | bit);
    f.border = (mask != 0).then_some(mask);
  }
  f
}

/// Read a number format code into kind, decimals and grouping.
fn number_format(code: &str, f: &mut Format) {
  // The first section, without quoted text, escapes and [colors]/[$-locale] parts.
  let mut plain = String::new();
  let (mut quoted, mut bracket, mut escape) = (false, false, false);
  for ch in code.split(';').next().unwrap_or("").chars() {
    match ch {
      _ if escape => escape = false,
      '\\' => escape = true,
      '"' => quoted = !quoted,
      '[' if !quoted => bracket = true,
      ']' if bracket => bracket = false,
      _ if quoted || bracket => {}
      c => plain.push(c.to_ascii_lowercase()),
    }
  }
  if plain.is_empty() || plain == "general" || plain == "@" {
    return;
  }
  // Codes the built-in kinds cannot show (sections, colors, text, fractions, month and day
  // names, scaling) are kept as they are.
  if needs_code(code, &plain) {
    if crate::numfmt::check(code).is_ok() {
      f.code = Some(crate::numfmt::Code::new(code));
    }
    return;
  }
  let has = |c: char| plain.contains(c);
  let date = has('y') || has('d') || (has('m') && !has('h') && !has('s'));
  let time = has('h') || has('s');
  let currency = code.contains('$') || code.contains('€') || code.contains('£');
  let decimals = plain
    .split_once('.')
    .map(|(_, d)| d.chars().take_while(|c| *c == '0' || *c == '#').count() as u8);
  f.number = Some(match () {
    _ if date && time => NumberKind::DateTime,
    _ if date => NumberKind::Date,
    _ if time => NumberKind::Time,
    _ if has('%') => NumberKind::Percent,
    _ if plain.contains("e+") || plain.contains("e-") => NumberKind::Scientific,
    _ if currency => NumberKind::Currency,
    _ => NumberKind::General,
  });
  if !date && !time {
    f.decimals = Some(decimals.unwrap_or(0).min(15));
    f.thousands = has(',').then_some(true);
  }
  if f.number == Some(NumberKind::General) {
    f.number = None;
  }
}

/// Whether a number format code needs to be kept as a code (see `number_format`).
fn needs_code(code: &str, plain: &str) -> bool {
  let first = code.split(';').next().unwrap_or("");
  let extra_sections = code.split(';').skip(1).any(|s| {
    // `0.00;-0.00` style negative sections add nothing.
    let s = s.trim();
    !(s.is_empty() || s == "@" || s.trim_start_matches('-') == first.trim())
  });
  let bracket_color = code.contains("[Red]")
    || code.contains("[Blue]")
    || code.contains("[Green]")
    || code.contains('[') && !code.contains("[$");
  // Quoted text other than a currency symbol (`"$"#,##0.00` is plain currency).
  let quoted_text = first
    .split('"')
    .skip(1)
    .step_by(2)
    .any(|t| !t.trim().chars().all(|c| matches!(c, '$' | '€' | '£' | '¥')));
  let has_text = quoted_text || first.contains('\\') || first.contains('@');
  let date = plain.contains('y') || plain.contains('d') || plain.contains('h');
  let names = plain.contains("mmm") || plain.contains("ddd") || plain.contains("am/pm");
  let fractions = plain.contains('/') && !date;
  let scaled = plain.trim_end_matches('%').ends_with(',');
  extra_sections || bracket_color || has_text || names || fractions || scaled || plain.contains('?')
}

// ---- writing

/// Write the workbook as `.xlsx` (atomically). Returns what was left out, for the message.
pub fn save(
  wb: &Workbook,
  path: &Path,
  nums: &NumberSettings,
) -> anyhow::Result<Vec<&'static str>> {
  let mut out = xw::Workbook::new();
  let mut left_out = Vec::new();
  for (si, s) in wb.sheets.iter().enumerate() {
    let ws = out.add_worksheet();
    ws.set_name(&s.name)?;
    // Conditional formats, in priority order (common spreadsheets: the first added has priority 1).
    for c in &s.conditional {
      if !conditional(ws, c, nums)? && !left_out.contains(&"some conditional formats") {
        left_out.push("some conditional formats");
      }
    }
    for c in &s.charts {
      match office_chart(c, &s.name) {
        Some(chart) => {
          ws.insert_chart(c.anchor.row, c.anchor.col as u16, &chart)?;
        }
        None => {
          if !left_out.contains(&"charts office spreadsheet files cannot hold") {
            left_out.push("charts office spreadsheet files cannot hold");
          }
        }
      }
    }
    // Cells with content, cell formats, and the empty cells of (reasonably small) ranges.
    let mut addrs: std::collections::BTreeSet<CellAddr> = s.cells.keys().copied().collect();
    addrs.extend(s.formats.keys().copied());
    for r in &s.ranges {
      let area = (r.hi.col - r.lo.col + 1) as u64 * (r.hi.row - r.lo.row + 1) as u64;
      if area <= 100_000 {
        for row in r.lo.row..=r.hi.row {
          for col in r.lo.col..=r.hi.col {
            addrs.insert(CellAddr::new(col, row));
          }
        }
      }
    }
    for a in addrs {
      let (row, col) = (a.row, a.col as u16);
      let v = wb.value(si, a);
      let fmt = xformat(&wb.effective_format(si, a), v, nums);
      let raw = wb.raw(si, a);
      if let Some(src) = raw.strip_prefix('=') {
        let result = match v {
          Value::Number(n) => number_text(*n),
          Value::Bool(b) => if *b { "TRUE" } else { "FALSE" }.into(),
          other => other.display(),
        };
        ws.write_formula_with_format(row, col, xw::Formula::new(src).set_result(result), &fmt)?;
        continue;
      }
      match v {
        Value::Number(n) => ws.write_number_with_format(row, col, *n, &fmt)?,
        Value::Bool(b) => ws.write_boolean_with_format(row, col, *b, &fmt)?,
        Value::Empty => ws.write_blank(row, col, &fmt)?,
        other => ws.write_string_with_format(row, col, other.display(), &fmt)?,
      };
    }
    for (col, w) in &s.col_widths {
      ws.set_column_width(*col as u16, f64::from(w.saturating_sub(1)))?;
    }
    for col in &s.hidden_cols {
      ws.set_column_hidden(*col as u16)?;
    }
    if s.freeze != CellAddr::new(0, 0) {
      ws.set_freeze_panes(s.freeze.row, s.freeze.col as u16)?;
    }
    // Page setup.
    let p = &s.print;
    ws.set_paper_size(p.paper.office_code());
    match p.orientation {
      crate::pdf::Orientation::Landscape => {
        ws.set_landscape();
      }
      crate::pdf::Orientation::Portrait => {
        ws.set_portrait();
      }
      crate::pdf::Orientation::Auto => {}
    }
    if p.fit_width {
      ws.set_print_fit_to_pages(1, 0);
    }
    ws.set_print_gridlines(p.gridlines);
    ws.set_print_headings(p.headings);
    if let Some((first, last)) = p.repeat_rows {
      ws.set_repeat_rows(first, last)?;
    }
    if let Some((lo, hi)) = p.area {
      ws.set_print_area(lo.row, lo.col as u16, hi.row, hi.col as u16)?;
    }
    for (a, n) in &s.notes {
      ws.insert_note(a.row, a.col as u16, &xw::Note::new(n))?;
    }
    if let Some(f) = &s.filter {
      ws.autofilter(f.lo.row, f.lo.col as u16, f.hi.row, f.hi.col as u16)?;
      for (col, cf) in &f.columns {
        if let Some(cond) = filter_condition(cf) {
          ws.filter_column(*col as u16, &cond)?;
        }
      }
    }
    // Hidden rows, including those the AutoFilter hides (common spreadsheets store them hidden).
    let last = s
      .cells
      .keys()
      .map(|a| a.row)
      .chain(s.hidden_rows.iter().copied())
      .max()
      .unwrap_or(0);
    for row in 0..=last {
      if wb.row_hidden(si, row) {
        ws.set_row_hidden(row)?;
      }
    }
    for v in s.validation.iter().rev() {
      if let Some(dv) = validation(v) {
        ws.add_data_validation(v.lo.row, v.lo.col as u16, v.hi.row, v.hi.col as u16, &dv)?;
      }
    }
  }
  for n in &wb.names {
    if !n.sheet.is_empty() {
      out.define_name(&n.name, &format!("={}", n.refers_to()))?;
    }
  }
  let bytes = out
    .save_to_buffer()
    .context("cannot build the .xlsx file")?;
  crate::file::write_bytes_atomic(path, &bytes)
    .with_context(|| format!("cannot save {}", path.display()))?;
  Ok(left_out)
}

/// A rule value: `=formula`, a number, or text.
fn cf_value(t: &str) -> xw::ConditionalFormatValue {
  let t = t.trim();
  if t.starts_with('=') {
    return xw::Formula::new(t).into();
  }
  match Value::from_literal(t) {
    Value::Number(n) => n.into(),
    _ => t.into(),
  }
}

fn xrgb(c: Color) -> xw::Color {
  let (r, g, b) = crate::conditional::rgb(c);
  xw::Color::RGB((u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b))
}

/// Add a conditional format rule; `false` when common spreadsheets have no such rule.
fn conditional(
  ws: &mut xw::Worksheet,
  c: &crate::conditional::CondFormat,
  nums: &NumberSettings,
) -> anyhow::Result<bool> {
  use crate::conditional::RuleKind as K;
  use xw::ConditionalFormatCellRule as Cell;
  let fmt = xformat(&c.format, &Value::Empty, nums);
  let (r0, c0, r1, c1) = (c.lo.row, c.lo.col as u16, c.hi.row, c.hi.col as u16);
  let v = |i: usize| cf_value(&c.values[i]);
  let count = |i: usize| c.values[i].trim().parse::<f64>().unwrap_or(10.0).max(1.0) as u16;
  macro_rules! add {
    ($cf:expr) => {{
      ws.add_conditional_format(r0, c0, r1, c1, &$cf)?;
    }};
  }
  let cell = |rule: Cell<xw::ConditionalFormatValue>| {
    xw::ConditionalFormatCell::new()
      .set_rule(rule)
      .set_format(&fmt)
  };
  let text = |rule: xw::ConditionalFormatTextRule| {
    xw::ConditionalFormatText::new()
      .set_rule(rule)
      .set_format(&fmt)
  };
  let formula = |f: String| {
    xw::ConditionalFormatFormula::new()
      .set_rule(f.as_str())
      .set_format(&fmt)
  };
  // Banding is counted from the range's first row/column.
  let (first_row, first_col) = (r0 + 1, c0 + 1);
  match c.kind {
    K::Greater => add!(cell(Cell::GreaterThan(v(0)))),
    K::Less => add!(cell(Cell::LessThan(v(0)))),
    K::GreaterEq => add!(cell(Cell::GreaterThanOrEqualTo(v(0)))),
    K::LessEq => add!(cell(Cell::LessThanOrEqualTo(v(0)))),
    K::Equal => add!(cell(Cell::EqualTo(v(0)))),
    K::NotEqual => add!(cell(Cell::NotEqualTo(v(0)))),
    K::Between => add!(cell(Cell::Between(v(0), v(1)))),
    K::NotBetween => add!(cell(Cell::NotBetween(v(0), v(1)))),
    K::Contains => add!(text(xw::ConditionalFormatTextRule::Contains(
      c.values[0].clone()
    ))),
    K::NotContains => add!(text(xw::ConditionalFormatTextRule::DoesNotContain(
      c.values[0].clone()
    ))),
    K::BeginsWith => add!(text(xw::ConditionalFormatTextRule::BeginsWith(
      c.values[0].clone()
    ))),
    K::EndsWith => add!(text(xw::ConditionalFormatTextRule::EndsWith(
      c.values[0].clone()
    ))),
    K::Blank => add!(xw::ConditionalFormatBlank::new().set_format(&fmt)),
    K::NotBlank => add!(xw::ConditionalFormatBlank::new().invert().set_format(&fmt)),
    K::Error => add!(xw::ConditionalFormatError::new().set_format(&fmt)),
    K::NoError => add!(xw::ConditionalFormatError::new().invert().set_format(&fmt)),
    K::OddRows => add!(formula(format!("=MOD(ROW()-{first_row},2)=0"))),
    K::EvenRows => add!(formula(format!("=MOD(ROW()-{first_row},2)=1"))),
    K::OddColumns => add!(formula(format!("=MOD(COLUMN()-{first_col},2)=0"))),
    K::EvenColumns => add!(formula(format!("=MOD(COLUMN()-{first_col},2)=1"))),
    K::Formula => {
      let src = c.values[0].trim();
      let f = if src.starts_with('=') {
        src.to_string()
      } else {
        format!("={src}")
      };
      add!(formula(f))
    }
    K::TopN => add!(
      xw::ConditionalFormatTop::new()
        .set_rule(xw::ConditionalFormatTopRule::Top(count(0)))
        .set_format(&fmt)
    ),
    K::BottomN => add!(
      xw::ConditionalFormatTop::new()
        .set_rule(xw::ConditionalFormatTopRule::Bottom(count(0)))
        .set_format(&fmt)
    ),
    K::TopPercent => add!(
      xw::ConditionalFormatTop::new()
        .set_rule(xw::ConditionalFormatTopRule::TopPercent(count(0)))
        .set_format(&fmt)
    ),
    K::BottomPercent => add!(
      xw::ConditionalFormatTop::new()
        .set_rule(xw::ConditionalFormatTopRule::BottomPercent(count(0)))
        .set_format(&fmt)
    ),
    K::AboveAverage => add!(
      xw::ConditionalFormatAverage::new()
        .set_rule(xw::ConditionalFormatAverageRule::AboveAverage)
        .set_format(&fmt)
    ),
    K::BelowAverage => add!(
      xw::ConditionalFormatAverage::new()
        .set_rule(xw::ConditionalFormatAverageRule::BelowAverage)
        .set_format(&fmt)
    ),
    K::Duplicate => add!(xw::ConditionalFormatDuplicate::new().set_format(&fmt)),
    K::Unique => add!(
      xw::ConditionalFormatDuplicate::new()
        .invert()
        .set_format(&fmt)
    ),
    K::ColorScale => {
      let Some(colors) = crate::conditional::parse_colors(&c.values[0]) else {
        return Ok(false);
      };
      if colors.len() == 2 {
        add!(
          xw::ConditionalFormat2ColorScale::new()
            .set_minimum_color(xrgb(colors[0]))
            .set_maximum_color(xrgb(colors[1]))
        )
      } else {
        add!(
          xw::ConditionalFormat3ColorScale::new()
            .set_minimum_color(xrgb(colors[0]))
            .set_midpoint_color(xrgb(colors[1]))
            .set_maximum_color(xrgb(colors[2]))
        )
      }
    }
    K::DataBar => {
      let color = Color::parse(&c.values[0]).unwrap_or(Color::Ansi(4));
      add!(xw::ConditionalFormatDataBar::new().set_fill_color(xrgb(color)))
    }
    K::IconSet => {
      let icons = match c.values[0].trim() {
        "triangles" => xw::ConditionalFormatIconType::ThreeTriangles,
        "circles" => xw::ConditionalFormatIconType::ThreeTrafficLights,
        _ => xw::ConditionalFormatIconType::ThreeArrows,
      };
      add!(xw::ConditionalFormatIconSet::new().set_icon_type(icons))
    }
  }
  Ok(true)
}

/// A spreadsheet chart like a calcrs chart (`None` for the types office spreadsheet files cannot hold: box,
/// waterfall, histogram, bubble; or data on a deleted sheet). Size: 9 x 18 pixels per cell.
fn office_chart(c: &crate::chart::Chart, own_sheet: &str) -> Option<xw::Chart> {
  use crate::chart::{ChartKind as K, Grid, LegendPos, SeriesStyle, Stacking, Trend};
  use xw::ChartType as T;
  let sheet = match c.data_sheet.as_deref() {
    None => own_sheet,
    Some("") => return None,
    Some(name) => name,
  };
  let by_stacking = |plain: T, stacked: T, percent: T| match c.stacking {
    Stacking::None => plain,
    Stacking::Stacked => stacked,
    Stacking::Percent => percent,
  };
  let ty = match c.kind {
    K::Line => T::Line,
    K::Column | K::Combo => by_stacking(T::Column, T::ColumnStacked, T::ColumnPercentStacked),
    K::Bar => by_stacking(T::Bar, T::BarStacked, T::BarPercentStacked),
    K::Area => by_stacking(T::Area, T::AreaStacked, T::AreaPercentStacked),
    K::Scatter if c.lines => T::ScatterStraightWithMarkers,
    K::Scatter => T::Scatter,
    K::Pie => T::Pie,
    K::Doughnut => T::Doughnut,
    K::Radar if c.markers => T::RadarWithMarkers,
    K::Radar => T::Radar,
    K::Histogram | K::Bubble | K::BoxPlot | K::Waterfall => return None,
  };
  let range = |cells: &[CellAddr]| -> Option<(String, u32, u16, u32, u16)> {
    let (a, b) = (cells.first()?, cells.last()?);
    Some((sheet.to_string(), a.row, a.col as u16, b.row, b.col as u16))
  };
  let mut chart = xw::Chart::new(ty);
  let mut lines = xw::Chart::new(T::Line);
  let mut has_lines = false;
  let labels = c.label_cells();
  let series = c.series_cells();
  let n = series.len();
  for (i, cells) in series.iter().enumerate() {
    if matches!(c.kind, K::Pie) && i > 0 {
      break;
    }
    let style = SeriesStyle::of(&c.combo, i, n);
    let line = c.kind == K::Combo && style.line;
    let target = if line { &mut lines } else { &mut chart };
    has_lines |= line;
    let sr = target.add_series();
    let Some((s, r0, c0, r1, c1)) = range(cells) else {
      continue;
    };
    sr.set_values((s.as_str(), r0, c0, r1, c1));
    if let Some((s, r0, c0, r1, c1)) = range(&labels) {
      sr.set_categories((s.as_str(), r0, c0, r1, c1));
    }
    if c.header {
      let h = c.cell(i as u32 + u32::from(c.labels), 0);
      sr.set_name((sheet, h.row, h.col as u16));
    }
    if c.kind == K::Combo && style.right {
      sr.set_secondary_axis(true);
    }
    // tab10 colors like the chart in calcrs (pies and doughnuts keep the usual per slice).
    if !matches!(c.kind, K::Pie | K::Doughnut) {
      let k = c
        .series_colors
        .get(i)
        .copied()
        .flatten()
        .map_or(i, usize::from);
      let (r, g, b) = crate::chart::TAB10[k % crate::chart::TAB10.len()];
      let rgb = xw::Color::RGB((u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b));
      let mut f = xw::ChartFormat::new();
      if matches!(c.kind, K::Line | K::Radar | K::Scatter) || line {
        f.set_line(xw::ChartLine::new().set_color(rgb));
      } else {
        f.set_solid_fill(xw::ChartSolidFill::new().set_color(rgb));
      }
      sr.set_format(&mut f);
    }
    if c.markers && matches!(c.kind, K::Line | K::Combo) {
      sr.set_marker(xw::ChartMarker::new().set_automatic());
    }
    if c.data_labels {
      sr.set_data_label(xw::ChartDataLabel::new().show_value());
    }
    let trend = match c.trend {
      Trend::Linear => Some(xw::ChartTrendlineType::Linear),
      Trend::Exponential => Some(xw::ChartTrendlineType::Exponential),
      Trend::Logarithmic => Some(xw::ChartTrendlineType::Logarithmic),
      Trend::Power => Some(xw::ChartTrendlineType::Power),
      Trend::Polynomial => Some(xw::ChartTrendlineType::Polynomial(2)),
      _ => None,
    };
    if let Some(t) = trend
      && c.kind == K::Scatter
    {
      let mut tl = xw::ChartTrendline::new();
      tl.set_type(t);
      if c.trend_equation {
        tl.display_equation(true).display_r_squared(true);
      }
      sr.set_trendline(&tl);
    }
  }
  if has_lines {
    chart.combine(&lines);
  }
  if c.title.is_empty() {
    chart.title().set_hidden();
  } else {
    chart.title().set_name(c.title.as_str());
  }
  // Bar charts: the usual x axis is the vertical (category) one; calcrs names them as seen.
  let (horizontal, vertical) = if c.kind == K::Bar {
    (&c.y_title, &c.x_title)
  } else {
    (&c.x_title, &c.y_title)
  };
  if !matches!(c.kind, K::Pie | K::Doughnut) {
    if !horizontal.is_empty() {
      chart.x_axis().set_name(horizontal.as_str());
    }
    if !vertical.is_empty() {
      chart.y_axis().set_name(vertical.as_str());
    }
    if !c.y2_title.is_empty() && c.kind == K::Combo {
      chart.y2_axis().set_name(c.y2_title.as_str());
    }
    chart.y_axis().set_major_gridlines(c.grid != Grid::None);
    if c.grid == Grid::Both {
      chart.x_axis().set_major_gridlines(true);
    }
    if let Some(v) = c.scale.value_min {
      chart.y_axis().set_min(v);
    }
    if let Some(v) = c.scale.value_max {
      chart.y_axis().set_max(v);
    }
    if c.kind == K::Scatter {
      if let Some(v) = c.scale.x_min {
        chart.x_axis().set_min(v);
      }
      if let Some(v) = c.scale.x_max {
        chart.x_axis().set_max(v);
      }
      if c.x_log {
        chart.x_axis().set_log_base(10);
      }
    }
    if c.log_scale {
      chart.y_axis().set_log_base(10);
    }
  }
  if c.kind == K::Doughnut {
    chart.set_hole_size(50);
  }
  if !c.legend || c.kind == K::BoxPlot {
    chart.legend().set_hidden();
  } else {
    let pos = match c.legend_pos {
      LegendPos::Right => Some(xw::ChartLegendPosition::Right),
      LegendPos::Bottom => Some(xw::ChartLegendPosition::Bottom),
      LegendPos::UpperRight => Some(xw::ChartLegendPosition::TopRight),
      _ => None,
    };
    if let Some(p) = pos {
      chart.legend().set_position(p);
    }
  }
  chart.set_width(u32::from(c.width) * 9);
  chart.set_height(u32::from(c.height) * 18);
  Some(chart)
}

/// Digits needed to show a number exactly (at most 10), for formats without fixed decimals.
fn needed_decimals(n: f64) -> usize {
  let t = format!("{:.10}", n.abs());
  let t = t.trim_end_matches('0');
  t.split_once('.').map_or(0, |(_, d)| d.len())
}

fn xcolor(c: Color) -> Option<xw::Color> {
  match c {
    Color::Default => None,
    c => {
      let (r, g, b) = crate::conditional::rgb(c);
      Some(xw::Color::RGB(
        (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b),
      ))
    }
  }
}

/// An office format for a calcrs format (and the value, for general decimals).
fn xformat(f: &Format, v: &Value, nums: &NumberSettings) -> xw::Format {
  let mut x = xw::Format::new();
  if f.bold == Some(true) {
    x = x.set_bold();
  }
  if f.italic == Some(true) {
    x = x.set_italic();
  }
  if f.underline == Some(true) {
    x = x.set_underline(xw::FormatUnderline::Single);
  }
  if f.strikethrough == Some(true) {
    x = x.set_font_strikethrough();
  }
  if let Some(c) = f.fg.and_then(xcolor) {
    x = x.set_font_color(c);
  }
  if let Some(c) = f.bg.and_then(xcolor) {
    x = x.set_background_color(c);
  }
  x = match f.align {
    Some(Align::Left) => x.set_align(xw::FormatAlign::Left),
    Some(Align::Center) => x.set_align(xw::FormatAlign::Center),
    Some(Align::Right) => x.set_align(xw::FormatAlign::Right),
    _ => x,
  };
  let n = match v {
    Value::Number(n) => *n,
    _ => 0.0,
  };
  let digits = |default: Option<usize>, scale: f64| {
    let d = f
      .decimals
      .map(usize::from)
      .or(default)
      .unwrap_or_else(|| needed_decimals(n * scale));
    if d == 0 {
      String::new()
    } else {
      format!(".{}", "0".repeat(d))
    }
  };
  let group = |on: bool| if on { "#,##0" } else { "0" };
  let code = match f.number.unwrap_or(NumberKind::General) {
    NumberKind::Date => "yyyy-mm-dd".to_string(),
    NumberKind::Time => "hh:mm:ss".to_string(),
    NumberKind::DateTime => "yyyy-mm-dd hh:mm".to_string(),
    NumberKind::Percent => format!(
      "{}{}%",
      group(f.thousands == Some(true)),
      digits(None, 100.0)
    ),
    NumberKind::Scientific => format!("0{}E+00", digits(Some(2), 1.0)),
    NumberKind::Currency => {
      let num = format!(
        "{}{}",
        group(f.thousands != Some(false)),
        digits(Some(2), 1.0)
      );
      let sym = format!("\"{}\"", nums.currency.replace('"', ""));
      if nums.currency_after {
        format!("{num}{sym}")
      } else {
        format!("{sym}{num}")
      }
    }
    NumberKind::General if f.decimals.is_some() || f.thousands == Some(true) => {
      format!("{}{}", group(f.thousands == Some(true)), digits(None, 1.0))
    }
    NumberKind::General => String::new(),
  };
  let code = match f.code {
    Some(c) => c.text().to_string(),
    None => code,
  };
  if !code.is_empty() {
    x = x.set_num_format(code);
  }
  if let Some(m) = f.border.filter(|m| *m != 0) {
    use crate::format::border::*;
    let thin = xw::FormatBorder::Thin;
    if m & TOP != 0 {
      x = x.set_border_top(thin);
    }
    if m & BOTTOM != 0 {
      x = x.set_border_bottom(thin);
    }
    if m & LEFT != 0 {
      x = x.set_border_left(thin);
    }
    if m & RIGHT != 0 {
      x = x.set_border_right(thin);
    }
  }
  x
}

/// The AutoFilter of a column: its value list, or a condition `>10`, `<>x`, `a*`.
fn filter_condition(cf: &crate::filter::ColumnFilter) -> Option<xw::FilterCondition> {
  if let Some(values) = &cf.values {
    let mut c = xw::FilterCondition::new();
    for v in values {
      c = if v.is_empty() {
        c.add_list_blanks_filter()
      } else {
        c.add_list_filter(v.as_str())
      };
    }
    return Some(c);
  }
  let t = cf.condition.trim();
  if t.is_empty() {
    return None;
  }
  use xw::FilterCriteria as C;
  let (crit, rest) = [
    (">=", C::GreaterThanOrEqualTo),
    ("<=", C::LessThanOrEqualTo),
    ("<>", C::NotEqualTo),
    (">", C::GreaterThan),
    ("<", C::LessThan),
    ("=", C::EqualTo),
  ]
  .into_iter()
  .find_map(|(op, c)| t.strip_prefix(op).map(|r| (c, r)))
  .unwrap_or((C::EqualTo, t));
  let c = match rest.trim().parse::<f64>() {
    Ok(n) => xw::FilterCondition::new().add_custom_filter(crit, n),
    Err(_) => xw::FilterCondition::new().add_custom_filter(crit, rest.trim()),
  };
  Some(c)
}

/// A validation bound as a spreadsheet formula: `=formula`, a date as its serial, a number.
fn bound(t: &str) -> Option<xw::Formula> {
  let t = t.trim();
  if t.is_empty() {
    return None;
  }
  if t.starts_with('=') {
    return Some(xw::Formula::new(t));
  }
  match Value::from_literal(t) {
    Value::Number(n) => Some(xw::Formula::new(number_text(n))),
    _ => None,
  }
}

fn validation(v: &crate::validation::Validation) -> Option<xw::DataValidation> {
  use xw::DataValidationRule as R;
  let rule = || -> Option<R<xw::Formula>> {
    Some(match (bound(&v.values[0]), bound(&v.values[1])) {
      (Some(a), Some(b)) => R::Between(a, b),
      (Some(a), None) => R::GreaterThanOrEqualTo(a),
      (None, Some(b)) => R::LessThanOrEqualTo(b),
      (None, None) => R::GreaterThanOrEqualTo(xw::Formula::new("-1E+307")),
    })
  };
  let dv = xw::DataValidation::new();
  let dv = match v.kind {
    ValidationKind::List => {
      let src = v.values[0].trim();
      if src.starts_with('=') {
        dv.allow_list_formula(xw::Formula::new(src))
      } else {
        let items: Vec<&str> = src
          .split(',')
          .map(str::trim)
          .filter(|s| !s.is_empty())
          .collect();
        dv.allow_list_strings(&items).ok()?
      }
    }
    ValidationKind::Whole => dv.allow_whole_number_formula(rule()?),
    ValidationKind::Decimal => dv.allow_decimal_number_formula(rule()?),
    ValidationKind::Date => dv.allow_date_formula(rule()?),
    ValidationKind::TextLength => dv.allow_text_length_formula(rule()?),
    ValidationKind::Custom => {
      let src = v.values[0].trim();
      dv.allow_custom(xw::Formula::new(src.strip_prefix('=').unwrap_or(src)))
    }
  };
  Some(if v.stop {
    dv
  } else {
    dv.set_error_style(xw::DataValidationErrorStyle::Warning)
  })
}

#[cfg(test)]
mod tests {
  use super::*;

  fn a(s: &str) -> CellAddr {
    CellAddr::parse(s).unwrap()
  }

  #[test]
  fn xlsx_roundtrip() {
    let mut wb = Workbook::new();
    wb.set_cell(0, a("A1"), "Item");
    wb.set_cell(0, a("B1"), "Cost");
    wb.set_cell(0, a("A2"), "Rent");
    wb.set_cell(0, a("B2"), "1200.5");
    wb.set_cell(0, a("A3"), "Food");
    wb.set_cell(0, a("B3"), "300");
    wb.set_cell(0, a("B4"), "=SUM(Costs)");
    wb.set_cell(0, a("C2"), "2026-12-09");
    wb.set_cell(0, a("C3"), "'42");
    wb.set_cell(0, a("C4"), "=CONCAT(A2,\"!\")");
    wb.set_cell(0, a("D2"), "TRUE");
    let s = &mut wb.sheets[0];
    s.formats.insert(
      a("A1"),
      Format {
        bold: Some(true),
        fg: Some(Color::Ansi(1)),
        ..Format::default()
      },
    );
    s.formats.insert(
      a("B2"),
      Format {
        decimals: Some(2),
        thousands: Some(true),
        ..Format::default()
      },
    );
    s.formats.insert(
      a("C2"),
      Format {
        number: Some(NumberKind::Date),
        ..Format::default()
      },
    );
    s.formats.insert(
      a("B3"),
      Format {
        code: Some(crate::numfmt::Code::new("0.0 \"kg\"")),
        border: Some(crate::format::border::ALL),
        ..Format::default()
      },
    );
    s.notes.insert(a("A2"), "monthly".into());
    s.freeze = a("A2");
    s.hidden_cols.insert(4);
    s.col_widths.insert(0, 21);
    s.validation.push(crate::validation::Validation {
      lo: a("B2"),
      hi: a("B9"),
      kind: ValidationKind::Decimal,
      values: ["0".into(), "=$F$1".into()],
      stop: false,
    });
    s.filter = Some(crate::filter::AutoFilter::new(a("A1"), a("B3")));
    wb.set_names(vec![NamedRange {
      name: "Costs".into(),
      sheet: "Sheet1".into(),
      lo: a("B2"),
      hi: a("B3"),
    }]);
    let dir = std::env::temp_dir().join(format!("calcrs-xlsx-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("book.xlsx");
    let left = save(&wb, &path, &NumberSettings::default()).unwrap();
    assert!(left.is_empty(), "{left:?}");
    let back = load(&path).unwrap();
    assert_eq!(back.sheets[0].name, "Sheet1");
    for cell in ["A1", "B2", "B4", "C3", "C4", "D2"] {
      assert_eq!(back.raw(0, a(cell)), wb.raw(0, a(cell)), "{cell}");
    }
    assert_eq!(back.value(0, a("B4")).display(), "1500.5");
    assert_eq!(back.value(0, a("C4")).display(), "Rent!");
    // The typed date comes back as its serial with a date format.
    assert_eq!(back.raw(0, a("C2")), "46365");
    assert_eq!(
      back.effective_format(0, a("C2")).number,
      Some(NumberKind::Date)
    );
    let f = back.effective_format(0, a("A1"));
    assert_eq!((f.bold, f.fg), (Some(true), Some(Color::Rgb(205, 0, 0))));
    let f = back.effective_format(0, a("B2"));
    assert_eq!((f.decimals, f.thousands), (Some(2), Some(true)));
    let f = back.effective_format(0, a("B3"));
    assert_eq!(
      f.code.map(|c| c.text().to_string()).as_deref(),
      Some("0.0 \"kg\"")
    );
    assert_eq!(f.border, Some(crate::format::border::ALL));
    assert_eq!(back.names.len(), 1);
    assert_eq!(back.names[0].refers_to(), "Sheet1!$B$2:$B$3");
    // Conditional formats and charts: written; a histogram is reported as left out.
    use crate::conditional::{CondFormat, RuleKind};
    let s = &mut wb.sheets[0];
    let bold = Format {
      bold: Some(true),
      ..Format::default()
    };
    s.conditional = vec![
      CondFormat::new(
        a("B2"),
        a("B3"),
        RuleKind::Greater,
        ["500".into(), String::new()],
        bold,
      ),
      CondFormat::new(
        a("A2"),
        a("B3"),
        RuleKind::EvenRows,
        Default::default(),
        bold,
      ),
      CondFormat::new(
        a("B2"),
        a("B3"),
        RuleKind::ColorScale,
        ["red green".into(), String::new()],
        Format::default(),
      ),
    ];
    let mut chart = crate::chart::Chart::new(a("A1"), a("B3"), |c| {
      if c.col == 0 || c.row == 0 {
        crate::chart::CellKind::Text
      } else {
        crate::chart::CellKind::Number
      }
    });
    chart.kind = crate::chart::ChartKind::Column;
    chart.title = "Costs".into();
    let mut hist = chart.clone();
    hist.kind = crate::chart::ChartKind::Histogram;
    s.charts = vec![chart, hist];
    let left = save(&wb, &path, &NumberSettings::default()).unwrap();
    assert_eq!(left, ["charts office spreadsheet files cannot hold"]);
    let zip = std::fs::read(&path).unwrap();
    let has = |needle: &str| zip.windows(needle.len()).any(|w| w == needle.as_bytes());
    assert!(has("xl/charts/chart1.xml"));
    assert!(!has("xl/charts/chart2.xml"), "the histogram is not written");
    if std::env::var_os("CALCRS_KEEP_XLSX").is_none() {
      std::fs::remove_dir_all(&dir).ok();
    }
  }

  #[test]
  fn office_number_formats() {
    let kind = |code: &str| {
      let mut f = Format::default();
      number_format(code, &mut f);
      (f.number, f.decimals, f.thousands)
    };
    assert_eq!(kind("General"), (None, None, None));
    assert_eq!(kind("0.00"), (None, Some(2), None));
    assert_eq!(kind("#,##0"), (None, Some(0), Some(true)));
    assert_eq!(kind("0.0%"), (Some(NumberKind::Percent), Some(1), None));
    assert_eq!(kind("[$-409]yyyy-mm-dd;@").0, Some(NumberKind::Date));
    assert_eq!(kind("d/m/yy h:mm").0, Some(NumberKind::DateTime));
    assert_eq!(kind("hh:mm:ss").0, Some(NumberKind::Time));
    assert_eq!(kind("\"$\"#,##0.00").0, Some(NumberKind::Currency));
    assert_eq!(kind("0.00E+00").0, Some(NumberKind::Scientific));
    assert_eq!(kind("0 \"days\"").0, None, "quoted text is not a date code");
    // Codes the kinds cannot show are kept.
    let code = |c: &str| {
      let mut f = Format::default();
      number_format(c, &mut f);
      f.code.map(|c| c.text().to_string())
    };
    assert_eq!(code("0 \"days\"").as_deref(), Some("0 \"days\""));
    assert_eq!(
      code("#,##0;[Red]-#,##0").as_deref(),
      Some("#,##0;[Red]-#,##0")
    );
    assert_eq!(code("ddd d mmm").as_deref(), Some("ddd d mmm"));
    assert_eq!(code("#,##0.00"), None);
    assert_eq!(code("0.00;-0.00"), None);
    assert_eq!(code("[$-409]yyyy-mm-dd;@"), None);
  }
}
