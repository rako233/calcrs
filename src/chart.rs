//! Charts: objects floating over a sheet (anchor cell + size in screen cells), drawn from a
//! data range with `plotters` in a matplotlib-like style and shown with the Kitty graphics
//! protocol (see `graphics`).

use std::hash::{Hash, Hasher};

use plotters::prelude::*;

use crate::address::CellAddr;
use crate::format::{Format, NumberKind, NumberSettings, display_value};
use crate::value::Value;

/// Chart types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChartKind {
  Line,
  /// Vertical bars.
  Column,
  /// Horizontal bars.
  Bar,
  /// Filled area under each series (or stacked).
  Area,
  Scatter,
  /// Shares of the first series.
  Pie,
  /// Columns and lines mixed, on a left and a right value axis (per series).
  Combo,
  /// Distribution of each series' values in bins.
  Histogram,
  /// Scatter with a bubble size per point: series come in pairs (values, sizes).
  Bubble,
  /// Median, quartiles, whiskers and outliers of each series.
  BoxPlot,
  /// Running total of the first series' changes as floating bars.
  Waterfall,
  /// Pie with a hole; each series is a ring.
  Doughnut,
  /// Each series as a closed outline over spokes (the categories).
  Radar,
}

impl ChartKind {
  pub const ALL: [ChartKind; 13] = [
    ChartKind::Line,
    ChartKind::Column,
    ChartKind::Bar,
    ChartKind::Area,
    ChartKind::Scatter,
    ChartKind::Bubble,
    ChartKind::Histogram,
    ChartKind::BoxPlot,
    ChartKind::Waterfall,
    ChartKind::Pie,
    ChartKind::Doughnut,
    ChartKind::Radar,
    ChartKind::Combo,
  ];

  /// Types without x/y axes (drawn around a center).
  pub fn is_round(self) -> bool {
    matches!(
      self,
      ChartKind::Pie | ChartKind::Doughnut | ChartKind::Radar
    )
  }

  /// Types with numbers on the x axis.
  pub fn numeric_x(self) -> bool {
    matches!(self, ChartKind::Scatter | ChartKind::Bubble)
  }

  /// Types whose series can be stacked.
  pub fn stacks(self) -> bool {
    matches!(self, ChartKind::Column | ChartKind::Bar | ChartKind::Area)
  }

  /// Name in files and the dialog.
  pub fn name(self) -> &'static str {
    match self {
      ChartKind::Line => "line",
      ChartKind::Column => "column",
      ChartKind::Bar => "bar",
      ChartKind::Area => "area",
      ChartKind::Scatter => "scatter",
      ChartKind::Pie => "pie",
      ChartKind::Combo => "combo",
      ChartKind::Histogram => "histogram",
      ChartKind::Bubble => "bubble",
      ChartKind::BoxPlot => "box",
      ChartKind::Waterfall => "waterfall",
      ChartKind::Doughnut => "doughnut",
      ChartKind::Radar => "radar",
    }
  }

  pub fn parse(s: &str) -> Option<Self> {
    Self::ALL
      .into_iter()
      .find(|k| k.name().eq_ignore_ascii_case(s.trim()))
  }
}

/// Gridlines across the plot.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Grid {
  #[default]
  None,
  /// At the value axis ticks (horizontal; vertical for bar charts).
  Value,
  /// At the ticks of both axes.
  Both,
}

impl Grid {
  pub const ALL: [Grid; 3] = [Grid::None, Grid::Value, Grid::Both];

  pub fn name(self) -> &'static str {
    match self {
      Grid::None => "none",
      Grid::Value => "value",
      Grid::Both => "both",
    }
  }

  pub fn parse(s: &str) -> Option<Self> {
    Self::ALL
      .into_iter()
      .find(|k| k.name().eq_ignore_ascii_case(s.trim()))
  }
}

/// Trendline of scatter charts: a least-squares fit per series, like the usual ones.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Trend {
  #[default]
  None,
  /// y = a·x + b
  Linear,
  /// y = b·e^(a·x) (all y > 0)
  Exponential,
  /// y = a·ln(x) + b (all x > 0)
  Logarithmic,
  /// y = b·x^a (all x, y > 0)
  Power,
  /// y = a·x² + b·x + c
  Polynomial,
  /// Average of the last `period` points (in data order).
  MovingAverage,
}

impl Trend {
  pub const ALL: [Trend; 7] = [
    Trend::None,
    Trend::Linear,
    Trend::Exponential,
    Trend::Logarithmic,
    Trend::Power,
    Trend::Polynomial,
    Trend::MovingAverage,
  ];

  pub fn name(self) -> &'static str {
    match self {
      Trend::None => "none",
      Trend::Linear => "linear",
      Trend::Exponential => "exponential",
      Trend::Logarithmic => "logarithmic",
      Trend::Power => "power",
      Trend::Polynomial => "polynomial",
      Trend::MovingAverage => "moving_average",
    }
  }

  pub fn parse(s: &str) -> Option<Self> {
    Self::ALL
      .into_iter()
      .find(|k| k.name().eq_ignore_ascii_case(s.trim()))
  }
}

/// Moving average over `period` points in data order: (x, average) from the point where a
/// full period is available (like common spreadsheets).
pub fn moving_average(pts: &[(f64, f64)], period: usize) -> Vec<(f64, f64)> {
  let p = period.max(2);
  if pts.len() < p {
    return Vec::new();
  }
  pts
    .windows(p)
    .map(|w| (w[p - 1].0, w.iter().map(|q| q.1).sum::<f64>() / p as f64))
    .collect()
}

/// Error bars of line, column/bar, scatter and bubble charts (like the usual ones).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum ErrorBars {
  #[default]
  None,
  /// ± a fixed amount (default 1).
  Fixed,
  /// ± a percentage of each value (default 5).
  Percent,
  /// ± a multiple of the series' standard deviation (default 1).
  StdDev,
  /// ± the series' standard error.
  StdErr,
}

impl ErrorBars {
  pub const ALL: [ErrorBars; 5] = [
    ErrorBars::None,
    ErrorBars::Fixed,
    ErrorBars::Percent,
    ErrorBars::StdDev,
    ErrorBars::StdErr,
  ];

  pub fn name(self) -> &'static str {
    match self {
      ErrorBars::None => "none",
      ErrorBars::Fixed => "fixed",
      ErrorBars::Percent => "percent",
      ErrorBars::StdDev => "stddev",
      ErrorBars::StdErr => "stderr",
    }
  }

  pub fn parse(s: &str) -> Option<Self> {
    Self::ALL
      .into_iter()
      .find(|k| k.name().eq_ignore_ascii_case(s.trim()))
  }

  /// The amount used when none is set.
  pub fn default_amount(self) -> f64 {
    match self {
      ErrorBars::Percent => 5.0,
      _ => 1.0,
    }
  }

  /// The ± size at each value of a series (`None` without error bars or values).
  pub fn sizes(self, amount: Option<f64>, values: &[Option<f64>]) -> Vec<Option<f64>> {
    let a = amount.unwrap_or(self.default_amount());
    let nums: Vec<f64> = values.iter().flatten().copied().collect();
    let n = nums.len() as f64;
    let sd = if nums.len() > 1 {
      let mean = nums.iter().sum::<f64>() / n;
      (nums.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (n - 1.0)).sqrt()
    } else {
      0.0
    };
    values
      .iter()
      .map(|v| {
        let v = (*v)?;
        Some(match self {
          ErrorBars::None => return None,
          ErrorBars::Fixed => a,
          ErrorBars::Percent => v.abs() * a / 100.0,
          ErrorBars::StdDev => sd * a,
          ErrorBars::StdErr => sd / n.sqrt(),
        })
      })
      .collect()
  }
}

/// Where the legend goes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum LegendPos {
  /// The corner with the fewest data points (like matplotlib's `best`).
  #[default]
  Auto,
  UpperRight,
  UpperLeft,
  LowerRight,
  LowerLeft,
  /// Outside, right of the plot.
  Right,
  /// Outside, below the plot.
  Bottom,
}

impl LegendPos {
  pub const ALL: [LegendPos; 7] = [
    LegendPos::Auto,
    LegendPos::UpperRight,
    LegendPos::UpperLeft,
    LegendPos::LowerRight,
    LegendPos::LowerLeft,
    LegendPos::Right,
    LegendPos::Bottom,
  ];

  pub fn name(self) -> &'static str {
    match self {
      LegendPos::Auto => "auto",
      LegendPos::UpperRight => "upper_right",
      LegendPos::UpperLeft => "upper_left",
      LegendPos::LowerRight => "lower_right",
      LegendPos::LowerLeft => "lower_left",
      LegendPos::Right => "right",
      LegendPos::Bottom => "bottom",
    }
  }

  pub fn parse(s: &str) -> Option<Self> {
    Self::ALL
      .into_iter()
      .find(|k| k.name().eq_ignore_ascii_case(s.trim()))
  }
}

/// RGB of a series color choice.
pub fn color_rgb(i: u8) -> (u8, u8, u8) {
  TAB10[i as usize % TAB10.len()]
}

/// Names of the series colors to choose from (matplotlib's `tab10`, in its order).
pub const COLOR_NAMES: [&str; 10] = [
  "blue", "orange", "green", "red", "purple", "brown", "pink", "gray", "olive", "cyan",
];

/// A fitted trendline: y = f(x) with coefficients `a`, `b`, `c` (see `Trend`) and R².
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fit {
  pub trend: Trend,
  pub a: f64,
  pub b: f64,
  pub c: f64,
  pub r2: f64,
}

/// Least squares y = a·x + b; with R². `None` for fewer than 2 points or equal x.
fn linear_fit(pts: &[(f64, f64)]) -> Option<(f64, f64, f64)> {
  let n = pts.len() as f64;
  if pts.len() < 2 {
    return None;
  }
  let (mx, my) = (
    pts.iter().map(|p| p.0).sum::<f64>() / n,
    pts.iter().map(|p| p.1).sum::<f64>() / n,
  );
  let sxx: f64 = pts.iter().map(|p| (p.0 - mx).powi(2)).sum();
  let sxy: f64 = pts.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum();
  let syy: f64 = pts.iter().map(|p| (p.1 - my).powi(2)).sum();
  if sxx == 0.0 {
    return None;
  }
  let a = sxy / sxx;
  let b = my - a * mx;
  // All y equal: the line fits exactly.
  let r2 = if syy == 0.0 {
    1.0
  } else {
    sxy * sxy / (sxx * syy)
  };
  Some((a, b, r2))
}

impl Fit {
  /// Fit points (x, y) like common spreadsheets: exponential, logarithmic and power fits are linear fits
  /// of the logarithms (and their R² is that of the transformed fit, as in common spreadsheets). `None`
  /// when the data does not allow the fit (too few points, logarithm of values <= 0).
  pub fn new(trend: Trend, pts: &[(f64, f64)]) -> Option<Fit> {
    let fit = |a, b, c, r2| Some(Fit { trend, a, b, c, r2 });
    let ln = |v: f64| (v > 0.0).then(|| v.ln());
    match trend {
      Trend::None | Trend::MovingAverage => None,
      Trend::Linear => {
        let (a, b, r2) = linear_fit(pts)?;
        fit(a, b, 0.0, r2)
      }
      Trend::Exponential => {
        let t: Option<Vec<_>> = pts.iter().map(|&(x, y)| Some((x, ln(y)?))).collect();
        let (a, lb, r2) = linear_fit(&t?)?;
        fit(a, lb.exp(), 0.0, r2)
      }
      Trend::Logarithmic => {
        let t: Option<Vec<_>> = pts.iter().map(|&(x, y)| Some((ln(x)?, y))).collect();
        let (a, b, r2) = linear_fit(&t?)?;
        fit(a, b, 0.0, r2)
      }
      Trend::Power => {
        let t: Option<Vec<_>> = pts.iter().map(|&(x, y)| Some((ln(x)?, ln(y)?))).collect();
        let (a, lb, r2) = linear_fit(&t?)?;
        fit(a, lb.exp(), 0.0, r2)
      }
      Trend::Polynomial => {
        if pts.len() < 3 {
          return None;
        }
        // Normal equations for c + b·x + a·x², centered on the mean x for accuracy.
        let n = pts.len() as f64;
        let mx = pts.iter().map(|p| p.0).sum::<f64>() / n;
        let s = |k: i32| pts.iter().map(|p| (p.0 - mx).powi(k)).sum::<f64>();
        let t = |k: i32| pts.iter().map(|p| (p.0 - mx).powi(k) * p.1).sum::<f64>();
        let m = [[n, s(1), s(2)], [s(1), s(2), s(3)], [s(2), s(3), s(4)]];
        let [c0, c1, c2] = solve3(m, [t(0), t(1), t(2)])?;
        // Back from centered x: c2 (x-m)² + c1 (x-m) + c0.
        let a = c2;
        let b = c1 - 2.0 * c2 * mx;
        let c = c2 * mx * mx - c1 * mx + c0;
        let my = pts.iter().map(|p| p.1).sum::<f64>() / n;
        let ss_tot: f64 = pts.iter().map(|p| (p.1 - my).powi(2)).sum();
        let ss_res: f64 = pts
          .iter()
          .map(|p| (p.1 - (a * p.0 * p.0 + b * p.0 + c)).powi(2))
          .sum();
        let r2 = if ss_tot == 0.0 {
          1.0
        } else {
          1.0 - ss_res / ss_tot
        };
        fit(a, b, c, r2)
      }
    }
  }

  /// The fitted y at x (`None` outside the domain, e.g. x <= 0 for log and power).
  pub fn eval(&self, x: f64) -> Option<f64> {
    let y = match self.trend {
      Trend::None | Trend::MovingAverage => return None,
      Trend::Linear => self.a * x + self.b,
      Trend::Exponential => self.b * (self.a * x).exp(),
      Trend::Logarithmic if x > 0.0 => self.a * x.ln() + self.b,
      Trend::Power if x > 0.0 => self.b * x.powf(self.a),
      Trend::Logarithmic | Trend::Power => return None,
      Trend::Polynomial => self.a * x * x + self.b * x + self.c,
    };
    y.is_finite().then_some(y)
  }

  /// The equation like common spreadsheets show it, e.g. `y = 1.5x + 2`, `y = 2e^(0.3x)`.
  pub fn equation(&self) -> String {
    // Rounding residue (e.g. 1e-15 for an exact fit) counts as 0.
    let scale = self.a.abs().max(self.b.abs()).max(self.c.abs()).max(1.0);
    let clean = |v: f64| if v.abs() < scale * 1e-10 { 0.0 } else { v };
    let (av, bv, cv) = (clean(self.a), clean(self.b), clean(self.c));
    let (a, b, c) = (sig(av), sig(bv), sig(cv));
    // "+ 2" or "- 2" for a following term; nothing for 0.
    let term = |v: f64, s: String| {
      if v == 0.0 {
        String::new()
      } else if v < 0.0 {
        format!(" - {}", s.trim_start_matches('-'))
      } else {
        format!(" + {s}")
      }
    };
    match self.trend {
      Trend::None | Trend::MovingAverage => String::new(),
      Trend::Linear => format!("y = {a}x{}", term(bv, b)),
      Trend::Exponential => format!("y = {b}e^({a}x)"),
      Trend::Logarithmic => format!("y = {a} ln(x){}", term(bv, b)),
      Trend::Power => format!("y = {b}x^{a}"),
      Trend::Polynomial => format!("y = {a}x²{}{}", term(bv, format!("{b}x")), term(cv, c)),
    }
  }
}

/// A number with 4 significant digits, without trailing zeros (exponent form outside
/// 1e-4..1e6).
fn sig(v: f64) -> String {
  if v == 0.0 || !v.is_finite() {
    return "0".into();
  }
  let mag = v.abs().log10().floor() as i32;
  if !(-4..6).contains(&mag) {
    return format!("{v:.3e}");
  }
  let decimals = (3 - mag).max(0) as usize;
  let s = format!("{v:.decimals$}");
  if s.contains('.') {
    s.trim_end_matches('0').trim_end_matches('.').to_string()
  } else {
    s
  }
}

/// Solve a 3x3 linear system (Gaussian elimination with partial pivoting).
fn solve3(mut m: [[f64; 3]; 3], mut v: [f64; 3]) -> Option<[f64; 3]> {
  for col in 0..3 {
    let p = (col..3).max_by(|&i, &j| m[i][col].abs().total_cmp(&m[j][col].abs()))?;
    if m[p][col].abs() < 1e-12 {
      return None;
    }
    m.swap(col, p);
    v.swap(col, p);
    let pivot = m[col];
    for r in col + 1..3 {
      let f = m[r][col] / pivot[col];
      for (x, p) in m[r].iter_mut().zip(pivot).skip(col) {
        *x -= f * p;
      }
      v[r] -= f * v[col];
    }
  }
  let mut x = [0.0; 3];
  for r in (0..3).rev() {
    let s: f64 = (r + 1..3).map(|k| m[r][k] * x[k]).sum();
    x[r] = (v[r] - s) / m[r][r];
  }
  Some(x)
}

/// How one series of a combo chart is drawn.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct SeriesStyle {
  /// A line instead of columns.
  pub line: bool,
  /// On the right value axis.
  pub right: bool,
}

impl SeriesStyle {
  /// The four choices, in the dialog's order.
  pub const ALL: [SeriesStyle; 4] = [
    SeriesStyle {
      line: false,
      right: false,
    },
    SeriesStyle {
      line: false,
      right: true,
    },
    SeriesStyle {
      line: true,
      right: false,
    },
    SeriesStyle {
      line: true,
      right: true,
    },
  ];

  pub fn label(self) -> &'static str {
    match (self.line, self.right) {
      (false, false) => "column, left",
      (false, true) => "column, right",
      (true, false) => "line, left",
      (true, true) => "line, right",
    }
  }

  /// Style of series `i` of `n`: the stored one, or the default like the usual "column - line
  /// on secondary axis" (the last series a line on the right, the others columns on the
  /// left).
  pub fn of(styles: &[SeriesStyle], i: usize, n: usize) -> SeriesStyle {
    styles.get(i).copied().unwrap_or(SeriesStyle {
      line: n > 1 && i == n - 1,
      right: n > 1 && i == n - 1,
    })
  }
}

/// How the series of column, bar and area charts are combined.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Stacking {
  /// Side by side (bars) or overlapping (areas).
  #[default]
  None,
  /// On top of each other.
  Stacked,
  /// On top of each other, as shares of each category's total (100%).
  Percent,
}

impl Stacking {
  pub const ALL: [Stacking; 3] = [Stacking::None, Stacking::Stacked, Stacking::Percent];

  pub fn name(self) -> &'static str {
    match self {
      Stacking::None => "none",
      Stacking::Stacked => "stacked",
      Stacking::Percent => "percent",
    }
  }

  pub fn parse(s: &str) -> Option<Self> {
    Self::ALL
      .into_iter()
      .find(|k| k.name().eq_ignore_ascii_case(s.trim()))
  }
}

/// Default size of a new chart in screen columns and rows (about 3:2 on most fonts).
pub const DEFAULT_WIDTH: u16 = 60;
pub const DEFAULT_HEIGHT: u16 = 18;
/// Size limits; the upper one comes from the Kitty placeholder diacritics (297 positions).
pub const MIN_WIDTH: u16 = 10;
pub const MIN_HEIGHT: u16 = 4;
pub const MAX_SIZE: u16 = 290;

