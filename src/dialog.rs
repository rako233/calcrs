//! Format dialog state (see CLAUDE.md "Formatting"). The dialog edits one `Format` for one level
//! (cells, a range or the sheet); the app loads the level's format and applies the result.

use crate::address::CellAddr;
use crate::chart::{
  COLOR_NAMES, Chart, ChartKind, ErrorBars, Grid, LegendPos, SeriesStyle, Stacking, Trend,
};
use crate::conditional::{CondFormat, RuleKind};
use crate::config::{Config, check_config};
use crate::date::DateStyle;
use crate::file::parse_range;
use crate::filter::ColumnFilter;
use crate::format::{Align, Color, Format, MAX_DECIMALS, NumberKind};
use crate::pdf::{Orientation, Paper, PrintSettings};
use crate::pivot::Agg;
use crate::transfer::DataFormat;
use crate::validation::{Validation, ValidationKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
  Cells,
  Range,
  Sheet,
}

impl Level {
  pub const ALL: [Level; 3] = [Level::Cells, Level::Range, Level::Sheet];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
  ApplyTo,
  Fg,
  Bg,
  Bold,
  Italic,
  Underline,
  Strike,
  Align,
  Number,
  Decimals,
  Thousands,
  Code,
  Border,
  Wrap,
}

impl Field {
  pub const ALL: [Field; 14] = [
    Field::ApplyTo,
    Field::Fg,
    Field::Bg,
    Field::Bold,
    Field::Italic,
    Field::Underline,
    Field::Strike,
    Field::Align,
    Field::Number,
    Field::Decimals,
    Field::Thousands,
    Field::Code,
    Field::Border,
    Field::Wrap,
  ];

  /// Label; `&` marks the accelerator letter (unique, checked by a test).
  pub fn label(self) -> &'static str {
    match self {
      Field::ApplyTo => "&Apply to",
      Field::Fg => "&Text color",
      Field::Bg => "Back&ground",
      Field::Bold => "&Bold",
      Field::Italic => "&Italic",
      Field::Underline => "&Underline",
      Field::Strike => "&Strikethrough",
      Field::Align => "A&lignment",
      Field::Number => "&Number",
      Field::Decimals => "&Decimals",
      Field::Thousands => "T&housands",
      Field::Code => "Format &code",
      Field::Border => "Bo&rder",
      Field::Wrap => "&Wrap text",
    }
  }
}

/// Choices of a color field: inherit, default, the 16 ANSI colors, custom.
pub const COLOR_CHOICES: usize = 19;
pub const CUSTOM: usize = 18;

/// A color field: chosen index into the color choices and the custom hex digits.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ColorEdit {
  pub choice: usize,
  pub hex: String,
}

impl ColorEdit {
  fn load(c: Option<Color>) -> Self {
    match c {
      None => Self::default(),
      Some(Color::Default) => Self {
        choice: 1,
        hex: String::new(),
      },
      Some(Color::Ansi(i)) => Self {
        choice: 2 + (i as usize % 16),
        hex: String::new(),
      },
      Some(Color::Rgb(r, g, b)) => Self {
        choice: CUSTOM,
        hex: format!("{r:02x}{g:02x}{b:02x}"),
      },
    }
  }

  /// The chosen color; a custom color needs all six hex digits.
  pub fn value(&self) -> Result<Option<Color>, ()> {
    Ok(match self.choice {
      0 => None,
      1 => Some(Color::Default),
      CUSTOM => Some(Color::parse(&format!("#{}", self.hex)).ok_or(())?),
      i => Some(Color::Ansi((i - 2) as u8)),
    })
  }
}

/// What the app has to do after a dialog key.
#[derive(Debug, PartialEq)]
pub enum Outcome {
  None,
  /// "Apply to" changed: load the format of the new level.
  LevelChanged,
}

#[derive(Debug, Clone)]
pub struct FormatDialog {
  pub level: Level,
  /// Focused field (index into `Field::ALL`).
  pub field: usize,
  /// Edited attributes (colors are in `fg`/`bg` while editing).
  pub format: Format,
  pub fg: ColorEdit,
  pub bg: ColorEdit,
  /// The level's format when it was loaded; for cells only changed attributes are applied.
  pub initial: Format,
  /// Rectangle for "Apply to: Range" (the selection, or the range being edited).
  pub range: (CellAddr, CellAddr),
  /// Index of the range format being edited, if one exists for this rectangle.
  pub range_index: Option<usize>,
  /// Opened from the range manager: return there when closed.
  pub from_manager: bool,
  /// Custom colors are offered on 24 bit terminals (and kept if a format already has one).
  pub truecolor: bool,
  /// Editing the format of a conditional rule (its description): "Apply to" is fixed.
  pub for_rule: Option<String>,
  /// Text of the format code field (empty = inherit).
  pub code_text: String,
}

/// Border choices of the Format dialog: inherit, none, all, then single sides and pairs.
pub const BORDER_CHOICES: [Option<u8>; 9] = {
  use crate::format::border::*;
  [
    None,
    Some(0),
    Some(ALL),
    Some(BOTTOM),
    Some(TOP),
    Some(LEFT),
    Some(RIGHT),
    Some(TOP | BOTTOM),
    Some(LEFT | RIGHT),
  ]
};

impl FormatDialog {
  pub fn new(level: Level, range: (CellAddr, CellAddr), truecolor: bool) -> Self {
    Self {
      level,
      field: 0,
      format: Format::default(),
      fg: ColorEdit::default(),
      bg: ColorEdit::default(),
      initial: Format::default(),
      range,
      range_index: None,
      from_manager: false,
      truecolor,
      for_rule: None,
      code_text: String::new(),
    }
  }

  pub fn focused(&self) -> Field {
    Field::ALL[self.field]
  }

  /// Load the format of the current level.
  pub fn load(&mut self, f: Format) {
    self.format = f;
    self.initial = f;
    self.fg = ColorEdit::load(f.fg);
    self.bg = ColorEdit::load(f.bg);
    self.code_text = f.code.map_or(String::new(), |c| c.text().to_string());
  }

  /// The edited format, or an error message (incomplete custom color).
  pub fn result(&self) -> Result<Format, String> {
    let fg = self
      .fg
      .value()
      .map_err(|_| "Text color: custom color needs 6 hex digits".to_string())?;
    let bg = self
      .bg
      .value()
      .map_err(|_| "Background: custom color needs 6 hex digits".to_string())?;
    let code = match self.code_text.trim() {
      "" => None,
      t => {
        crate::numfmt::check(t).map_err(|e| format!("Format code: {e}"))?;
        Some(crate::numfmt::Code::new(t))
      }
    };
    Ok(Format {
      fg,
      bg,
      code,
      ..self.format
    })
  }

  pub fn move_field(&mut self, step: isize) {
    let n = Field::ALL.len() as isize;
    self.field = (self.field as isize + step).rem_euclid(n) as usize;
  }

  /// Change the focused field's value by `step` choices (wrapping).
  pub fn change(&mut self, step: isize) -> Outcome {
    let field = self.focused();
    let f = &mut self.format;
    match field {
      Field::ApplyTo if self.for_rule.is_some() => {}
      Field::ApplyTo => {
        self.level = cycle(&Level::ALL, self.level, step);
        return Outcome::LevelChanged;
      }
      Field::Fg => cycle_color(&mut self.fg, step, self.truecolor),
      Field::Bg => cycle_color(&mut self.bg, step, self.truecolor),
      Field::Bold => f.bold = cycle(&TRI, f.bold, step),
      Field::Italic => f.italic = cycle(&TRI, f.italic, step),
      Field::Underline => f.underline = cycle(&TRI, f.underline, step),
      Field::Strike => f.strikethrough = cycle(&TRI, f.strikethrough, step),
      Field::Thousands => f.thousands = cycle(&TRI, f.thousands, step),
      Field::Align => {
        let opts: Vec<Option<Align>> = std::iter::once(None)
          .chain(Align::ALL.into_iter().map(Some))
          .collect();
        f.align = cycle(&opts, f.align, step);
      }
      Field::Number => {
        let opts: Vec<Option<NumberKind>> = std::iter::once(None)
          .chain(NumberKind::ALL.into_iter().map(Some))
          .collect();
        f.number = cycle(&opts, f.number, step);
      }
      Field::Decimals => {
        let opts: Vec<Option<u8>> = std::iter::once(None)
          .chain((0..=MAX_DECIMALS).map(Some))
          .collect();
        f.decimals = cycle(&opts, f.decimals, step);
      }
      Field::Code => {}
      Field::Border => f.border = cycle(&BORDER_CHOICES, f.border, step),
      Field::Wrap => f.wrap = cycle(&TRI, f.wrap, step),
    }
    Outcome::None
  }

  /// Delete/Backspace: remove the last custom hex digit, otherwise reset the field to inherit.
  pub fn delete(&mut self) {
    let field = self.focused();
    let f = &mut self.format;
    match field {
      Field::ApplyTo => {}
      Field::Fg | Field::Bg => {
        let c = if field == Field::Fg {
          &mut self.fg
        } else {
          &mut self.bg
        };
        if c.choice == CUSTOM && c.hex.pop().is_some() {
          return;
        }
        *c = ColorEdit::default();
      }
      Field::Bold => f.bold = None,
      Field::Italic => f.italic = None,
      Field::Underline => f.underline = None,
      Field::Strike => f.strikethrough = None,
      Field::Align => f.align = None,
      Field::Number => f.number = None,
      Field::Decimals => f.decimals = None,
      Field::Thousands => f.thousands = None,
      Field::Code => {
        self.code_text.pop();
      }
      Field::Border => f.border = None,
      Field::Wrap => f.wrap = None,
    }
  }

  /// A typed character: space changes the field, hex digits go into a custom color being
  /// edited, other letters jump to the field with that accelerator.
  pub fn type_char(&mut self, c: char) -> Outcome {
    if self.focused() == Field::Code {
      self.code_text.push(c);
      return Outcome::None;
    }
    if c == ' ' {
      return self.change(1);
    }
    let color = match self.focused() {
      Field::Fg => Some(&mut self.fg),
      Field::Bg => Some(&mut self.bg),
      _ => None,
    };
    if let Some(color) = color
      && color.choice == CUSTOM
      && c.is_ascii_hexdigit()
    {
      if color.hex.len() < 6 {
        color.hex.push(c.to_ascii_lowercase());
      }
      return Outcome::None;
    }
    let lower = c.to_ascii_lowercase();
    if let Some(i) = Field::ALL
      .iter()
      .position(|f| crate::menu::accelerator(f.label()) == Some(lower))
    {
      self.field = i;
    }
    Outcome::None
  }
}

const TRI: [Option<bool>; 3] = [None, Some(true), Some(false)];

fn cycle<T: PartialEq + Copy>(opts: &[T], cur: T, step: isize) -> T {
  let i = opts.iter().position(|o| *o == cur).unwrap_or(0) as isize;
  opts[(i + step).rem_euclid(opts.len() as isize) as usize]
}

