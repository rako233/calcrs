//! Printing to PDF (see CLAUDE.md "Print to PDF"): a sheet range laid out on A4 pages and
//! written as a PDF by hand. Text uses the base-14 Helvetica fonts (WinAnsi encoding, no
//! embedded font); charts are RGB images; streams are Flate-compressed.

use std::fmt::Write as _;

use crate::address::CellAddr;
use crate::format::{Align, Color, NumberSettings, display_value};
use crate::value::Value;
use crate::workbook::Workbook;

/// A4 in points.
const A4: (f32, f32) = (595.28, 841.89);
const MARGIN: f32 = 36.0;
/// Space for the header and footer line inside the margins.
const HEADER: f32 = 18.0;
const FONT: f32 = 9.0;
/// One screen column (a digit's width at 9 pt) and one row.
pub const CHAR_PT: f32 = 5.0;
pub const ROW_PT: f32 = 12.0;
const PAD: f32 = 2.0;

// ---- fonts

#[derive(Clone, Copy, PartialEq)]
enum Font {
  Regular,
  Bold,
  Italic,
  BoldItalic,
}

impl Font {
  fn of(bold: bool, italic: bool) -> Self {
    match (bold, italic) {
      (false, false) => Font::Regular,
      (true, false) => Font::Bold,
      (false, true) => Font::Italic,
      (true, true) => Font::BoldItalic,
    }
  }

  fn res(self) -> &'static str {
    match self {
      Font::Regular => "F1",
      Font::Bold => "F2",
      Font::Italic => "F3",
      Font::BoldItalic => "F4",
    }
  }

  fn bold(self) -> bool {
    matches!(self, Font::Bold | Font::BoldItalic)
  }
}

/// Glyph widths (1/1000 em) of Helvetica and Helvetica-Bold for ASCII 32..=126 (from the
/// Adobe AFM files; the oblique faces have the same widths).
const HELVETICA: [u16; 95] = [
  278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556,
  556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667,
  611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667,
  667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500,
  222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];
const HELVETICA_BOLD: [u16; 95] = [
  278, 333, 474, 556, 556, 889, 722, 238, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556,
  556, 556, 556, 556, 556, 556, 556, 333, 333, 584, 584, 584, 611, 975, 722, 722, 722, 722, 667,
  611, 778, 722, 278, 556, 722, 611, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667,
  667, 611, 333, 278, 333, 584, 556, 333, 556, 611, 556, 611, 556, 333, 611, 611, 278, 278, 556,
  278, 889, 611, 611, 611, 611, 389, 556, 333, 611, 556, 778, 556, 556, 500, 389, 280, 389, 584,
];

/// The WinAnsi byte of a character (`?` when it has none).
fn win_ansi(c: char) -> u8 {
  match c as u32 {
    0x20..=0x7e | 0xa0..=0xff => c as u8,
    _ => match c {
      '€' => 0x80,
      '‚' => 0x82,
      '„' => 0x84,
      '…' => 0x85,
      '‘' => 0x91,
      '’' => 0x92,
      '“' => 0x93,
      '”' => 0x94,
      '•' => 0x95,
      '–' => 0x96,
      '—' => 0x97,
      '™' => 0x99,
      _ => b'?',
    },
  }
}

/// Width of a WinAnsi byte in 1/1000 em.
fn byte_width(b: u8, bold: bool) -> u16 {
  let table = if bold { &HELVETICA_BOLD } else { &HELVETICA };
  let ascii = |c: u8| table[(c - 32) as usize];
  match b {
    32..=126 => ascii(b),
    0x80 | 0x96 => 556,
    0x85 | 0x97 => 1000,
    0x91 | 0x92 | 0x82 => 278,
    0x93 | 0x94 | 0x84 => {
      if bold {
        500
      } else {
        333
      }
    }
    0x95 => 350,
    0x99 => 1000,
    0xa0 => 278,
    0xd7 | 0xf7 | 0xb1 | 0xac => 584,
    0xb0 => 400,
    0xa9 | 0xae => 737,
    0xbc..=0xbe => 834,
    0xc6 => 1000,
    0xe6 => 889,
    0xdf => 611,
    // Accented letters: the width of their base letter.
    0xc0..=0xff => {
      let base = "AAAAAAACEEEEIIIIDNOOOOOxOUUUUYPsaaaaaaaceeeeiiiidnooooo/ouuuuypy";
      ascii(base.as_bytes()[(b - 0xc0) as usize])
    }
    _ => 556,
  }
}

fn text_width(s: &str, font: Font, size: f32) -> f32 {
  s.chars()
    .map(|c| f32::from(byte_width(win_ansi(c), font.bold())))
    .sum::<f32>()
    * size
    / 1000.0
}

/// A PDF literal string `(...)` in WinAnsi.
fn pdf_string(s: &str) -> String {
  let mut out = String::from("(");
  for c in s.chars() {
    match win_ansi(c) {
      b'(' => out.push_str("\\("),
      b')' => out.push_str("\\)"),
      b'\\' => out.push_str("\\\\"),
      b @ 32..=126 => out.push(b as char),
      b => {
        let _ = write!(out, "\\{b:03o}");
      }
    }
  }
  out.push(')');
  out
}