/// Manual axis bounds; `None` = automatic. `x_*` only apply to scatter charts (the other
/// types have categories on that axis).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Scale {
  pub value_min: Option<f64>,
  pub value_max: Option<f64>,
  /// The right value axis of combo charts.
  pub value2_min: Option<f64>,
  pub value2_max: Option<f64>,
  pub x_min: Option<f64>,
  pub x_max: Option<f64>,
  /// Histograms: width of a bin (`None` = automatic).
  pub bin_width: Option<f64>,
  /// Size of the error bars (`None` = the kind's default).
  pub error_amount: Option<f64>,
}

impl Eq for Scale {}

impl Hash for Scale {
  fn hash<H: Hasher>(&self, h: &mut H) {
    for v in [
      self.value_min,
      self.value_max,
      self.value2_min,
      self.value2_max,
      self.x_min,
      self.x_max,
      self.bin_width,
      self.error_amount,
    ] {
      v.map(f64::to_bits).hash(h);
    }
  }
}

impl Scale {
  /// Bounds must be finite and min below max where both are set; on a log scale (`log`:
  /// value axes, `x_log`: x axis) above 0; a bin width above 0.
  pub fn check_with(&self, log: bool, x_log: bool) -> Result<(), String> {
    self.check()?;
    let positive = |v: Option<f64>| v.is_none_or(|v| v > 0.0);
    if log
      && ![
        self.value_min,
        self.value_max,
        self.value2_min,
        self.value2_max,
      ]
      .into_iter()
      .all(positive)
    {
      return Err("Value axis bounds must be above 0 on a log scale".into());
    }
    if x_log && !(positive(self.x_min) && positive(self.x_max)) {
      return Err("X axis bounds must be above 0 on a log scale".into());
    }
    if !positive(self.bin_width) || self.bin_width.is_some_and(|w| !w.is_finite()) {
      return Err("Bin width must be a number above 0".into());
    }
    if self.error_amount.is_some_and(|a| !a.is_finite() || a < 0.0) {
      return Err("Error amount must be a number of 0 or more".into());
    }
    Ok(())
  }

  /// Bounds must be finite and min below max where both are set.
  pub fn check(&self) -> Result<(), String> {
    for (name, v) in [
      ("Value min", self.value_min),
      ("Value max", self.value_max),
      ("Right axis min", self.value2_min),
      ("Right axis max", self.value2_max),
      ("X min", self.x_min),
      ("X max", self.x_max),
    ] {
      if v.is_some_and(|v| !v.is_finite()) {
        return Err(format!("{name} must be a number"));
      }
    }
    if let (Some(a), Some(b)) = (self.value_min, self.value_max)
      && a >= b
    {
      return Err("Value min must be below value max".into());
    }
    if let (Some(a), Some(b)) = (self.value2_min, self.value2_max)
      && a >= b
    {
      return Err("Right axis min must be below right axis max".into());
    }
    if let (Some(a), Some(b)) = (self.x_min, self.x_max)
      && a >= b
    {
      return Err("X min must be below X max".into());
    }
    Ok(())
  }
}

/// Apply manual bounds to an automatic range; keeps min below max (a single manual bound
/// beyond the data gets a range of the data's span, at least 1).
fn bounded(auto: (f64, f64), min: Option<f64>, max: Option<f64>) -> (f64, f64) {
  let span = (auto.1 - auto.0).abs().max(1.0);
  match (min, max) {
    (Some(a), Some(b)) => (a, b),
    (Some(a), None) => (a, if auto.1 > a { auto.1 } else { a + span }),
    (None, Some(b)) => (if auto.0 < b { auto.0 } else { b - span }, b),
    (None, None) => auto,
  }
}

/// A chart on a sheet.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Chart {
  pub kind: ChartKind,
  /// Data range (corners, `lo` top-left).
  pub lo: CellAddr,
  pub hi: CellAddr,
  /// Series run along rows instead of columns.
  pub by_rows: bool,
  /// The first row (columns) / first column (rows) holds the series names.
  pub header: bool,
  /// The first column (columns) / first row (rows) holds the category labels (x values for
  /// scatter charts).
  pub labels: bool,
  pub title: String,
  /// Titles of the horizontal and the vertical axis (as on screen).
  pub x_title: String,
  pub y_title: String,
  /// Title of the right value axis (combo charts).
  pub y2_title: String,
  /// Combo charts: how each series is drawn (missing entries use `SeriesStyle::of`).
  pub combo: Vec<SeriesStyle>,
  pub legend: bool,
  /// Gridlines (not for pies).
  pub grid: Grid,
  /// Column, bar and area charts: side by side, stacked or 100% stacked.
  pub stacking: Stacking,
  /// Line charts: a dot at every data point.
  pub markers: bool,
  /// Scatter charts: trendline per series, and whether the legend shows its equation.
  pub trend: Trend,
  pub trend_equation: bool,
  /// Values written at the bars, points and areas.
  pub data_labels: bool,
  /// Logarithmic value axis (both value axes of a combo chart).
  pub log_scale: bool,
  /// Scatter charts: logarithmic x axis, and lines connecting the points in data order.
  pub x_log: bool,
  pub lines: bool,
  /// Line charts: steps instead of slopes (each value holds until the next point).
  pub steps: bool,
  /// Error bars (amount in `scale.error_amount`).
  pub error_bars: ErrorBars,
  /// Moving average trendline: points per average.
  pub period: u16,
  /// Where the legend goes.
  pub legend_pos: LegendPos,
  /// Per series: an index into `COLOR_NAMES` (`None` = automatic).
  pub series_colors: Vec<Option<u8>>,
  /// Sheet the data range is on (`None` = the chart's own sheet; empty = deleted, `#REF!`).
  pub data_sheet: Option<String>,
  /// Manual axis bounds (and the bin width of histograms).
  pub scale: Scale,
  /// Top-left cell the chart covers.
  pub anchor: CellAddr,
  /// Size in screen columns and rows.
  pub width: u16,
  pub height: u16,
}

impl Chart {
  /// A new chart for a data range, with header/labels/orientation guessed from its content
  /// (`kind_of` tells what a cell holds), placed right of the data.
  pub fn new(lo: CellAddr, hi: CellAddr, kind_of: impl Fn(CellAddr) -> CellKind) -> Self {
    let mut c = Chart {
      kind: ChartKind::Line,
      lo,
      hi,
      by_rows: false,
      header: false,
      labels: false,
      title: String::new(),
      x_title: String::new(),
      y_title: String::new(),
      y2_title: String::new(),
      combo: Vec::new(),
      legend: true,
      grid: Grid::None,
      stacking: Stacking::None,
      markers: false,
      trend: Trend::None,
      trend_equation: false,
      data_labels: false,
      log_scale: false,
      x_log: false,
      lines: false,
      steps: false,
      error_bars: ErrorBars::None,
      period: 2,
      legend_pos: LegendPos::Auto,
      series_colors: Vec::new(),
      data_sheet: None,
      scale: Scale::default(),
      anchor: CellAddr::new(hi.col + 2, lo.row),
      width: DEFAULT_WIDTH,
      height: DEFAULT_HEIGHT,
    };
    c.guess(kind_of);
    c
  }

  /// Guess orientation (like common spreadsheets: series along the longer side), header and labels.
  pub fn guess(&mut self, kind_of: impl Fn(CellAddr) -> CellKind) {
    let (w, h) = (self.hi.col - self.lo.col + 1, self.hi.row - self.lo.row + 1);
    self.by_rows = w > h;
    // In "columns" orientation: header = first row, labels = first column.
    let this = self.clone();
    let at = |series: u32, item: u32| this.cell(series, item);
    let (n_series, n_items) = self.dims();
    let text = |a| kind_of(a) == CellKind::Text;
    // Labels: the first line holds text (or dates) below its first cell.
    let mut labels = n_series > 1 && (1..n_items).any(|i| text(at(0, i)));
    // Header: text in the first item line (after the labels column).
    let first = u32::from(labels);
    let header = n_items > 1 && (first..n_series).any(|s| text(at(s, 0)));
    // An empty corner above labels and left of names is the classic table layout.
    if !labels && header && n_series > 1 && kind_of(at(0, 0)) == CellKind::Empty {
      labels = true;
    }
    self.labels = labels;
    self.header = header;
  }

  /// Number of lines along the series axis and along the items axis (whole range).
  fn dims(&self) -> (u32, u32) {
    let (w, h) = (self.hi.col - self.lo.col + 1, self.hi.row - self.lo.row + 1);
    if self.by_rows { (h, w) } else { (w, h) }
  }

  /// Cell of series line `s` and item `i` (both counted from the range's corner).
  pub fn cell(&self, s: u32, i: u32) -> CellAddr {
    if self.by_rows {
      CellAddr::new(self.lo.col + i, self.lo.row + s)
    } else {
      CellAddr::new(self.lo.col + s, self.lo.row + i)
    }
  }

  /// Read the chart's data: `number` gives a cell's number (if it is one), `text` its
  /// displayed text.
  pub fn data(
    &self,
    number: impl Fn(CellAddr) -> Option<f64>,
    text: impl Fn(CellAddr) -> String,
  ) -> ChartData {
    let (n_series, n_items) = self.dims();
    let s0 = u32::from(self.labels);
    let i0 = u32::from(self.header);
    let items = i0..n_items;
    let categories = items
      .clone()
      .map(|i| {
        if self.labels {
          text(self.cell(0, i))
        } else {
          (i - i0 + 1).to_string()
        }
      })
      .collect();
    let xs = items
      .clone()
      .map(|i| {
        if self.labels {
          number(self.cell(0, i))
        } else {
          Some((i - i0 + 1) as f64)
        }
      })
      .collect();
    let series = self
      .series_names(&text)
      .into_iter()
      .zip(s0..n_series)
      .map(|(name, s)| Series {
        name,
        values: items.clone().map(|i| number(self.cell(s, i))).collect(),
      })
      .collect();
    ChartData {
      categories,
      xs,
      series,
    }
  }

  /// The data range as text: `A1:C13`, `Data!A1:C13`, `'My Data'!A1:C13`, `#REF!A1:C13`
  /// when its sheet was deleted.
  pub fn data_range_text(&self) -> String {
    let range = format!("{}:{}", self.lo, self.hi);
    match self.data_sheet.as_deref() {
      None => range,
      Some("") => format!("#REF!{range}"),
      Some(name) => format!("{}!{range}", crate::formula::quote_sheet_name(name)),
    }
  }

  /// The data cells of each series (without header and labels), in order.
  pub fn series_cells(&self) -> Vec<Vec<CellAddr>> {
    let (n_series, n_items) = self.dims();
    let (s0, i0) = (u32::from(self.labels), u32::from(self.header));
    (s0..n_series)
      .map(|s| (i0..n_items).map(|i| self.cell(s, i)).collect())
      .collect()
  }

  /// The label cells (category labels, scatter x values); empty without labels.
  pub fn label_cells(&self) -> Vec<CellAddr> {
    let (_, n_items) = self.dims();
    if !self.labels {
      return Vec::new();
    }
    (u32::from(self.header)..n_items)
      .map(|i| self.cell(0, i))
      .collect()
  }

  /// Names of the series: the header cells, or `Series 1`, `Series 2`, ...
  pub fn series_names(&self, text: impl Fn(CellAddr) -> String) -> Vec<String> {
    let (n_series, _) = self.dims();
    let s0 = u32::from(self.labels);
    (s0..n_series)
      .map(|s| {
        if self.header {
          text(self.cell(s, 0))
        } else {
          format!("Series {}", s - s0 + 1)
        }
      })
      .collect()
  }

  /// What to render for this chart with the given data, pixel size, font and colors.
  pub fn job(
    &self,
    data: ChartData,
    (px_w, px_h): (u32, u32),
    font_px: u32,
    colors: ChartColors,
  ) -> RenderJob {
    RenderJob {
      kind: self.kind,
      title: self.title.clone(),
      x_title: self.x_title.clone(),
      y_title: self.y_title.clone(),
      y2_title: self.y2_title.clone(),
      combo: self.combo.clone(),
      legend: self.legend,
      grid: self.grid,
      stacking: self.stacking,
      markers: self.markers,
      trend: self.trend,
      trend_equation: self.trend_equation,
      data_labels: self.data_labels,
      log_scale: self.log_scale,
      x_log: self.x_log,
      lines: self.lines,
      steps: self.steps,
      error_bars: self.error_bars,
      period: self.period,
      legend_pos: self.legend_pos,
      series_colors: self.series_colors.clone(),
      scale: self.scale,
      data,
      formats: NumFormats::default(),
      px_w,
      px_h,
      font_px,
      colors,
    }
  }

  /// Whether the chart covers a row.
  pub fn covers_row(&self, row: u32) -> bool {
    row >= self.anchor.row && row < self.anchor.row + self.height as u32
  }
}

/// Parse a data range as `Chart::data_range_text` writes it (also a single cell): the sheet
/// (`None` = the chart's own, empty = deleted) and the corners.
pub fn parse_data_range(text: &str) -> Option<(Option<String>, CellAddr, CellAddr)> {
  let text = text.trim();
  if let Some(rest) = text.strip_prefix("#REF!") {
    let (lo, hi) = crate::file::parse_range(&rest.to_ascii_uppercase())?;
    return Some((Some(String::new()), lo, hi));
  }
  use crate::formula::Expr;
  let (sheet, a, b) = match crate::formula::parse(text).ok()? {
    Expr::Ref { sheet, cell } => (sheet, cell.addr, cell.addr),
    Expr::Range { sheet, start, end } => (sheet, start.addr, end.addr),
    _ => return None,
  };
  let lo = CellAddr::new(a.col.min(b.col), a.row.min(b.row));
  let hi = CellAddr::new(a.col.max(b.col), a.row.max(b.row));
  Some((sheet, lo, hi))
}

/// What a cell holds, for guessing a chart's layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellKind {
  Empty,
  Number,
  /// Text, or a number shown as date/time (category labels).
  Text,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Series {
  pub name: String,
  /// One value per category; `None` for cells that are not numbers (gaps).
  pub values: Vec<Option<f64>>,
}

/// Data read from the sheet.
#[derive(Debug, Clone, PartialEq)]
pub struct ChartData {
  pub categories: Vec<String>,
  /// Numeric x values (scatter charts): the labels as numbers, or 1, 2, ...
  pub xs: Vec<Option<f64>>,
  pub series: Vec<Series>,
}

impl Hash for ChartData {
  fn hash<H: Hasher>(&self, h: &mut H) {
    self.categories.hash(h);
    let bits = |v: &Option<f64>| v.map(f64::to_bits);
    self.xs.iter().map(bits).for_each(|b| b.hash(h));
    for s in &self.series {
      s.name.hash(h);
      s.values.iter().map(bits).for_each(|b| b.hash(h));
    }
  }
}

/// Number formats a chart shows its numbers in: per series (the display format of its first
/// number cell), of the x values (scatter charts), and the separator/currency settings.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct NumFormats {
  pub series: Vec<Format>,
  pub x: Format,
  pub numbers: NumberSettings,
}

impl NumFormats {
  /// A number in a format; plain numbers (general, no decimals or grouping) are given to
  /// `plain` (compact tick or label style).
  fn show(&self, v: f64, f: &Format, plain: fn(f64) -> String) -> String {
    if Self::is_plain(f) {
      return plain(v);
    }
    display_value(&Value::Number(v), f, &self.numbers)
  }

  /// Whether a format shows numbers plainly (general, no decimals or grouping).
  fn is_plain(f: &Format) -> bool {
    matches!(f.number, None | Some(NumberKind::General))
      && f.decimals.is_none()
      && !f.thousands.unwrap_or(false)
  }

  /// Tick label of a log axis at log10 position `t` in a format.
  fn log_tick(&self, t: &f64, span: f64, f: &Format) -> String {
    if Self::is_plain(f) {
      log_tick(t, span)
    } else {
      log_tick_with(t, span, |v| self.show(v, f, sig))
    }
  }

  fn series(&self, i: usize) -> Format {
    self.series.get(i).copied().unwrap_or_default()
  }
}

/// Colors of a rendered chart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChartColors {
  /// Text, axes and legend border.
  pub fg: (u8, u8, u8),
  pub bg: (u8, u8, u8),
}

impl Default for ChartColors {
  /// matplotlib: black on white.
  fn default() -> Self {
    Self {
      fg: (0, 0, 0),
      bg: (255, 255, 255),
    }
  }
}

/// matplotlib's default color cycle (`tab10`).
pub const TAB10: [(u8, u8, u8); 10] = [
  (0x1f, 0x77, 0xb4),
  (0xff, 0x7f, 0x0e),
  (0x2c, 0xa0, 0x2c),
  (0xd6, 0x27, 0x28),
  (0x94, 0x67, 0xbd),
  (0x8c, 0x56, 0x4b),
  (0xe3, 0x77, 0xc2),
  (0x7f, 0x7f, 0x7f),
  (0xbc, 0xbd, 0x22),
  (0x17, 0xbe, 0xcf),
];

const FONT: &str = "sans-serif";
static FONT_DATA: &[u8] = include_bytes!("../assets/fonts/DejaVuSans.ttf");

/// Register the bundled font with plotters (once).
fn register_font() {
  static ONCE: std::sync::Once = std::sync::Once::new();
  ONCE.call_once(|| {
    let _ = plotters::style::register_font(FONT, FontStyle::Normal, FONT_DATA);
  });
}

/// What to render: chart settings, data, pixel size and colors. Its hash identifies the image.
#[derive(Debug, Clone, PartialEq, Hash)]
pub struct RenderJob {
  pub kind: ChartKind,
  pub title: String,
  pub x_title: String,
  pub y_title: String,
  pub y2_title: String,
  pub combo: Vec<SeriesStyle>,
  pub legend: bool,
  pub grid: Grid,
  pub stacking: Stacking,
  pub markers: bool,
  pub trend: Trend,
  pub trend_equation: bool,
  pub data_labels: bool,
  pub log_scale: bool,
  pub x_log: bool,
  pub lines: bool,
  pub steps: bool,
  pub error_bars: ErrorBars,
  pub period: u16,
  pub legend_pos: LegendPos,
  pub series_colors: Vec<Option<u8>>,
  pub scale: Scale,
  pub data: ChartData,
  /// Number formats of the data, for axes and data labels.
  pub formats: NumFormats,
  pub px_w: u32,
  pub px_h: u32,
  /// Height of a terminal cell in pixels: text is sized like the terminal's.
  pub font_px: u32,
  pub colors: ChartColors,
}