fn cycle_color(c: &mut ColorEdit, step: isize, truecolor: bool) {
  // Custom is offered on 24 bit terminals, or when the format already has a custom color.
  let n = if truecolor || c.choice == CUSTOM {
    COLOR_CHOICES
  } else {
    COLOR_CHOICES - 1
  };
  c.choice = (c.choice as isize + step).rem_euclid(n as isize) as usize;
}

/// The conditional rule dialog: range, rule kind and its values; the format is chosen in the
/// Format dialog afterwards.
#[derive(Debug, Clone)]
pub struct RuleDialog {
  pub range: String,
  pub kind: RuleKind,
  pub values: [String; 2],
  pub format: Format,
  /// Focused field: 0 range, 1 rule, 2 value, 3 second value (hidden fields are skipped).
  pub field: usize,
  /// Index of the rule being edited; `None` adds a new rule (at the top).
  pub index: Option<usize>,
  /// Opened from the rules manager: return there when closed.
  pub from_manager: bool,
}

impl RuleDialog {
  pub fn new(range: String) -> Self {
    Self {
      range,
      kind: RuleKind::Greater,
      values: Default::default(),
      format: Format::default(),
      field: 1,
      index: None,
      from_manager: false,
    }
  }

  pub fn edit(c: &CondFormat, index: usize) -> Self {
    Self {
      range: format!("{}:{}", c.lo, c.hi),
      kind: c.kind,
      values: c.values.clone(),
      format: c.format,
      field: 1,
      index: Some(index),
      from_manager: true,
    }
  }

  /// Number of fields shown for the current rule kind.
  pub fn fields(&self) -> usize {
    2 + self.kind.values()
  }

  pub fn move_field(&mut self, step: isize) {
    let n = self.fields() as isize;
    self.field = (self.field as isize + step).rem_euclid(n) as usize;
  }

  /// Left/right/space on the rule field: the next or previous rule kind. A value left at
  /// the previous kind's default (or empty) gets the new kind's default (`10`, colors, ...).
  pub fn change(&mut self, step: isize) {
    if self.field == 1 {
      let old = self.kind;
      self.kind = cycle(&RuleKind::ALL, self.kind, step);
      if self.values[0].is_empty() || self.values[0] == old.default_value() {
        self.values[0] = self.kind.default_value().to_string();
      }
      self.field = self.field.min(self.fields() - 1);
    }
  }

  fn text(&mut self) -> Option<&mut String> {
    match self.field {
      0 => Some(&mut self.range),
      2 => Some(&mut self.values[0]),
      3 => Some(&mut self.values[1]),
      _ => None,
    }
  }

  /// A typed character goes into the focused text field; space on the rule field changes it.
  pub fn type_char(&mut self, c: char) {
    match self.text() {
      Some(t) => t.push(c),
      None if c == ' ' => self.change(1),
      None => {}
    }
  }

  /// Backspace/Delete: remove the last character of the focused text field.
  pub fn delete(&mut self) {
    if let Some(t) = self.text() {
      t.pop();
    }
  }

  /// The rule (with `format`), or a message what is missing.
  pub fn rule(&self, format: Format) -> Result<CondFormat, String> {
    let (lo, hi) = parse_range(self.range.trim().to_ascii_uppercase().as_str())
      .ok_or_else(|| format!("Invalid range: {}", self.range))?;
    let n = self.kind.values();
    let mut values = self.values.clone();
    for (i, v) in values.iter_mut().enumerate() {
      if i >= n {
        v.clear();
      } else if v.trim().is_empty() {
        return Err("Enter a value".into());
      }
    }
    let rule = CondFormat::new(lo, hi, self.kind, values, format);
    rule.check()?;
    for i in 0..n {
      if let Some(Err(())) = rule.expr(i) {
        return Err(format!("Formula error in: {}", rule.values[i]));
      }
    }
    Ok(rule)
  }
}

/// The Chart dialog: type, data range and layout of a new or existing chart.
#[derive(Debug, Clone)]
pub struct ChartDialog {
  /// The chart being edited (anchor and size are kept; other fields come from the dialog).
  pub chart: Chart,
  /// Text of the data range field (`A1:C13`, `Data!A1:C13`).
  pub range: String,
  /// Range text the layout fields were last guessed for.
  pub guessed_for: String,
  pub field: usize,
  /// Index of the chart being edited; `None` adds a new one.
  pub index: Option<usize>,
  /// Text of the axis bound fields (value, right axis and x min/max); empty = automatic.
  pub bounds: [String; 6],
  /// Names of the chart's series (set by the app from the data), for the series rows.
  pub series_names: Vec<String>,
  /// Text of the bin width field (histograms); empty = automatic.
  pub bin_text: String,
  /// Text of the moving average period and the error bar amount (empty = default).
  pub period_text: String,
  pub error_text: String,
}

impl ChartDialog {
  pub const TYPE: usize = 0;
  pub const DATA: usize = 1;
  pub const SERIES_IN: usize = 2;
  pub const HEADER: usize = 3;
  pub const LABELS: usize = 4;
  pub const TITLE: usize = 5;
  pub const X_TITLE: usize = 6;
  pub const Y_TITLE: usize = 7;
  pub const Y2_TITLE: usize = 8;
  pub const LEGEND: usize = 9;
  pub const GRID: usize = 10;
  pub const DATA_LABELS: usize = 11;
  pub const STACKING: usize = 12;
  pub const MARKERS: usize = 13;
  pub const STEPS: usize = 14;
  pub const LINES: usize = 15;
  pub const TREND: usize = 16;
  pub const TREND_EQUATION: usize = 17;
  pub const PERIOD: usize = 18;
  pub const ERRORS: usize = 19;
  pub const ERROR_AMOUNT: usize = 20;
  pub const LOG: usize = 21;
  pub const X_LOG: usize = 22;
  pub const BIN_WIDTH: usize = 23;
  pub const VALUE_MIN: usize = 24;
  pub const VALUE_MAX: usize = 25;
  pub const VALUE2_MIN: usize = 26;
  pub const VALUE2_MAX: usize = 27;
  pub const X_MIN: usize = 28;
  pub const X_MAX: usize = 29;
  /// Per series two fields from here on: the combo style, then the color.
  pub const SERIES0: usize = 30;

  pub fn new(chart: Chart, index: Option<usize>) -> Self {
    let range = chart.data_range_text();
    let s = chart.scale;
    let text = |v: Option<f64>| v.map_or(String::new(), |v| v.to_string());
    Self {
      bounds: [
        text(s.value_min),
        text(s.value_max),
        text(s.value2_min),
        text(s.value2_max),
        text(s.x_min),
        text(s.x_max),
      ],
      bin_text: text(s.bin_width),
      error_text: text(s.error_amount),
      period_text: if chart.period == 2 {
        String::new()
      } else {
        chart.period.to_string()
      },
      chart,
      guessed_for: range.clone(),
      range,
      field: Self::TYPE,
      index,
      series_names: Vec::new(),
    }
  }

  /// The series names of the current data; combo styles and colors are kept per position,
  /// new series get the defaults.
  pub fn set_series(&mut self, names: Vec<String>) {
    let n = names.len();
    let old = std::mem::take(&mut self.chart.combo);
    self.chart.combo = (0..n).map(|i| SeriesStyle::of(&old, i, n)).collect();
    self.chart.series_colors.resize(n, None);
    self.series_names = names;
    if self.field >= self.fields() {
      self.field = Self::TYPE;
    }
  }

  /// Number of fields, including the two per series.
  pub fn fields(&self) -> usize {
    Self::SERIES0 + 2 * self.series_names.len()
  }

  /// Whether a field applies to the chart type.
  pub fn shows(&self, field: usize) -> bool {
    let kind = self.chart.kind;
    let round = kind.is_round();
    let pie = matches!(kind, ChartKind::Pie | ChartKind::Doughnut);
    let stacked = kind.stacks() && self.chart.stacking != Stacking::None;
    match field {
      Self::X_TITLE | Self::Y_TITLE | Self::GRID | Self::DATA_LABELS => !round,
      // A box plot names its series on the axis; pies name their slices.
      Self::LEGEND => !pie && kind != ChartKind::BoxPlot,
      Self::VALUE_MIN | Self::VALUE_MAX => !pie,
      // Shares of 100% on a log scale make no sense; neither do running totals.
      Self::LOG => {
        !round
          && kind != ChartKind::Waterfall
          && !(kind.stacks() && self.chart.stacking == Stacking::Percent)
      }
      Self::LINES | Self::TREND => kind == ChartKind::Scatter,
      Self::X_LOG | Self::X_MIN | Self::X_MAX => kind.numeric_x(),
      Self::BIN_WIDTH => kind == ChartKind::Histogram,
      Self::STACKING => kind.stacks(),
      Self::MARKERS => matches!(kind, ChartKind::Line | ChartKind::Combo | ChartKind::Radar),
      Self::STEPS => matches!(kind, ChartKind::Line | ChartKind::Combo),
      Self::TREND_EQUATION => {
        kind == ChartKind::Scatter
          && !matches!(self.chart.trend, Trend::None | Trend::MovingAverage)
      }
      Self::PERIOD => kind == ChartKind::Scatter && self.chart.trend == Trend::MovingAverage,
      Self::ERRORS => {
        matches!(
          kind,
          ChartKind::Line
            | ChartKind::Column
            | ChartKind::Bar
            | ChartKind::Scatter
            | ChartKind::Bubble
            | ChartKind::Combo
        ) && !stacked
      }
      Self::ERROR_AMOUNT => {
        self.shows(Self::ERRORS)
          && !matches!(self.chart.error_bars, ErrorBars::None | ErrorBars::StdErr)
      }
      Self::Y2_TITLE | Self::VALUE2_MIN | Self::VALUE2_MAX => kind == ChartKind::Combo,
      f if f >= Self::SERIES0 => {
        f < self.fields()
          && if (f - Self::SERIES0) % 2 == 0 {
            kind == ChartKind::Combo
          } else {
            // Pies color by category; waterfalls by increase/decrease.
            !pie && kind != ChartKind::Waterfall
          }
      }
      _ => true,
    }
  }

  pub fn move_field(&mut self, step: isize) {
    let n = self.fields() as isize;
    loop {
      self.field = (self.field as isize + step).rem_euclid(n) as usize;
      if self.shows(self.field) {
        break;
      }
    }
  }