// ---- pages

/// An RGB image placed on a page.
pub struct Image {
  pub px_w: u32,
  pub px_h: u32,
  pub rgb: Vec<u8>,
}

/// One page: size, content stream (top-down coordinates are converted when drawing) and
/// images (`/Im<n>`).
struct Page {
  w: f32,
  h: f32,
  ops: String,
  images: Vec<Image>,
}

impl Page {
  fn new(w: f32, h: f32) -> Self {
    Self {
      w,
      h,
      ops: String::new(),
      images: Vec::new(),
    }
  }

  fn color(&mut self, (r, g, b): (u8, u8, u8), fill: bool) {
    let f = |v: u8| f32::from(v) / 255.0;
    let op = if fill { "rg" } else { "RG" };
    let _ = writeln!(self.ops, "{:.3} {:.3} {:.3} {op}", f(r), f(g), f(b));
  }

  /// A filled rectangle; `y` is the top edge from the page top.
  fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, rgb: (u8, u8, u8)) {
    self.color(rgb, true);
    let _ = writeln!(self.ops, "{x:.2} {:.2} {w:.2} {h:.2} re f", self.h - y - h);
  }

  fn line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, width: f32, rgb: (u8, u8, u8)) {
    self.color(rgb, false);
    let _ = writeln!(
      self.ops,
      "{width:.2} w {x1:.2} {:.2} m {x2:.2} {:.2} l S",
      self.h - y1,
      self.h - y2
    );
  }

  /// Text with its baseline at `y` (from the top).
  fn text(&mut self, x: f32, y: f32, s: &str, font: Font, size: f32, rgb: (u8, u8, u8)) {
    self.color(rgb, true);
    let _ = writeln!(
      self.ops,
      "BT /{} {size} Tf {x:.2} {:.2} Td {} Tj ET",
      font.res(),
      self.h - y,
      pdf_string(s)
    );
  }

  /// Start clipping to a rectangle (until `end_clip`).
  fn clip(&mut self, x: f32, y: f32, w: f32, h: f32) {
    let _ = writeln!(
      self.ops,
      "q {x:.2} {:.2} {w:.2} {h:.2} re W n",
      self.h - y - h
    );
  }

  fn end_clip(&mut self) {
    self.ops.push_str("Q\n");
  }

  fn image(&mut self, x: f32, y: f32, w: f32, h: f32, img: Image) {
    let n = self.images.len();
    self.images.push(img);
    let _ = writeln!(
      self.ops,
      "q {w:.2} 0 0 {h:.2} {x:.2} {:.2} cm /Im{n} Do Q",
      self.h - y - h
    );
  }
}

fn deflate(data: &[u8]) -> Vec<u8> {
  miniz_oxide::deflate::compress_to_vec_zlib(data, 6)
}

/// Write the pages as a PDF file.
fn write_pdf(pages: Vec<Page>, title: &str) -> Vec<u8> {
  let mut out: Vec<u8> = b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n".to_vec();
  let mut offsets: Vec<usize> = Vec::new();
  // Objects: 1 catalog, 2 page tree, 3 info, 4..=7 fonts, then per page: page, content,
  // images.
  let mut objects: Vec<Vec<u8>> = Vec::new();
  let mut page_ids = Vec::new();
  let mut next = 8;
  let mut body: Vec<Vec<u8>> = Vec::new();
  for page in pages {
    let page_id = next;
    let content_id = next + 1;
    let first_image = next + 2;
    next += 2 + page.images.len();
    page_ids.push(page_id);
    let xobjects: String = (0..page.images.len())
      .map(|i| format!("/Im{i} {} 0 R ", first_image + i))
      .collect();
    body.push(
      format!(
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {:.2} {:.2}] /Resources << /Font << /F1 4 0 R /F2 5 0 R /F3 6 0 R /F4 7 0 R >> /XObject << {xobjects}>> >> /Contents {content_id} 0 R >>",
        page.w, page.h
      )
      .into_bytes(),
    );
    body.push(stream(&[], &deflate(page.ops.as_bytes())));
    for img in &page.images {
      let dict = format!(
        "/Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8 ",
        img.px_w, img.px_h
      );
      body.push(stream(dict.as_bytes(), &deflate(&img.rgb)));
    }
  }
  let kids: String = page_ids.iter().map(|id| format!("{id} 0 R ")).collect();
  objects.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
  objects.push(
    format!(
      "<< /Type /Pages /Kids [{kids}] /Count {} >>",
      page_ids.len()
    )
    .into_bytes(),
  );
  objects.push(format!("<< /Title {} /Producer (calcrs) >>", pdf_string(title)).into_bytes());
  for name in [
    "Helvetica",
    "Helvetica-Bold",
    "Helvetica-Oblique",
    "Helvetica-BoldOblique",
  ] {
    objects.push(
      format!("<< /Type /Font /Subtype /Type1 /BaseFont /{name} /Encoding /WinAnsiEncoding >>")
        .into_bytes(),
    );
  }
  objects.extend(body);
  for (i, obj) in objects.iter().enumerate() {
    offsets.push(out.len());
    out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
    out.extend_from_slice(obj);
    out.extend_from_slice(b"\nendobj\n");
  }
  let xref = out.len();
  let mut tail = format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1);
  for o in &offsets {
    let _ = writeln!(tail, "{o:010} 00000 n ");
  }
  let _ = write!(
    tail,
    "trailer\n<< /Size {} /Root 1 0 R /Info 3 0 R >>\nstartxref\n{xref}\n%%EOF\n",
    objects.len() + 1
  );
  out.extend_from_slice(tail.as_bytes());
  out
}