impl RenderJob {
  pub fn key(&self) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    self.hash(&mut h);
    h.finish()
  }

  /// Render to PNG bytes.
  pub fn png(&self) -> Result<Vec<u8>, String> {
    let rgb = self.rgb()?;
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, self.px_w, self.px_h);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_compression(png::Compression::Fast);
    let mut w = enc.write_header().map_err(|e| e.to_string())?;
    w.write_image_data(&rgb).map_err(|e| e.to_string())?;
    drop(w);
    Ok(out)
  }

  /// Render to RGB pixels.
  ///
  /// plotters draws background, axes, bars, areas and texts. Lines, markers and points are
  /// stroked afterwards by `stroke` (plotters turns thick lines into one polygon with
  /// whole-pixel vertices and mitred corners, so their width varies), pies are rasterized by
  /// `fill_pie`; then labels and the legend go on top in a second plotters pass.
  pub fn rgb(&self) -> Result<Vec<u8>, String> {
    register_font();
    let (w, h) = (self.px_w, self.px_h);
    let mut buf = vec![0u8; w as usize * h as usize * 3];
    let overlay = {
      let root = BitMapBackend::with_buffer(&mut buf, (w, h)).into_drawing_area();
      let overlay = draw(&root, self).map_err(|e| e.to_string())?;
      root.present().map_err(|e| e.to_string())?;
      overlay
    };
    if let Some(pie) = &overlay.pie {
      fill_pie(&mut buf, w, h, pie);
    }
    for (pts, color, alpha) in &overlay.fills {
      fill_polygon(&mut buf, w, h, pts, *color, *alpha);
    }
    for s in &overlay.strokes {
      stroke(&mut buf, w, h, s);
    }
    // Texts and the legend: own rasterizing, so every glyph sits on the baseline (plotters
    // rounds each glyph's offset towards zero, which lifts a `.` by a pixel at small sizes).
    for l in &overlay.labels {
      let pos = (l.pos.0 as f64, l.pos.1 as f64);
      draw_text(&mut buf, w, h, &l.text, l.size, pos, (l.h, l.v), l.color);
    }
    if let Some(legend) = &overlay.legend {
      draw_legend(&mut buf, w, h, legend, self);
    }
    Ok(buf)
  }
}

type DrawResult<T = ()> = Result<T, Box<dyn std::error::Error>>;
use plotters::style::text_anchor::{HPos, VPos};

/// A polyline in pixel coordinates, stroked with antialiasing and round joins. A single
/// point gives a filled disc of diameter `width` (markers, scatter points).
#[derive(Debug, Clone)]
struct Stroke {
  pts: Vec<(f64, f64)>,
  width: f64,
  color: (u8, u8, u8),
  /// Pixels outside (x0, y0, x1, y1) are not touched (the plot area).
  clip: (f64, f64, f64, f64),
  /// Opacity (bubbles are see-through).
  alpha: f64,
}

/// How a series looks in the legend.
#[derive(Debug, Clone, Copy)]
enum Sample {
  /// A line, with a marker of that diameter.
  Line(Option<f64>),
  Block,
  /// A dot of that diameter.
  Dot(f64),
  /// A dashed line (trendline).
  Dashed,
}

/// Legend content and where it goes: a corner of the plot area (x0, y0, x1, y1).
#[derive(Debug, Clone)]
struct LegendSpec {
  entries: Vec<(String, Sample, (u8, u8, u8))>,
  place: LegendPlace,
  area: (i32, i32, i32, i32),
  line_width: f64,
}

/// Where a legend is drawn: in a corner of the plot area, or outside right of / below it
/// (the plot was made smaller for it).
#[derive(Debug, Clone)]
enum LegendPlace {
  Corner(SeriesLabelPosition),
  Right,
  Bottom,
}

/// Size of a legend box with these names: entries one per row, or side by side.
fn legend_size(names: &[String], fs: f64, side_by_side: bool) -> (i32, i32) {
  let size = fs * 0.85;
  let row = (fs * 1.3).round() as i32;
  let pad = (fs * 0.4).round() as i32;
  let sample_w = (fs * 1.6).round() as i32;
  let gap = (fs * 0.4).round() as i32;
  let widths = names.iter().map(|n| text_width(n, size).ceil() as i32);
  if side_by_side {
    let w: i32 = widths.map(|t| sample_w + gap + t + pad * 2).sum();
    (w + pad, pad * 2 + row)
  } else {
    let t = widths.max().unwrap_or(0);
    (
      pad * 2 + sample_w + gap + t,
      pad * 2 + row * names.len() as i32,
    )
  }
}

/// A text placed in the second pass (pie labels).
#[derive(Clone)]
struct Label {
  text: String,
  pos: (i32, i32),
  h: HPos,
  v: VPos,
  size: f64,
  color: (u8, u8, u8),
}

/// An RGB color.
type Rgb = (u8, u8, u8);
/// A ring of a pie or doughnut: inner radius, outer radius, slices (end angle, color).
type Ring = (f64, f64, Vec<(f64, Rgb)>);
/// A see-through polygon: pixel points, color, alpha.
type Fill = (Vec<(f64, f64)>, Rgb, f64);
/// A bar or area segment (base, top); `None` = nothing to draw.
type Segment = Option<(f64, f64)>;

/// A pie or doughnut: center, start angle (radians, clockwise from 3 o'clock on screen) and
/// rings (inner radius, outer radius, slices as (end angle relative to the start, color)).
#[derive(Debug, Clone)]
struct PieSpec {
  center: (f64, f64),
  start: f64,
  rings: Vec<Ring>,
}

/// What `draw` leaves for later passes.
#[derive(Default)]
struct Overlay {
  /// See-through polygons (pixel coordinates, color, alpha), drawn before the strokes.
  fills: Vec<Fill>,
  strokes: Vec<Stroke>,
  legend: Option<LegendSpec>,
  pie: Option<PieSpec>,
  labels: Vec<Label>,
}

/// Stroke a polyline into an RGB buffer: each pixel's coverage comes from its distance to the
/// nearest segment (so the width is the same everywhere, joins and ends are round), taken as
/// the maximum over all segments and blended once.
fn stroke(buf: &mut [u8], w: u32, h: u32, s: &Stroke) {
  if s.pts.is_empty() {
    return;
  }
  let r = s.width / 2.0;
  let pad = r + 1.0;
  let (cx0, cy0, cx1, cy1) = s.clip;
  let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
  for &(x, y) in &s.pts {
    x0 = x0.min(x - pad);
    y0 = y0.min(y - pad);
    x1 = x1.max(x + pad);
    y1 = y1.max(y + pad);
  }
  let bx0 = x0.max(cx0).max(0.0).floor() as i64;
  let by0 = y0.max(cy0).max(0.0).floor() as i64;
  let bx1 = (x1.min(cx1).min(w as f64).ceil() as i64).min(w as i64);
  let by1 = (y1.min(cy1).min(h as f64).ceil() as i64).min(h as i64);
  if bx1 <= bx0 || by1 <= by0 {
    return;
  }
  let bw = (bx1 - bx0) as usize;
  let mut cov = vec![0f32; bw * (by1 - by0) as usize];
  let segs: Vec<((f64, f64), (f64, f64))> = if s.pts.len() == 1 {
    vec![(s.pts[0], s.pts[0])]
  } else {
    s.pts.windows(2).map(|p| (p[0], p[1])).collect()
  };
  for (a, b) in segs {
    let sx0 = ((a.0.min(b.0) - pad).floor() as i64).max(bx0);
    let sx1 = ((a.0.max(b.0) + pad).ceil() as i64).min(bx1);
    let sy0 = ((a.1.min(b.1) - pad).floor() as i64).max(by0);
    let sy1 = ((a.1.max(b.1) + pad).ceil() as i64).min(by1);
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len2 = dx * dx + dy * dy;
    for py in sy0..sy1 {
      for px in sx0..sx1 {
        let (qx, qy) = (px as f64 + 0.5, py as f64 + 0.5);
        let t = if len2 > 0.0 {
          (((qx - a.0) * dx + (qy - a.1) * dy) / len2).clamp(0.0, 1.0)
        } else {
          0.0
        };
        let (ex, ey) = (qx - (a.0 + t * dx), qy - (a.1 + t * dy));
        let d = (ex * ex + ey * ey).sqrt();
        let c = (r + 0.5 - d).clamp(0.0, 1.0) as f32;
        let i = (py - by0) as usize * bw + (px - bx0) as usize;
        if c > cov[i] {
          cov[i] = c;
        }
      }
    }
  }
  for (i, &c) in cov.iter().enumerate() {
    if c <= 0.0 {
      continue;
    }
    let (px, py) = (bx0 as usize + i % bw, by0 as usize + i / bw);
    let o = (py * w as usize + px) * 3;
    let c = c * s.alpha as f32;
    for (k, v) in [s.color.0, s.color.1, s.color.2].into_iter().enumerate() {
      let old = buf[o + k] as f32;
      buf[o + k] = (old + (v as f32 - old) * c).round() as u8;
    }
  }
}

/// Dash and gap lengths for a line width (like matplotlib's dashed style).
fn dash_lengths(width: f64) -> (f64, f64) {
  (width * 3.7, width * 1.6)
}

/// Split a polyline into dashes of length `on` with gaps `off`, measured along the line.
fn dashes(pts: &[(f64, f64)], on: f64, off: f64) -> Vec<Vec<(f64, f64)>> {
  let mut out: Vec<Vec<(f64, f64)>> = Vec::new();
  let mut cur: Vec<(f64, f64)> = Vec::new();
  // Position within the current dash/gap period, and whether we are in a dash.
  let mut left = on;
  let mut drawing = true;
  for w in pts.windows(2) {
    let (mut a, b) = (w[0], w[1]);
    let mut len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
    if drawing && cur.is_empty() {
      cur.push(a);
    }
    while len > left {
      let t = left / len;
      let p = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
      if drawing {
        cur.push(p);
        out.push(std::mem::take(&mut cur));
      } else {
        cur.push(p);
      }
      len -= left;
      a = p;
      drawing = !drawing;
      left = if drawing { on } else { off };
    }
    left -= len;
    if drawing {
      cur.push(b);
    } else {
      cur.clear();
    }
  }
  if drawing && cur.len() > 1 {
    out.push(cur);
  }
  out
}

/// Fill a pie with antialiased edges (4 x 4 samples per pixel).
fn fill_pie(buf: &mut [u8], w: u32, h: u32, p: &PieSpec) {
  const S: usize = 4;
  let (cx, cy) = p.center;
  let r = p.rings.iter().map(|ring| ring.1).fold(0.0, f64::max);
  let x0 = ((cx - r - 1.0).floor().max(0.0)) as usize;
  let y0 = ((cy - r - 1.0).floor().max(0.0)) as usize;
  let x1 = ((cx + r + 1.0).ceil() as usize).min(w as usize);
  let y1 = ((cy + r + 1.0).ceil() as usize).min(h as usize);
  let tau = std::f64::consts::TAU;
  for py in y0..y1 {
    for px in x0..x1 {
      let mut acc = [0f64; 3];
      let mut hits = 0;
      for sy in 0..S {
        for sx in 0..S {
          let dx = px as f64 + (sx as f64 + 0.5) / S as f64 - cx;
          let dy = py as f64 + (sy as f64 + 0.5) / S as f64 - cy;
          let d = (dx * dx + dy * dy).sqrt();
          let Some((_, _, slices)) = p.rings.iter().find(|(r0, r1, _)| d >= *r0 && d <= *r1) else {
            continue;
          };
          let t = (dy.atan2(dx) - p.start).rem_euclid(tau);
          let c = slices
            .iter()
            .find(|(end, _)| t < *end)
            .or(slices.last())
            .map_or((0, 0, 0), |(_, c)| *c);
          acc[0] += c.0 as f64;
          acc[1] += c.1 as f64;
          acc[2] += c.2 as f64;
          hits += 1;
        }
      }
      if hits == 0 {
        continue;
      }
      let n = (S * S) as f64;
      let cov = hits as f64 / n;
      let o = (py * w as usize + px) * 3;
      for k in 0..3 {
        let old = buf[o + k] as f64;
        buf[o + k] = (old * (1.0 - cov) + acc[k] / n).round() as u8;
      }
    }
  }
}

/// The bundled font for own text rasterizing.
fn font() -> &'static ab_glyph::FontRef<'static> {
  static FONT_REF: std::sync::OnceLock<ab_glyph::FontRef<'static>> = std::sync::OnceLock::new();
  FONT_REF.get_or_init(|| ab_glyph::FontRef::try_from_slice(FONT_DATA).expect("bundled font"))
}

/// Width of a text in pixels (advances and kerning).
fn text_width(text: &str, size: f64) -> f64 {
  use ab_glyph::{Font, ScaleFont};
  let sf = font().as_scaled(size as f32);
  let mut w = 0.0;
  let mut prev = None;
  for c in text.chars() {
    let id = sf.glyph_id(c);
    if let Some(p) = prev {
      w += sf.kern(p, id);
    }
    w += sf.h_advance(id);
    prev = Some(id);
  }
  w as f64
}

/// Draw a text anchored at `pos` (horizontal: left/center/right; vertical: top of the line,
/// middle of the digits, bottom of the line), each glyph placed on the common baseline.
#[allow(clippy::too_many_arguments)]
fn draw_text(
  buf: &mut [u8],
  w: u32,
  h: u32,
  text: &str,
  size: f64,
  (x, y): (f64, f64),
  (hpos, vpos): (HPos, VPos),
  color: (u8, u8, u8),
) {
  use ab_glyph::{Font, ScaleFont};
  let f = font();
  let sf = f.as_scaled(size as f32);
  let width = text_width(text, size);
  let left = match hpos {
    HPos::Left => x,
    HPos::Center => x - width / 2.0,
    HPos::Right => x - width,
  };
  let (ascent, descent) = (sf.ascent() as f64, sf.descent() as f64);
  let baseline = match vpos {
    VPos::Top => y + ascent,
    // Digits are centered: their height is about 0.73 of the size.
    VPos::Center => y + size * 0.365,
    VPos::Bottom => y + descent,
  };
  let mut pen = left as f32;
  let mut prev = None;
  for c in text.chars() {
    let id = sf.glyph_id(c);
    if let Some(p) = prev {
      pen += sf.kern(p, id);
    }
    let glyph = id.with_scale_and_position(sf.scale(), ab_glyph::point(pen, baseline as f32));
    if let Some(outline) = f.outline_glyph(glyph) {
      let b = outline.px_bounds();
      outline.draw(|gx, gy, cov| {
        let (px, py) = (b.min.x as i64 + gx as i64, b.min.y as i64 + gy as i64);
        if px < 0 || py < 0 || px >= w as i64 || py >= h as i64 {
          return;
        }
        let o = (py as usize * w as usize + px as usize) * 3;
        for (k, v) in [color.0, color.1, color.2].into_iter().enumerate() {
          let old = buf[o + k] as f32;
          buf[o + k] = (old + (v as f32 - old) * cov.min(1.0)).round() as u8;
        }
      });
    }
    pen += sf.h_advance(id);
    prev = Some(id);
  }
}

/// Fill a rectangle (pixels x0..x1, y0..y1), blending `color` with `alpha`.
fn fill_rect(
  buf: &mut [u8],
  w: u32,
  h: u32,
  r: (i32, i32, i32, i32),
  color: (u8, u8, u8),
  alpha: f64,
) {
  let (x0, y0) = (r.0.max(0) as usize, r.1.max(0) as usize);
  let (x1, y1) = (
    r.2.min(w as i32).max(0) as usize,
    r.3.min(h as i32).max(0) as usize,
  );
  for py in y0..y1 {
    for px in x0..x1 {
      let o = (py * w as usize + px) * 3;
      for (k, v) in [color.0, color.1, color.2].into_iter().enumerate() {
        let old = buf[o + k] as f64;
        buf[o + k] = (old + (v as f64 - old) * alpha).round() as u8;
      }
    }
  }
}

/// Fill a polygon (pixel coordinates, even-odd rule, sampled at pixel centers), blending
/// `color` with `alpha`.
fn fill_polygon(
  buf: &mut [u8],
  w: u32,
  h: u32,
  pts: &[(f64, f64)],
  color: (u8, u8, u8),
  alpha: f64,
) {
  if pts.len() < 3 {
    return;
  }
  let (ymin, ymax) = pts
    .iter()
    .fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p.1), b.max(p.1)));
  let y0 = ymin.floor().max(0.0) as i64;
  let y1 = (ymax.ceil() as i64).min(h as i64);
  for py in y0..y1 {
    let y = py as f64 + 0.5;
    let mut xs: Vec<f64> = Vec::new();
    for k in 0..pts.len() {
      let (a, b) = (pts[k], pts[(k + 1) % pts.len()]);
      if (a.1 <= y) != (b.1 <= y) {
        xs.push(a.0 + (y - a.1) / (b.1 - a.1) * (b.0 - a.0));
      }
    }
    xs.sort_by(f64::total_cmp);
    for span in xs.chunks(2) {
      if let [xa, xb] = span {
        let x0 = (xa - 0.5).ceil().max(0.0) as i32;
        let x1 = ((xb - 0.5).floor() as i32 + 1).min(w as i32);
        fill_rect(buf, w, h, (x0, py as i32, x1, py as i32 + 1), color, alpha);
      }
    }
  }
}

/// Draw the legend: box, samples and names.
fn draw_legend(buf: &mut [u8], w: u32, h: u32, lg: &LegendSpec, job: &RenderJob) {
  let (fg, bg) = (job.colors.fg, job.colors.bg);
  let fs = job.font_px.max(8) as f64;
  let size = fs * 0.85;
  let row = (fs * 1.3).round() as i32;
  let pad = (fs * 0.4).round() as i32;
  let sample_w = (fs * 1.6).round() as i32;
  let gap = (fs * 0.4).round() as i32;
  let names: Vec<String> = lg.entries.iter().map(|e| e.0.clone()).collect();
  let side_by_side = matches!(lg.place, LegendPlace::Bottom);
  let (bw, bh) = legend_size(&names, fs, side_by_side);
  let margin = (fs * 0.5).round() as i32;
  let (ax0, ay0, ax1, ay1) = lg.area;
  let (x0, y0) = match &lg.place {
    LegendPlace::Corner(c) => {
      let (right, upper) = match c {
        SeriesLabelPosition::UpperLeft => (false, true),
        SeriesLabelPosition::LowerRight => (true, false),
        SeriesLabelPosition::LowerLeft => (false, false),
        _ => (true, true),
      };
      (
        if right {
          ax1 - margin - bw
        } else {
          ax0 + margin
        },
        if upper {
          ay0 + margin
        } else {
          ay1 - margin - bh
        },
      )
    }
    // Outside: at the image's right edge, centered on the plot; below, centered.
    LegendPlace::Right => (w as i32 - margin - bw, (ay0 + ay1 - bh) / 2),
    LegendPlace::Bottom => ((ax0 + ax1 - bw) / 2, h as i32 - margin - bh),
  };
  // Box: slightly see-through background, faint 1 px border.
  fill_rect(buf, w, h, (x0, y0, x0 + bw, y0 + bh), bg, 0.85);
  for r in [
    (x0, y0, x0 + bw, y0 + 1),
    (x0, y0 + bh - 1, x0 + bw, y0 + bh),
    (x0, y0, x0 + 1, y0 + bh),
    (x0 + bw - 1, y0, x0 + bw, y0 + bh),
  ] {
    fill_rect(buf, w, h, r, fg, 0.3);
  }
  // Entry positions: rows, or side by side.
  let mut next_x = x0 + pad;
  let starts: Vec<(i32, i32)> = names
    .iter()
    .enumerate()
    .map(|(i, n)| {
      if side_by_side {
        let at = (next_x, y0 + pad + row / 2);
        next_x += sample_w + gap + text_width(n, size).ceil() as i32 + pad * 2;
        at
      } else {
        (x0 + pad, y0 + pad + row * i as i32 + row / 2)
      }
    })
    .collect();
  let no_clip = (0.0, 0.0, f64::MAX, f64::MAX);
  for (i, (name, sample, color)) in lg.entries.iter().enumerate() {
    let (sx, cy) = starts[i];
    let mid = ((sx + sample_w / 2) as f64, cy as f64);
    let line = [(sx as f64, cy as f64), ((sx + sample_w) as f64, cy as f64)];
    let mut strokes = Vec::new();
    match *sample {
      Sample::Line(marker) => {
        strokes.push(Stroke {
          pts: line.to_vec(),
          width: lg.line_width,
          color: *color,
          clip: no_clip,
          alpha: 1.0,
        });
        if let Some(d) = marker {
          strokes.push(Stroke {
            pts: vec![mid],
            width: d,
            color: *color,
            clip: no_clip,
            alpha: 1.0,
          });
        }
      }
      Sample::Block => {
        let half = (fs * 0.35).round() as i32;
        let r = (
          sx + sample_w / 4,
          cy - half,
          sx + sample_w * 3 / 4,
          cy + half,
        );
        fill_rect(buf, w, h, r, *color, 1.0);
      }
      Sample::Dot(d) => strokes.push(Stroke {
        pts: vec![mid],
        width: d,
        color: *color,
        clip: no_clip,
        alpha: 1.0,
      }),
      Sample::Dashed => {
        let (on, off) = dash_lengths(lg.line_width);
        for pts in dashes(&line, on, off) {
          strokes.push(Stroke {
            pts,
            width: lg.line_width,
            color: *color,
            clip: no_clip,
            alpha: 1.0,
          });
        }
      }
    }
    for s in &strokes {
      stroke(buf, w, h, s);
    }
    let at = ((sx + sample_w + gap) as f64, cy as f64);
    draw_text(buf, w, h, name, size, at, (HPos::Left, VPos::Center), fg);
  }
}

