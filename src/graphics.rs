//! Terminal graphics for charts: the Kitty graphics protocol with Unicode placeholders.
//!
//! An image is transmitted once (PNG, as a virtual placement of `c` x `r` cells) and shown by
//! writing placeholder characters into the cells it covers. Each placeholder names its image
//! row and column (diacritics) and the image id (foreground color + third diacritic), so a
//! chart can be clipped at any edge or split by frozen panes without sending it again, and
//! the placeholders go through ratatui's buffer and tmux like text. Terminal detection (Kitty
//! support, tmux passthrough) uses `ratatui-image`'s picker.
//!
//! Terminals with Sixel or the iTerm2 protocol instead (`Mode::Image`) get the visible part
//! of each chart as an image through `ratatui-image`'s protocols; those paint over the
//! screen, so the screen is cleared when a chart moves, and charts are hidden while a menu
//! or dialog is open.

use std::collections::HashMap;
use std::num::NonZeroU16;

use ratatui::buffer::{Cell, CellDiffOption};
use ratatui::style::Color;
use ratatui_image::picker::{Capability, Picker, ProtocolType};

use crate::chart::RenderJob;

/// Unused images kept in the terminal (e.g. of another sheet) before they are deleted.
const KEEP_UNUSED: usize = 16;

struct Image {
  id: u32,
  /// Frame counter value when last used.
  used: u64,
}

/// How charts reach the terminal.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Mode {
  /// No graphics: charts show a note.
  #[default]
  None,
  /// Kitty graphics protocol with Unicode placeholders.
  Kitty,
  /// Sixel or iTerm2: images painted at their place each time they change.
  Image,
}

/// Where an image is shown in `Mode::Image`: image handle, screen rectangle (x, y, w, h)
/// and the cells of the image shown (first column, first row).
pub type Placement = (u32, (u16, u16, u16, u16), (u16, u16));

/// Graphics support of the terminal and the images transmitted to it.
#[derive(Default)]
pub struct Graphics {
  mode: Mode,
  /// Running in tmux: sequences are wrapped for passthrough.
  tmux: bool,
  /// Cell size in pixels.
  cell_px: (u16, u16),
  images: HashMap<u64, Image>,
  /// Ids are `id_base` plus a counter, so several instances in one terminal do not clash.
  id_base: u32,
  next_id: u32,
  frame: u64,
  /// Escape sequences to write to the terminal (before the frame is drawn).
  out: String,
  /// `Mode::Image`: the picker (protocol, cell size), rendered pixels per handle (RGB,
  /// width, height), protocols per placement, and the placements of this and the last frame.
  picker: Option<Picker>,
  pixels: HashMap<u32, (Vec<u8>, u32, u32)>,
  protocols: HashMap<Placement, ratatui_image::protocol::Protocol>,
  placements: Vec<Placement>,
  last_placements: Vec<Placement>,
}

impl Graphics {
  /// No graphics (tests, terminals without Kitty support).
  pub fn none() -> Self {
    Self::default()
  }

  /// Query the terminal. Must run before the event loop reads input (it reads the replies
  /// from stdin).
  pub fn detect() -> Self {
    let Ok(picker) = Picker::from_query_stdio() else {
      return Self::none();
    };
    let caps = picker.capabilities();
    let font = picker.font_size();
    // A high byte that differs between processes; ids then never reach 0.
    let id_base = ((std::process::id() % 200 + 20) as u32) << 24;
    let sized = font.width > 0 && font.height > 0;
    let kitty = caps.contains(&Capability::Kitty) && sized;
    let image = !kitty
      && sized
      && matches!(
        picker.protocol_type(),
        ProtocolType::Sixel | ProtocolType::Iterm2
      );
    Self {
      mode: if kitty {
        Mode::Kitty
      } else if image {
        Mode::Image
      } else {
        Mode::None
      },
      tmux: picker.tmux_detected(),
      cell_px: (font.width, font.height),
      id_base,
      picker: image.then_some(picker),
      ..Self::default()
    }
  }

  pub fn enabled(&self) -> bool {
    self.mode != Mode::None
  }

  pub fn mode(&self) -> Mode {
    self.mode
  }