  /// Left/right/space: next or previous value of a choice field.
  pub fn change(&mut self, step: isize) {
    let c = &mut self.chart;
    match self.field {
      Self::TYPE => c.kind = cycle(&ChartKind::ALL, c.kind, step),
      Self::SERIES_IN => c.by_rows = !c.by_rows,
      Self::HEADER => c.header = !c.header,
      Self::LABELS => c.labels = !c.labels,
      // No legend, then the positions.
      Self::LEGEND => {
        let opts: Vec<Option<LegendPos>> = std::iter::once(None)
          .chain(LegendPos::ALL.into_iter().map(Some))
          .collect();
        let cur = c.legend.then_some(c.legend_pos);
        match cycle(&opts, cur, step) {
          None => c.legend = false,
          Some(p) => {
            c.legend = true;
            c.legend_pos = p;
          }
        }
      }
      Self::GRID => c.grid = cycle(&Grid::ALL, c.grid, step),
      Self::DATA_LABELS => c.data_labels = !c.data_labels,
      Self::LINES => c.lines = !c.lines,
      Self::LOG => c.log_scale = !c.log_scale,
      Self::X_LOG => c.x_log = !c.x_log,
      Self::STACKING => c.stacking = cycle(&Stacking::ALL, c.stacking, step),
      Self::MARKERS => c.markers = !c.markers,
      Self::STEPS => c.steps = !c.steps,
      Self::TREND => c.trend = cycle(&Trend::ALL, c.trend, step),
      Self::TREND_EQUATION => c.trend_equation = !c.trend_equation,
      Self::ERRORS => c.error_bars = cycle(&ErrorBars::ALL, c.error_bars, step),
      f if f >= Self::SERIES0 => {
        let i = (f - Self::SERIES0) / 2;
        if (f - Self::SERIES0) % 2 == 0 {
          if let Some(st) = c.combo.get_mut(i) {
            *st = cycle(&SeriesStyle::ALL, *st, step);
          }
        } else if let Some(col) = c.series_colors.get_mut(i) {
          // Automatic, then the ten colors.
          let opts: Vec<Option<u8>> = std::iter::once(None)
            .chain((0..COLOR_NAMES.len() as u8).map(Some))
            .collect();
          *col = cycle(&opts, *col, step);
        }
      }
      _ => {}
    }
  }

  fn text(&mut self) -> Option<&mut String> {
    match self.field {
      Self::DATA => Some(&mut self.range),
      Self::TITLE => Some(&mut self.chart.title),
      Self::X_TITLE => Some(&mut self.chart.x_title),
      Self::Y_TITLE => Some(&mut self.chart.y_title),
      Self::Y2_TITLE => Some(&mut self.chart.y2_title),
      Self::BIN_WIDTH => Some(&mut self.bin_text),
      Self::PERIOD => Some(&mut self.period_text),
      Self::ERROR_AMOUNT => Some(&mut self.error_text),
      f @ Self::VALUE_MIN..=Self::X_MAX => Some(&mut self.bounds[f - Self::VALUE_MIN]),
      _ => None,
    }
  }

  /// A typed character goes into the focused text field; space on a choice changes it.
  /// Number fields take only characters of numbers.
  pub fn type_char(&mut self, c: char) {
    let number_field = (Self::VALUE_MIN..=Self::X_MAX).contains(&self.field)
      || matches!(
        self.field,
        Self::BIN_WIDTH | Self::PERIOD | Self::ERROR_AMOUNT
      );
    if number_field && !(c.is_ascii_digit() || "+-.,eE".contains(c)) {
      return;
    }
    match self.text() {
      Some(t) => t.push(c),
      None if c == ' ' => self.change(1),
      None => {}
    }
  }

  /// Backspace/Delete: remove the last character of the focused text field.
  pub fn delete(&mut self) {
    if let Some(t) = self.text() {
      t.pop();
    }
  }

  /// The data range typed, if valid: its sheet (`None` = the chart's own) and corners.
  pub fn data_range(&self) -> Option<(Option<String>, CellAddr, CellAddr)> {
    crate::chart::parse_data_range(&self.range)
  }

  /// The chart, or a message what is wrong. Values of fields the type does not show are
  /// not kept. (Whether the data sheet exists is checked by the app.)
  pub fn result(&self) -> Result<Chart, String> {
    let (data_sheet, lo, hi) = self
      .data_range()
      .ok_or_else(|| format!("Invalid data range: {}", self.range))?;
    let number = |field: usize, name: &str, text: &str| -> Result<Option<f64>, String> {
      let t = text.trim();
      if t.is_empty() || !self.shows(field) {
        return Ok(None);
      }
      // `.` as decimal point like in formulas; `,` is accepted too.
      t.replace(',', ".")
        .parse()
        .map(Some)
        .map_err(|_| format!("{name}: '{t}' is not a number"))
    };
    let names = [
      "Value min",
      "Value max",
      "Right axis min",
      "Right axis max",
      "X min",
      "X max",
    ];
    let mut b = [None; 6];
    for (i, text) in self.bounds.iter().enumerate() {
      b[i] = number(Self::VALUE_MIN + i, names[i], text)?;
    }
    let scale = crate::chart::Scale {
      value_min: b[0],
      value_max: b[1],
      value2_min: b[2],
      value2_max: b[3],
      x_min: b[4],
      x_max: b[5],
      bin_width: number(Self::BIN_WIDTH, "Bin width", &self.bin_text)?,
      error_amount: number(Self::ERROR_AMOUNT, "Error amount", &self.error_text)?,
    };
    let log = self.shows(Self::LOG) && self.chart.log_scale;
    let x_log = self.shows(Self::X_LOG) && self.chart.x_log;
    scale.check_with(log, x_log)?;
    let period = match number(Self::PERIOD, "Period", &self.period_text)? {
      None => 2,
      Some(p) if (2.0..=1000.0).contains(&p) && p.fract() == 0.0 => p as u16,
      Some(_) => return Err("Period: a whole number from 2 to 1000".into()),
    };
    let c = &self.chart;
    let kept = |field: usize, text: &str| {
      if self.shows(field) {
        text.trim().to_string()
      } else {
        String::new()
      }
    };
    let combo = c.kind == ChartKind::Combo;
    let colors = if self.shows(Self::SERIES0 + 1) && c.series_colors.iter().any(Option::is_some) {
      c.series_colors.clone()
    } else {
      Vec::new()
    };
    Ok(Chart {
      lo,
      hi,
      data_sheet,
      title: c.title.trim().to_string(),
      x_title: kept(Self::X_TITLE, &c.x_title),
      y_title: kept(Self::Y_TITLE, &c.y_title),
      y2_title: kept(Self::Y2_TITLE, &c.y2_title),
      stacking: if c.kind.stacks() {
        c.stacking
      } else {
        Stacking::None
      },
      markers: c.markers && self.shows(Self::MARKERS),
      steps: c.steps && self.shows(Self::STEPS),
      grid: if self.shows(Self::GRID) {
        c.grid
      } else {
        Grid::None
      },
      trend: if self.shows(Self::TREND) {
        c.trend
      } else {
        Trend::None
      },
      trend_equation: c.trend_equation && self.shows(Self::TREND_EQUATION),
      period,
      error_bars: if self.shows(Self::ERRORS) {
        c.error_bars
      } else {
        ErrorBars::None
      },
      data_labels: c.data_labels && self.shows(Self::DATA_LABELS),
      lines: c.lines && self.shows(Self::LINES),
      log_scale: log,
      x_log,
      combo: if combo { c.combo.clone() } else { Vec::new() },
      series_colors: colors,
      scale,
      ..c.clone()
    })
  }
}

/// The pivot table dialog: source range, row/column fields, up to three value fields with
/// their summary, and where the output goes.
#[derive(Debug, Clone)]
pub struct PivotDialog {
  pub source: String,
  /// Field names of the source (set by the app from its header row).
  pub names: Vec<String>,
  /// Source text the names were read for.
  pub names_for: String,
  pub rows: usize,
  pub cols: Option<usize>,
  pub values: [Option<(usize, Agg)>; 3],
  /// Where the output goes (`F2`, `Sheet2!A1`); empty = a new sheet.
  pub place: String,
  pub field: usize,
  /// Editing: the sheet (index) and pivot index.
  pub editing: Option<(usize, usize)>,
}

impl PivotDialog {
  pub const SOURCE: usize = 0;
  pub const ROWS: usize = 1;
  pub const COLS: usize = 2;
  /// Value field i: `VALUE + 2 i`, its function `VALUE + 2 i + 1`.
  pub const VALUE: usize = 3;
  pub const PLACE: usize = 9;
  pub const FIELDS: usize = 10;

  pub fn new(source: String, place: String) -> Self {
    Self {
      source,
      names: Vec::new(),
      names_for: String::new(),
      rows: 0,
      cols: None,
      values: [Some((0, Agg::Sum)), None, None],
      place,
      field: Self::ROWS,
      editing: None,
    }
  }

  /// Fields shown: more value fields only without a column field.
  pub fn shows(&self, field: usize) -> bool {
    !(self.cols.is_some() && (Self::VALUE + 2..Self::PLACE).contains(&field))
  }

  pub fn move_field(&mut self, step: isize) {
    loop {
      self.field = (self.field as isize + step).rem_euclid(Self::FIELDS as isize) as usize;
      if self.shows(self.field) {
        break;
      }
    }
  }

  pub fn change(&mut self, step: isize) {
    let n = self.names.len();
    if n == 0 {
      return;
    }
    let names: Vec<usize> = (0..n).collect();
    let optional: Vec<Option<usize>> = std::iter::once(None).chain((0..n).map(Some)).collect();
    match self.field {
      Self::ROWS => self.rows = cycle(&names, self.rows.min(n - 1), step),
      Self::COLS => self.cols = cycle(&optional, self.cols, step),
      Self::PLACE | Self::SOURCE => {}
      f => {
        let i = (f - Self::VALUE) / 2;
        let cur = self.values[i];
        if (f - Self::VALUE) % 2 == 0 {
          // The field: the first one is required, later ones may be none.
          let field = cur.map(|v| v.0);
          let opts = if i == 0 {
            names.iter().map(|k| Some(*k)).collect()
          } else {
            optional
          };
          let next = cycle(&opts, field, step);
          self.values[i] = next.map(|k| (k, cur.map_or(Agg::Sum, |v| v.1)));
        } else if let Some((k, agg)) = cur {
          self.values[i] = Some((k, cycle(&Agg::ALL, agg, step)));
        }
      }
    }
  }

  fn text(&mut self) -> Option<&mut String> {
    match self.field {
      Self::SOURCE => Some(&mut self.source),
      Self::PLACE => Some(&mut self.place),
      _ => None,
    }
  }

  pub fn type_char(&mut self, c: char) {
    match self.text() {
      Some(t) => t.push(c),
      None if c == ' ' => self.change(1),
      None => {}
    }
  }

  pub fn delete(&mut self) {
    match self.field {
      Self::COLS => self.cols = None,
      f if f > Self::VALUE && f < Self::PLACE && (f - Self::VALUE) / 2 > 0 => {
        if (f - Self::VALUE) % 2 == 0 {
          self.values[(f - Self::VALUE) / 2] = None;
        }
      }
      _ => {
        if let Some(t) = self.text() {
          t.pop();
        }
      }
    }
  }

  /// New field names (the source changed): keep choices that still exist, guess the rest
  /// (`numeric[i]`: column i holds numbers below the header).
  pub fn set_names(&mut self, names: Vec<String>, numeric: Vec<bool>) {
    let n = names.len();
    let fresh = self.names.is_empty();
    self.names = names;
    self.names_for = self.source.clone();
    if n == 0 {
      return;
    }
    if fresh || self.rows >= n {
      self.rows = numeric.iter().position(|b| !b).unwrap_or(0);
    }
    if self.cols.is_some_and(|c| c >= n) {
      self.cols = None;
    }
    for (i, v) in self.values.iter_mut().enumerate() {
      if v.is_some_and(|v| v.0 >= n) || (fresh && i == 0) {
        *v = if i == 0 {
          let k = numeric.iter().rposition(|b| *b).unwrap_or(n - 1);
          let agg = if numeric.get(k) == Some(&true) {
            Agg::Sum
          } else {
            Agg::Count
          };
          Some((k, agg))
        } else {
          None
        };
      }
    }
  }
}