fn stream(dict: &[u8], data: &[u8]) -> Vec<u8> {
  let mut s = b"<< ".to_vec();
  s.extend_from_slice(dict);
  s.extend_from_slice(
    format!("/Filter /FlateDecode /Length {} >>\nstream\n", data.len()).as_bytes(),
  );
  s.extend_from_slice(data);
  s.extend_from_slice(b"\nendstream");
  s
}

// ---- sheet layout

/// A chart to print: anchor cell, size in screen columns x rows, and its image.
pub struct ChartImage {
  pub anchor: CellAddr,
  pub cols: u16,
  pub rows: u16,
  pub image: Image,
}

/// What to print.
pub struct PrintJob<'a> {
  pub book: &'a Workbook,
  pub sheet: usize,
  pub lo: CellAddr,
  pub hi: CellAddr,
  pub numbers: &'a NumberSettings,
  /// Header text (left: the sheet name; right: e.g. the file name).
  pub title: String,
  pub charts: Vec<ChartImage>,
  pub settings: &'a PrintSettings,
}

/// Paper sizes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Paper {
  #[default]
  A4,
  Letter,
  Legal,
  A3,
}

impl Paper {
  pub const ALL: [Paper; 4] = [Paper::A4, Paper::Letter, Paper::Legal, Paper::A3];

  pub fn name(self) -> &'static str {
    match self {
      Paper::A4 => "a4",
      Paper::Letter => "letter",
      Paper::Legal => "legal",
      Paper::A3 => "a3",
    }
  }

  pub fn parse(s: &str) -> Option<Self> {
    Self::ALL
      .into_iter()
      .find(|p| p.name().eq_ignore_ascii_case(s.trim()))
  }

  /// Portrait width and height in points.
  pub fn size(self) -> (f32, f32) {
    match self {
      Paper::A4 => A4,
      Paper::Letter => (612.0, 792.0),
      Paper::Legal => (612.0, 1008.0),
      Paper::A3 => (841.89, 1190.55),
    }
  }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Orientation {
  /// Landscape when the columns are wider than a portrait page.
  #[default]
  Auto,
  Portrait,
  Landscape,
}

impl Orientation {
  pub const ALL: [Orientation; 3] = [
    Orientation::Auto,
    Orientation::Portrait,
    Orientation::Landscape,
  ];

  pub fn name(self) -> &'static str {
    match self {
      Orientation::Auto => "auto",
      Orientation::Portrait => "portrait",
      Orientation::Landscape => "landscape",
    }
  }

  pub fn parse(s: &str) -> Option<Self> {
    Self::ALL
      .into_iter()
      .find(|o| o.name().eq_ignore_ascii_case(s.trim()))
  }
}

/// Page setup of a sheet (stored with it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrintSettings {
  pub paper: Paper,
  pub orientation: Orientation,
  /// Scale down so all columns fit the page width.
  pub fit_width: bool,
  /// Rows (0-based, first..=last) printed on top of every page.
  pub repeat_rows: Option<(u32, u32)>,
  /// Row numbers and column letters.
  pub headings: bool,
  pub gridlines: bool,
  /// What is printed when nothing is selected (`None` = the used area).
  pub area: Option<(CellAddr, CellAddr)>,
}

impl Default for PrintSettings {
  fn default() -> Self {
    Self {
      paper: Paper::A4,
      orientation: Orientation::Auto,
      fit_width: false,
      repeat_rows: None,
      headings: false,
      gridlines: true,
      area: None,
    }
  }
}

const BLACK: (u8, u8, u8) = (0, 0, 0);
const GRID: (u8, u8, u8) = (208, 208, 208);

fn rgb(c: Option<Color>) -> Option<(u8, u8, u8)> {
  match c {
    None | Some(Color::Default) => None,
    Some(c) => Some(crate::conditional::rgb(c)),
  }
}