/// Pixel rectangle of a chart's plot area.
fn plot_rect<DB: DrawingBackend, X: Ranged<ValueType = f64>, Y: Ranged<ValueType = f64>>(
  chart: &ChartContext<'_, DB, Cartesian2d<X, Y>>,
) -> (i32, i32, i32, i32) {
  let (xr, yr) = chart.plotting_area().get_pixel_range();
  (xr.start, yr.start, xr.end, yr.end)
}

fn rgb(c: (u8, u8, u8)) -> RGBColor {
  RGBColor(c.0, c.1, c.2)
}

/// (base, top) of each series' value per category. Without stacking the base is 0.
/// Stacked bars put positive values on top of each other upwards from 0 and negative ones
/// downwards; stacked areas add up like matplotlib's `stackplot` (gaps count as 0). Percent
/// stacking first divides by the category's total of absolute values.
fn segments(d: &ChartData, kind: ChartKind, stacking: Stacking) -> Vec<Vec<Option<(f64, f64)>>> {
  let n = d.categories.len();
  let value = |s: &Series, i: usize| s.values.get(i).copied().flatten();
  if stacking == Stacking::None || !kind.stacks() {
    return d
      .series
      .iter()
      .map(|s| (0..n).map(|i| value(s, i).map(|v| (0.0, v))).collect())
      .collect();
  }
  let totals: Vec<f64> = (0..n)
    .map(|i| {
      d.series
        .iter()
        .filter_map(|s| value(s, i))
        .map(f64::abs)
        .sum()
    })
    .collect();
  let scaled = |i: usize, v: f64| match stacking {
    Stacking::Percent if totals[i] > 0.0 => v / totals[i] * 100.0,
    Stacking::Percent => 0.0,
    _ => v,
  };
  let mut pos = vec![0.0; n];
  let mut neg = vec![0.0; n];
  d.series
    .iter()
    .map(|s| {
      (0..n)
        .map(|i| {
          if kind == ChartKind::Area {
            let v = scaled(i, value(s, i).unwrap_or(0.0));
            let base = pos[i];
            pos[i] += v;
            return Some((base, pos[i]));
          }
          let v = scaled(i, value(s, i)?);
          let acc = if v >= 0.0 { &mut pos[i] } else { &mut neg[i] };
          let base = *acc;
          *acc += v;
          Some((base, *acc))
        })
        .collect()
    })
    .collect()
}

/// "No numbers to chart" in the middle.
fn no_data<DB: DrawingBackend>(
  root: &DrawingArea<DB, plotters::coord::Shift>,
  job: &RenderJob,
) -> DrawResult<Overlay>
where
  DB::ErrorType: 'static,
{
  let fs = job.font_px.max(8) as f64;
  let style =
    (FONT, fs)
      .into_font()
      .color(&rgb(job.colors.fg))
      .pos(plotters::style::text_anchor::Pos::new(
        HPos::Center,
        VPos::Center,
      ));
  let (w, h) = root.dim_in_pixel();
  root.draw(&Text::new(
    "No numbers to chart",
    (w as i32 / 2, h as i32 / 2),
    style,
  ))?;
  Ok(Overlay::default())
}