/// Format as table: range, name, totals row, banded rows (`editing`: the table's index on
/// the active sheet).
#[derive(Debug, Clone)]
pub struct TableDialog {
  pub range: String,
  pub name: String,
  pub totals: bool,
  pub banded: bool,
  pub field: usize,
  pub editing: Option<usize>,
}

impl TableDialog {
  pub const RANGE: usize = 0;
  pub const NAME: usize = 1;
  pub const TOTALS: usize = 2;
  pub const BANDED: usize = 3;

  pub fn move_field(&mut self, step: isize) {
    self.field = (self.field as isize + step).rem_euclid(4) as usize;
  }

  pub fn toggle(&mut self) {
    match self.field {
      Self::TOTALS => self.totals = !self.totals,
      Self::BANDED => self.banded = !self.banded,
      _ => {}
    }
  }

  pub fn type_char(&mut self, c: char) {
    match self.field {
      Self::RANGE => self.range.push(c),
      Self::NAME => self.name.push(c),
      _ if c == ' ' => self.toggle(),
      _ => {}
    }
  }

  pub fn delete(&mut self) {
    match self.field {
      Self::RANGE => {
        self.range.pop();
      }
      Self::NAME => {
        self.name.pop();
      }
      _ => {}
    }
  }
}

/// Goal seek: the formula cell, the value it should reach, the cell that is changed.
#[derive(Debug, Clone, Default)]
pub struct GoalSeekDialog {
  pub target: String,
  pub value: String,
  pub changing: String,
  pub field: usize,
}

impl GoalSeekDialog {
  pub fn text(&mut self) -> &mut String {
    match self.field {
      0 => &mut self.target,
      1 => &mut self.value,
      _ => &mut self.changing,
    }
  }

  pub fn move_field(&mut self, step: isize) {
    self.field = (self.field as isize + step).rem_euclid(3) as usize;
  }
}

/// What the solver aims at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SolveGoal {
  Max,
  Min,
  Value,
}

/// Solver: objective cell, goal, variable cells, constraints (`B2:B4 >= 0`).
#[derive(Debug, Clone)]
pub struct SolverDialog {
  pub objective: String,
  pub goal: SolveGoal,
  pub value: String,
  pub variables: String,
  pub constraints: [String; 4],
  pub field: usize,
}

impl SolverDialog {
  pub const OBJECTIVE: usize = 0;
  pub const GOAL: usize = 1;
  pub const VALUE: usize = 2;
  pub const VARIABLES: usize = 3;
  /// Constraint i: `CONSTRAINT + i`.
  pub const CONSTRAINT: usize = 4;
  pub const FIELDS: usize = 8;

  pub fn shows(&self, field: usize) -> bool {
    field != Self::VALUE || self.goal == SolveGoal::Value
  }

  pub fn move_field(&mut self, step: isize) {
    loop {
      self.field = (self.field as isize + step).rem_euclid(Self::FIELDS as isize) as usize;
      if self.shows(self.field) {
        break;
      }
    }
  }

  pub fn change(&mut self, step: isize) {
    if self.field == Self::GOAL {
      self.goal = cycle(
        &[SolveGoal::Max, SolveGoal::Min, SolveGoal::Value],
        self.goal,
        step,
      );
    }
  }

  pub fn text(&mut self) -> Option<&mut String> {
    match self.field {
      Self::OBJECTIVE => Some(&mut self.objective),
      Self::VALUE => Some(&mut self.value),
      Self::VARIABLES => Some(&mut self.variables),
      f if f >= Self::CONSTRAINT => self.constraints.get_mut(f - Self::CONSTRAINT),
      _ => None,
    }
  }
}

/// Calculation options: iterative calculation and its limits.
#[derive(Debug, Clone)]
pub struct CalcDialog {
  pub iterative: bool,
  pub iterations: String,
  pub change: String,
  pub field: usize,
}

impl CalcDialog {
  pub const ITERATIVE: usize = 0;
  pub const ITERATIONS: usize = 1;
  pub const CHANGE: usize = 2;

  pub fn new(c: crate::workbook::CalcSettings) -> Self {
    Self {
      iterative: c.iterative,
      iterations: c.max_iterations.to_string(),
      change: crate::transfer::number_text(c.max_change),
      field: Self::ITERATIVE,
    }
  }

  pub fn move_field(&mut self, step: isize) {
    self.field = (self.field as isize + step).rem_euclid(3) as usize;
  }

  pub fn type_char(&mut self, c: char) {
    match self.field {
      Self::ITERATIONS if c.is_ascii_digit() => self.iterations.push(c),
      Self::CHANGE if c.is_ascii_digit() || c == '.' || c == ',' => self.change.push(c),
      Self::ITERATIVE if c == ' ' => self.iterative = !self.iterative,
      _ => {}
    }
  }

  pub fn delete(&mut self) {
    match self.field {
      Self::ITERATIONS => {
        self.iterations.pop();
      }
      Self::CHANGE => {
        self.change.pop();
      }
      _ => {}
    }
  }

  pub fn result(&self) -> Result<crate::workbook::CalcSettings, String> {
    let max_iterations = self
      .iterations
      .parse::<u32>()
      .ok()
      .filter(|n| (1..=32_767).contains(n))
      .ok_or("Maximum iterations: 1 to 32767")?;
    let max_change = self
      .change
      .replace(',', ".")
      .parse::<f64>()
      .ok()
      .filter(|x| *x > 0.0)
      .ok_or("Maximum change: a number above 0")?;
    Ok(crate::workbook::CalcSettings {
      iterative: self.iterative,
      max_iterations,
      max_change,
    })
  }
}

/// Remove duplicates: the range, whether its first row is a header, and the columns that
/// are compared.
#[derive(Debug, Clone)]
pub struct DedupDialog {
  pub lo: CellAddr,
  pub hi: CellAddr,
  pub header: bool,
  /// Per column of the range: header text (or "") and whether it is compared.
  pub cols: Vec<(String, bool)>,
  /// Focused line: 0 header, 1 select all, 2.. the columns.
  pub cursor: usize,
}

impl DedupDialog {
  /// The name shown for column `i`: its header text with a header row, else its letters.
  pub fn name(&self, i: usize) -> String {
    let letters = format!(
      "Column {}",
      crate::address::col_to_letters(self.lo.col + i as u32)
    );
    match &self.cols[i].0 {
      t if self.header && !t.trim().is_empty() => t.clone(),
      _ => letters,
    }
  }

  pub fn move_cursor(&mut self, step: isize) {
    let n = (self.cols.len() + 2) as isize;
    self.cursor = (self.cursor as isize + step).rem_euclid(n) as usize;
  }

  pub fn toggle(&mut self) {
    match self.cursor {
      0 => self.header = !self.header,
      1 => {
        let all = self.cols.iter().all(|c| c.1);
        for c in &mut self.cols {
          c.1 = !all;
        }
      }
      k => {
        if let Some(c) = self.cols.get_mut(k - 2) {
          c.1 = !c.1;
        }
      }
    }
  }
}

/// Subtotal functions: name in the dialog, `SUBTOTAL` code, label word (`East Total`).
pub const SUBTOTAL_FUNCS: [(&str, u8, &str); 11] = [
  ("Sum", 9, "Total"),
  ("Count", 3, "Count"),
  ("Average", 1, "Average"),
  ("Max", 4, "Max"),
  ("Min", 5, "Min"),
  ("Product", 6, "Product"),
  ("Count numbers", 2, "Count"),
  ("StdDev", 7, "StdDev"),
  ("StdDevp", 8, "StdDevp"),
  ("Var", 10, "Var"),
  ("Varp", 11, "Varp"),
];

/// Data › Subtotals: the range (first row = header), the column whose changes start a new
/// group, the function, the columns that get subtotals, whether old subtotals are replaced.
#[derive(Debug, Clone)]
pub struct SubtotalDialog {
  pub lo: CellAddr,
  pub hi: CellAddr,
  /// Column offset in the range.
  pub at: usize,
  /// Index into `SUBTOTAL_FUNCS`.
  pub func: usize,
  /// Per column: header text and whether it gets a subtotal.
  pub cols: Vec<(String, bool)>,
  pub replace: bool,
  /// Focused line: 0 at each change in, 1 function, 2 replace, 3.. the columns.
  pub cursor: usize,
}

impl SubtotalDialog {
  pub fn name(&self, i: usize) -> String {
    match &self.cols[i].0 {
      t if !t.trim().is_empty() => t.clone(),
      _ => format!(
        "Column {}",
        crate::address::col_to_letters(self.lo.col + i as u32)
      ),
    }
  }

  pub fn move_cursor(&mut self, step: isize) {
    let n = (self.cols.len() + 3) as isize;
    self.cursor = (self.cursor as isize + step).rem_euclid(n) as usize;
  }

  /// Left/right/space: cycle the column or function, toggle the switches.
  pub fn change(&mut self, step: isize) {
    let cycle = |i: usize, n: usize| (i as isize + step).rem_euclid(n as isize) as usize;
    match self.cursor {
      0 => self.at = cycle(self.at, self.cols.len()),
      1 => self.func = cycle(self.func, SUBTOTAL_FUNCS.len()),
      2 => self.replace = !self.replace,
      k => {
        if let Some(c) = self.cols.get_mut(k - 3) {
          c.1 = !c.1;
        }
      }
    }
  }
}

/// How text to columns splits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Split {
  /// The most frequent of `,` `;` tab in the first cell (like CSV import).
  Auto,
  Comma,
  Semicolon,
  Tab,
  Space,
  /// The character typed in the dialog.
  Other,
}

impl Split {
  pub const ALL: [Split; 6] = [
    Split::Auto,
    Split::Comma,
    Split::Semicolon,
    Split::Tab,
    Split::Space,
    Split::Other,
  ];

  pub fn name(self) -> &'static str {
    match self {
      Split::Auto => "auto",
      Split::Comma => "comma",
      Split::Semicolon => "semicolon",
      Split::Tab => "tab",
      Split::Space => "space",
      Split::Other => "other",
    }
  }
}

/// Text to columns: the column cells, how to split, where to put the pieces.
#[derive(Debug, Clone)]
pub struct SplitDialog {
  pub lo: CellAddr,
  pub hi: CellAddr,
  pub split: Split,
  /// The character for `Split::Other`.
  pub other: String,
  /// Several delimiters in a row count as one (no empty pieces).
  pub merge: bool,
  /// Top-left cell of the result (text).
  pub dest: String,
  pub field: usize,
  /// The user was told that cells will be replaced: the next OK goes ahead.
  pub confirmed: bool,
}