/// Lay the range out on pages (down, then across; landscape when it is wider than a
/// portrait page) and return the PDF and the number of pages.
pub fn print(job: PrintJob) -> (Vec<u8>, usize) {
  let wb = job.book;
  let sheet = job.sheet;
  let ps = job.settings;
  let cols: Vec<(u32, f32)> = (job.lo.col..=job.hi.col)
    .filter(|c| !wb.col_hidden(sheet, *c))
    .map(|c| (c, f32::from(wb.col_width(sheet, c)) * CHAR_PT))
    .collect();
  let rows: Vec<u32> = (job.lo.row..=job.hi.row)
    .filter(|r| !wb.row_hidden(sheet, *r))
    .collect();
  let repeat: Vec<u32> = ps
    .repeat_rows
    .map(|(a, b)| (a..=b).filter(|r| !wb.row_hidden(sheet, *r)).collect())
    .unwrap_or_default();
  let (head_w, head_h) = if ps.headings {
    (6.0 * CHAR_PT, ROW_PT)
  } else {
    (0.0, 0.0)
  };
  let total_w: f32 = cols.iter().map(|c| c.1).sum::<f32>() + head_w;
  let (pw0, ph0) = ps.paper.size();
  let landscape = match ps.orientation {
    Orientation::Auto => total_w > pw0 - 2.0 * MARGIN,
    Orientation::Portrait => false,
    Orientation::Landscape => true,
  };
  let (pw, ph) = if landscape { (ph0, pw0) } else { (pw0, ph0) };
  // Fit to width: the cells are laid out on a larger page and scaled down.
  let scale = if ps.fit_width {
    ((pw - 2.0 * MARGIN) / total_w).min(1.0)
  } else {
    1.0
  };
  let (vw, vh) = (pw / scale, ph / scale);
  let (m, hdr) = (MARGIN / scale, HEADER / scale);
  let area_w = vw - 2.0 * m - head_w;
  let area_h = vh - 2.0 * m - 2.0 * hdr - head_h;
  // Column blocks that fit the page width (at least one column each).
  let mut blocks: Vec<Vec<(u32, f32)>> = vec![Vec::new()];
  let mut used = 0.0;
  for &c in &cols {
    let block = blocks.last_mut().expect("one block");
    if !block.is_empty() && used + c.1 > area_w {
      blocks.push(vec![c]);
      used = c.1;
    } else {
      block.push(c);
      used += c.1;
    }
  }
  // Row chunks that fit the page height (rows are `row_height` lines tall); repeated rows
  // above a chunk are printed on top of it.
  let rh = |r: u32| f32::from(wb.row_height(sheet, r)) * ROW_PT;
  let mut chunks: Vec<Vec<u32>> = Vec::new();
  let mut i = 0;
  while i < rows.len() {
    let mut page: Vec<u32> = repeat
      .iter()
      .copied()
      .filter(|r| *r < rows[i] && !rows[i..].contains(r))
      .collect();
    let mut used: f32 = page.iter().map(|r| rh(*r)).sum();
    let start = i;
    while i < rows.len() && (i == start || used + rh(rows[i]) <= area_h + 0.01) {
      used += rh(rows[i]);
      i += 1;
    }
    page.extend(&rows[start..i]);
    chunks.push(page);
  }
  if chunks.is_empty() {
    chunks.push(Vec::new());
  }
  let mut charts: Vec<Option<ChartImage>> = job.charts.into_iter().map(Some).collect();
  let mut pages = Vec::new();
  let count = blocks.len() * chunks.len();
  for block in &blocks {
    for chunk in &chunks {
      let mut content = Page::new(vw, vh);
      let (left, top) = (m + head_w, m + hdr + head_h);
      // Each row with its top and height.
      let placed: Vec<(u32, f32, f32)> = chunk
        .iter()
        .scan(top, |y, r| {
          let at = *y;
          *y += rh(*r);
          Some((*r, at, rh(*r)))
        })
        .collect();
      let chunk = &placed;
      if ps.headings {
        draw_headings(&mut content, block, chunk, left, top, ps.gridlines);
      }
      draw_cells(
        &mut content,
        wb,
        sheet,
        job.numbers,
        block,
        chunk,
        (left, top),
        ps.gridlines,
      );
      // Charts anchored on this page.
      for slot in charts.iter_mut() {
        let Some(c) = slot else { continue };
        let Some(ci) = block.iter().position(|b| b.0 == c.anchor.col) else {
          continue;
        };
        let Some(&(_, y, _)) = chunk.iter().find(|p| p.0 == c.anchor.row) else {
          continue;
        };
        let c = slot.take().expect("checked");
        let x = left + block[..ci].iter().map(|b| b.1).sum::<f32>();
        let (w, h) = (f32::from(c.cols) * CHAR_PT, f32::from(c.rows) * ROW_PT);
        content.clip(left, top, area_w, area_h);
        content.image(x, y, w, h, c.image);
        content.end_clip();
      }
      let mut page = Page::new(pw, ph);
      if scale < 1.0 {
        page.ops = format!("q {scale:.5} 0 0 {scale:.5} 0 0 cm\n{}Q\n", content.ops);
      } else {
        page.ops = content.ops;
      }
      page.images = content.images;
      // Header and footer (not scaled).
      let n = pages.len() + 1;
      page.text(MARGIN, MARGIN + FONT, &job.title, Font::Bold, FONT, BLACK);
      let foot = format!("Page {n} of {count}");
      let fw = text_width(&foot, Font::Regular, 8.0);
      page.text(
        (pw - fw) / 2.0,
        ph - MARGIN,
        &foot,
        Font::Regular,
        8.0,
        BLACK,
      );
      pages.push(page);
    }
  }
  (write_pdf(pages, &job.title), count)
}

