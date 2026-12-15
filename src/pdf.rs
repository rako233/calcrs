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
  let cols: Vec<(u32, f32)> = (job.lo.col..=job.hi.col)
    .filter(|c| !wb.col_hidden(sheet, *c))
    .map(|c| (c, f32::from(wb.col_width(sheet, c)) * CHAR_PT))
    .collect();
  let rows: Vec<u32> = (job.lo.row..=job.hi.row)
    .filter(|r| !wb.row_hidden(sheet, *r))
    .collect();
  let total_w: f32 = cols.iter().map(|c| c.1).sum();
  let (pw, ph) = if total_w > A4.0 - 2.0 * MARGIN {
    (A4.1, A4.0)
  } else {
    A4
  };
  let (area_w, area_h) = (pw - 2.0 * MARGIN, ph - 2.0 * MARGIN - 2.0 * HEADER);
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
  let per_page = ((area_h / ROW_PT) as usize).max(1);
  let chunks: Vec<&[u32]> = if rows.is_empty() {
    vec![&[]]
  } else {
    rows.chunks(per_page).collect()
  };
  let mut charts: Vec<Option<ChartImage>> = job.charts.into_iter().map(Some).collect();
  let mut pages = Vec::new();
  let count = blocks.len() * chunks.len();
  for block in &blocks {
    for chunk in &chunks {
      let mut page = Page::new(pw, ph);
      let top = MARGIN + HEADER;
      draw_cells(
        &mut page,
        &job.title,
        wb,
        sheet,
        job.numbers,
        block,
        chunk,
        top,
      );
      // Charts anchored on this page.
      for slot in charts.iter_mut() {
        let Some(c) = slot else { continue };
        let Some(ci) = block.iter().position(|b| b.0 == c.anchor.col) else {
          continue;
        };
        let Some(ri) = chunk.iter().position(|r| *r == c.anchor.row) else {
          continue;
        };
        let c = slot.take().expect("checked");
        let x = MARGIN + block[..ci].iter().map(|b| b.1).sum::<f32>();
        let y = top + ri as f32 * ROW_PT;
        let (w, h) = (f32::from(c.cols) * CHAR_PT, f32::from(c.rows) * ROW_PT);
        page.clip(MARGIN, top, area_w, area_h);
        page.image(x, y, w, h, c.image);
        page.end_clip();
      }
      // Header and footer.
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

/// Fills, gridlines and texts of one page's cells.
#[allow(clippy::too_many_arguments)]
fn draw_cells(
  page: &mut Page,
  _title: &str,
  wb: &Workbook,
  sheet: usize,
  nums: &NumberSettings,
  cols: &[(u32, f32)],
  rows: &[u32],
  top: f32,
) {
  let xs: Vec<f32> = cols
    .iter()
    .scan(MARGIN, |x, c| {
      let at = *x;
      *x += c.1;
      Some(at)
    })
    .collect();
  let right = xs
    .last()
    .map_or(MARGIN, |x| x + cols.last().map_or(0.0, |c| c.1));
  let bottom = top + rows.len() as f32 * ROW_PT;
  // Backgrounds.
  for (ri, row) in rows.iter().enumerate() {
    for (ci, (col, w)) in cols.iter().enumerate() {
      let f = wb.display_format(sheet, CellAddr::new(*col, *row));
      if let Some(bg) = rgb(f.bg) {
        page.fill_rect(xs[ci], top + ri as f32 * ROW_PT, *w, ROW_PT, bg);
      }
    }
  }
  // Gridlines.
  for i in 0..=rows.len() {
    let y = top + i as f32 * ROW_PT;
    page.line(MARGIN, y, right, y, 0.3, GRID);
  }
  for x in xs.iter().copied().chain(std::iter::once(right)) {
    page.line(x, top, x, bottom, 0.3, GRID);
  }
  // Texts, clipped to their cell or the empty cells they spill into.
  let empty = |ci: usize, row: u32| wb.raw(sheet, CellAddr::new(cols[ci].0, row)).is_empty();
  for (ri, row) in rows.iter().enumerate() {
    let y = top + ri as f32 * ROW_PT;
    for (ci, (col, w)) in cols.iter().enumerate() {
      let a = CellAddr::new(*col, *row);
      let v = wb.value(sheet, a);
      if matches!(v, Value::Empty) {
        continue;
      }
      let f = wb.display_format(sheet, a);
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
        let hash = text_width("#", font, FONT);
        text = "#".repeat(((w - 2.0 * PAD) / hash).max(1.0) as usize);
      }
      let tw = text_width(&text, font, FONT);
      // The clip area: the cell, grown over empty neighbours when text spills.
      let (mut x0, mut x1) = (xs[ci], xs[ci] + w);
      if !number && tw > w - 2.0 * PAD {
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
        Align::Right => xs[ci] + w - PAD - tw,
        Align::Center => xs[ci] + (w - tw) / 2.0,
        _ => xs[ci] + PAD,
      };
      let base = y + FONT;
      let color = rgb(f.fg).unwrap_or(BLACK);
      page.clip(x0, y, x1 - x0, ROW_PT);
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