impl SplitDialog {
  pub const SPLIT: usize = 0;
  pub const OTHER: usize = 1;
  pub const MERGE: usize = 2;
  pub const DEST: usize = 3;
  pub const FIELDS: usize = 4;

  pub fn new(lo: CellAddr, hi: CellAddr) -> Self {
    Self {
      lo,
      hi,
      split: Split::Auto,
      other: String::new(),
      merge: false,
      dest: lo.to_string(),
      field: Self::SPLIT,
      confirmed: false,
    }
  }

  pub fn shows(&self, field: usize) -> bool {
    field != Self::OTHER || self.split == Split::Other
  }

  pub fn move_field(&mut self, step: isize) {
    loop {
      self.field = (self.field as isize + step).rem_euclid(Self::FIELDS as isize) as usize;
      if self.shows(self.field) {
        break;
      }
    }
  }

  pub fn change(&mut self, step: isize) {
    self.confirmed = false;
    match self.field {
      Self::SPLIT => self.split = cycle(&Split::ALL, self.split, step),
      Self::MERGE => self.merge = !self.merge,
      _ => {}
    }
  }

  pub fn type_char(&mut self, c: char) {
    self.confirmed = false;
    match self.field {
      Self::OTHER => self.other = c.to_string(),
      Self::DEST => self.dest.push(c),
      _ if c == ' ' => self.change(1),
      _ => {}
    }
  }

  pub fn delete(&mut self) {
    self.confirmed = false;
    match self.field {
      Self::OTHER => self.other.clear(),
      Self::DEST => {
        self.dest.pop();
      }
      _ => {}
    }
  }

  /// The delimiter for a text (auto looks at it).
  pub fn delimiter(&self, sample: &str) -> Option<char> {
    Some(match self.split {
      Split::Auto => crate::transfer::detect_delimiter(sample),
      Split::Comma => ',',
      Split::Semicolon => ';',
      Split::Tab => '\t',
      Split::Space => ' ',
      Split::Other => self.other.chars().next()?,
    })
  }

  /// The pieces of one cell's text: quotes are respected like CSV; with `merge` (and
  /// always for spaces) empty pieces between delimiters are dropped.
  pub fn pieces(&self, text: &str, delim: char) -> Vec<String> {
    let row = crate::transfer::parse_csv(text, delim)
      .into_iter()
      .next()
      .unwrap_or_default();
    let mut out: Vec<String> = row
      .into_iter()
      .map(|it| match it {
        crate::transfer::Item::Text(t) => t,
        _ => String::new(),
      })
      .collect();
    if self.merge || delim == ' ' {
      out.retain(|p| !p.is_empty());
    }
    out
  }
}

/// The Print dialog: what to print, the sheet's page setup and the PDF file.
#[derive(Debug, Clone)]
pub struct PrintDialog {
  /// Print area text (empty = the used area).
  pub area: String,
  pub settings: PrintSettings,
  /// Repeated rows text (`1` or `1:2`, empty = none).
  pub repeat: String,
  pub file: String,
  pub field: usize,
  /// The file exists and the user was told so: the next OK overwrites.
  pub overwrite: bool,
}

impl PrintDialog {
  pub const AREA: usize = 0;
  pub const PAPER: usize = 1;
  pub const ORIENTATION: usize = 2;
  pub const FIT: usize = 3;
  pub const REPEAT: usize = 4;
  pub const HEADINGS: usize = 5;
  pub const GRID: usize = 6;
  pub const FILE: usize = 7;
  pub const FIELDS: usize = 8;

  pub fn new(area: String, settings: PrintSettings, file: String) -> Self {
    let repeat = settings.repeat_rows.map_or(String::new(), |(a, b)| {
      if a == b {
        format!("{}", a + 1)
      } else {
        format!("{}:{}", a + 1, b + 1)
      }
    });
    Self {
      area,
      settings,
      repeat,
      file,
      field: Self::FILE,
      overwrite: false,
    }
  }

  pub fn move_field(&mut self, step: isize) {
    self.field = (self.field as isize + step).rem_euclid(Self::FIELDS as isize) as usize;
  }

  pub fn change(&mut self, step: isize) {
    let s = &mut self.settings;
    match self.field {
      Self::PAPER => s.paper = cycle(&Paper::ALL, s.paper, step),
      Self::ORIENTATION => s.orientation = cycle(&Orientation::ALL, s.orientation, step),
      Self::FIT => s.fit_width = !s.fit_width,
      Self::HEADINGS => s.headings = !s.headings,
      Self::GRID => s.gridlines = !s.gridlines,
      _ => {}
    }
  }

  fn text(&mut self) -> Option<&mut String> {
    match self.field {
      Self::AREA => Some(&mut self.area),
      Self::REPEAT => Some(&mut self.repeat),
      Self::FILE => Some(&mut self.file),
      _ => None,
    }
  }

  pub fn type_char(&mut self, c: char) {
    self.overwrite = false;
    match self.text() {
      Some(t) => t.push(c),
      None if c == ' ' => self.change(1),
      None => {}
    }
  }

  pub fn delete(&mut self) {
    self.overwrite = false;
    if let Some(t) = self.text() {
      t.pop();
    }
  }

  /// The page setup with the area and repeated rows, or what is wrong.
  pub fn result(&self) -> Result<PrintSettings, String> {
    let area = match self.area.trim() {
      "" => None,
      t => Some(parse_range(&t.to_ascii_uppercase()).ok_or_else(|| format!("Invalid area: {t}"))?),
    };
    let repeat_rows = match self.repeat.trim() {
      "" => None,
      t => Some(
        crate::file::parse_rows(t).ok_or_else(|| format!("Rows to repeat: 1 or 1:2, not {t}"))?,
      ),
    };
    if self.file.trim().is_empty() {
      return Err("Enter a file name".into());
    }
    Ok(PrintSettings {
      area,
      repeat_rows,
      ..self.settings
    })
  }
}

/// The data validation dialog: range, type (`None` = no rule: removes it), values and
/// whether invalid input is refused.
#[derive(Debug, Clone)]
pub struct ValidationDialog {
  pub range: String,
  pub kind: Option<ValidationKind>,
  pub values: [String; 2],
  pub stop: bool,
  pub field: usize,
  /// Index of the rule being edited; `None` adds one.
  pub index: Option<usize>,
}

impl ValidationDialog {
  pub const RANGE: usize = 0;
  pub const TYPE: usize = 1;
  pub const VALUE: usize = 2;
  pub const VALUE2: usize = 3;
  pub const ERROR: usize = 4;

  pub fn new(range: String) -> Self {
    Self {
      range,
      kind: Some(ValidationKind::List),
      values: Default::default(),
      stop: true,
      field: Self::TYPE,
      index: None,
    }
  }

  pub fn edit(v: &Validation, index: usize) -> Self {
    Self {
      range: format!("{}:{}", v.lo, v.hi),
      kind: Some(v.kind),
      values: v.values.clone(),
      stop: v.stop,
      field: Self::TYPE,
      index: Some(index),
    }
  }

  pub fn shows(&self, field: usize) -> bool {
    match field {
      Self::VALUE | Self::ERROR => self.kind.is_some(),
      Self::VALUE2 => self.kind.is_some_and(ValidationKind::bounded),
      _ => true,
    }
  }

  pub fn move_field(&mut self, step: isize) {
    loop {
      self.field = (self.field as isize + step).rem_euclid(5) as usize;
      if self.shows(self.field) {
        break;
      }
    }
  }

  pub fn change(&mut self, step: isize) {
    match self.field {
      Self::TYPE => {
        let opts: Vec<Option<ValidationKind>> = std::iter::once(None)
          .chain(ValidationKind::ALL.into_iter().map(Some))
          .collect();
        self.kind = cycle(&opts, self.kind, step);
      }
      Self::ERROR => self.stop = !self.stop,
      _ => {}
    }
  }

  fn text(&mut self) -> Option<&mut String> {
    match self.field {
      Self::RANGE => Some(&mut self.range),
      Self::VALUE => Some(&mut self.values[0]),
      Self::VALUE2 => Some(&mut self.values[1]),
      _ => None,
    }
  }

  pub fn type_char(&mut self, c: char) {
    match self.text() {
      Some(t) => t.push(c),
      None if c == ' ' => self.change(1),
      None => {}
    }
  }

  pub fn delete(&mut self) {
    if let Some(t) = self.text() {
      t.pop();
    }
  }

  /// The rule (`None` = remove), or what is wrong.
  pub fn result(&self) -> Result<Option<Validation>, String> {
    let (lo, hi) = parse_range(self.range.trim().to_ascii_uppercase().as_str())
      .ok_or_else(|| format!("Invalid range: {}", self.range))?;
    let Some(kind) = self.kind else {
      return Ok(None);
    };
    let mut values = self.values.clone();
    if !kind.bounded() {
      values[1].clear();
    }
    let v = Validation {
      lo,
      hi,
      kind,
      values,
      stop: self.stop,
    };
    v.check()?;
    Ok(Some(v))
  }
}

/// The AutoFilter dialog of one column: a condition and a checklist of its values.
#[derive(Debug, Clone)]
pub struct FilterDialog {
  pub col: u32,
  /// Values as shown, and whether they are let through.
  pub items: Vec<(String, bool)>,
  pub condition: String,
  /// Focused line: 0 condition, 1 "select all", 2.. the values.
  pub cursor: usize,
}

impl FilterDialog {
  pub fn new(col: u32, values: Vec<String>, current: Option<&ColumnFilter>) -> Self {
    let allowed = current.and_then(|c| c.values.as_ref());
    Self {
      col,
      items: values
        .into_iter()
        .map(|v| {
          let on = allowed.is_none_or(|set| set.contains(&v));
          (v, on)
        })
        .collect(),
      condition: current.map_or(String::new(), |c| c.condition.clone()),
      cursor: 1,
    }
  }

  pub fn move_cursor(&mut self, step: isize) {
    let n = (self.items.len() + 2) as isize;
    self.cursor = (self.cursor as isize + step).rem_euclid(n) as usize;
  }

  /// Toggle the focused value, or all of them on "select all".
  pub fn toggle(&mut self) {
    match self.cursor {
      0 => {}
      1 => {
        let all = self.items.iter().all(|i| i.1);
        for i in &mut self.items {
          i.1 = !all;
        }
      }
      k => {
        if let Some(i) = self.items.get_mut(k - 2) {
          i.1 = !i.1;
        }
      }
    }
  }

  pub fn type_char(&mut self, c: char) {
    if self.cursor == 0 {
      self.condition.push(c);
    } else if c == ' ' {
      self.toggle();
    }
  }

  pub fn delete(&mut self) {
    if self.cursor == 0 {
      self.condition.pop();
    }
  }

  /// The column's filter (all values checked = no value list).
  pub fn result(&self) -> ColumnFilter {
    let values = (!self.items.iter().all(|i| i.1)).then(|| {
      self
        .items
        .iter()
        .filter(|i| i.1)
        .map(|i| i.0.clone())
        .collect()
    });
    ColumnFilter {
      values,
      condition: self.condition.trim().to_string(),
    }
  }
}