/// Column letters above and row numbers left of the cells, on a light gray background.
fn draw_headings(
  page: &mut Page,
  cols: &[(u32, f32)],
  rows: &[(u32, f32, f32)],
  left: f32,
  top: f32,
  grid: bool,
) {
  const SHADE: (u8, u8, u8) = (235, 235, 235);
  let head_w = 6.0 * CHAR_PT;
  let width: f32 = cols.iter().map(|c| c.1).sum();
  let height: f32 = rows.iter().map(|r| r.2).sum();
  page.fill_rect(left - head_w, top - ROW_PT, head_w + width, ROW_PT, SHADE);
  page.fill_rect(left - head_w, top, head_w, height, SHADE);
  let mut x = left;
  for (col, w) in cols {
    let t = crate::address::col_to_letters(*col);
    let tw = text_width(&t, Font::Regular, FONT);
    page.text(
      x + (w - tw) / 2.0,
      top - ROW_PT + FONT,
      &t,
      Font::Regular,
      FONT,
      BLACK,
    );
    if grid {
      page.line(x, top - ROW_PT, x, top, 0.3, GRID);
    }
    x += w;
  }
  for &(row, y, _) in rows {
    let t = (row + 1).to_string();
    let tw = text_width(&t, Font::Regular, FONT);
    page.text(left - PAD - tw, y + FONT, &t, Font::Regular, FONT, BLACK);
    if grid {
      page.line(left - head_w, y, left, y, 0.3, GRID);
    }
  }
}