  /// `Mode::Image`: the protocol showing cells from `first` (column, row) of image `handle`
  /// in a screen rectangle (created and kept for later frames), recording the placement.
  pub fn protocol(
    &mut self,
    handle: u32,
    rect: (u16, u16, u16, u16),
    first: (u16, u16),
  ) -> Option<&ratatui_image::protocol::Protocol> {
    let key: Placement = (handle, rect, first);
    self.placements.push(key);
    if !self.protocols.contains_key(&key) {
      let picker = self.picker.as_ref()?;
      let (rgb, w, h) = self.pixels.get(&handle)?;
      let (cw, ch) = (self.cell_px.0 as u32, self.cell_px.1 as u32);
      let (x0, y0) = (first.0 as u32 * cw, first.1 as u32 * ch);
      if x0 >= *w || y0 >= *h {
        return None;
      }
      let (pw, ph) = (
        (rect.2 as u32 * cw).min(w - x0),
        (rect.3 as u32 * ch).min(h - y0),
      );
      if pw == 0 || ph == 0 {
        return None;
      }
      let mut crop = Vec::with_capacity((pw * ph * 3) as usize);
      for y in y0..y0 + ph {
        let row = ((y * w + x0) * 3) as usize;
        crop.extend_from_slice(&rgb[row..row + (pw * 3) as usize]);
      }
      let img = image::RgbImage::from_raw(pw, ph, crop)?;
      let size = ratatui::layout::Size::new(rect.2, rect.3);
      let proto = picker
        .new_protocol(
          image::DynamicImage::ImageRgb8(img),
          size,
          ratatui_image::Resize::Fit(None),
        )
        .ok()?;
      self.protocols.insert(key, proto);
    }
    self.protocols.get(&key)
  }

  /// `Mode::Image`: whether the images changed place since the last frame (the screen must
  /// be cleared then; painted images do not go away by themselves). Call after drawing.
  pub fn placements_changed(&mut self) -> bool {
    let now = std::mem::take(&mut self.placements);
    let changed = self.mode == Mode::Image && now != self.last_placements;
    // Protocols of places no longer shown are dropped.
    self.protocols.retain(|k, _| now.contains(k));
    self.last_placements = now;
    changed
  }

  pub fn cell_px(&self) -> (u16, u16) {
    self.cell_px
  }

  /// Start a frame: images not asked for until `end_frame` count as unused.
  pub fn begin_frame(&mut self) {
    self.frame += 1;
  }

  /// The image id for a rendered chart covering `cols` x `rows` cells; renders and queues
  /// the transmission when it is new. `None` if rendering failed or there is no graphics.
  pub fn image(&mut self, job: &RenderJob, cols: u16, rows: u16) -> Option<u32> {
    if self.mode == Mode::None {
      return None;
    }
    let mut h = std::collections::hash_map::DefaultHasher::new();
    std::hash::Hash::hash(&(job.key(), cols, rows), &mut h);
    let key = std::hash::Hasher::finish(&h);
    if let Some(img) = self.images.get_mut(&key) {
      img.used = self.frame;
      return Some(img.id);
    }
    self.next_id = (self.next_id + 1) & 0x00ff_ffff;
    let id = self.id_base | self.next_id.max(1);
    if self.mode == Mode::Image {
      self
        .pixels
        .insert(id, (job.rgb().ok()?, job.px_w, job.px_h));
    } else {
      let png = job.png().ok()?;
      self
        .out
        .push_str(&transmit(&png, id, cols, rows, self.tmux));
    }
    self.images.insert(
      key,
      Image {
        id,
        used: self.frame,
      },
    );
    Some(id)
  }

  /// End a frame: delete the oldest unused images beyond `KEEP_UNUSED`.
  pub fn end_frame(&mut self) {
    let mut unused: Vec<(u64, u64)> = self
      .images
      .iter()
      .filter(|(_, i)| i.used != self.frame)
      .map(|(k, i)| (i.used, *k))
      .collect();
    if unused.len() <= KEEP_UNUSED {
      return;
    }
    unused.sort();
    let n = unused.len() - KEEP_UNUSED;
    for (_, key) in unused.into_iter().take(n) {
      if let Some(img) = self.images.remove(&key)
        && self.pixels.remove(&img.id).is_none()
      {
        self.out.push_str(&delete(img.id, self.tmux));
      }
    }
  }

  /// Delete all images of this process (at exit).
  pub fn clear(&mut self) {
    for (_, img) in self.images.drain() {
      if self.mode == Mode::Kitty {
        self.out.push_str(&delete(img.id, self.tmux));
      }
    }
  }

  /// Escape sequences to write to the terminal.
  pub fn take_output(&mut self) -> String {
    std::mem::take(&mut self.out)
  }
}