/// Where Find & Replace looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplaceScope {
  Sheet,
  Selection,
  Workbook,
}

/// The Find & Replace dialog.
#[derive(Debug, Clone)]
pub struct ReplaceDialog {
  pub find: String,
  pub with: String,
  pub match_case: bool,
  pub whole_cell: bool,
  pub scope: ReplaceScope,
  /// The selection's range, if there is one (scope `Selection`).
  pub selection: Option<(CellAddr, CellAddr)>,
  pub one_by_one: bool,
  /// One by one: a match was found and is under the cursor (the next OK replaces it).
  pub at_match: bool,
  pub field: usize,
}

impl ReplaceDialog {
  pub const FIND: usize = 0;
  pub const WITH: usize = 1;
  pub const CASE: usize = 2;
  pub const WHOLE: usize = 3;
  pub const SCOPE: usize = 4;
  pub const MODE: usize = 5;
  pub const FIELDS: usize = 6;

  pub fn new(find: String, selection: Option<(CellAddr, CellAddr)>) -> Self {
    Self {
      find,
      with: String::new(),
      match_case: false,
      whole_cell: false,
      scope: if selection.is_some() {
        ReplaceScope::Selection
      } else {
        ReplaceScope::Sheet
      },
      selection,
      one_by_one: false,
      at_match: false,
      field: Self::FIND,
    }
  }

  pub fn move_field(&mut self, step: isize) {
    let n = Self::FIELDS as isize;
    self.field = (self.field as isize + step).rem_euclid(n) as usize;
  }

  pub fn change(&mut self, step: isize) {
    match self.field {
      Self::CASE => self.match_case = !self.match_case,
      Self::WHOLE => self.whole_cell = !self.whole_cell,
      Self::SCOPE => {
        let opts: Vec<ReplaceScope> = [
          ReplaceScope::Sheet,
          ReplaceScope::Selection,
          ReplaceScope::Workbook,
        ]
        .into_iter()
        .filter(|s| *s != ReplaceScope::Selection || self.selection.is_some())
        .collect();
        self.scope = cycle(&opts, self.scope, step);
      }
      Self::MODE => self.one_by_one = !self.one_by_one,
      _ => {}
    }
    self.at_match = false;
  }

  fn text(&mut self) -> Option<&mut String> {
    match self.field {
      Self::FIND => Some(&mut self.find),
      Self::WITH => Some(&mut self.with),
      _ => None,
    }
  }

  pub fn type_char(&mut self, c: char) {
    match self.text() {
      Some(t) => t.push(c),
      None if c == ' ' => self.change(1),
      None => {}
    }
    self.at_match = false;
  }

  pub fn delete(&mut self) {
    if let Some(t) = self.text() {
      t.pop();
    }
    self.at_match = false;
  }

  /// The content with the replacement applied, if it matches: the whole content equal to
  /// the search text, or every occurrence in it (case-insensitive unless `match_case`).
  pub fn apply(&self, content: &str) -> Option<String> {
    if self.find.is_empty() {
      return None;
    }
    let eq = |a: &str, b: &str| {
      if self.match_case {
        a == b
      } else {
        a.to_lowercase() == b.to_lowercase()
      }
    };
    if self.whole_cell {
      return eq(content, &self.find).then(|| self.with.clone());
    }
    // Scan by characters so case folding cannot shift byte positions.
    let hay: Vec<char> = content.chars().collect();
    let needle: Vec<char> = self.find.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    let mut found = false;
    while i < hay.len() {
      if i + needle.len() <= hay.len()
        && eq(
          &hay[i..i + needle.len()].iter().collect::<String>(),
          &self.find,
        )
      {
        out.push_str(&self.with);
        i += needle.len();
        found = true;
      } else {
        out.push(hay[i]);
        i += 1;
      }
    }
    found.then_some(out)
  }
}

/// The name dialog: a named range's name and what it refers to (`Sheet1!$B$2:$B$13`).
#[derive(Debug, Clone)]
pub struct NameDialog {
  pub name: String,
  pub refers: String,
  /// 0 name, 1 refers to.
  pub field: usize,
  /// Index of the name being edited; `None` adds one.
  pub index: Option<usize>,
  /// Opened from the name list: return there when closed.
  pub from_manager: bool,
}

impl NameDialog {
  fn text(&mut self) -> &mut String {
    if self.field == 0 {
      &mut self.name
    } else {
      &mut self.refers
    }
  }

  pub fn type_char(&mut self, c: char) {
    self.text().push(c);
  }

  pub fn delete(&mut self) {
    self.text().pop();
  }
}

/// Fields of the Import/Export dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransferField {
  Format,
  /// Export: the selection or the whole sheet.
  Scope,
  /// Export: values or formulas.
  Content,
  /// Export YAML/JSON: rows or records.
  Layout,
  File,
  /// Import: at the cursor or into a new sheet.
  Into,
  /// Import CSV: the delimiter.
  Delimiter,
}

/// The Import/Export dialog (File › Import…, Export…).
#[derive(Debug, Clone)]
pub struct TransferDialog {
  pub export: bool,
  /// Export: the format; import: `None` = by the file's extension.
  pub format: Option<DataFormat>,
  pub path: String,
  /// Export: the selection's range, if there is one; `scope_selection` exports it.
  pub selection: Option<String>,
  pub scope_selection: bool,
  pub formulas: bool,
  pub records: bool,
  /// Import: into a new sheet instead of at the cursor (`at`, e.g. `B7`).
  pub new_sheet: bool,
  pub at: String,
  /// Import CSV: `None` = detected.
  pub delimiter: Option<char>,
  pub field: usize,
  /// Export: the path the user was told exists (Enter again overwrites it).
  pub confirmed: Option<String>,
}

/// Delimiter choices of a CSV import.
pub const DELIMITERS: [Option<char>; 4] = [None, Some(','), Some(';'), Some('\t')];

impl TransferDialog {
  pub fn export(path: String, selection: Option<String>) -> Self {
    Self {
      export: true,
      format: DataFormat::of_path(&path).or(Some(DataFormat::Csv)),
      path,
      scope_selection: selection.is_some(),
      selection,
      formulas: false,
      records: false,
      new_sheet: false,
      at: String::new(),
      delimiter: None,
      field: 0,
      confirmed: None,
    }
  }

  pub fn import(path: String, at: String) -> Self {
    Self {
      export: false,
      format: None,
      path,
      selection: None,
      scope_selection: false,
      formulas: false,
      records: false,
      new_sheet: false,
      at,
      delimiter: None,
      field: 0,
      confirmed: None,
    }
  }

  /// The format in effect: chosen, or by the file's extension.
  pub fn effective_format(&self) -> Option<DataFormat> {
    self.format.or_else(|| DataFormat::of_path(&self.path))
  }

  /// The fields shown, in order.
  pub fn fields(&self) -> Vec<TransferField> {
    use TransferField as F;
    if self.export {
      let mut f = vec![F::Format];
      if self.selection.is_some() {
        f.push(F::Scope);
      }
      f.push(F::Content);
      if self.format != Some(DataFormat::Csv) {
        f.push(F::Layout);
      }
      f.push(F::File);
      f
    } else {
      let mut f = vec![F::File, F::Format, F::Into];
      if self.effective_format() == Some(DataFormat::Csv) {
        f.push(F::Delimiter);
      }
      f
    }
  }

  pub fn current(&self) -> TransferField {
    let f = self.fields();
    f[self.field.min(f.len() - 1)]
  }

  pub fn move_field(&mut self, step: isize) {
    let n = self.fields().len() as isize;
    self.field = (self.field.min(n as usize - 1) as isize + step).rem_euclid(n) as usize;
  }

  /// Left/right/space: next or previous value of a choice.
  pub fn change(&mut self, step: isize) {
    match self.current() {
      TransferField::Format if self.export => {
        let old = self.format.unwrap_or(DataFormat::Csv);
        let new = cycle(&DataFormat::ALL, old, step);
        self.format = Some(new);
        // The file name follows the format when it has one of the known extensions.
        if DataFormat::of_path(&self.path).is_some()
          && let Some((stem, _)) = self.path.rsplit_once('.')
        {
          self.path = format!("{stem}{}", new.ext());
        }
      }
      TransferField::Format => {
        let opts = [
          None,
          Some(DataFormat::Csv),
          Some(DataFormat::Yaml),
          Some(DataFormat::Json),
        ];
        self.format = cycle(&opts, self.format, step);
      }
      TransferField::Scope => self.scope_selection = !self.scope_selection,
      TransferField::Content => self.formulas = !self.formulas,
      TransferField::Layout => self.records = !self.records,
      TransferField::Into => self.new_sheet = !self.new_sheet,
      TransferField::Delimiter => self.delimiter = cycle(&DELIMITERS, self.delimiter, step),
      TransferField::File => {}
    }
    // The field list may have changed (e.g. Layout for YAML/JSON).
    let n = self.fields().len();
    self.field = self.field.min(n - 1);
  }

  /// Typed characters go into the file name; space changes a choice.
  pub fn type_char(&mut self, c: char) {
    if self.current() == TransferField::File {
      self.path.push(c);
      self.confirmed = None;
    } else if c == ' ' {
      self.change(1);
    }
  }

  pub fn delete(&mut self) {
    if self.current() == TransferField::File {
      self.path.pop();
      self.confirmed = None;
    }
  }
}

/// One sort key: a column and its direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SortKey {
  pub col: u32,
  pub descending: bool,
}

/// Number of sort keys the dialog offers.
pub const SORT_KEYS: usize = 3;

/// Sort dialog: header choice and up to three keys (the first is required).
#[derive(Debug, Clone)]
pub struct SortDialog {
  pub lo: CellAddr,
  pub hi: CellAddr,
  pub header: bool,
  pub keys: [Option<SortKey>; SORT_KEYS],
  /// Focused field: 0 header, then column and order of each key (1 + 2 * key + 0/1).
  pub field: usize,
}

impl SortDialog {
  pub fn new(lo: CellAddr, hi: CellAddr, header: bool, col: u32) -> Self {
    let col = col.clamp(lo.col, hi.col);
    Self {
      lo,
      hi,
      header,
      keys: [
        Some(SortKey {
          col,
          descending: false,
        }),
        None,
        None,
      ],
      field: 1,
    }
  }

  pub const FIELDS: usize = 1 + 2 * SORT_KEYS;

  /// The keys that are set, in order.
  pub fn keys(&self) -> Vec<SortKey> {
    self.keys.iter().flatten().copied().collect()
  }

  pub fn move_field(&mut self, step: isize) {
    let n = Self::FIELDS as isize;
    self.field = (self.field as isize + step).rem_euclid(n) as usize;
  }