fn draw<DB: DrawingBackend>(
  root: &DrawingArea<DB, plotters::coord::Shift>,
  job: &RenderJob,
) -> DrawResult<Overlay>
where
  DB::ErrorType: 'static,
{
  let fg = rgb(job.colors.fg);
  let bg = rgb(job.colors.bg);
  root.fill(&bg)?;
  match job.kind {
    ChartKind::Pie | ChartKind::Doughnut => return draw_pie(root, job),
    ChartKind::Radar => return draw_radar(root, job),
    _ => {}
  }
  let fs = job.font_px.max(8) as f64;
  let font = |scale: f64| (FONT, fs * scale).into_font().color(&fg);
  let line_w = (fs / 10.0).round().max(1.0) as u32;
  // Data lines: about matplotlib's 1.5 pt; markers and points about 4 times that.
  let data_w = (fs / 8.0).max(1.5);
  let marker_d = (data_w * 3.2).max(5.0);
  let dot_d = (fs / 2.0).max(4.0);

  let kind = job.kind;
  // Bubble: series come in pairs (values, sizes); box plot: one box per series, named on
  // the category axis; waterfall: the first series only.
  let shaped;
  let (d, sizes): (&ChartData, Vec<Vec<Option<f64>>>) = match kind {
    ChartKind::Bubble => {
      let d0 = &job.data;
      shaped = ChartData {
        categories: d0.categories.clone(),
        xs: d0.xs.clone(),
        series: d0.series.iter().step_by(2).cloned().collect(),
      };
      let sizes = d0
        .series
        .iter()
        .skip(1)
        .step_by(2)
        .map(|s| s.values.clone())
        .collect();
      (&shaped, sizes)
    }
    ChartKind::BoxPlot => {
      shaped = ChartData {
        categories: job.data.series.iter().map(|s| s.name.clone()).collect(),
        xs: Vec::new(),
        series: job.data.series.clone(),
      };
      (&shaped, Vec::new())
    }
    ChartKind::Waterfall => {
      shaped = ChartData {
        series: job.data.series.iter().take(1).cloned().collect(),
        ..job.data.clone()
      };
      (&shaped, Vec::new())
    }
    _ => (&job.data, Vec::new()),
  };
  // Index of a series in the original data (for its number format).
  let orig = |si: usize| {
    if kind == ChartKind::Bubble {
      2 * si
    } else {
      si
    }
  };
  let n = d.categories.len();
  let ns = d.series.len();
  // Log axes: values are drawn as log10 (values <= 0 cannot be shown and are left out).
  let log = job.log_scale;
  let x_log = job.x_log && kind.numeric_x();
  let lv = move |v: f64| -> Option<f64> {
    if !log {
      Some(v)
    } else {
      (v > 0.0).then(|| v.log10())
    }
  };
  let lx = move |x: f64| -> Option<f64> {
    if !x_log {
      Some(x)
    } else {
      (x > 0.0).then(|| x.log10())
    }
  };
  let ix = move |t: f64| if x_log { 10f64.powf(t) } else { t };
  let hist = if kind == ChartKind::Histogram {
    histogram(&d.series, job.scale.bin_width)
  } else {
    None
  };
  // Each series' own type and axis: combo series are columns or lines, left or right.
  let combo = kind == ChartKind::Combo;
  let styles: Vec<SeriesStyle> = (0..ns)
    .map(|i| SeriesStyle::of(&job.combo, i, ns))
    .collect();
  let kinds: Vec<ChartKind> = (0..ns)
    .map(|i| match (combo, styles[i].line) {
      (false, _) => kind,
      (true, true) => ChartKind::Line,
      (true, false) => ChartKind::Column,
    })
    .collect();
  let mut right: Vec<bool> = (0..ns).map(|i| combo && styles[i].right).collect();
  // (base, top) per series and category (histograms: per bin) in real values, and in axis
  // units; a base a log axis cannot show (0) is -inf there, meaning the axis bottom.
  let (wf_segs, wf_kinds) = waterfall(d);
  let raw_segs: Vec<Vec<Option<(f64, f64)>>> = match &hist {
    Some(h) => h
      .counts
      .iter()
      .map(|c| c.iter().map(|&k| Some((0.0, k))).collect())
      .collect(),
    None if kind == ChartKind::Waterfall => vec![wf_segs],
    None => segments(d, kind, job.stacking),
  };
  let segs: Vec<Vec<Option<(f64, f64)>>> = raw_segs
    .iter()
    .map(|s| {
      s.iter()
        .map(|seg| {
          let (b, t) = (*seg)?;
          Some((lv(b).unwrap_or(f64::NEG_INFINITY), lv(t)?))
        })
        .collect()
    })
    .collect();
  let values: Vec<Vec<Option<f64>>> = d
    .series
    .iter()
    .map(|s| s.values.iter().map(|v| v.and_then(lv)).collect())
    .collect();
  let xs: Vec<Option<f64>> = d.xs.iter().map(|x| x.and_then(lx)).collect();
  let stacked = kind.stacks() && job.stacking != Stacking::None;
  let percent = kind.stacks() && job.stacking == Stacking::Percent;
  let filled_kind = |k: ChartKind| {
    matches!(
      k,
      ChartKind::Column
        | ChartKind::Bar
        | ChartKind::Area
        | ChartKind::Histogram
        | ChartKind::Waterfall
    )
  };
  // Values of the series on one axis, and whether any of them is filled (starts at 0).
  let axis_values = |on_right: bool, right: &[bool]| {
    let mut vals = Vec::new();
    let mut filled = false;
    for si in (0..ns).filter(|&si| right[si] == on_right) {
      if filled_kind(kinds[si]) {
        filled = true;
        vals.extend(
          segs[si]
            .iter()
            .flatten()
            .flat_map(|&(b, t)| [b, t])
            .filter(|v| v.is_finite()),
        );
      } else {
        vals.extend(values[si].iter().flatten());
      }
      // Error bars belong in the automatic scale (not on stacked bars).
      let with_errors = matches!(
        kinds[si],
        ChartKind::Line
          | ChartKind::Scatter
          | ChartKind::Bubble
          | ChartKind::Column
          | ChartKind::Bar
      ) && !(kind.stacks() && job.stacking != Stacking::None);
      if with_errors {
        let s = &d.series[si];
        for (v, e) in s
          .values
          .iter()
          .zip(job.error_bars.sizes(job.scale.error_amount, &s.values))
        {
          if let (Some(v), Some(e)) = (v, e) {
            vals.extend([v - e, v + e].into_iter().filter_map(lv));
          }
        }
      }
    }
    // A log axis does not start at 0.
    (vals, filled && !log)
  };
  let (mut lvals, mut lfilled) = axis_values(false, &right);
  let (mut rvals, mut rfilled) = axis_values(true, &right);
  if lvals.is_empty() {
    // Everything on the right: one axis is enough.
    right = vec![false; ns];
    (lvals, lfilled) = (std::mem::take(&mut rvals), rfilled);
    rfilled = false;
  }
  let has_right = right.iter().any(|r| *r);
  if (n == 0 && hist.is_none()) || lvals.is_empty() {
    return no_data(root, job);
  }
  let bound = |v: Option<f64>| v.and_then(lv);
  let (vlo, vhi) = bounded(
    auto_range(&lvals, lfilled, percent && !log),
    bound(job.scale.value_min),
    bound(job.scale.value_max),
  );
  // Data labels above (below negative) values need room inside the frame; stacked bars
  // carry them inside, manual bounds stay as set.
  let (vlo, vhi) = if job.data_labels && !(kind.stacks() && job.stacking != Stacking::None) {
    let room = (vhi - vlo) * 0.08;
    (
      if job.scale.value_min.is_none() && vlo < 0.0 && !log {
        vlo - room
      } else {
        vlo
      },
      if job.scale.value_max.is_none() {
        vhi + room
      } else {
        vhi
      },
    )
  } else {
    (vlo, vhi)
  };
  let (v2lo, v2hi) = if has_right {
    bounded(
      auto_range(&rvals, rfilled, false),
      bound(job.scale.value2_min),
      bound(job.scale.value2_max),
    )
  } else {
    (vlo, vhi)
  };
  // Bubbles need room around their centers.
  let (vlo, vhi) = if kind == ChartKind::Bubble {
    let room = (vhi - vlo) * 0.06;
    (
      if job.scale.value_min.is_none() {
        vlo - room
      } else {
        vlo
      },
      if job.scale.value_max.is_none() {
        vhi + room
      } else {
        vhi
      },
    )
  } else {
    (vlo, vhi)
  };
  // Right-axis values are drawn in left-axis units.
  let to_left = move |v: f64| vlo + (v - v2lo) / (v2hi - v2lo) * (vhi - vlo);

  // Number formats: the value axis shows its first series' format, the right axis that of
  // its first series, the x axis that of the x values (histograms: of the values).
  let nf = &job.formats;
  let axis_format = |on_right: bool| {
    if kind == ChartKind::Histogram {
      return Format::default();
    }
    (0..ns)
      .find(|&i| right[i] == on_right)
      .map(|i| nf.series(orig(i)))
      .unwrap_or_default()
  };
  let (left_fmt, right_fmt) = (axis_format(false), axis_format(true));
  let x_fmt = match kind {
    ChartKind::Scatter | ChartKind::Bubble => nf.x,
    ChartKind::Histogram => nf.series(0),
    _ => Format::default(),
  };
  let plain_tick = |v: f64| tick(&v);
  let horizontal = kind == ChartKind::Bar;
  // Equations are shown in the legend, so they bring it along; a box plot names its series
  // on the axis already.
  let equations = kind == ChartKind::Scatter && job.trend != Trend::None && job.trend_equation;
  let show_legend = (job.legend || equations) && kind != ChartKind::BoxPlot;
  let mut builder = ChartBuilder::on(root);
  builder.margin((fs * 0.8) as i32);
  // A legend outside the plot makes it smaller: measure it first.
  if show_legend && matches!(job.legend_pos, LegendPos::Right | LegendPos::Bottom) {
    let mut names: Vec<String> = Vec::new();
    if kind == ChartKind::Waterfall {
      names.extend(["Increase", "Decrease", "Total"].map(String::from));
    } else {
      for (si, s) in d.series.iter().enumerate() {
        names.push(if right[si] {
          format!("{} (right)", s.name)
        } else {
          s.name.clone()
        });
        if kind == ChartKind::Scatter && job.trend != Trend::None {
          let pts: Vec<(f64, f64)> = d
            .xs
            .iter()
            .zip(&s.values)
            .filter_map(|(x, v)| Some(((*x)?, (*v)?)))
            .collect();
          names.push(trend_label(
            job,
            &s.name,
            Fit::new(job.trend, &pts).as_ref(),
          ));
        }
      }
    }
    let bottom = job.legend_pos == LegendPos::Bottom;
    let (bw, bh) = legend_size(&names, fs, bottom);
    let room = fs * 1.3;
    if bottom {
      builder.margin_bottom((fs * 0.8 + bh as f64 + room) as i32);
    } else {
      builder.margin_right((fs * 0.8 + bw as f64 + room) as i32);
    }
  }
  if !job.title.is_empty() {
    builder.caption(&job.title, font(1.15));
  }
  let title_room = |t: &str| if t.is_empty() { 0.0 } else { fs * 1.5 };
  let label_area_x = (fs * 1.8 + title_room(&job.x_title)) as u32;
  // Room for the longest value or category label on the vertical axis.
  let longest_cat = d
    .categories
    .iter()
    .map(|c| c.chars().count())
    .max()
    .unwrap_or(1);
  // Integer digits, sign and (for small spans) decimals of the value ticks.
  let int_digits = |v: f64| format!("{}", v.abs().floor() as i64).len();
  let chars = |lo: f64, hi: f64, f: &Format| {
    let shown = |v: f64| nf.show(v, f, plain_tick).chars().count();
    if log {
      return [lo.floor(), hi.ceil()]
        .map(|k| shown(10f64.powf(k)))
        .into_iter()
        .max()
        .unwrap_or(4)
        + 1;
    }
    let general = nf.show(1.5, f, plain_tick) == "1.5";
    if !general && !percent {
      return [lo, hi, (lo + hi) / 2.0]
        .map(shown)
        .into_iter()
        .max()
        .unwrap_or(4)
        + 1;
    }
    int_digits(lo).max(int_digits(hi))
      + usize::from(lo < 0.0)
      + if hi - lo < 10.0 { 2 } else { 0 }
      + usize::from(percent)
      + 1
  };
  let value_chars = chars(vlo, vhi, &left_fmt);
  let y_chars = if horizontal {
    longest_cat.min(20)
  } else {
    value_chars
  };
  let label_area_y = (fs * 0.62 * y_chars as f64 + fs * 0.8 + title_room(&job.y_title)) as u32;
  builder
    .x_label_area_size(label_area_x)
    .y_label_area_size(label_area_y);
  if has_right {
    let w = fs * 0.62 * chars(v2lo, v2hi, &right_fmt) as f64 + fs * 0.8 + title_room(&job.y2_title);
    builder.right_y_label_area_size(w as u32);
  }

  // Category axis: categories at 0..n-1 (top to bottom for horizontal bars); scatter
  // charts and histograms have numbers there.
  let cat_pos = |i: usize| {
    if horizontal {
      (n - 1 - i) as f64
    } else {
      i as f64
    }
  };
  let numeric_x = kind.numeric_x() || kind == ChartKind::Histogram;
  let (clo, chi) = match (kind, &hist) {
    (ChartKind::Histogram, Some(h)) => (h.start, h.start + h.w * h.bins() as f64),
    (ChartKind::Scatter | ChartKind::Bubble, _) => {
      let (a, b) = xs
        .iter()
        .flatten()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), x| {
          (a.min(*x), b.max(*x))
        });
      // Bubbles need more room than points.
      let m = if kind == ChartKind::Bubble { 0.1 } else { 0.05 };
      let auto = if a.is_finite() {
        let p = if b > a { (b - a) * m } else { 1.0 };
        (a - p, b + p)
      } else {
        (0.0, 1.0)
      };
      bounded(
        auto,
        job.scale.x_min.and_then(lx),
        job.scale.x_max.and_then(lx),
      )
    }
    // Lines span the categories with matplotlib's margins (also a combo of lines only).
    (ChartKind::Line | ChartKind::Combo, _) if !kinds.contains(&ChartKind::Column) => {
      let m = ((n as f64 - 1.0) * 0.05).max(0.5);
      (-m, n as f64 - 1.0 + m)
    }
    // Areas fill from the first to the last category.
    (ChartKind::Area, _) if n > 1 => (0.0, n as f64 - 1.0),
    _ => (-0.5, n as f64 - 0.5),
  };
  // The secondary coordinates only label the right axis (series are drawn in left-axis
  // units); without a right axis they are not drawn.
  let mut chart = if horizontal {
    builder
      .build_cartesian_2d(vlo..vhi, clo..chi)?
      .set_secondary_coord(vlo..vhi, clo..chi)
  } else {
    builder
      .build_cartesian_2d(clo..chi, vlo..vhi)?
      .set_secondary_coord(clo..chi, v2lo..v2hi)
  };
  let cat_label = |c: &f64| -> String {
    let i = c.round();
    if (c - i).abs() > 1e-6 || i < 0.0 || i as usize >= n {
      return String::new();
    }
    let i = i as usize;
    d.categories[if horizontal { n - 1 - i } else { i }].clone()
  };
  let value_label = |v: &f64| {
    if log {
      nf.log_tick(v, vhi - vlo, &left_fmt)
    } else if percent {
      format!("{}%", tick(v))
    } else {
      nf.show(*v, &left_fmt, plain_tick)
    }
  };
  let value2_label = |v: &f64| {
    if log {
      nf.log_tick(v, v2hi - v2lo, &right_fmt)
    } else {
      nf.show(*v, &right_fmt, plain_tick)
    }
  };
  let x_label = |v: &f64| {
    if x_log {
      nf.log_tick(v, chi - clo, &x_fmt)
    } else {
      nf.show(*v, &x_fmt, plain_tick)
    }
  };
  let axis = ShapeStyle::from(&fg).stroke_width(line_w);
  // As many horizontal-axis labels as fit side by side (plot ~75% of the width, a gap of
  // one font size between labels).
  let fit = |label_w: f64| ((job.px_w as f64 * 0.75) / (label_w + fs)).floor().max(2.0) as usize;
  let label_px = |t: &str| text_width(t, fs * 0.9);
  let x_label_count = if numeric_x {
    let widest = [clo, chi, (clo + chi) / 2.0]
      .iter()
      .map(|v| label_px(&x_label(v)))
      .fold(0.0, f64::max);
    fit(widest).min(8)
  } else {
    0
  };
  let widest_cat = d.categories.iter().map(|c| label_px(c)).fold(0.0, f64::max);
  let max_labels = if horizontal {
    n.clamp(1, 12)
  } else {
    n.clamp(1, 12).min(fit(widest_cat))
  };
  let value_x_count = {
    let widest = [vlo, vhi]
      .iter()
      .map(|v| label_px(&value_label(v)))
      .fold(0.0, f64::max);
    fit(widest).min(6)
  };
  {
    let mut mesh = chart.configure_mesh();
    // Gridlines: faint lines in the text color at the major ticks, under the data; the
    // value axis is x for horizontal bars.
    let grid_style = ShapeStyle::from(&fg.mix(0.18)).stroke_width(1);
    let (value_grid, other_grid) = match job.grid {
      Grid::None => (false, false),
      Grid::Value => (true, false),
      Grid::Both => (true, true),
    };
    let (x_grid, y_grid) = if horizontal {
      (value_grid, other_grid)
    } else {
      (other_grid, value_grid)
    };
    mesh
      .bold_line_style(grid_style)
      .light_line_style(TRANSPARENT);
    if !x_grid {
      mesh.disable_x_mesh();
    }
    if !y_grid {
      mesh.disable_y_mesh();
    }
    mesh
      .axis_style(axis)
      .label_style(font(0.9))
      .axis_desc_style(font(0.95));
    if !job.x_title.is_empty() {
      mesh.x_desc(&job.x_title);
    }
    if !job.y_title.is_empty() {
      mesh.y_desc(&job.y_title);
    }
    if horizontal {
      mesh
        .x_labels(value_x_count)
        .x_label_formatter(&value_label)
        .y_labels(max_labels)
        .y_label_formatter(&cat_label);
    } else {
      mesh.y_labels(6).y_label_formatter(&value_label);
      if numeric_x {
        mesh.x_labels(x_label_count).x_label_formatter(&x_label);
      } else {
        mesh.x_labels(max_labels).x_label_formatter(&cat_label);
      }
    }
    mesh.draw()?;
  }
  if has_right {
    let mut sec = chart.configure_secondary_axes();
    sec
      .axis_style(axis)
      .label_style(font(0.9))
      .axis_desc_style(font(0.95))
      .y_labels(6)
      .y_label_formatter(&value2_label);
    if !job.y2_title.is_empty() {
      sec.y_desc(&job.y2_title);
    }
    sec.draw()?;
  }

  // (category, value) -> plotters coordinate and -> pixel (floating point, plotters' mapping
  // without rounding).
  let coord = move |c: f64, v: f64| if horizontal { (v, c) } else { (c, v) };
  let ((xlo, xhi), (ylo, yhi)) = if horizontal {
    ((vlo, vhi), (clo, chi))
  } else {
    ((clo, chi), (vlo, vhi))
  };
  let (p0, p1) = (
    chart.backend_coord(&(xlo, ylo)),
    chart.backend_coord(&(xhi, yhi)),
  );
  let to_px = move |c: f64, v: f64| {
    let (x, y) = coord(c, v);
    (
      p0.0 as f64 + (x - xlo) / (xhi - xlo) * (p1.0 - p0.0) as f64,
      p0.1 as f64 + (y - ylo) / (yhi - ylo) * (p1.1 - p0.1) as f64,
    )
  };
  // Legend placement works on points in 0..1 screen coordinates (y up).
  let norm = move |c: f64, v: f64| {
    let (x, y) = coord(c, v);
    ((x - xlo) / (xhi - xlo), (y - ylo) / (yhi - ylo))
  };
  let area = plot_rect(&*chart);
  // Lines stay inside the frame.
  let inset = line_w as f64;
  let clip = (
    area.0 as f64 + inset,
    area.1 as f64 + inset,
    area.2 as f64 - inset,
    area.3 as f64 - inset,
  );
  // Data labels: texts placed in the second pass, only inside the plot.
  let label_size = fs * 0.75;
  let mut dlabels: Vec<Label> = Vec::new();
  let mut put_label = |text: String, (x, y): (f64, f64), h: HPos, v: VPos, color| {
    if x >= area.0 as f64 && x <= area.2 as f64 && y >= area.1 as f64 && y <= area.3 as f64 {
      dlabels.push(Label {
        text,
        pos: (x.round() as i32, y.round() as i32),
        h,
        v,
        size: label_size,
        color,
      });
    }
  };
  // Text on a filled shape: black or white, whichever reads better.
  let on = |c: (u8, u8, u8)| {
    let lum = 0.299 * c.0 as f64 + 0.587 * c.1 as f64 + 0.114 * c.2 as f64;
    if lum > 150.0 {
      (0, 0, 0)
    } else {
      (255, 255, 255)
    }
  };
  let above = fs * 0.25;
  let mut overlay = Overlay::default();
  let mut entries = Vec::new();
  let mut occupied: Vec<(f64, f64)> = Vec::new();
  // Bars share the category width: all series, or the column series of a combo.
  let bar_slot: Vec<usize> = (0..ns)
    .map(|si| (0..si).filter(|&j| kinds[j] == kinds[si]).count())
    .collect();
  let k = (0..ns)
    .filter(|&j| matches!(kinds[j], ChartKind::Column | ChartKind::Bar))
    .count()
    .max(1) as f64;
  // Bubbles: the largest size gets 15% of the plot's smaller side as diameter.
  let max_size = sizes
    .iter()
    .flatten()
    .flatten()
    .copied()
    .filter(|v| *v > 0.0)
    .fold(0.0, f64::max);
  let bubble_max = ((area.2 - area.0).min(area.3 - area.1)) as f64 * 0.15;
  let mut wf_legend = [false; 3];
  for (si, s) in d.series.iter().enumerate() {
    let tc = series_color(job, orig(si), si);
    let c = rgb(tc);
    let conv = |v: f64| if right[si] { to_left(v) } else { v };
    // An error bar at axis position `c` around the real value `v` (± `e`), with caps; on a
    // log axis an end at 0 or below goes to the axis bottom.
    let error_bar = |strokes: &mut Vec<Stroke>, c: f64, v: f64, e: f64| {
      let end = |x: f64| conv(lv(x).unwrap_or(vlo));
      let (a, b) = (to_px(c, end(v - e)), to_px(c, end(v + e)));
      let cap = fs * 0.3;
      let caps = |p: (f64, f64)| {
        if horizontal {
          vec![(p.0, p.1 - cap), (p.0, p.1 + cap)]
        } else {
          vec![(p.0 - cap, p.1), (p.0 + cap, p.1)]
        }
      };
      for pts in [vec![a, b], caps(a), caps(b)] {
        strokes.push(Stroke {
          pts,
          width: line_w as f64,
          color: job.colors.fg,
          clip,
          alpha: 0.85,
        });
      }
    };
    // Base of a filled shape: -inf (0 on a log axis) is the axis bottom.
    let base = |b: f64| if b.is_finite() { conv(b) } else { vlo };
    let name = if right[si] {
      format!("{} (right)", s.name)
    } else {
      s.name.clone()
    };
    // The real value of category `i` as label text (percent stacking: the share).
    let value_text = |i: usize| -> Option<String> {
      if percent {
        let (b, t) = raw_segs[si].get(i).copied().flatten()?;
        return Some(format!("{:.0}%", t - b));
      }
      let f = nf.series(orig(si));
      Some(nf.show(s.values.get(i).copied().flatten()?, &f, sig))
    };
    match kinds[si] {
      ChartKind::Line => {
        // Gaps split the line.
        let mut runs: Vec<Vec<(f64, f64)>> = vec![Vec::new()];
        for (i, v) in values[si].iter().enumerate() {
          match v {
            Some(v) => runs
              .last_mut()
              .expect("non-empty")
              .push((i as f64, conv(*v))),
            None => runs.push(Vec::new()),
          }
        }
        if job.data_labels {
          for (i, v) in values[si].iter().enumerate() {
            if let (Some(v), Some(text)) = (v, value_text(i)) {
              let (x, y) = to_px(i as f64, conv(*v));
              put_label(
                text,
                (x, y - above),
                HPos::Center,
                VPos::Bottom,
                job.colors.fg,
              );
            }
          }
        }
        // Error bars at the points.
        let errs = job.error_bars.sizes(job.scale.error_amount, &s.values);
        for (i, e) in errs.iter().enumerate() {
          if let (Some(e), Some(v)) = (e, s.values.get(i).copied().flatten()) {
            error_bar(&mut overlay.strokes, i as f64, v, *e);
          }
        }
        for run in runs.into_iter().filter(|r| !r.is_empty()) {
          // Steps: each value holds until the next point.
          let run: Vec<(f64, f64)> = if job.steps {
            let mut st = Vec::with_capacity(run.len() * 2);
            for (k, p) in run.iter().enumerate() {
              if k > 0 {
                st.push((p.0, run[k - 1].1));
              }
              st.push(*p);
            }
            st
          } else {
            run
          };
          for w in run.windows(2) {
            for t in 1..8 {
              let t = t as f64 / 8.0;
              occupied.push(norm(
                w[0].0 + (w[1].0 - w[0].0) * t,
                w[0].1 + (w[1].1 - w[0].1) * t,
              ));
            }
          }
          occupied.extend(run.iter().map(|&(c, v)| norm(c, v)));
          let pts: Vec<(f64, f64)> = run.iter().map(|&(c, v)| to_px(c, v)).collect();
          if job.markers {
            // At the data points (not at the step corners).
            for (k, p) in pts.iter().enumerate() {
              if job.steps && k % 2 == 1 {
                continue;
              }
              overlay.strokes.push(Stroke {
                pts: vec![*p],
                width: marker_d,
                color: tc,
                clip,
                alpha: 1.0,
              });
            }
          }
          overlay.strokes.push(Stroke {
            pts,
            width: data_w,
            color: tc,
            clip,
            alpha: 1.0,
          });
        }
        entries.push((name, Sample::Line(job.markers.then_some(marker_d)), tc));
      }
      ChartKind::Scatter => {
        // Optional lines through the points in data order (gaps split them).
        let mut runs: Vec<Vec<(f64, f64)>> = vec![Vec::new()];
        for (i, (x, v)) in xs.iter().zip(&values[si]).enumerate() {
          let (Some(x), Some(v)) = (x, v) else {
            runs.push(Vec::new());
            continue;
          };
          occupied.push(norm(*x, *v));
          let p = to_px(*x, *v);
          runs.last_mut().expect("non-empty").push(p);
          overlay.strokes.push(Stroke {
            pts: vec![p],
            width: dot_d,
            color: tc,
            clip,
            alpha: 1.0,
          });
          if job.data_labels
            && let Some(text) = value_text(i)
          {
            put_label(
              text,
              (p.0, p.1 - dot_d / 2.0 - above),
              HPos::Center,
              VPos::Bottom,
              job.colors.fg,
            );
          }
        }
        let errs = job.error_bars.sizes(job.scale.error_amount, &s.values);
        for (i, e) in errs.iter().enumerate() {
          if let (Some(e), Some(x), Some(v)) = (e, xs[i], s.values[i]) {
            error_bar(&mut overlay.strokes, x, v, *e);
          }
        }
        if job.lines {
          for pts in runs.into_iter().filter(|r| r.len() > 1) {
            overlay.strokes.push(Stroke {
              pts,
              width: data_w,
              color: tc,
              clip,
              alpha: 1.0,
            });
          }
        }
        entries.push((
          name,
          if job.lines {
            Sample::Line(Some(dot_d))
          } else {
            Sample::Dot(dot_d)
          },
          tc,
        ));
        // Trendline: fitted to the real values, sampled across the x axis, dashed.
        let pts: Vec<(f64, f64)> = d
          .xs
          .iter()
          .zip(&s.values)
          .filter_map(|(x, v)| Some(((*x)?, (*v)?)))
          .collect();
        if let Some(fit) = Fit::new(job.trend, &pts) {
          const STEPS: usize = 200;
          let curve: Vec<(f64, f64)> = (0..=STEPS)
            .filter_map(|k| {
              let xt = clo + (chi - clo) * k as f64 / STEPS as f64;
              let y = lv(fit.eval(ix(xt))?)?;
              // Far outside the plot: cut (clipping does the rest).
              let span = vhi - vlo;
              (y > vlo - 10.0 * span && y < vhi + 10.0 * span).then_some((xt, y))
            })
            .collect();
          for &(x, y) in curve.iter().step_by(10) {
            occupied.push(norm(x, y));
          }
          let px: Vec<(f64, f64)> = curve.iter().map(|&(x, y)| to_px(x, y)).collect();
          let (on, off) = dash_lengths(data_w);
          for pts in dashes(&px, on, off) {
            overlay.strokes.push(Stroke {
              pts,
              width: data_w,
              color: tc,
              clip,
              alpha: 1.0,
            });
          }
          entries.push((trend_label(job, &s.name, Some(&fit)), Sample::Dashed, tc));
        }
        // Moving average: in data order, dashed through the averages.
        if job.trend == Trend::MovingAverage {
          let avg = moving_average(&pts, job.period as usize);
          let px: Vec<(f64, f64)> = avg
            .iter()
            .filter_map(|&(x, y)| Some(to_px(lx(x)?, lv(y)?)))
            .collect();
          if px.len() > 1 {
            let (on, off) = dash_lengths(data_w);
            for pts in dashes(&px, on, off) {
              overlay.strokes.push(Stroke {
                pts,
                width: data_w,
                color: tc,
                clip,
                alpha: 1.0,
              });
            }
            entries.push((trend_label(job, &s.name, None), Sample::Dashed, tc));
          }
        }
      }
      ChartKind::Column | ChartKind::Bar => {
        let w = 0.8 / k;
        let col_errs = job.error_bars.sizes(job.scale.error_amount, &s.values);
        let mut col_err_bars: Vec<(f64, f64, f64)> = Vec::new();
        let mut rects = Vec::new();
        for (i, seg) in segs[si].iter().enumerate() {
          let Some((b, t)) = *seg else { continue };
          let (b, t) = (base(b), conv(t));
          let p = cat_pos(i);
          let slot = bar_slot[si] as f64;
          let (c0, c1) = if stacked {
            (p - 0.4, p + 0.4)
          } else if horizontal {
            // Series top to bottom within the category.
            let top = p + 0.4 - slot * w;
            (top - w, top)
          } else {
            let left = p - 0.4 + slot * w;
            (left, left + w)
          };
          for step in 0..=10 {
            let v = b + (t - b) * step as f64 / 10.0;
            occupied.push(norm((c0 + c1) / 2.0, v));
          }
          rects.push(Rectangle::new([coord(c0, b), coord(c1, t)], c.filled()));
          if !stacked
            && let Some(Some(e)) = col_errs.get(i)
            && let Some(real) = s.values.get(i).copied().flatten()
          {
            col_err_bars.push(((c0 + c1) / 2.0, real, *e));
          }
          if job.data_labels
            && let Some(text) = value_text(i)
          {
            let mid = (c0 + c1) / 2.0;
            let (bx, by) = to_px(mid, b);
            let (tx, ty) = to_px(mid, t);
            let up = t >= b;
            if stacked {
              // Inside the segment, if it is big enough.
              let len = if horizontal { tx - bx } else { by - ty }.abs();
              if len >= label_size {
                let m = ((bx + tx) / 2.0, (by + ty) / 2.0);
                put_label(text, m, HPos::Center, VPos::Center, on(tc));
              }
            } else if horizontal {
              let (h, dx) = if up {
                (HPos::Left, above)
              } else {
                (HPos::Right, -above)
              };
              put_label(text, (tx + dx, ty), h, VPos::Center, job.colors.fg);
            } else {
              let (v, dy) = if up {
                (VPos::Bottom, -above)
              } else {
                (VPos::Top, above)
              };
              put_label(text, (tx, ty + dy), HPos::Center, v, job.colors.fg);
            }
          }
        }
        chart.draw_series(rects)?;
        for (c, v, e) in col_err_bars {
          error_bar(&mut overlay.strokes, c, v, e);
        }
        entries.push((name, Sample::Block, tc));
      }
      ChartKind::Histogram => {
        let Some(h) = &hist else { continue };
        // Several series overlap see-through; bins are separated by a thin gap.
        let alpha = if ns > 1 { 0.6 } else { 1.0 };
        let mut rects = Vec::new();
        for (i, seg) in segs[si].iter().enumerate() {
          let Some((b, t)) = *seg else { continue };
          let (b, t) = (base(b), t);
          let (x0, x1) = (h.start + h.w * i as f64, h.start + h.w * (i + 1) as f64);
          for step in 0..=10 {
            occupied.push(norm((x0 + x1) / 2.0, b + (t - b) * step as f64 / 10.0));
          }
          rects.push(Rectangle::new([(x0, b), (x1, t)], c.mix(alpha).filled()));
          rects.push(Rectangle::new(
            [(x0, b), (x1, t)],
            ShapeStyle::from(&bg).stroke_width(1),
          ));
          if job.data_labels {
            let (x, y) = to_px((x0 + x1) / 2.0, t);
            let count = raw_segs[si][i].map_or(0.0, |(_, t)| t);
            put_label(
              sig(count),
              (x, y - above),
              HPos::Center,
              VPos::Bottom,
              job.colors.fg,
            );
          }
        }
        chart.draw_series(rects)?;
        entries.push((name, Sample::Block, tc));
      }
      ChartKind::Area => {
        // Overlapping areas are see-through; stacked ones nearly solid.
        let alpha = if stacked { 0.85 } else { 0.4 };
        let mut runs: Vec<Vec<(f64, f64, f64)>> = vec![Vec::new()];
        for (i, seg) in segs[si].iter().enumerate() {
          match seg {
            Some((b, t)) => {
              let (b, t) = (base(*b), conv(*t));
              runs.last_mut().expect("non-empty").push((cat_pos(i), b, t));
              if job.data_labels
                && let Some(text) = value_text(i)
              {
                let (x, y) = to_px(cat_pos(i), t);
                put_label(
                  text,
                  (x, y - above),
                  HPos::Center,
                  VPos::Bottom,
                  job.colors.fg,
                );
              }
            }
            None => runs.push(Vec::new()),
          }
        }
        for run in runs.into_iter().filter(|r| !r.is_empty()) {
          let mut poly: Vec<(f64, f64)> = run.iter().map(|&(c, _, t)| coord(c, t)).collect();
          poly.extend(run.iter().rev().map(|&(c, b, _)| coord(c, b)));
          chart.draw_series(std::iter::once(Polygon::new(poly, c.mix(alpha).filled())))?;
          for &(c, b, t) in &run {
            for step in 0..=10 {
              occupied.push(norm(c, b + (t - b) * step as f64 / 10.0));
            }
          }
          overlay.strokes.push(Stroke {
            pts: run.iter().map(|&(c, _, t)| to_px(c, t)).collect(),
            width: data_w * 0.8,
            color: tc,
            clip,
            alpha: 1.0,
          });
        }
        entries.push((name, Sample::Block, tc));
      }
      ChartKind::Bubble => {
        for (i, (x, v)) in xs.iter().zip(&values[si]).enumerate() {
          let (Some(x), Some(v)) = (x, v) else { continue };
          // Area proportional to the size (like common spreadsheets); without sizes all are equal.
          let size = sizes.get(si).map(|s| s.get(i).copied().flatten());
          let diam = match size {
            Some(Some(z)) if z > 0.0 && max_size > 0.0 => (z / max_size).sqrt() * bubble_max,
            Some(_) => continue,
            None => bubble_max * 0.5,
          }
          .max(3.0);
          let p = to_px(*x, *v);
          occupied.push(norm(*x, *v));
          if let Some(Some(e)) = job
            .error_bars
            .sizes(job.scale.error_amount, &s.values)
            .get(i)
            && let Some(real) = s.values[i]
            && let Some(xt) = xs[i]
          {
            error_bar(&mut overlay.strokes, xt, real, *e);
          }
          overlay.strokes.push(Stroke {
            pts: vec![p],
            width: diam,
            color: tc,
            clip,
            alpha: 0.6,
          });
          if job.data_labels
            && let Some(text) = value_text(i)
          {
            let at = (p.0, p.1 - diam / 2.0 - above);
            put_label(text, at, HPos::Center, VPos::Bottom, job.colors.fg);
          }
        }
        entries.push((name, Sample::Dot(dot_d), tc));
      }
      ChartKind::BoxPlot => {
        // Statistics of the real values, drawn in axis units.
        let mut v: Vec<f64> = s.values.iter().flatten().copied().collect();
        v.sort_by(f64::total_cmp);
        let Some(st) = box_stats(&v) else { continue };
        let x = si as f64;
        let half = 0.25;
        let y = |v: f64| lv(v).unwrap_or(vlo);
        let (q1, med, q3, wlo, whi) = (y(st.q1), y(st.median), y(st.q3), y(st.low), y(st.high));
        chart.draw_series(std::iter::once(Rectangle::new(
          [(x - half, q1), (x + half, q3)],
          c.mix(0.35).filled(),
        )))?;
        let px = |c: f64, v: f64| to_px(c, v);
        let lw = line_w as f64 + 0.5;
        let mut lines = vec![
          (
            vec![
              px(x - half, q1),
              px(x + half, q1),
              px(x + half, q3),
              px(x - half, q3),
              px(x - half, q1),
            ],
            lw,
          ),
          (vec![px(x - half, med), px(x + half, med)], data_w * 1.6),
          (vec![px(x, q3), px(x, whi)], lw),
          (vec![px(x, q1), px(x, wlo)], lw),
        ];
        for w in [wlo, whi] {
          lines.push((vec![px(x - half / 2.0, w), px(x + half / 2.0, w)], lw));
        }
        for (pts, width) in lines {
          overlay.strokes.push(Stroke {
            pts,
            width,
            color: tc,
            clip,
            alpha: 1.0,
          });
        }
        for o in &st.outliers {
          let Some(o) = lv(*o) else { continue };
          occupied.push(norm(x, o));
          overlay.strokes.push(Stroke {
            pts: vec![px(x, o)],
            width: dot_d * 0.6,
            color: tc,
            clip,
            alpha: 1.0,
          });
        }
        for k in 0..=10 {
          occupied.push(norm(x, wlo + (whi - wlo) * k as f64 / 10.0));
        }
        if job.data_labels {
          let f = nf.series(orig(si));
          let (lx_, ly_) = px(x + half, med);
          put_label(
            nf.show(st.median, &f, sig),
            (lx_ + above, ly_),
            HPos::Left,
            VPos::Center,
            job.colors.fg,
          );
        }
      }
      ChartKind::Waterfall => {
        // Increase, decrease, total; thin connectors at the running total between bars.
        let colors = [TAB10[0], TAB10[1], TAB10[7]];
        let mut rects = Vec::new();
        let mut prev: Option<(f64, f64)> = None;
        for (i, seg) in segs[si].iter().enumerate() {
          let (Some((b, t)), Some(k)) = (*seg, wf_kinds[i]) else {
            continue;
          };
          let p = cat_pos(i);
          let color = colors[k as usize];
          wf_legend[k as usize] = true;
          rects.push(Rectangle::new(
            [coord(p - 0.4, b), coord(p + 0.4, t)],
            rgb(color).filled(),
          ));
          for step in 0..=10 {
            occupied.push(norm(p, b + (t - b) * step as f64 / 10.0));
          }
          if let Some((pp, level)) = prev {
            overlay.strokes.push(Stroke {
              pts: vec![to_px(pp + 0.4, level), to_px(p - 0.4, level)],
              width: 1.0,
              color: job.colors.fg,
              clip,
              alpha: 0.45,
            });
          }
          prev = Some((p, t));
          if job.data_labels {
            let f = nf.series(orig(si));
            let shown = match k {
              WaterfallBar::Total => t,
              _ => t - b,
            };
            let text = nf.show(shown, &f, sig);
            let up = t >= b;
            let (x, y) = to_px(p, t);
            let (v, dy) = if up {
              (VPos::Bottom, -above)
            } else {
              (VPos::Top, above)
            };
            put_label(text, (x, y + dy), HPos::Center, v, job.colors.fg);
          }
        }
        chart.draw_series(rects)?;
      }
      ChartKind::Pie | ChartKind::Doughnut | ChartKind::Radar | ChartKind::Combo => {
        unreachable!("round charts: own functions; combo: per series")
      }
    }
  }
  overlay.labels = dlabels;
  if kind == ChartKind::Waterfall {
    let names = ["Increase", "Decrease", "Total"];
    let colors = [TAB10[0], TAB10[1], TAB10[7]];
    for k in 0..3 {
      if wf_legend[k] {
        entries.push((names[k].to_string(), Sample::Block, colors[k]));
      }
    }
  }
  frame(&*chart, axis)?;
  if show_legend {
    overlay.legend = Some(LegendSpec {
      entries,
      place: match job.legend_pos {
        LegendPos::Auto => LegendPlace::Corner(legend_corner(occupied.into_iter())),
        LegendPos::UpperRight => LegendPlace::Corner(SeriesLabelPosition::UpperRight),
        LegendPos::UpperLeft => LegendPlace::Corner(SeriesLabelPosition::UpperLeft),
        LegendPos::LowerRight => LegendPlace::Corner(SeriesLabelPosition::LowerRight),
        LegendPos::LowerLeft => LegendPlace::Corner(SeriesLabelPosition::LowerLeft),
        LegendPos::Right => LegendPlace::Right,
        LegendPos::Bottom => LegendPlace::Bottom,
      },
      area,
      line_width: data_w,
    });
  }
  Ok(overlay)
}