/// Wrap a graphics command (`_G...` without the leading ESC) for the terminal, or for tmux
/// passthrough (ESC doubled inside `ESC P tmux; ... ESC \`).
fn apc(body: &str, tmux: bool) -> String {
  if tmux {
    format!("\x1bPtmux;\x1b\x1b{body}\x1b\x1b\\\x1b\\")
  } else {
    format!("\x1b{body}\x1b\\")
  }
}

/// Transmit a PNG as image `id` with a virtual placement (`U=1`) of `cols` x `rows` cells, in
/// chunks of 4096 base64 characters.
fn transmit(png: &[u8], id: u32, cols: u16, rows: u16, tmux: bool) -> String {
  let data = crate::clipboard::base64(png);
  let chunks: Vec<&str> = data
    .as_bytes()
    .chunks(4096)
    .map(|c| std::str::from_utf8(c).expect("base64 is ascii"))
    .collect();
  let mut out = String::with_capacity(data.len() + chunks.len() * 40);
  for (i, chunk) in chunks.iter().enumerate() {
    let more = u8::from(i + 1 < chunks.len());
    let body = if i == 0 {
      format!("_Gq=2,a=T,U=1,f=100,t=d,i={id},c={cols},r={rows},m={more};{chunk}")
    } else {
      format!("_Gq=2,m={more};{chunk}")
    };
    out.push_str(&apc(&body, tmux));
  }
  out
}

/// Delete image `id` and its data.
fn delete(id: u32, tmux: bool) -> String {
  apc(&format!("_Gq=2,a=d,d=I,i={id}"), tmux)
}

/// The character Kitty reserves for image placeholders.
const PLACEHOLDER: char = '\u{10EEEE}';

/// Make `cell` show row `row`, column `col` of image `id`.
pub fn set_placeholder(cell: &mut Cell, id: u32, row: u16, col: u16) {
  let [hi, r, g, b] = id.to_be_bytes();
  let mut s = String::with_capacity(16);
  s.push(PLACEHOLDER);
  s.push(diacritic(row));
  s.push(diacritic(col));
  s.push(diacritic(hi as u16));
  cell
    .set_symbol(&s)
    .set_fg(Color::Rgb(r, g, b))
    .set_diff_option(CellDiffOption::ForcedWidth(
      NonZeroU16::new(1).expect("non-zero"),
    ));
}

fn diacritic(n: u16) -> char {
  DIACRITICS[(n as usize).min(DIACRITICS.len() - 1)]
}