/// Fills, gridlines and texts of one page's cells.
#[allow(clippy::too_many_arguments)]
fn draw_cells(
  page: &mut Page,
  wb: &Workbook,
  sheet: usize,
  nums: &NumberSettings,
  cols: &[(u32, f32)],
  rows: &[(u32, f32, f32)],
  (left, top): (f32, f32),
  gridlines: bool,
) {
  let xs: Vec<f32> = cols
    .iter()
    .scan(left, |x, c| {
      let at = *x;
      *x += c.1;
      Some(at)
    })
    .collect();
  let right = xs
    .last()
    .map_or(left, |x| x + cols.last().map_or(0.0, |c| c.1));
  let bottom = rows.last().map_or(top, |r| r.1 + r.2);
  // A merged area on this page: (x, y, width, height) and whether `a` is its first shown
  // cell (where its top-left's text goes).
  let merged = |a: CellAddr| -> Option<(CellAddr, f32, f32, f32, f32, bool)> {
    let (lo, hi) = wb.merge_at(sheet, a)?;
    let cs: Vec<usize> = (0..cols.len())
      .filter(|&i| (lo.col..=hi.col).contains(&cols[i].0))
      .collect();
    let rs: Vec<&(u32, f32, f32)> = rows
      .iter()
      .filter(|r| (lo.row..=hi.row).contains(&r.0))
      .collect();
    let (c0, r0) = (*cs.first()?, *rs.first()?);
    let w: f32 = cs.iter().map(|&i| cols[i].1).sum();
    let h: f32 = rs.iter().map(|r| r.2).sum();
    let first = cols[c0].0 == a.col && r0.0 == a.row;
    Some((lo, xs[c0], r0.1, w, h, first))
  };
  // Backgrounds (a merged area takes its top-left's).
  for &(row, y, h) in rows {
    for (ci, (col, w)) in cols.iter().enumerate() {
      let at = CellAddr::new(*col, row);
      let f = wb.display_format(sheet, wb.merge_at(sheet, at).map_or(at, |m| m.0));
      if let Some(bg) = rgb(f.bg) {
        page.fill_rect(xs[ci], y, *w, h, bg);
      } else if wb.table_band(sheet, at) {
        page.fill_rect(xs[ci], y, *w, h, (238, 243, 249));
      }
    }
  }
  // Gridlines.
  if gridlines {
    for y in rows.iter().map(|r| r.1).chain(std::iter::once(bottom)) {
      page.line(left, y, right, y, 0.3, GRID);
    }
    for x in xs.iter().copied().chain(std::iter::once(right)) {
      page.line(x, top, x, bottom, 0.3, GRID);
    }
  }
  // Merged areas cover the gridlines inside them.
  for &(row, _, _) in rows {
    for (col, _) in cols {
      if let Some((lo, x, y, w, h, true)) = merged(CellAddr::new(*col, row)) {
        let bg = rgb(wb.display_format(sheet, lo).bg).unwrap_or((255, 255, 255));
        page.fill_rect(x, y, w, h, bg);
        if gridlines {
          for (ax, ay, bx, by) in [
            (x, y, x + w, y),
            (x, y + h, x + w, y + h),
            (x, y, x, y + h),
            (x + w, y, x + w, y + h),
          ] {
            page.line(ax, ay, bx, by, 0.3, GRID);
          }
        }
      }
    }
  }
  // Texts, clipped to their cell or the empty cells they spill into.
  let empty = |ci: usize, row: u32| {
    let a = CellAddr::new(cols[ci].0, row);
    wb.raw(sheet, a).is_empty() && wb.merge_at(sheet, a).is_none() && !wb.is_spilled(sheet, a)
  };
  for &(row, y, h) in rows {
    let row = &row;
    for (ci, (col, w)) in cols.iter().enumerate() {
      let mut a = CellAddr::new(*col, *row);
      // A merged area: its top-left's text across the whole area, once.
      let (mut xs_ci, mut w, mut y, mut h) = (xs[ci], *w, y, h);
      if let Some((lo, mx, my, mw, mh, first)) = merged(a) {
        if !first {
          continue;
        }
        a = lo;
        (xs_ci, w, y, h) = (mx, mw, my, mh);
      }
      let (w, xs_ci) = (&w, xs_ci);
      let v = wb.value(sheet, a);
      if matches!(v, Value::Empty) {
        continue;
      }
      let f = wb.display_format(sheet, a);
      // Wrapped text: line by line in the cell, no spilling.
      if f.wrap == Some(true) && matches!(v, Value::Text(_)) {
        let font = Font::of(f.bold == Some(true), f.italic == Some(true));
        let color = rgb(f.fg).unwrap_or(BLACK);
        page.clip(xs_ci, y, *w, h);
        for (k, line) in wb.wrapped_lines(sheet, a, nums).iter().enumerate() {
          let tw = text_width(line, font, FONT);
          let tx = match f.align.unwrap_or(Align::General) {
            Align::Right => xs_ci + w - PAD - tw,
            Align::Center => xs_ci + (w - tw) / 2.0,
            _ => xs_ci + PAD,
          };
          let base = y + k as f32 * ROW_PT + FONT;
          page.text(tx, base, line, font, FONT, color);
          if f.underline == Some(true) {
            page.line(tx, base + 1.2, tx + tw, base + 1.2, 0.5, color);
          }
          if f.strikethrough == Some(true) {
            page.line(tx, base - 2.8, tx + tw, base - 2.8, 0.5, color);
          }
        }
        page.end_clip();
        continue;
      }
      let font = Font::of(f.bold == Some(true), f.italic == Some(true));
      let number = matches!(v, Value::Number(_));
      let mut text = display_value(v, &f, nums);
      let tw = text_width(&text, font, FONT);
      let align = match f.align.unwrap_or(Align::General) {
        Align::General if number || matches!(v, Value::Bool(_)) => Align::Right,
        Align::General => Align::Left,
        a => a,
      };
      if number && tw > w - 2.0 * PAD {
        let room = w - 2.0 * PAD;
        text = crate::format::fit_number(v, &f, nums, |t| text_width(t, font, FONT) <= room)
          .unwrap_or_else(|| {
            let hash = text_width("#", font, FONT);
            "#".repeat((room / hash).max(1.0) as usize)
          });
      }
      let tw = text_width(&text, font, FONT);
      // The clip area: the cell, grown over empty neighbours when text spills.
      let (mut x0, mut x1) = (xs_ci, xs_ci + w);
      if !number && tw > w - 2.0 * PAD && wb.merge_at(sheet, a).is_none() {
        let spill_right = matches!(align, Align::Left | Align::Center);
        let spill_left = matches!(align, Align::Right | Align::Center);
        let mut k = ci + 1;
        while spill_right && k < cols.len() && empty(k, *row) && x1 - x0 < tw + 2.0 * PAD {
          x1 += cols[k].1;
          k += 1;
        }
        let mut k = ci;
        while spill_left && k > 0 && empty(k - 1, *row) && x1 - x0 < tw + 2.0 * PAD {
          k -= 1;
          x0 -= cols[k].1;
        }
      }
      let tx = match align {
        Align::Right => xs_ci + w - PAD - tw,
        Align::Center => xs_ci + (w - tw) / 2.0,
        _ => xs_ci + PAD,
      };
      let base = y + FONT;
      let color = rgb(f.fg).unwrap_or(BLACK);
      page.clip(x0, y, x1 - x0, h);
      page.text(tx, base, &text, font, FONT, color);
      if f.underline == Some(true) {
        page.line(tx, base + 1.2, tx + tw, base + 1.2, 0.5, color);
      }
      if f.strikethrough == Some(true) {
        page.line(tx, base - 2.8, tx + tw, base - 2.8, 0.5, color);
      }
      page.end_clip();
    }
  }
  // Borders on top of everything.
  if wb.has_borders(sheet) {
    use crate::format::border::*;
    for &(row, y, h) in rows {
      for (ci, (col, w)) in cols.iter().enumerate() {
        let m = wb
          .display_format(sheet, CellAddr::new(*col, row))
          .border
          .unwrap_or(0);
        let (x0, x1, y1) = (xs[ci], xs[ci] + w, y + h);
        for (side, (ax, ay, bx, by)) in [
          (TOP, (x0, y, x1, y)),
          (BOTTOM, (x0, y1, x1, y1)),
          (LEFT, (x0, y, x0, y1)),
          (RIGHT, (x1, y, x1, y1)),
        ] {
          if m & side != 0 {
            page.line(ax, ay, bx, by, 0.6, BLACK);
          }
        }
      }
    }
  }
}