/// Legend name of a trendline, like the usual ones: `Linear (Sales)` (with equation and R² when
/// asked for), `2 per. Mov. Avg. (Sales)`.
fn trend_label(job: &RenderJob, name: &str, fit: Option<&Fit>) -> String {
  if job.trend == Trend::MovingAverage {
    return format!("{} per. Mov. Avg. ({name})", job.period.max(2));
  }
  let kind = job.trend.name();
  let label = format!("{}{} ({name})", kind[..1].to_uppercase(), &kind[1..]);
  match fit {
    Some(f) if job.trend_equation => format!("{label}: {}, R² = {:.4}", f.equation(), f.r2),
    _ => label,
  }
}

/// Color of series `si` (`orig`: its index in the data, which the color choices follow):
/// the chosen one, or the next of matplotlib's cycle.
fn series_color(job: &RenderJob, orig: usize, si: usize) -> Rgb {
  match job.series_colors.get(orig).copied().flatten() {
    Some(c) => TAB10[c as usize % TAB10.len()],
    None => TAB10[si % TAB10.len()],
  }
}

/// Kind of a waterfall bar (also the index of its color and legend entry).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WaterfallBar {
  Increase = 0,
  Decrease = 1,
  Total = 2,
}

/// Waterfall of the first series: each value moves the running total; categories whose
/// name contains "total" (case-insensitive) show the running total from 0 (their value is
/// not added). Bars as (base, top) and their kinds.
fn waterfall(d: &ChartData) -> (Vec<Segment>, Vec<Option<WaterfallBar>>) {
  let Some(s) = d.series.first() else {
    return (Vec::new(), Vec::new());
  };
  let mut run = 0.0;
  d.categories
    .iter()
    .enumerate()
    .map(|(i, name)| {
      if name.to_lowercase().contains("total") {
        return (Some((0.0, run)), Some(WaterfallBar::Total));
      }
      match s.values.get(i).copied().flatten() {
        Some(v) => {
          let b = run;
          run += v;
          let k = if v >= 0.0 {
            WaterfallBar::Increase
          } else {
            WaterfallBar::Decrease
          };
          (Some((b, run)), Some(k))
        }
        None => (None, None),
      }
    })
    .unzip()
}

/// Box plot statistics of sorted values: quartiles with linear interpolation (like
/// matplotlib/numpy), whiskers at the most extreme values within 1.5 IQR of the box,
/// outliers beyond.
#[derive(Debug, Clone, PartialEq)]
struct BoxStats {
  q1: f64,
  median: f64,
  q3: f64,
  low: f64,
  high: f64,
  outliers: Vec<f64>,
}

fn box_stats(sorted: &[f64]) -> Option<BoxStats> {
  if sorted.is_empty() {
    return None;
  }
  let q = |p: f64| {
    let pos = p * (sorted.len() - 1) as f64;
    let (i, f) = (pos.floor() as usize, pos.fract());
    let next = sorted[(i + 1).min(sorted.len() - 1)];
    sorted[i] + (next - sorted[i]) * f
  };
  let (q1, median, q3) = (q(0.25), q(0.5), q(0.75));
  let iqr = q3 - q1;
  let (lo_lim, hi_lim) = (q1 - 1.5 * iqr, q3 + 1.5 * iqr);
  let inside = || {
    sorted
      .iter()
      .copied()
      .filter(|v| *v >= lo_lim && *v <= hi_lim)
  };
  Some(BoxStats {
    q1,
    median,
    q3,
    low: inside().fold(f64::INFINITY, f64::min).min(q1),
    high: inside().fold(f64::NEG_INFINITY, f64::max).max(q3),
    outliers: sorted
      .iter()
      .copied()
      .filter(|v| *v < lo_lim || *v > hi_lim)
      .collect(),
  })
}

/// Bins shared by all series of a histogram: start, width and the count per series and bin.
#[derive(Debug, Clone, PartialEq)]
struct Hist {
  start: f64,
  w: f64,
  counts: Vec<Vec<f64>>,
}

impl Hist {
  fn bins(&self) -> usize {
    self.counts.first().map_or(0, Vec::len)
  }
}

/// Most bins a histogram gets (a smaller bin width is widened).
const MAX_BINS: usize = 500;

/// Count each series' values in bins of `width` (automatic: Scott's rule 3.5·σ/n^(1/3) like
/// Common spreadsheets, rounded up to 1, 2, 2.5 or 5 times a power of ten); bins start at a multiple of
/// the width. `None` without any value.
fn histogram(series: &[Series], width: Option<f64>) -> Option<Hist> {
  let all: Vec<f64> = series
    .iter()
    .flat_map(|s| s.values.iter().flatten().copied())
    .collect();
  if all.is_empty() {
    return None;
  }
  let (min, max) = all
    .iter()
    .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| {
      (a.min(*v), b.max(*v))
    });
  let n = all.len() as f64;
  let mean = all.iter().sum::<f64>() / n;
  let sd = if all.len() > 1 {
    (all.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (n - 1.0)).sqrt()
  } else {
    0.0
  };
  let auto = 3.5 * sd / n.cbrt();
  let mut w = match width {
    Some(w) if w > 0.0 && w.is_finite() => w,
    _ if auto > 0.0 && auto.is_finite() => nice(auto),
    // All values equal (or a single one): one bin of width 1, or of a tenth of the span.
    _ if max > min => nice((max - min) / 10.0),
    _ => 1.0,
  };
  if (max - min) / w > MAX_BINS as f64 {
    w = nice((max - min) / MAX_BINS as f64);
  }
  let start = (min / w).floor() * w;
  let bins = (((max - start) / w).floor() as usize + 1).min(MAX_BINS + 1);
  let counts = series
    .iter()
    .map(|s| {
      let mut c = vec![0.0; bins];
      for v in s.values.iter().flatten() {
        let i = (((v - start) / w).floor().max(0.0) as usize).min(bins - 1);
        c[i] += 1.0;
      }
      c
    })
    .collect();
  Some(Hist { start, w, counts })
}

/// The smallest of 1, 2, 2.5, 5, 10 times a power of ten that is at least `x`.
fn nice(x: f64) -> f64 {
  let p = 10f64.powf(x.log10().floor());
  [1.0, 2.0, 2.5, 5.0, 10.0]
    .into_iter()
    .map(|m| m * p)
    .find(|v| *v >= x * (1.0 - 1e-9))
    .unwrap_or(10.0 * p)
}

/// Tick label of a plain log axis at log10 position `t`: powers of ten (`1`, `100`, `1e7`);
/// other ticks (4 significant digits) only when the axis spans less than two decades.
fn log_tick(t: &f64, span: f64) -> String {
  if (t - t.round()).abs() < 1e-9 {
    let k = t.round() as i32;
    return if (-4..=6).contains(&k) {
      tick(&10f64.powi(k))
    } else {
      format!("1e{k}")
    };
  }
  log_tick_with(t, span, sig)
}

/// `log_tick` with a number format (`show`) for all labels.
fn log_tick_with(t: &f64, span: f64, show: impl Fn(f64) -> String) -> String {
  if (t - t.round()).abs() < 1e-9 {
    return show(10f64.powi(t.round() as i32));
  }
  if span < 2.0 {
    show(10f64.powf(*t))
  } else {
    String::new()
  }
}

/// Automatic range of an axis: the values with matplotlib's 5% margins; filled charts
/// include 0 and get no margin beyond it; percent stacking gets no margins at all.
fn auto_range(vals: &[f64], filled: bool, percent: bool) -> (f64, f64) {
  let (mut lo, mut hi) = vals
    .iter()
    .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
      (lo.min(*v), hi.max(*v))
    });
  if !lo.is_finite() {
    return (0.0, 1.0);
  }
  if filled {
    lo = lo.min(0.0);
    hi = hi.max(0.0);
  }
  if percent {
    return (lo, hi);
  }
  let span = if hi > lo { hi - lo } else { lo.abs().max(1.0) };
  let pad = span * 0.05;
  (
    if filled && lo == 0.0 { 0.0 } else { lo - pad },
    if filled && hi == 0.0 { 0.0 } else { hi + pad },
  )
}