  /// Change the focused field: header yes/no, a key's column (`none` allowed for keys 2 and
  /// 3), or its order.
  pub fn change(&mut self, step: isize) {
    if self.field == 0 {
      self.header = !self.header;
      return;
    }
    let k = (self.field - 1) / 2;
    let cols = self.hi.col - self.lo.col + 1;
    if (self.field - 1).is_multiple_of(2) {
      // Choices: the range's columns, plus "none" (index `cols`) for keys after the first.
      let n = if k == 0 { cols } else { cols + 1 } as isize;
      let cur = match self.keys[k] {
        Some(key) => (key.col - self.lo.col) as isize,
        None => cols as isize,
      };
      let next = (cur + step).rem_euclid(n) as u32;
      self.keys[k] = (next < cols).then(|| SortKey {
        col: self.lo.col + next,
        descending: self.keys[k].is_some_and(|key| key.descending),
      });
    } else if let Some(key) = self.keys[k].as_mut() {
      key.descending = !key.descending;
    }
  }

  /// Delete: remove a key after the first.
  pub fn delete(&mut self) {
    let k = self.field.saturating_sub(1) / 2;
    if self.field > 0 && k > 0 {
      self.keys[k] = None;
    }
  }
}

/// Setup dialog (File › Settings…): the settings of `config.yaml` that are not key bindings.
#[derive(Debug, Clone)]
pub struct SettingsDialog {
  pub config: Config,
  /// Theme names to choose from (`default` first).
  pub themes: Vec<String>,
  /// Text of the number fields while typing.
  pub undo_text: String,
  pub timeout_text: String,
  pub autosave_text: String,
  pub field: usize,
}

/// Choices of the separator fields: (value in the config, shown text).
pub const DECIMAL_SEPARATORS: [(&str, &str); 2] = [(".", "."), (",", ",")];
pub const THOUSANDS_SEPARATORS: [(&str, &str); 5] = [
  (",", ","),
  (".", "."),
  (" ", "space"),
  ("'", "'"),
  ("", "none"),
];
pub const CURRENCY_POSITIONS: [&str; 2] = ["before", "after"];

impl SettingsDialog {
  pub const THEME: usize = 0;
  pub const LEADER: usize = 1;
  pub const DECIMAL: usize = 2;
  pub const THOUSANDS: usize = 3;
  pub const CURRENCY: usize = 4;
  pub const POSITION: usize = 5;
  pub const DATE: usize = 6;
  pub const UNDO: usize = 7;
  pub const TIMEOUT: usize = 8;
  pub const CLIPBOARD: usize = 9;
  pub const MOUSE: usize = 10;
  pub const AUTOCOMPLETE: usize = 11;
  pub const AUTOSAVE: usize = 12;
  pub const BACKUP: usize = 13;
  pub const FIELDS: usize = 14;

  pub fn new(config: Config, themes: Vec<String>) -> Self {
    let mut themes = themes;
    if !themes.contains(&config.theme) {
      themes.push(config.theme.clone());
    }
    Self {
      undo_text: config.undo_limit.to_string(),
      timeout_text: config.key_timeout_ms.to_string(),
      autosave_text: config.autosave_minutes.to_string(),
      config,
      themes,
      field: 0,
    }
  }

  pub fn move_field(&mut self, step: isize) {
    self.field = (self.field as isize + step).rem_euclid(Self::FIELDS as isize) as usize;
  }

  /// Left/right/space: the next or previous choice of the focused field.
  pub fn change(&mut self, step: isize) {
    let n = &mut self.config.number;
    let next = |opts: &[&str], cur: &str| -> String {
      let i = opts.iter().position(|o| *o == cur).unwrap_or(0) as isize;
      opts[(i + step).rem_euclid(opts.len() as isize) as usize].to_string()
    };
    match self.field {
      Self::THEME => {
        let names: Vec<&str> = self.themes.iter().map(String::as_str).collect();
        self.config.theme = next(&names, &self.config.theme);
      }
      Self::DECIMAL => {
        let opts: Vec<&str> = DECIMAL_SEPARATORS.iter().map(|o| o.0).collect();
        n.decimal_separator = next(&opts, &n.decimal_separator);
      }
      Self::THOUSANDS => {
        let opts: Vec<&str> = THOUSANDS_SEPARATORS.iter().map(|o| o.0).collect();
        n.thousands_separator = next(&opts, &n.thousands_separator);
      }
      Self::POSITION => n.currency_position = next(&CURRENCY_POSITIONS, &n.currency_position),
      Self::DATE => {
        let opts: Vec<&str> = DateStyle::ALL.iter().map(|d| d.name()).collect();
        n.date_format = next(&opts, &n.date_format);
      }
      Self::CLIPBOARD => self.config.system_clipboard = !self.config.system_clipboard,
      Self::MOUSE => self.config.mouse = !self.config.mouse,
      Self::AUTOCOMPLETE => self.config.autocomplete = !self.config.autocomplete,
      Self::BACKUP => self.config.backup_on_save = !self.config.backup_on_save,
      _ => {}
    }
  }

  fn text(&mut self) -> Option<&mut String> {
    match self.field {
      Self::CURRENCY => Some(&mut self.config.number.currency_symbol),
      Self::LEADER => Some(&mut self.config.leader),
      Self::UNDO => Some(&mut self.undo_text),
      Self::TIMEOUT => Some(&mut self.timeout_text),
      Self::AUTOSAVE => Some(&mut self.autosave_text),
      _ => None,
    }
  }

  /// A typed character goes into the focused text field (digits only for numbers); space
  /// elsewhere changes the choice.
  pub fn type_char(&mut self, c: char) {
    let numeric = matches!(self.field, Self::UNDO | Self::TIMEOUT | Self::AUTOSAVE);
    match self.text() {
      Some(t) if !numeric || c.is_ascii_digit() => t.push(c),
      Some(_) => {}
      None if c == ' ' => self.change(1),
      None => {}
    }
  }

  pub fn delete(&mut self) {
    if let Some(t) = self.text() {
      t.pop();
    }
  }