/// The last row and column with content (or a chart) on a sheet, for printing it whole.
pub fn used_range(wb: &Workbook, sheet: usize) -> Option<(CellAddr, CellAddr)> {
  let s = &wb.sheets[sheet];
  let mut hi: Option<CellAddr> = None;
  let mut grow = |a: CellAddr| {
    let h = hi.get_or_insert(a);
    h.col = h.col.max(a.col);
    h.row = h.row.max(a.row);
  };
  for a in s.cells.keys() {
    grow(*a);
  }
  for c in &s.charts {
    // The cell under the chart's bottom-right corner.
    let mut col = c.anchor.col;
    let mut w = 0u32;
    while w < u32::from(c.width) {
      w += u32::from(wb.col_width(sheet, col));
      col += 1;
    }
    grow(CellAddr::new(
      col.saturating_sub(1),
      c.anchor.row + u32::from(c.height) - 1,
    ));
  }
  hi.map(|h| (CellAddr::new(0, 0), h))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn widths_and_strings() {
    assert_eq!(text_width("0", Font::Regular, 9.0), 5.004);
    assert_eq!(text_width("Wi", Font::Bold, 10.0), 12.22);
    assert_eq!(pdf_string("a(b)\\ é€"), "(a\\(b\\)\\\\ \\351\\200)");
    assert_eq!(byte_width(win_ansi('é'), false), 556);
    assert_eq!(byte_width(win_ansi('Ö'), true), 778);
  }

  #[test]
  fn prints_a_sheet() {
    let mut wb = Workbook::new();
    for r in 0..120u32 {
      wb.set_cell(0, CellAddr::new(0, r), &format!("Row {r}"));
      wb.set_cell(0, CellAddr::new(1, r), &format!("{}", r * 10));
    }
    wb.set_cell(
      0,
      CellAddr::new(2, 0),
      "a long text that spills (into) the next cells",
    );
    wb.sheets[0].hidden_rows.insert(5);
    let nums = NumberSettings::default();
    let (lo, hi) = used_range(&wb, 0).unwrap();
    assert_eq!(hi, CellAddr::new(2, 119));
    let (pdf, pages) = print(PrintJob {
      settings: &PrintSettings::default(),
      book: &wb,
      sheet: 0,
      lo,
      hi,
      numbers: &nums,
      title: "Sheet1".into(),
      charts: vec![Image {
        px_w: 2,
        px_h: 1,
        rgb: vec![255, 0, 0, 0, 0, 255],
      }]
      .into_iter()
      .map(|image| ChartImage {
        anchor: CellAddr::new(1, 2),
        cols: 20,
        rows: 6,
        image,
      })
      .collect(),
    });
    // 119 visible rows at 60 rows per portrait page: 2 pages.
    assert_eq!(pages, 2);
    assert!(pdf.starts_with(b"%PDF-1.4"));
    assert!(pdf.ends_with(b"%%EOF\n"));
    let text = String::from_utf8_lossy(&pdf);
    assert!(text.contains("/Count 2"));
    assert!(text.contains("/Subtype /Image /Width 2 /Height 1"));
    // The xref offsets point at the objects (bytes: streams are binary).
    let tail = &pdf[pdf.len() - 40..];
    let tail = String::from_utf8_lossy(tail);
    let start: usize = tail
      .split("startxref\n")
      .nth(1)
      .unwrap()
      .lines()
      .next()
      .unwrap()
      .parse()
      .unwrap();
    assert!(pdf[start..].starts_with(b"xref"));
    let table = String::from_utf8_lossy(&pdf[start..]);
    for (i, line) in table.lines().skip(3).take(8).enumerate() {
      let off: usize = line[..10].parse().unwrap();
      assert!(
        pdf[off..].starts_with(format!("{} 0 obj", i + 1).as_bytes()),
        "object {}",
        i + 1
      );
    }
    // Page contents decompress to text operators.
    let content = inflate_first_stream(&pdf);
    assert!(content.contains("(Row 0) Tj"), "{content}");
    assert!(content.contains("(a long text that spills \\(into\\) the next cells) Tj"));
    assert!(!content.contains("(Row 5) Tj"), "hidden row");
  }

  #[test]
  fn page_setup() {
    let mut wb = Workbook::new();
    wb.set_cell(0, CellAddr::new(0, 0), "Header");
    for r in 1..600u32 {
      wb.set_cell(0, CellAddr::new(0, r), &format!("Row {r}"));
    }
    // Wide: 30 columns of 20 characters.
    for c in 0..30u32 {
      wb.sheets[0].col_widths.insert(c, 20);
    }
    let nums = NumberSettings::default();
    let job = |settings: &PrintSettings| {
      print(PrintJob {
        book: &wb,
        sheet: 0,
        lo: CellAddr::new(0, 0),
        hi: CellAddr::new(29, 599),
        numbers: &nums,
        title: "S".into(),
        charts: Vec::new(),
        settings,
      })
    };
    let plain = PrintSettings::default();
    let (_, pages) = job(&plain);
    assert!(pages > 10, "{pages}: many column blocks");
    // Fit to width: one column block, the content scaled.
    let fit = PrintSettings {
      fit_width: true,
      orientation: Orientation::Landscape,
      paper: Paper::Letter,
      repeat_rows: Some((0, 0)),
      headings: true,
      ..plain
    };
    let (pdf, pages) = job(&fit);
    let text = String::from_utf8_lossy(&pdf).to_string();
    assert!(
      text.contains("/MediaBox [0 0 792.00 612.00]"),
      "landscape Letter"
    );
    let streams = content_streams(&pdf);
    assert_eq!(streams.len(), pages);
    assert!(streams[0].starts_with("q 0."), "scaled");
    assert!(
      streams[0].contains("(A) Tj") && streams[0].contains("(AD) Tj"),
      "headings"
    );
    // The header row is repeated on every page; page 2 does not start with row 2.
    for s in &streams {
      assert!(s.contains("(Header) Tj"));
    }
    assert!(!streams[1].contains("(Row 1) Tj"));
    assert!(
      streams[1].contains("(1) Tj"),
      "row number of the repeated row"
    );
  }

  #[test]
  fn wrapped_text_and_tall_rows() {
    let mut wb = Workbook::new();
    wb.set_cell(0, CellAddr::new(0, 0), "one two three four");
    wb.set_cell(0, CellAddr::new(0, 1), "below");
    wb.set_format(
      0,
      CellAddr::new(0, 0),
      crate::format::Format {
        wrap: Some(true),
        ..crate::format::Format::default()
      },
    );
    wb.refit(0);
    let nums = NumberSettings::default();
    let (pdf, _) = print(PrintJob {
      book: &wb,
      sheet: 0,
      lo: CellAddr::new(0, 0),
      hi: CellAddr::new(0, 1),
      numbers: &nums,
      title: "S".into(),
      charts: Vec::new(),
      settings: &PrintSettings::default(),
    });
    let s = &content_streams(&pdf)[0];
    // Three lines of 12 pt: the text below starts 36 pt lower than the first line.
    let y = |t: &str| -> f32 {
      let i = s
        .find(&format!("({t}) Tj"))
        .unwrap_or_else(|| panic!("{t}: {s}"));
      let td = s[..i].rfind(" Td").unwrap();
      s[..td].split_whitespace().last().unwrap().parse().unwrap()
    };
    assert_eq!(y("one two") - y("three"), ROW_PT);
    assert_eq!(y("one two") - y("below"), 3.0 * ROW_PT);
  }

  #[test]
  fn merged_cells_print_as_one() {
    let mut wb = Workbook::new();
    wb.set_cell(0, CellAddr::new(0, 0), "Title");
    wb.set_cell(0, CellAddr::new(1, 0), "hidden");
    wb.set_cell(0, CellAddr::new(0, 1), "x");
    wb.sheets[0]
      .merges
      .push((CellAddr::new(0, 0), CellAddr::new(2, 0)));
    let nums = NumberSettings::default();
    let (pdf, _) = print(PrintJob {
      book: &wb,
      sheet: 0,
      lo: CellAddr::new(0, 0),
      hi: CellAddr::new(2, 1),
      numbers: &nums,
      title: "S".into(),
      charts: Vec::new(),
      settings: &PrintSettings::default(),
    });
    let s = &content_streams(&pdf)[0];
    assert!(s.contains("(Title) Tj"));
    assert!(!s.contains("(hidden) Tj"), "only the top-left value");
    // The area is filled white over the inner gridlines: 3 columns of 50 pt.
    assert!(s.contains(" 150.00 12.00 re f"), "{s}");
  }

  /// The decompressed content streams (the ones that are text).
  fn content_streams(pdf: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    let mut pos = 0;
    while let Some(i) = pdf[pos..].windows(7).position(|w| w == b"stream\n") {
      let start = pos + i + 7;
      let end = start
        + pdf[start..]
          .windows(10)
          .position(|w| w == b"\nendstream")
          .unwrap();
      if let Ok(data) = miniz_oxide::inflate::decompress_to_vec_zlib(&pdf[start..end])
        && let Ok(t) = String::from_utf8(data)
      {
        out.push(t);
      }
      pos = end + 10;
    }
    out
  }

  fn inflate_first_stream(pdf: &[u8]) -> String {
    let start = pdf.windows(7).position(|w| w == b"stream\n").unwrap() + 7;
    let end = start
      + pdf[start..]
        .windows(10)
        .position(|w| w == b"\nendstream")
        .unwrap();
    let data = miniz_oxide::inflate::decompress_to_vec_zlib(&pdf[start..end]).unwrap();
    String::from_utf8(data).unwrap()
  }
}