/// Row/column diacritics of the Kitty protocol, from
/// <https://sw.kovidgoyal.net/kitty/_downloads/1792bad15b12979994cd6ecc54c967a6/rowcolumn-diacritics.txt>
/// (table taken from ratatui-image, MIT).
static DIACRITICS: [char; 297] = [
  '\u{305}',
  '\u{30D}',
  '\u{30E}',
  '\u{310}',
  '\u{312}',
  '\u{33D}',
  '\u{33E}',
  '\u{33F}',
  '\u{346}',
  '\u{34A}',
  '\u{34B}',
  '\u{34C}',
  '\u{350}',
  '\u{351}',
  '\u{352}',
  '\u{357}',
  '\u{35B}',
  '\u{363}',
  '\u{364}',
  '\u{365}',
  '\u{366}',
  '\u{367}',
  '\u{368}',
  '\u{369}',
  '\u{36A}',
  '\u{36B}',
  '\u{36C}',
  '\u{36D}',
  '\u{36E}',
  '\u{36F}',
  '\u{483}',
  '\u{484}',
  '\u{485}',
  '\u{486}',
  '\u{487}',
  '\u{592}',
  '\u{593}',
  '\u{594}',
  '\u{595}',
  '\u{597}',
  '\u{598}',
  '\u{599}',
  '\u{59C}',
  '\u{59D}',
  '\u{59E}',
  '\u{59F}',
  '\u{5A0}',
  '\u{5A1}',
  '\u{5A8}',
  '\u{5A9}',
  '\u{5AB}',
  '\u{5AC}',
  '\u{5AF}',
  '\u{5C4}',
  '\u{610}',
  '\u{611}',
  '\u{612}',
  '\u{613}',
  '\u{614}',
  '\u{615}',
  '\u{616}',
  '\u{617}',
  '\u{657}',
  '\u{658}',
  '\u{659}',
  '\u{65A}',
  '\u{65B}',
  '\u{65D}',
  '\u{65E}',
  '\u{6D6}',
  '\u{6D7}',
  '\u{6D8}',
  '\u{6D9}',
  '\u{6DA}',
  '\u{6DB}',
  '\u{6DC}',
  '\u{6DF}',
  '\u{6E0}',
  '\u{6E1}',
  '\u{6E2}',
  '\u{6E4}',
  '\u{6E7}',
  '\u{6E8}',
  '\u{6EB}',
  '\u{6EC}',
  '\u{730}',
  '\u{732}',
  '\u{733}',
  '\u{735}',
  '\u{736}',
  '\u{73A}',
  '\u{73D}',
  '\u{73F}',
  '\u{740}',
  '\u{741}',
  '\u{743}',
  '\u{745}',
  '\u{747}',
  '\u{749}',
  '\u{74A}',
  '\u{7EB}',
  '\u{7EC}',
  '\u{7ED}',
  '\u{7EE}',
  '\u{7EF}',
  '\u{7F0}',
  '\u{7F1}',
  '\u{7F3}',
  '\u{816}',
  '\u{817}',
  '\u{818}',
  '\u{819}',
  '\u{81B}',
  '\u{81C}',
  '\u{81D}',
  '\u{81E}',
  '\u{81F}',
  '\u{820}',
  '\u{821}',
  '\u{822}',
  '\u{823}',
  '\u{825}',
  '\u{826}',
  '\u{827}',
  '\u{829}',
  '\u{82A}',
  '\u{82B}',
  '\u{82C}',
  '\u{82D}',
  '\u{951}',
  '\u{953}',
  '\u{954}',
  '\u{F82}',
  '\u{F83}',
  '\u{F86}',
  '\u{F87}',
  '\u{135D}',
  '\u{135E}',
  '\u{135F}',
  '\u{17DD}',
  '\u{193A}',
  '\u{1A17}',
  '\u{1A75}',
  '\u{1A76}',
  '\u{1A77}',
  '\u{1A78}',
  '\u{1A79}',
  '\u{1A7A}',
  '\u{1A7B}',
  '\u{1A7C}',
  '\u{1B6B}',
  '\u{1B6D}',
  '\u{1B6E}',
  '\u{1B6F}',
  '\u{1B70}',
  '\u{1B71}',
  '\u{1B72}',
  '\u{1B73}',
  '\u{1CD0}',
  '\u{1CD1}',
  '\u{1CD2}',
  '\u{1CDA}',
  '\u{1CDB}',
  '\u{1CE0}',
  '\u{1DC0}',
  '\u{1DC1}',
  '\u{1DC3}',
  '\u{1DC4}',
  '\u{1DC5}',
  '\u{1DC6}',
  '\u{1DC7}',
  '\u{1DC8}',
  '\u{1DC9}',
  '\u{1DCB}',
  '\u{1DCC}',
  '\u{1DD1}',
  '\u{1DD2}',
  '\u{1DD3}',
  '\u{1DD4}',
  '\u{1DD5}',
  '\u{1DD6}',
  '\u{1DD7}',
  '\u{1DD8}',
  '\u{1DD9}',
  '\u{1DDA}',
  '\u{1DDB}',
  '\u{1DDC}',
  '\u{1DDD}',
  '\u{1DDE}',
  '\u{1DDF}',
  '\u{1DE0}',
  '\u{1DE1}',
  '\u{1DE2}',
  '\u{1DE3}',
  '\u{1DE4}',
  '\u{1DE5}',
  '\u{1DE6}',
  '\u{1DFE}',
  '\u{20D0}',
  '\u{20D1}',
  '\u{20D4}',
  '\u{20D5}',
  '\u{20D6}',
  '\u{20D7}',
  '\u{20DB}',
  '\u{20DC}',
  '\u{20E1}',
  '\u{20E7}',
  '\u{20E9}',
  '\u{20F0}',
  '\u{2CEF}',
  '\u{2CF0}',
  '\u{2CF1}',
  '\u{2DE0}',
  '\u{2DE1}',
  '\u{2DE2}',
  '\u{2DE3}',
  '\u{2DE4}',
  '\u{2DE5}',
  '\u{2DE6}',
  '\u{2DE7}',
  '\u{2DE8}',
  '\u{2DE9}',
  '\u{2DEA}',
  '\u{2DEB}',
  '\u{2DEC}',
  '\u{2DED}',
  '\u{2DEE}',
  '\u{2DEF}',
  '\u{2DF0}',
  '\u{2DF1}',
  '\u{2DF2}',
  '\u{2DF3}',
  '\u{2DF4}',
  '\u{2DF5}',
  '\u{2DF6}',
  '\u{2DF7}',
  '\u{2DF8}',
  '\u{2DF9}',
  '\u{2DFA}',
  '\u{2DFB}',
  '\u{2DFC}',
  '\u{2DFD}',
  '\u{2DFE}',
  '\u{2DFF}',
  '\u{A66F}',
  '\u{A67C}',
  '\u{A67D}',
  '\u{A6F0}',
  '\u{A6F1}',
  '\u{A8E0}',
  '\u{A8E1}',
  '\u{A8E2}',
  '\u{A8E3}',
  '\u{A8E4}',
  '\u{A8E5}',
  '\u{A8E6}',
  '\u{A8E7}',
  '\u{A8E8}',
  '\u{A8E9}',
  '\u{A8EA}',
  '\u{A8EB}',
  '\u{A8EC}',
  '\u{A8ED}',
  '\u{A8EE}',
  '\u{A8EF}',
  '\u{A8F0}',
  '\u{A8F1}',
  '\u{AAB0}',
  '\u{AAB2}',
  '\u{AAB3}',
  '\u{AAB7}',
  '\u{AAB8}',
  '\u{AABE}',
  '\u{AABF}',
  '\u{AAC1}',
  '\u{FE20}',
  '\u{FE21}',
  '\u{FE22}',
  '\u{FE23}',
  '\u{FE24}',
  '\u{FE25}',
  '\u{FE26}',
  '\u{10A0F}',
  '\u{10A38}',
  '\u{1D185}',
  '\u{1D186}',
  '\u{1D187}',
  '\u{1D188}',
  '\u{1D189}',
  '\u{1D1AA}',
  '\u{1D1AB}',
  '\u{1D1AC}',
  '\u{1D1AD}',
  '\u{1D242}',
  '\u{1D243}',
  '\u{1D244}',
];

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn transmission_is_chunked_and_wrapped() {
    let png = vec![7u8; 5000];
    let t = transmit(&png, 0x1500_0002, 30, 10, false);
    assert!(t.starts_with("\x1b_Gq=2,a=T,U=1,f=100,t=d,i=352321538,c=30,r=10,m=1;"));
    assert_eq!(t.matches("\x1b_G").count(), 2);
    assert!(t.ends_with("\x1b\\") && t.contains("_Gq=2,m=0;"));
    let t = transmit(&png[..10], 5, 1, 1, true);
    assert!(t.starts_with("\x1bPtmux;\x1b\x1b_G") && t.ends_with("\x1b\x1b\\\x1b\\"));
  }

  #[test]
  fn placeholder_encodes_id_row_and_column() {
    let mut c = Cell::default();
    set_placeholder(&mut c, 0x1502_0304, 1, 2);
    let chars: Vec<char> = c.symbol().chars().collect();
    assert_eq!(
      chars,
      [PLACEHOLDER, DIACRITICS[1], DIACRITICS[2], DIACRITICS[0x15]]
    );
    assert_eq!(c.fg, Color::Rgb(2, 3, 4));
  }

  #[test]
  fn unused_images_are_deleted_beyond_the_limit() {
    let mut g = Graphics {
      mode: Mode::Kitty,
      cell_px: (10, 20),
      ..Graphics::default()
    };
    let job = |n: u32| RenderJob {
      kind: crate::chart::ChartKind::Line,
      title: n.to_string(),
      x_title: String::new(),
      y_title: String::new(),
      y2_title: String::new(),
      combo: Vec::new(),
      legend: false,
      grid: Default::default(),
      stacking: Default::default(),
      markers: false,
      trend: Default::default(),
      trend_equation: false,
      data_labels: false,
      log_scale: false,
      x_log: false,
      lines: false,
      steps: false,
      error_bars: Default::default(),
      period: 2,
      legend_pos: Default::default(),
      series_colors: Vec::new(),
      scale: Default::default(),
      formats: Default::default(),
      data: crate::chart::ChartData {
        categories: vec![],
        xs: vec![],
        series: vec![],
      },
      px_w: 40,
      px_h: 20,
      font_px: 10,
      colors: Default::default(),
    };
    for n in 0..20 {
      g.begin_frame();
      assert!(g.image(&job(n), 4, 1).is_some());
      g.end_frame();
    }
    assert_eq!(g.images.len(), KEEP_UNUSED + 1);
    assert_eq!(g.take_output().matches("a=d").count(), 20 - KEEP_UNUSED - 1);
    // A known image is not sent again.
    g.begin_frame();
    g.image(&job(19), 4, 1);
    assert!(g.take_output().is_empty());
  }
}