/// A radar chart: one spoke per category (the first at 12 o'clock, clockwise), a polygon
/// grid at the value ticks, each series a lightly filled closed outline. The radial axis runs
/// from min(0, smallest value) to the largest, on nice ticks; manual value bounds apply.
fn draw_radar<DB: DrawingBackend>(
  root: &DrawingArea<DB, plotters::coord::Shift>,
  job: &RenderJob,
) -> DrawResult<Overlay>
where
  DB::ErrorType: 'static,
{
  let fs = job.font_px.max(8) as f64;
  let d = &job.data;
  let n = d.categories.len();
  let vals: Vec<f64> = d
    .series
    .iter()
    .flat_map(|s| s.values.iter().flatten().copied())
    .collect();
  if n < 3 || vals.is_empty() {
    return no_data(root, job);
  }
  let (w, h) = root.dim_in_pixel();
  let (w, h) = (w as f64, h as f64);
  let top = round_title(root, job)?;
  let (dmin, dmax) = vals
    .iter()
    .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| {
      (a.min(*v), b.max(*v))
    });
  let (lo, hi) = bounded(
    (
      dmin.min(0.0),
      if dmax > dmin.min(0.0) {
        dmax
      } else {
        dmin.min(0.0) + 1.0
      },
    ),
    job.scale.value_min,
    job.scale.value_max,
  );
  // Nice ticks: about four steps.
  let step = nice((hi - lo) / 4.0);
  let lo = if job.scale.value_min.is_some() {
    lo
  } else {
    (lo / step).floor() * step
  };
  let hi = if job.scale.value_max.is_some() {
    hi
  } else {
    (hi / step).ceil() * step
  };
  let label_size = fs * 0.9;
  let label_w = d
    .categories
    .iter()
    .map(|c| text_width(c, label_size))
    .fold(0.0, f64::max);
  let margin = fs * 0.6;
  let r = ((w - 2.0 * (label_w + 2.0 * margin)) / 2.0)
    .min((h - top - 2.0 * margin - 2.0 * label_size) / 2.0)
    .max(8.0);
  let center = (w / 2.0, top + (h - top) / 2.0);
  let tau = std::f64::consts::TAU;
  let angle = |i: usize| -tau / 4.0 + tau * i as f64 / n as f64;
  let point = |i: usize, rr: f64| {
    let a = angle(i);
    (center.0 + rr * a.cos(), center.1 + rr * a.sin())
  };
  let radius = |v: f64| ((v - lo) / (hi - lo)).clamp(0.0, 1.0) * r;
  let (fg, bg) = (job.colors.fg, job.colors.bg);
  // The grid color: the text color faded into the background.
  let mix = |t: f64| {
    let m = |a: u8, b: u8| (a as f64 * t + b as f64 * (1.0 - t)).round() as u8;
    (m(fg.0, bg.0), m(fg.1, bg.1), m(fg.2, bg.2))
  };
  let grid = mix(0.25);
  let no_clip = (0.0, 0.0, f64::MAX, f64::MAX);
  let line = |pts: Vec<(f64, f64)>, width: f64, color| Stroke {
    pts,
    width,
    color,
    clip: no_clip,
    alpha: 1.0,
  };
  let mut ov = Overlay::default();
  let nf = &job.formats;
  let fmt = nf.series(0);
  let mut t = lo;
  while t <= hi + step * 1e-9 {
    let rr = radius(t);
    let mut ring: Vec<(f64, f64)> = (0..n).map(|i| point(i, rr)).collect();
    ring.push(ring[0]);
    ov.strokes.push(line(ring, 1.0, grid));
    // Tick value right of the top spoke.
    if rr > 0.0 || t == lo {
      ov.labels.push(Label {
        text: nf.show(t, &fmt, |v| tick(&v)),
        pos: ((center.0 + fs * 0.3) as i32, (center.1 - rr) as i32),
        h: HPos::Left,
        v: VPos::Center,
        size: fs * 0.75,
        color: mix(0.7),
      });
    }
    t += step;
  }
  for i in 0..n {
    ov.strokes.push(line(vec![center, point(i, r)], 1.0, grid));
    let a = angle(i);
    let (hp, vp) = outside_anchor(a.cos(), a.sin());
    let p = point(i, r + fs * 0.4);
    ov.labels.push(Label {
      text: d.categories[i].clone(),
      pos: (p.0.round() as i32, p.1.round() as i32),
      h: hp,
      v: vp,
      size: label_size,
      color: fg,
    });
  }
  let data_w = (fs / 8.0).max(1.5);
  let marker_d = (data_w * 3.2).max(5.0);
  let mut entries = Vec::new();
  for (si, s) in d.series.iter().enumerate() {
    let tc = series_color(job, si, si);
    // An empty cell counts as the axis minimum (the center).
    let pts: Vec<(f64, f64)> = (0..n)
      .map(|i| point(i, radius(s.values.get(i).copied().flatten().unwrap_or(lo))))
      .collect();
    ov.fills.push((pts.clone(), tc, 0.15));
    if job.markers {
      for p in &pts {
        ov.strokes.push(line(vec![*p], marker_d, tc));
      }
    }
    let mut outline = pts;
    outline.push(outline[0]);
    ov.strokes.push(line(outline, data_w, tc));
    entries.push((
      s.name.clone(),
      Sample::Line(job.markers.then_some(marker_d)),
      tc,
    ));
  }
  if job.legend {
    ov.legend = Some(LegendSpec {
      entries,
      place: LegendPlace::Corner(match job.legend_pos {
        LegendPos::UpperLeft => SeriesLabelPosition::UpperLeft,
        LegendPos::LowerRight => SeriesLabelPosition::LowerRight,
        LegendPos::LowerLeft => SeriesLabelPosition::LowerLeft,
        _ => SeriesLabelPosition::UpperRight,
      }),
      area: (0, top as i32, w as i32, h as i32),
      line_width: data_w,
    });
  }
  Ok(ov)
}

/// Color of category `i` of `n` in round charts: the color cycle repeats, but the last
/// slice must not match the first, which it touches.
fn slice_color(i: usize, n: usize) -> (u8, u8, u8) {
  let mut ci = i % TAB10.len();
  if i == n - 1 && n > 1 && ci == 0 {
    ci = 1;
  }
  TAB10[ci]
}

/// Draw a chart title above a round chart; returns the y below it.
fn round_title<DB: DrawingBackend>(
  root: &DrawingArea<DB, plotters::coord::Shift>,
  job: &RenderJob,
) -> DrawResult<f64>
where
  DB::ErrorType: 'static,
{
  let fs = job.font_px.max(8) as f64;
  let mut top = fs * 0.6;
  if !job.title.is_empty() {
    let (w, _) = root.dim_in_pixel();
    let style = (FONT, fs * 1.15)
      .into_font()
      .color(&rgb(job.colors.fg))
      .pos(plotters::style::text_anchor::Pos::new(
        HPos::Center,
        VPos::Top,
      ));
    root.draw(&Text::new(
      job.title.as_str(),
      ((w / 2) as i32, (fs * 0.6) as i32),
      style,
    ))?;
    top += fs * 1.8;
  }
  Ok(top)
}

/// Where a label outside a round chart goes for a direction: aligned away from the center.
fn outside_anchor(cos: f64, sin: f64) -> (HPos, VPos) {
  let h = if cos > 0.15 {
    HPos::Left
  } else if cos < -0.15 {
    HPos::Right
  } else {
    HPos::Center
  };
  let v = if sin < -0.85 {
    VPos::Bottom
  } else if sin > 0.85 {
    VPos::Top
  } else {
    VPos::Center
  };
  (h, v)
}

/// A pie of the first series' positive values, or a doughnut with a ring per series (the
/// first inside), starting at 12 o'clock and going clockwise (like common spreadsheets). Category names
/// outside, percentages inside the segments that are big enough.
fn draw_pie<DB: DrawingBackend>(
  root: &DrawingArea<DB, plotters::coord::Shift>,
  job: &RenderJob,
) -> DrawResult<Overlay>
where
  DB::ErrorType: 'static,
{
  let fs = job.font_px.max(8) as f64;
  let d = &job.data;
  let doughnut = job.kind == ChartKind::Doughnut;
  let series: Vec<&Series> = if doughnut {
    d.series.iter().collect()
  } else {
    d.series.iter().take(1).collect()
  };
  let ncat = d.categories.len();
  let positive = |s: &Series, i: usize| s.values.get(i).copied().flatten().filter(|v| *v > 0.0);
  let any = series
    .iter()
    .any(|s| (0..ncat).any(|i| positive(s, i).is_some()));
  if !any {
    return no_data(root, job);
  }
  let (w, h) = root.dim_in_pixel();
  let (w, h) = (w as f64, h as f64);
  let top = round_title(root, job)?;
  // Names outside: those of categories with a value in the outer ring.
  let outer = series[series.len() - 1];
  let label_size = fs * 0.9;
  let label_w = (0..ncat)
    .filter(|&i| positive(outer, i).is_some())
    .map(|i| text_width(&d.categories[i], label_size))
    .fold(0.0, f64::max);
  let margin = fs * 0.6;
  let r = ((w - 2.0 * (label_w + 2.0 * margin)) / 2.0)
    .min((h - top - 2.0 * margin - 2.0 * label_size) / 2.0)
    .max(8.0);
  let center = (w / 2.0, top + (h - top) / 2.0);
  let tau = std::f64::consts::TAU;
  let start = -tau / 4.0;
  // Doughnut: the hole is half the radius; the rest is shared by the rings.
  let hole = if doughnut { r * 0.5 } else { 0.0 };
  let ring_w = (r - hole) / series.len() as f64;
  let mut spec = PieSpec {
    center,
    start,
    rings: Vec::new(),
  };
  let mut labels = Vec::new();
  for (ri, s) in series.iter().enumerate() {
    let (r0, r1) = (hole + ring_w * ri as f64, hole + ring_w * (ri + 1) as f64);
    let total: f64 = (0..ncat).filter_map(|i| positive(s, i)).sum();
    let mut slices = Vec::new();
    let mut acc = 0.0;
    for i in 0..ncat {
      let Some(v) = positive(s, i) else { continue };
      let color = slice_color(i, ncat);
      let frac = v / total;
      let a0 = acc * tau;
      acc += frac;
      let a1 = acc * tau;
      slices.push((a1, color));
      let mid = start + (a0 + a1) / 2.0;
      let (cos, sin) = (mid.cos(), mid.sin());
      let at = |rr: f64| {
        (
          (center.0 + rr * cos).round() as i32,
          (center.1 + rr * sin).round() as i32,
        )
      };
      if ri == series.len() - 1 {
        let (hp, vp) = outside_anchor(cos, sin);
        labels.push(Label {
          text: d.categories[i].clone(),
          pos: at(r + fs * 0.4),
          h: hp,
          v: vp,
          size: label_size,
          color: job.colors.fg,
        });
      }
      // Percentages where the segment is big enough.
      let arc = (a1 - a0) * (r0 + r1) / 2.0;
      if frac >= 0.04 && ring_w >= fs * 0.9 && arc >= fs * 1.6 {
        let pct = frac * 100.0;
        let text = if pct >= 10.0 {
          format!("{pct:.0}%")
        } else {
          format!("{pct:.1}%")
        };
        let lum = 0.299 * color.0 as f64 + 0.587 * color.1 as f64 + 0.114 * color.2 as f64;
        let mid_r = if doughnut { (r0 + r1) / 2.0 } else { r * 0.62 };
        labels.push(Label {
          text,
          pos: at(mid_r),
          h: HPos::Center,
          v: VPos::Center,
          size: fs * 0.8,
          color: if lum > 150.0 {
            (0, 0, 0)
          } else {
            (255, 255, 255)
          },
        });
      }
    }
    spec.rings.push((r0, r1, slices));
  }
  Ok(Overlay {
    pie: Some(spec),
    labels,
    ..Overlay::default()
  })
}