  /// The edited settings, checked.
  pub fn result(&self) -> Result<Config, String> {
    let mut c = self.config.clone();
    c.undo_limit = self
      .undo_text
      .parse()
      .map_err(|_| "Undo steps must be a number".to_string())?;
    c.key_timeout_ms = self
      .timeout_text
      .parse()
      .map_err(|_| "Key timeout must be a number".to_string())?;
    c.autosave_minutes = self
      .autosave_text
      .parse()
      .map_err(|_| "Autosave must be a number of minutes".to_string())?;
    c.leader = c.leader.trim().to_ascii_lowercase();
    check_config(&c)?;
    Ok(c)
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn dialog() -> FormatDialog {
    let a = CellAddr::new(0, 0);
    FormatDialog::new(Level::Cells, (a, a), false)
  }

  #[test]
  fn accelerators_unique() {
    let mut keys: Vec<char> = Field::ALL
      .iter()
      .map(|f| crate::menu::accelerator(f.label()).expect("has accelerator"))
      .collect();
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), Field::ALL.len());
  }

  #[test]
  fn tri_state_and_cycling() {
    let mut d = dialog();
    d.type_char('b');
    assert_eq!(d.focused(), Field::Bold);
    d.change(1);
    assert_eq!(d.format.bold, Some(true));
    d.change(1);
    assert_eq!(d.format.bold, Some(false));
    d.change(1);
    assert_eq!(d.format.bold, None);
    d.change(-1);
    assert_eq!(d.format.bold, Some(false), "wraps backwards");
    d.delete();
    assert_eq!(d.format.bold, None);
    d.type_char('d');
    d.change(3);
    assert_eq!(d.format.decimals, Some(2));
    assert_eq!(d.change(0), Outcome::None);
    d.type_char('a');
    assert_eq!(d.change(1), Outcome::LevelChanged);
    assert_eq!(d.level, Level::Range);
  }

  #[test]
  fn colors() {
    let mut d = dialog();
    d.type_char('t');
    d.change(3); // inherit -> default -> black -> red
    assert_eq!(d.result().unwrap().fg, Some(Color::Ansi(1)));
    d.change(-4);
    assert_eq!(
      d.fg.choice, 17,
      "no custom without truecolor: wraps to bright_white"
    );
    d.truecolor = true;
    d.change(1);
    assert_eq!(d.fg.choice, CUSTOM);
    for c in "ff80zz0".chars() {
      d.type_char(c);
    }
    assert!(d.result().is_err(), "incomplete");
    assert_eq!(d.focused(), Field::Fg, "z is not an accelerator, stays");
    d.type_char('0');
    d.type_char('0');
    assert_eq!(d.fg.hex, "ff8000");
    assert_eq!(d.result().unwrap().fg, Some(Color::Rgb(255, 128, 0)));
    d.delete();
    assert_eq!(d.fg.hex, "ff800");
  }

  #[test]
  fn sort_dialog() {
    let mut d = SortDialog::new(CellAddr::new(1, 0), CellAddr::new(3, 9), true, 2);
    assert_eq!(
      d.keys(),
      [SortKey {
        col: 2,
        descending: false
      }]
    );
    d.change(1);
    assert_eq!(d.keys[0].unwrap().col, 3);
    d.change(1);
    assert_eq!(d.keys[0].unwrap().col, 1, "first key has no 'none'");
    d.move_field(1);
    d.change(1);
    assert!(d.keys[0].unwrap().descending);
    d.move_field(1); // key 2 column
    d.change(-1);
    assert_eq!(d.keys[1].unwrap().col, 3, "none -> last column backwards");
    d.delete();
    assert_eq!(d.keys.iter().flatten().count(), 1);
    d.move_field(-3);
    assert_eq!(d.field, 0);
    d.change(1);
    assert!(!d.header);
  }

  #[test]
  fn chart_dialog_axis_bounds() {
    use crate::chart::{CellKind, Chart, ChartKind};
    let c = Chart::new(CellAddr::new(0, 0), CellAddr::new(1, 9), |_| {
      CellKind::Number
    });
    let mut d = ChartDialog::new(c, None);
    // Line chart: gridlines, no stacking (skipped), markers, then the value bounds.
    d.field = ChartDialog::LEGEND;
    d.move_field(1);
    assert_eq!(d.field, ChartDialog::GRID);
    d.change(1);
    assert_eq!(d.chart.grid, Grid::Value);
    d.move_field(1);
    assert_eq!(d.field, ChartDialog::DATA_LABELS);
    d.move_field(1);
    assert_eq!(d.field, ChartDialog::MARKERS);
    d.move_field(1);
    assert_eq!(d.field, ChartDialog::STEPS);
    d.move_field(1);
    assert_eq!(
      d.field,
      ChartDialog::ERRORS,
      "no lines, trendline or period"
    );
    d.change(1);
    assert_eq!(d.chart.error_bars, ErrorBars::Fixed);
    d.move_field(1);
    assert_eq!(d.field, ChartDialog::ERROR_AMOUNT);
    d.chart.error_bars = ErrorBars::None;
    d.move_field(1);
    assert_eq!(d.field, ChartDialog::LOG, "no x log or bins");
    d.move_field(1);
    assert_eq!(d.field, ChartDialog::VALUE_MIN);
    for ch in "-1x,5".chars() {
      d.type_char(ch);
    }
    assert_eq!(d.bounds[0], "-1,5", "only number characters");
    d.move_field(1);
    d.move_field(1);
    assert_eq!(d.field, ChartDialog::TYPE, "x bounds hidden");
    let x_min = ChartDialog::X_MIN - ChartDialog::VALUE_MIN;
    d.bounds[x_min] = "3".into();
    let r = d.result().unwrap();
    assert_eq!(r.scale.value_min, Some(-1.5));
    assert_eq!(r.scale.x_min, None, "x bounds only for scatter");
    d.chart.kind = ChartKind::Scatter;
    assert_eq!(d.result().unwrap().scale.x_min, Some(3.0));
    d.bounds[1] = "-2".into();
    assert!(d.result().unwrap_err().contains("below"));
    d.bounds[1] = "1e".into();
    assert!(d.result().unwrap_err().contains("not a number"));
    // Pie: no axes, legend, stacking or markers; hidden values are not kept.
    d.bounds = Default::default();
    d.chart.kind = ChartKind::Pie;
    d.chart.x_title = "x".into();
    d.chart.stacking = Stacking::Stacked;
    d.field = ChartDialog::TITLE;
    d.move_field(1);
    assert_eq!(d.field, ChartDialog::TYPE);
    let r = d.result().unwrap();
    assert_eq!((r.x_title.as_str(), r.stacking), ("", Stacking::None));
    assert_eq!(r.grid, Grid::None, "pies have no gridlines");
    d.chart.kind = ChartKind::Area;
    d.field = ChartDialog::DATA_LABELS;
    d.move_field(1);
    d.change(1);
    assert_eq!(d.chart.stacking, Stacking::Percent, "cycles from stacked");
    // Scatter: trendline, and its equation switch only with a trendline.
    d.chart.kind = ChartKind::Scatter;
    assert!(d.shows(ChartDialog::TREND) && !d.shows(ChartDialog::TREND_EQUATION));
    d.field = ChartDialog::TREND;
    d.change(1);
    assert_eq!(d.chart.trend, Trend::Linear);
    assert!(d.shows(ChartDialog::TREND_EQUATION));
    d.chart.trend_equation = true;
    let r = d.result().unwrap();
    assert!(r.trend == Trend::Linear && r.trend_equation);
    d.chart.kind = ChartKind::Line;
    let r = d.result().unwrap();
    assert!(r.trend == Trend::None && !r.trend_equation, "scatter only");
    // Log scale: bounds must be above 0; not offered with 100% stacking.
    d.chart.log_scale = true;
    d.bounds = Default::default();
    d.bounds[0] = "0".into();
    assert!(d.result().unwrap_err().contains("log scale"));
    d.bounds[0] = "1".into();
    assert!(d.result().unwrap().log_scale);
    d.chart.kind = ChartKind::Column;
    d.chart.stacking = Stacking::Percent;
    assert!(!d.shows(ChartDialog::LOG));
    assert!(!d.result().unwrap().log_scale);
    d.chart.stacking = Stacking::None;
    // Histogram: bin width (number characters only), no stacking or markers.
    d.chart.kind = ChartKind::Histogram;
    assert!(d.shows(ChartDialog::BIN_WIDTH) && !d.shows(ChartDialog::STACKING));
    d.field = ChartDialog::BIN_WIDTH;
    for ch in "2x.5".chars() {
      d.type_char(ch);
    }
    assert_eq!(d.result().unwrap().scale.bin_width, Some(2.5));
    d.bin_text = "0".into();
    assert!(d.result().unwrap_err().contains("Bin width"));
    d.bin_text.clear();
    // Scatter: lines and x log; data labels for everything but pies.
    d.chart.kind = ChartKind::Scatter;
    d.chart.lines = true;
    d.chart.x_log = true;
    d.chart.data_labels = true;
    let r = d.result().unwrap();
    assert!(r.lines && r.x_log && r.data_labels && r.scale.bin_width.is_none());
    d.chart.kind = ChartKind::Pie;
    let r = d.result().unwrap();
    assert!(!r.lines && !r.x_log && !r.data_labels && !r.log_scale);
    // Newer types: which fields they show.
    d.chart.kind = ChartKind::Radar;
    assert!(d.shows(ChartDialog::MARKERS) && d.shows(ChartDialog::VALUE_MIN));
    assert!(!d.shows(ChartDialog::X_TITLE) && !d.shows(ChartDialog::GRID));
    d.chart.kind = ChartKind::BoxPlot;
    assert!(!d.shows(ChartDialog::LEGEND) && d.shows(ChartDialog::LOG));
    d.chart.kind = ChartKind::Waterfall;
    assert!(!d.shows(ChartDialog::LOG) && d.shows(ChartDialog::DATA_LABELS));
    d.chart.kind = ChartKind::Bubble;
    assert!(d.shows(ChartDialog::X_LOG) && d.shows(ChartDialog::X_MIN));
    assert!(!d.shows(ChartDialog::TREND) && !d.shows(ChartDialog::LINES));
    d.chart.kind = ChartKind::Doughnut;
    assert!(!d.shows(ChartDialog::LEGEND) && !d.shows(ChartDialog::VALUE_MIN));
    d.chart.kind = ChartKind::Pie;
    // Existing bounds show in the fields.
    let mut c = d.chart.clone();
    c.scale.value_max = Some(2.5);
    assert_eq!(ChartDialog::new(c, Some(0)).bounds[1], "2.5");
  }

  #[test]
  fn chart_dialog_combo_series() {
    use crate::chart::{CellKind, Chart, ChartKind, SeriesStyle};
    let c = Chart::new(CellAddr::new(0, 0), CellAddr::new(2, 9), |_| {
      CellKind::Number
    });
    let mut d = ChartDialog::new(c, None);
    d.set_series(vec!["Sales".into(), "Margin".into()]);
    // Not a combo: series colors only, no right axis.
    assert_eq!(d.fields(), ChartDialog::SERIES0 + 4);
    assert!(!d.shows(ChartDialog::SERIES0) && d.shows(ChartDialog::SERIES0 + 1));
    assert!(!d.shows(ChartDialog::Y2_TITLE));
    d.chart.kind = ChartKind::Combo;
    assert!(d.shows(ChartDialog::SERIES0) && d.shows(ChartDialog::SERIES0 + 1));
    // Default: columns on the left, the last series a line on the right.
    assert_eq!(d.chart.combo[0], SeriesStyle::default());
    assert!(d.chart.combo[1].line && d.chart.combo[1].right);
    // The series fields come last; tab wraps from them to Type.
    d.field = ChartDialog::VALUE2_MAX;
    d.move_field(1);
    assert_eq!(d.field, ChartDialog::SERIES0, "x bounds hidden");
    d.change(1);
    assert_eq!(d.chart.combo[0].label(), "column, right");
    // Then its color: automatic, then the ten colors.
    d.move_field(1);
    assert_eq!(d.field, ChartDialog::SERIES0 + 1);
    d.change(1);
    d.change(1);
    assert_eq!(d.chart.series_colors[0], Some(1), "orange");
    d.move_field(1);
    d.move_field(1);
    d.move_field(1);
    assert_eq!(d.field, ChartDialog::TYPE);
    assert_eq!(d.result().unwrap().series_colors, [Some(1), None]);
    // Right axis title and bounds are kept for combos only.
    d.chart.y2_title = "Margin %".into();
    d.bounds[ChartDialog::VALUE2_MIN - ChartDialog::VALUE_MIN] = "0".into();
    d.bounds[ChartDialog::VALUE2_MAX - ChartDialog::VALUE_MIN] = "-1".into();
    assert!(d.result().unwrap_err().contains("Right axis"));
    d.bounds[ChartDialog::VALUE2_MAX - ChartDialog::VALUE_MIN] = "50".into();
    let r = d.result().unwrap();
    assert_eq!(
      (r.scale.value2_min, r.scale.value2_max),
      (Some(0.0), Some(50.0))
    );
    assert_eq!((r.y2_title.as_str(), r.combo.len()), ("Margin %", 2));
    d.chart.kind = ChartKind::Line;
    let r = d.result().unwrap();
    assert!(r.y2_title.is_empty() && r.combo.is_empty() && r.scale.value2_min.is_none());
    // A third series gets the default; existing styles stay.
    d.chart.kind = ChartKind::Combo;
    d.set_series(vec!["A".into(), "B".into(), "C".into()]);
    assert_eq!(d.chart.combo[0].label(), "column, right");
    assert!(d.chart.combo[2].line && d.chart.combo[2].right);
  }

  #[test]
  fn load_roundtrip() {
    let mut d = dialog();
    let f = Format {
      fg: Some(Color::Rgb(1, 2, 3)),
      bg: Some(Color::Ansi(12)),
      align: Some(Align::Center),
      ..Default::default()
    };
    d.load(f);
    assert_eq!(d.result().unwrap(), f);
  }

  #[test]
  fn settings_dialog() {
    let themes = vec!["default".to_string(), "dark".into(), "light".into()];
    let mut d = SettingsDialog::new(Config::default(), themes);
    d.change(-1);
    assert_eq!(d.config.theme, "light", "wraps");
    d.field = SettingsDialog::THOUSANDS;
    d.change(1);
    d.change(1);
    assert_eq!(d.config.number.thousands_separator, " ");
    d.field = SettingsDialog::DECIMAL;
    d.type_char(' ');
    assert_eq!(d.config.number.decimal_separator, ",");
    d.field = SettingsDialog::UNDO;
    d.type_char('x');
    d.type_char('5');
    assert_eq!(d.undo_text, "10005");
    d.field = SettingsDialog::CURRENCY;
    d.delete();
    d.type_char('€');
    let c = d.result().unwrap();
    assert_eq!(
      (c.undo_limit, c.number.currency_symbol.as_str()),
      (10005, "€")
    );
    d.field = SettingsDialog::TIMEOUT;
    d.delete();
    d.delete();
    d.delete();
    d.delete();
    assert!(d.result().unwrap_err().contains("Key timeout"));
    d.field = SettingsDialog::TIMEOUT;
    for c in "500".chars() {
      d.type_char(c);
    }
    d.field = SettingsDialog::LEADER;
    for _ in 0..10 {
      d.delete();
    }
    for c in "Ctrl+S".chars() {
      d.type_char(c);
    }
    assert!(d.result().unwrap_err().contains("already bound to save"));
    for _ in 0..6 {
      d.delete();
    }
    d.type_char('x');
    assert!(d.result().unwrap_err().contains("plain character"));
    d.delete();
    for c in "F9".chars() {
      d.type_char(c);
    }
    assert_eq!(d.result().unwrap().leader, "f9");
    d.field = SettingsDialog::TIMEOUT;
    d.move_field(1);
    assert_eq!(d.field, SettingsDialog::CLIPBOARD);
    d.move_field(1);
    assert_eq!(d.field, SettingsDialog::MOUSE);
    d.move_field(1);
    assert_eq!(d.field, SettingsDialog::AUTOCOMPLETE);
    d.move_field(1);
    assert_eq!(d.field, SettingsDialog::AUTOSAVE);
    d.move_field(2);
    assert_eq!(d.field, SettingsDialog::THEME);
    d.change(-1);
    d.move_field(-1);
    d.change(1);
    assert!(d.config.backup_on_save);
  }
}