/// Tick label: integers without decimals, others with up to 6 (trailing zeros removed).
fn tick(v: &f64) -> String {
  if (v - v.round()).abs() < 1e-9 {
    return format!("{}", v.round() as i64);
  }
  let s = format!("{v:.6}");
  s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// The legend's corner with the fewest data points nearby (like matplotlib's `best`). Points
/// are in 0..1 plot coordinates (y up); filled shapes come as several points.
fn legend_corner(pts: impl Iterator<Item = (f64, f64)>) -> SeriesLabelPosition {
  // Corner regions: a third of the width, 40% of the height.
  let corners = [
    (SeriesLabelPosition::UpperRight, true, true),
    (SeriesLabelPosition::UpperLeft, false, true),
    (SeriesLabelPosition::LowerRight, true, false),
    (SeriesLabelPosition::LowerLeft, false, false),
  ];
  let mut counts = [0usize; 4];
  for (x, y) in pts {
    for (i, &(_, right, upper)) in corners.iter().enumerate() {
      let in_x = if right { x > 0.62 } else { x < 0.38 };
      let in_y = if upper { y > 0.55 } else { y < 0.45 };
      if in_x && in_y {
        counts[i] += 1;
      }
    }
  }
  let best = (0..4).min_by_key(|&i| counts[i]).unwrap_or(0);
  corners[best].0.clone()
}

/// matplotlib draws all four spines.
fn frame<DB: DrawingBackend, X: Ranged<ValueType = f64>, Y: Ranged<ValueType = f64>>(
  chart: &ChartContext<'_, DB, Cartesian2d<X, Y>>,
  axis: ShapeStyle,
) -> DrawResult
where
  DB::ErrorType: 'static,
{
  let pa = chart.plotting_area();
  let (w, h) = pa.dim_in_pixel();
  let px = pa.strip_coord_spec();
  px.draw(&Rectangle::new(
    [(0, 0), (w as i32 - 1, h as i32 - 1)],
    axis.stroke_width(axis.stroke_width),
  ))?;
  Ok(())
}

#[cfg(test)]
mod tests {
  use super::*;

  fn a(s: &str) -> CellAddr {
    CellAddr::parse(s).unwrap()
  }

  /// A 3x4 table: corner empty, names in row 1, months in column A.
  fn table(addr: CellAddr) -> CellKind {
    match (addr.col, addr.row) {
      (0, 0) => CellKind::Empty,
      (_, 0) | (0, _) => CellKind::Text,
      _ => CellKind::Number,
    }
  }

  #[test]
  fn guesses_layout() {
    let c = Chart::new(a("A1"), a("C4"), table);
    assert!(!c.by_rows && c.header && c.labels);
    assert_eq!(c.anchor, a("E1"));
    // Only numbers: no header, no labels.
    let c = Chart::new(a("A1"), a("B5"), |_| CellKind::Number);
    assert!(!c.header && !c.labels && !c.by_rows);
    // Wide table: series in rows.
    let c = Chart::new(a("A1"), a("F2"), |addr| {
      if addr.col == 0 {
        CellKind::Text
      } else {
        CellKind::Number
      }
    });
    assert!(c.by_rows && c.header && !c.labels, "{c:?}");
  }

  #[test]
  fn reads_data() {
    let c = Chart::new(a("A1"), a("C4"), table);
    let d = c.data(
      |addr| (addr.col > 0 && addr.row > 0 && addr != a("C3")).then_some(addr.row as f64),
      |addr| format!("{addr}"),
    );
    assert_eq!(d.categories, ["A2", "A3", "A4"]);
    assert_eq!(d.series.len(), 2);
    assert_eq!(d.series[0].name, "B1");
    assert_eq!(d.series[1].values, [Some(1.0), None, Some(3.0)]);
  }

  #[test]
  fn manual_bounds_override_the_automatic_range() {
    assert_eq!(bounded((2.0, 8.0), None, None), (2.0, 8.0));
    assert_eq!(bounded((2.0, 8.0), Some(0.0), Some(100.0)), (0.0, 100.0));
    assert_eq!(bounded((2.0, 8.0), Some(0.0), None), (0.0, 8.0));
    assert_eq!(bounded((2.0, 8.0), None, Some(5.0)), (2.0, 5.0));
    // A single bound beyond the data still gives min < max.
    assert_eq!(bounded((2.0, 8.0), Some(10.0), None), (10.0, 16.0));
    assert_eq!(bounded((2.0, 8.0), None, Some(-1.0)), (-7.0, -1.0));
    let mut s = Scale {
      value_min: Some(5.0),
      value_max: Some(5.0),
      ..Scale::default()
    };
    assert!(s.check().is_err());
    s.value_max = Some(6.0);
    s.x_min = Some(f64::NAN);
    assert!(s.check().is_err());
    s.x_min = None;
    assert!(s.check().is_ok());
  }

  #[test]
  fn strokes_have_the_same_width_in_every_direction() {
    // Ink of a line of length 80 and width 4, horizontal and diagonal: equal up to the ends.
    let ink = |pts: Vec<(f64, f64)>| {
      let mut buf = vec![255u8; 100 * 100 * 3];
      stroke(
        &mut buf,
        100,
        100,
        &Stroke {
          pts,
          width: 4.0,
          color: (0, 0, 0),
          clip: (0.0, 0.0, 100.0, 100.0),
          alpha: 1.0,
        },
      );
      buf.iter().map(|&v| (255 - v) as f64 / 255.0).sum::<f64>() / 3.0
    };
    let d = 80.0 / 2f64.sqrt();
    let flat = ink(vec![(10.0, 50.0), (90.0, 50.0)]);
    let diag = ink(vec![(10.0, 10.0), (10.0 + d, 10.0 + d)]);
    // 80 * 4 plus the round caps (pi * 2^2).
    let expected = 320.0 + std::f64::consts::PI * 4.0;
    // Within 3% (point sampling on the pixel grid; the diagonal runs through pixel centers).
    assert!((flat - expected).abs() < expected * 0.03, "{flat}");
    assert!((diag - expected).abs() < expected * 0.03, "{diag}");
    // A right-angle joint: the round outer corner adds a quarter disc (pi r^2 / 4), the
    // inner overlap (r^2) is inked once, not twice.
    let bent = ink(vec![(10.0, 50.0), (50.0, 50.0), (50.0, 90.0)]);
    let joint = std::f64::consts::PI - 4.0;
    assert!((bent - flat - joint).abs() < 0.5, "{bent} vs {flat}");
  }

  #[test]
  fn trendline_fits() {
    let close = |a: f64, b: f64| (a - b).abs() < 1e-9 * (1.0 + b.abs());
    // Exact data: coefficients come back and R² is 1.
    let line: Vec<_> = (1..=5).map(|x| (x as f64, 2.0 * x as f64 + 1.0)).collect();
    let f = Fit::new(Trend::Linear, &line).unwrap();
    assert!(
      close(f.a, 2.0) && close(f.b, 1.0) && close(f.r2, 1.0),
      "{f:?}"
    );
    assert_eq!(f.equation(), "y = 2x + 1");
    let through_zero: Vec<_> = (1..=5).map(|x| (x as f64, 1.5 * x as f64)).collect();
    assert_eq!(
      Fit::new(Trend::Linear, &through_zero).unwrap().equation(),
      "y = 1.5x"
    );
    let exp: Vec<_> = (0..5)
      .map(|x| (x as f64, 3.0 * (0.5 * x as f64).exp()))
      .collect();
    let f = Fit::new(Trend::Exponential, &exp).unwrap();
    assert!(close(f.a, 0.5) && close(f.b, 3.0), "{f:?}");
    assert_eq!(f.equation(), "y = 3e^(0.5x)");
    let log: Vec<_> = (1..6)
      .map(|x| (x as f64, 2.0 * (x as f64).ln() - 1.0))
      .collect();
    let f = Fit::new(Trend::Logarithmic, &log).unwrap();
    assert!(close(f.a, 2.0) && close(f.b, -1.0), "{f:?}");
    assert_eq!(f.equation(), "y = 2 ln(x) - 1");
    let pow: Vec<_> = (1..6)
      .map(|x| (x as f64, 4.0 * (x as f64).powf(1.5)))
      .collect();
    let f = Fit::new(Trend::Power, &pow).unwrap();
    assert!(close(f.a, 1.5) && close(f.b, 4.0), "{f:?}");
    let poly: Vec<_> = (0..6)
      .map(|x| {
        let x = x as f64 + 100.0;
        (x, 0.5 * x * x - 3.0 * x + 2.0)
      })
      .collect();
    let f = Fit::new(Trend::Polynomial, &poly).unwrap();
    assert!(
      (f.a - 0.5).abs() < 1e-6 && (f.b + 3.0).abs() < 1e-4,
      "{f:?}"
    );
    assert!(close(f.eval(103.0).unwrap(), poly[3].1));
    // Noisy data: R² like the usual RSQ (x 1..5, y 2,4,5,4,5 -> 0.6).
    let noisy = [(1.0, 2.0), (2.0, 4.0), (3.0, 5.0), (4.0, 4.0), (5.0, 5.0)];
    let f = Fit::new(Trend::Linear, &noisy).unwrap();
    assert!(
      close(f.r2, 0.6) && close(f.a, 0.6) && close(f.b, 2.2),
      "{f:?}"
    );
    // Not possible: logarithms of values <= 0, too few points, equal x.
    assert!(Fit::new(Trend::Exponential, &[(1.0, 1.0), (2.0, -1.0)]).is_none());
    assert!(Fit::new(Trend::Logarithmic, &[(0.0, 1.0), (2.0, 1.0)]).is_none());
    assert!(Fit::new(Trend::Polynomial, &line[..2]).is_none());
    assert!(Fit::new(Trend::Linear, &[(1.0, 1.0), (1.0, 2.0)]).is_none());
    assert!(Fit::new(Trend::None, &line).is_none());
    // Logarithmic and power fits have no value for x <= 0.
    assert_eq!(Fit::new(Trend::Power, &pow).unwrap().eval(-1.0), None);
    assert_eq!(sig(1234.5678), "1235");
    assert_eq!(sig(0.012345), "0.01235");
    assert_eq!(sig(-2.5), "-2.5");
    assert_eq!(sig(1.5e7), "1.500e7");
  }

  #[test]
  fn histogram_bins() {
    let s = |v: &[f64]| Series {
      name: String::new(),
      values: v.iter().map(|x| Some(*x)).collect(),
    };
    // Given width: bins start at a multiple of it; the maximum falls in the last bin.
    let h = histogram(&[s(&[1.0, 2.0, 2.5, 7.0, 9.99])], Some(2.0)).unwrap();
    assert_eq!((h.start, h.w), (0.0, 2.0));
    assert_eq!(h.counts[0], [1.0, 2.0, 0.0, 1.0, 1.0]);
    // Shared bins across series.
    let h = histogram(&[s(&[1.0]), s(&[5.0, 5.5])], Some(1.0)).unwrap();
    assert_eq!((h.start, h.bins()), (1.0, 5));
    assert_eq!(h.counts[1], [0.0, 0.0, 0.0, 0.0, 2.0]);
    // Automatic: Scott's rule rounded to a nice number.
    let vals: Vec<f64> = (0..100).map(|i| i as f64).collect();
    let h = histogram(&[s(&vals)], None).unwrap();
    // sd = 29.01, 3.5 sd / 100^(1/3) = 21.9 -> 25.
    assert_eq!(h.w, 25.0);
    assert_eq!(h.counts[0].iter().sum::<f64>(), 100.0);
    // All equal: one bin; nothing: no histogram.
    assert_eq!(histogram(&[s(&[3.0, 3.0])], None).unwrap().bins(), 1);
    assert!(histogram(&[s(&[])], None).is_none());
    // Too many bins are limited.
    let h = histogram(&[s(&[0.0, 1e6])], Some(1.0)).unwrap();
    assert!(h.bins() <= MAX_BINS + 1, "{}", h.bins());
    assert_eq!((nice(21.9), nice(0.3), nice(1.0)), (25.0, 0.5, 1.0));
  }

  #[test]
  fn numbers_in_cell_formats() {
    let nf = NumFormats::default();
    let plain = |v: f64| tick(&v);
    assert_eq!(nf.show(2.5, &Format::default(), plain), "2.5");
    let money = Format {
      number: Some(NumberKind::Currency),
      ..Default::default()
    };
    assert_eq!(nf.show(1200.0, &money, plain), "$1,200.00");
    let pct = Format {
      number: Some(NumberKind::Percent),
      ..Default::default()
    };
    assert_eq!(nf.show(0.25, &pct, plain), "25%");
    let date = Format {
      number: Some(NumberKind::Date),
      ..Default::default()
    };
    assert_eq!(nf.show(46371.0, &date, plain), "2026-12-15");
    let two = Format {
      decimals: Some(2),
      ..Default::default()
    };
    assert_eq!(nf.show(3.0, &two, plain), "3.00");
    // Log axes: formatted powers of ten.
    assert_eq!(nf.log_tick(&3.0, 4.0, &money), "$1,000.00");
    assert_eq!(nf.log_tick(&8.0, 4.0, &Format::default()), "1e8");
  }

  #[test]
  fn log_ticks() {
    assert_eq!(log_tick(&2.0, 4.0), "100");
    assert_eq!(log_tick(&-2.0, 4.0), "0.01");
    assert_eq!(log_tick(&7.0, 4.0), "1e7");
    assert_eq!(log_tick(&0.5, 4.0), "", "between decades on a wide axis");
    assert_eq!(log_tick(&0.5, 1.0), "3.162", "narrow axis");
  }

  #[test]
  fn moving_averages_and_error_bars() {
    let pts: Vec<(f64, f64)> = (1..=5).map(|x| (x as f64, (x * x) as f64)).collect();
    assert_eq!(
      moving_average(&pts, 2),
      [(2.0, 2.5), (3.0, 6.5), (4.0, 12.5), (5.0, 20.5)]
    );
    assert_eq!(moving_average(&pts, 5), [(5.0, 11.0)]);
    assert!(moving_average(&pts[..1], 2).is_empty());
    let v = [Some(2.0), None, Some(4.0), Some(6.0)];
    assert_eq!(
      ErrorBars::Fixed.sizes(None, &v),
      [Some(1.0), None, Some(1.0), Some(1.0)]
    );
    assert_eq!(ErrorBars::Percent.sizes(Some(50.0), &v)[2], Some(2.0));
    // Sample standard deviation of 2, 4, 6 is 2; standard error 2 / sqrt(3).
    assert_eq!(ErrorBars::StdDev.sizes(Some(2.0), &v)[0], Some(4.0));
    let se = ErrorBars::StdErr.sizes(None, &v)[3].unwrap();
    assert!((se - 2.0 / 3f64.sqrt()).abs() < 1e-12);
    assert_eq!(ErrorBars::None.sizes(None, &v), [None, None, None, None]);
  }

  #[test]
  fn data_range_text_with_sheets() {
    let mut c = Chart::new(a("A1"), a("C10"), |_| CellKind::Number);
    assert_eq!(c.data_range_text(), "A1:C10");
    c.data_sheet = Some("My Data".into());
    assert_eq!(c.data_range_text(), "'My Data'!A1:C10");
    assert_eq!(
      parse_data_range("'My Data'!A1:C10"),
      Some((Some("My Data".into()), a("A1"), a("C10")))
    );
    assert_eq!(
      parse_data_range("data!c3:a1"),
      Some((Some("data".into()), a("A1"), a("C3")))
    );
    c.data_sheet = Some(String::new());
    assert_eq!(c.data_range_text(), "#REF!A1:C10");
    assert_eq!(
      parse_data_range("#REF!A1:C10"),
      Some((Some(String::new()), a("A1"), a("C10")))
    );
    assert_eq!(parse_data_range("B2"), Some((None, a("B2"), a("B2"))));
    assert!(parse_data_range("A1:").is_none());
  }

  #[test]
  fn box_plot_statistics() {
    // numpy.percentile([1..9, 30]) -> q1 3.25, median 5.5, q3 7.75; 30 is an outlier.
    let v: Vec<f64> = (1..=9).map(f64::from).chain([30.0]).collect();
    let st = box_stats(&v).unwrap();
    assert_eq!((st.q1, st.median, st.q3), (3.25, 5.5, 7.75));
    assert_eq!((st.low, st.high), (1.0, 9.0));
    assert_eq!(st.outliers, [30.0]);
    let one = box_stats(&[4.0]).unwrap();
    assert_eq!((one.q1, one.median, one.high), (4.0, 4.0, 4.0));
    assert!(box_stats(&[]).is_none());
  }

  #[test]
  fn waterfall_running_total() {
    let d = ChartData {
      categories: ["Start", "Sales", "Costs", "Subtotal", "Tax", "Total"]
        .map(String::from)
        .to_vec(),
      xs: vec![],
      series: vec![Series {
        name: String::new(),
        values: vec![
          Some(100.0),
          Some(50.0),
          Some(-30.0),
          Some(999.0),
          None,
          Some(0.0),
        ],
      }],
    };
    let (segs, kinds) = waterfall(&d);
    assert_eq!(segs[0], Some((0.0, 100.0)));
    assert_eq!(segs[2], Some((150.0, 120.0)));
    assert_eq!(kinds[2], Some(WaterfallBar::Decrease));
    // "Subtotal" shows the running total; its own value is not added.
    assert_eq!(
      (segs[3], kinds[3]),
      (Some((0.0, 120.0)), Some(WaterfallBar::Total))
    );
    assert_eq!((segs[4], kinds[4]), (None, None), "empty cell: no bar");
    assert_eq!(segs[5], Some((0.0, 120.0)));
  }

  #[test]
  fn dashes_follow_the_line() {
    // 0..20 along x, dashes of 4 with gaps of 2: 0-4, 6-10, 12-16, 18-20.
    let d = dashes(&[(0.0, 0.0), (7.0, 0.0), (20.0, 0.0)], 4.0, 2.0);
    let spans: Vec<(f64, f64)> = d.iter().map(|p| (p[0].0, p[p.len() - 1].0)).collect();
    assert_eq!(spans, [(0.0, 4.0), (6.0, 10.0), (12.0, 16.0), (18.0, 20.0)]);
    assert_eq!(
      d[1],
      [(6.0, 0.0), (7.0, 0.0), (10.0, 0.0)],
      "keeps the corner"
    );
  }

  fn segment_data(values: &[&[Option<f64>]]) -> ChartData {
    let n = values[0].len();
    ChartData {
      categories: (0..n).map(|i| i.to_string()).collect(),
      xs: vec![None; n],
      series: values
        .iter()
        .map(|v| Series {
          name: String::new(),
          values: v.to_vec(),
        })
        .collect(),
    }
  }

  #[test]
  fn stacking_segments() {
    let d = segment_data(&[
      &[Some(1.0), Some(2.0)],
      &[Some(3.0), None],
      &[Some(-1.0), Some(2.0)],
    ]);
    let none = segments(&d, ChartKind::Column, Stacking::None);
    assert_eq!(none[1], [Some((0.0, 3.0)), None]);
    // Stacked bars: positives up, negatives down from 0; gaps stay gaps.
    let st = segments(&d, ChartKind::Column, Stacking::Stacked);
    assert_eq!(st[0], [Some((0.0, 1.0)), Some((0.0, 2.0))]);
    assert_eq!(st[1], [Some((1.0, 4.0)), None]);
    assert_eq!(st[2], [Some((0.0, -1.0)), Some((2.0, 4.0))]);
    // Percent: shares of the absolute total (5 and 4).
    let pc = segments(&d, ChartKind::Bar, Stacking::Percent);
    assert_eq!(pc[1][0], Some((20.0, 80.0)));
    assert_eq!(pc[2][1], Some((50.0, 100.0)));
    // Areas: gaps count as 0, values simply add up.
    let ar = segments(&d, ChartKind::Area, Stacking::Stacked);
    assert_eq!(ar[1][1], Some((2.0, 2.0)));
    assert_eq!(ar[2][0], Some((4.0, 3.0)));
    // Stacking is ignored for lines.
    assert_eq!(
      segments(&d, ChartKind::Line, Stacking::Stacked)[1][0],
      Some((0.0, 3.0))
    );
  }

  fn sample() -> ChartData {
    ChartData {
      categories: (1..=12).map(|m| format!("M{m}")).collect(),
      xs: (1..=12).map(|x| Some(x as f64)).collect(),
      series: vec![
        Series {
          name: "Sales".into(),
          values: (1..=12)
            .map(|x| Some((x as f64).sin() * 10.0 + 12.0))
            .collect(),
        },
        Series {
          name: "Cost".into(),
          values: (1..=12)
            .map(|x| (x != 5).then_some(x as f64 * 1.5))
            .collect(),
        },
      ],
    }
  }

  fn render(name: &str, c: &Chart, data: ChartData) {
    let job = c.job(data, (600, 360), 18, ChartColors::default());
    let png = job.png().unwrap();
    assert!(png.starts_with(b"\x89PNG"), "{name}");
    if let Ok(dir) = std::env::var("CALCRS_CHART_DUMP") {
      std::fs::write(format!("{dir}/{name}.png"), png).unwrap();
    }
  }

  #[test]
  fn renders_every_kind() {
    let mut c = Chart::new(a("A1"), a("C13"), table);
    c.title = "Monthly".into();
    for kind in ChartKind::ALL {
      c.kind = kind;
      render(kind.name(), &c, sample());
    }
    // Options: stacking, markers, axis titles, manual bounds cutting off data.
    c.x_title = "Month".into();
    c.y_title = "Amount".into();
    for kind in [ChartKind::Column, ChartKind::Bar, ChartKind::Area] {
      c.kind = kind;
      for st in [Stacking::Stacked, Stacking::Percent] {
        c.stacking = st;
        render(&format!("{}-{}", kind.name(), st.name()), &c, sample());
      }
    }
    c.stacking = Stacking::None;
    c.kind = ChartKind::Line;
    c.markers = true;
    c.scale.value_min = Some(5.0);
    c.scale.value_max = Some(20.0);
    render("line-markers-bounds", &c, sample());
    // Empty data and a pie without positive values still render.
    let empty = ChartData {
      categories: vec![],
      xs: vec![],
      series: vec![],
    };
    render("empty", &c, empty.clone());
    c.kind = ChartKind::Pie;
    render("pie-empty", &c, empty);
    // Combo: columns on the left, a line on the right axis with its own scale.
    let mut data = sample();
    data.series.push(Series {
      name: "Margin".into(),
      values: (1..=12).map(|x| Some(0.1 + x as f64 * 0.02)).collect(),
    });
    c.kind = ChartKind::Combo;
    c.scale = Scale::default();
    c.y_title = "Amount".into();
    c.y2_title = "Margin".into();
    render("combo", &c, data.clone());
    // All on the right: drawn with one axis.
    c.combo = vec![
      SeriesStyle {
        line: true,
        right: true,
      };
      3
    ];
    render("combo-right-only", &c, data);
    // Data labels, log scale, scatter lines, histogram.
    c.trend = Trend::None;
    c.trend_equation = false;
    c.data_labels = true;
    c.kind = ChartKind::Column;
    render("column-labels", &c, sample());
    c.stacking = Stacking::Stacked;
    render("column-stacked-labels", &c, sample());
    c.stacking = Stacking::None;
    c.kind = ChartKind::Line;
    c.markers = true;
    render("line-labels", &c, sample());
    c.markers = false;
    c.data_labels = false;
    let mut growth = sample();
    growth.series[0].values = (0..12).map(|x| Some(3f64.powi(x))).collect();
    c.kind = ChartKind::Line;
    c.log_scale = true;
    render("line-log", &c, growth.clone());
    c.kind = ChartKind::Column;
    render("column-log", &c, growth);
    c.log_scale = false;
    c.kind = ChartKind::Scatter;
    c.lines = true;
    render("scatter-lines", &c, sample());
    c.lines = false;
    let mut normal = sample();
    normal.series[0].values = (0..200)
      .map(|i| {
        // A rough bell shape without randomness.
        let u = (i as f64 * 0.618).fract();
        let v = ((i * 7) as f64 * 0.414).fract();
        Some(50.0 + 10.0 * (u + v - 1.0) * 2.0)
      })
      .collect();
    normal.series.truncate(1);
    c.kind = ChartKind::Histogram;
    c.data_labels = true;
    render("histogram", &c, normal);
    c.data_labels = false;
    // Number formats: currency values, percent on the right axis, dates on scatter x.
    let money = Format {
      number: Some(NumberKind::Currency),
      ..Default::default()
    };
    let pct = Format {
      number: Some(NumberKind::Percent),
      ..Default::default()
    };
    let mut job = {
      let mut c = c.clone();
      c.kind = ChartKind::Combo;
      c.data_labels = true;
      let mut data = sample();
      data.series.push(Series {
        name: "Margin".into(),
        values: (1..=12).map(|x| Some(0.1 + x as f64 * 0.02)).collect(),
      });
      c.job(data, (600, 360), 18, ChartColors::default())
    };
    job.formats.series = vec![money, money, pct];
    let png = job.png().unwrap();
    if let Ok(dir) = std::env::var("CALCRS_CHART_DUMP") {
      std::fs::write(format!("{dir}/combo-formats.png"), png).unwrap();
    }
    let mut dates = sample();
    dates.xs = (0..12).map(|i| Some(46357.0 + 7.0 * i as f64)).collect();
    let mut sc = c.clone();
    sc.kind = ChartKind::Scatter;
    sc.data_labels = false;
    let mut job = sc.job(dates, (600, 360), 18, ChartColors::default());
    job.formats.x = Format {
      number: Some(NumberKind::Date),
      ..Default::default()
    };
    job.formats.series = vec![money, money];
    let png = job.png().unwrap();
    if let Ok(dir) = std::env::var("CALCRS_CHART_DUMP") {
      std::fs::write(format!("{dir}/scatter-dates.png"), png).unwrap();
    }
    // The five newest types.
    let mut nc = Chart::new(a("A1"), a("C13"), table);
    nc.title = "New types".into();
    let mut bub = sample();
    bub.series[1].name = "Size".into();
    bub.series[1].values = (1..=12).map(|x| Some((x * x) as f64)).collect();
    nc.kind = ChartKind::Bubble;
    nc.data_labels = false;
    render("bubble", &nc, bub);
    nc.kind = ChartKind::Doughnut;
    render("doughnut", &nc, sample());
    let mut boxes = sample();
    boxes.series[0].values.push(Some(60.0));
    boxes.categories.push("M13".into());
    boxes.series[1].values.push(Some(3.0));
    nc.kind = ChartKind::BoxPlot;
    nc.data_labels = true;
    render("box", &nc, boxes);
    let wf = ChartData {
      categories: ["Start", "Sales", "Service", "Costs", "Tax", "Total"]
        .map(String::from)
        .to_vec(),
      xs: vec![],
      series: vec![Series {
        name: "Cash".into(),
        values: vec![
          Some(100.0),
          Some(60.0),
          Some(25.0),
          Some(-70.0),
          Some(-20.0),
          None,
        ],
      }],
    };
    nc.kind = ChartKind::Waterfall;
    render("waterfall", &nc, wf);
    nc.kind = ChartKind::Radar;
    nc.data_labels = false;
    nc.markers = true;
    let mut radar = sample();
    radar.categories.truncate(6);
    for s in &mut radar.series {
      s.values.truncate(6);
    }
    radar.series[1].values[4] = Some(9.0);
    render("radar", &nc, radar);
    // Too few spokes or no numbers: a note instead.
    let mut two = sample();
    two.categories.truncate(2);
    render("radar-empty", &nc, two);
    // Error bars, steps, moving average, legend outside, series colors.
    let mut oc = Chart::new(a("A1"), a("C13"), table);
    oc.title = "Options".into();
    oc.kind = ChartKind::Column;
    oc.error_bars = ErrorBars::Percent;
    oc.scale.error_amount = Some(15.0);
    oc.legend_pos = LegendPos::Right;
    oc.series_colors = vec![Some(2), Some(3)];
    render("column-errors-right", &oc, sample());
    oc.kind = ChartKind::Line;
    oc.error_bars = ErrorBars::None;
    oc.steps = true;
    oc.markers = true;
    oc.legend_pos = LegendPos::Bottom;
    oc.series_colors.clear();
    render("line-steps-bottom", &oc, sample());
    oc.kind = ChartKind::Scatter;
    oc.steps = false;
    oc.trend = Trend::MovingAverage;
    oc.period = 3;
    oc.legend_pos = LegendPos::LowerRight;
    oc.error_bars = ErrorBars::StdErr;
    render("scatter-movavg", &oc, sample());
    // Gridlines: value axis (horizontal bars: vertical lines), both axes.
    c.combo.clear();
    c.y2_title.clear();
    c.grid = Grid::Value;
    c.kind = ChartKind::Column;
    render("column-grid", &c, sample());
    c.kind = ChartKind::Bar;
    render("bar-grid", &c, sample());
    c.grid = Grid::Both;
    c.kind = ChartKind::Scatter;
    render("scatter-grid", &c, sample());
    c.grid = Grid::None;
    // Scatter with trendlines (with equations, and a power fit).
    c.kind = ChartKind::Scatter;
    c.combo.clear();
    c.y2_title.clear();
    c.trend = Trend::Linear;
    c.trend_equation = true;
    render("scatter-trend", &c, sample());
    c.trend = Trend::Polynomial;
    c.trend_equation = false;
    render("scatter-poly", &c, sample());
  }
}
