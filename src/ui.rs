//! Rendering: menu line, edit line, table, sheet tabs, status line. All styles come from the theme.

use ratatui::{
  Frame,
  layout::{Constraint, Layout, Position, Rect},
  style::{Modifier, Style},
  text::{Line, Span},
  widgets::{Block, Clear, Paragraph},
};

use crate::{
  address::{CellAddr, col_to_letters},
  app::{App, Mode},
  format::{Align, Format, NumberSettings},
  keymap::{Action, KeyMode},
  menu::{MENUS, SEPARATOR, plain_label, split_label},
  theme::Styles,
  value::Value,
};

const COL_WIDTH: u16 = 10;
const ROW_HDR_WIDTH: u16 = 5;

pub fn draw(f: &mut Frame, app: &mut App) {
  let [menu, edit, table, tabs, status] = Layout::vertical([
    Constraint::Length(1),
    Constraint::Length(1),
    Constraint::Min(2),
    Constraint::Length(1),
    Constraint::Length(1),
  ])
  .areas(f.area());

  draw_menu(f, app, menu);
  draw_edit_line(f, app, edit);
  draw_table(f, app, table);
  draw_tabs(f, app, tabs);
  draw_status(f, app, status);
  if let Mode::Menu { menu: m, item } = app.mode {
    draw_dropdown(f, app, menu, m, item);
  }
}

/// Width of a menu title in the menu line (label plus one space on each side).
fn title_width(title: &str) -> u16 {
  plain_label(title).chars().count() as u16 + 2
}

/// Label with its accelerator letter in `key` style; padded with one space on each side.
fn label_spans(label: &'static str, style: Style, key: Style) -> Vec<Span<'static>> {
  let (before, accel, after) = split_label(label);
  let mut spans = vec![Span::styled(" ", style), Span::styled(before, style)];
  if let Some(c) = accel {
    spans.push(Span::styled(c.to_string(), key));
  }
  spans.push(Span::styled(after, style));
  spans.push(Span::styled(" ", style));
  spans
}

/// Spans are styled individually (no base style), so a highlight can replace the bar's style
/// instead of being merged with it (e.g. a reversed bar would stay reversed).
fn draw_menu(f: &mut Frame, app: &App, area: Rect) {
  let st = &app.styles;
  let open = match app.mode {
    Mode::Menu { menu, .. } => Some(menu),
    _ => None,
  };
  let mut spans = Vec::new();
  let mut used = 0;
  for (i, m) in MENUS.iter().enumerate() {
    let (style, key) = if open == Some(i) {
      (
        st.menu_active,
        st.menu_active.add_modifier(Modifier::UNDERLINED),
      )
    } else {
      (st.menu, st.menu_key)
    };
    spans.extend(label_spans(m.title, style, key));
    used += title_width(m.title);
  }
  let rest = area.width.saturating_sub(used) as usize;
  spans.push(Span::styled(" ".repeat(rest), st.menu));
  f.render_widget(Paragraph::new(Line::from(spans)), area);
}

/// The open menu, drawn below its title over the table.
fn draw_dropdown(f: &mut Frame, app: &App, bar: Rect, menu: usize, selected: usize) {
  let st = &app.styles;
  let m = &MENUS[menu];
  let hints: Vec<Option<String>> = m
    .items
    .iter()
    .map(|it| {
      it.action
        .and_then(|a| app.keymap.key_for(KeyMode::Navigate, a))
    })
    .collect();
  let label_w = m
    .items
    .iter()
    .map(|it| plain_label(it.label).chars().count())
    .max()
    .unwrap_or(0);
  let hint_w = hints
    .iter()
    .flatten()
    .map(|h| h.chars().count())
    .max()
    .unwrap_or(0);
  // " label   hint "
  let inner_w = label_w + 2 + if hint_w > 0 { hint_w + 3 } else { 0 };

  let screen = f.area();
  let w = (inner_w as u16 + 2).min(screen.width);
  let h = (m.items.len() as u16 + 2).min(screen.height.saturating_sub(bar.y + 1));
  let x: u16 = bar.x
    + MENUS[..menu]
      .iter()
      .map(|m| title_width(m.title))
      .sum::<u16>();
  let x = x.min(screen.width.saturating_sub(w));
  let rect = Rect::new(x, bar.y + 1, w, h);

  let lines: Vec<Line> = m
    .items
    .iter()
    .zip(&hints)
    .enumerate()
    .map(|(i, (it, hint))| {
      if it.label == SEPARATOR {
        return Line::from(Span::styled("─".repeat(inner_w), st.menu));
      }
      let (style, key) = match (it.is_selectable(), i == selected) {
        (false, _) => (st.menu_disabled, st.menu_disabled),
        (true, true) => (
          st.menu_selected,
          st.menu_selected.add_modifier(Modifier::UNDERLINED),
        ),
        (true, false) => (st.menu, st.menu_key),
      };
      let mut spans = label_spans(it.label, style, key);
      let used = plain_label(it.label).chars().count() + 2;
      let hint = hint.as_deref().unwrap_or("");
      let pad = inner_w.saturating_sub(used + hint.chars().count() + 1);
      spans.push(Span::styled(format!("{}{hint} ", " ".repeat(pad)), style));
      Line::from(spans)
    })
    .collect();

  f.render_widget(Clear, rect);
  let block = Block::bordered().border_style(st.menu);
  let inner = block.inner(rect);
  f.render_widget(block, rect);
  f.render_widget(Paragraph::new(lines), inner);
  // Join separator lines with the border.
  for (i, it) in m.items.iter().enumerate() {
    let y = inner.y + i as u16;
    if it.label == SEPARATOR && y < inner.bottom() {
      let buf = f.buffer_mut();
      buf[(rect.x, y)].set_symbol("├");
      buf[(rect.right() - 1, y)].set_symbol("┤");
    }
  }
}

fn draw_edit_line(f: &mut Frame, app: &App, area: Rect) {
  let st = &app.styles;
  // The address box shows the selected range, or the cursor cell.
  let label = if app.has_range() {
    let (lo, hi) = app.selection();
    format!("{lo}:{hi}")
  } else {
    app.cursor.to_string()
  };
  let addr = format!(" {label:<8}│ ");
  let prefix_len = addr.chars().count() as u16;
  let content = match app.mode {
    Mode::Edit => app.edit.as_string(),
    Mode::Navigate | Mode::Prompt(_) | Mode::Menu { .. } => app.current_display_raw(),
  };
  let line = Line::from(vec![
    Span::styled(addr, st.edit_address),
    Span::raw(content),
  ]);
  f.render_widget(Paragraph::new(line).style(st.edit_content), area);
  if app.mode == Mode::Edit {
    f.set_cursor_position(Position::new(
      area.x + prefix_len + app.edit.cursor as u16,
      area.y,
    ));
  }
}

fn draw_table(f: &mut Frame, app: &mut App, area: Rect) {
  let visible_cols = ((area.width.saturating_sub(ROW_HDR_WIDTH)) / COL_WIDTH).max(1) as u32;
  let visible_rows = area.height.saturating_sub(1).max(1) as u32;
  app.page_rows = visible_rows;

  // Keep the cursor visible.
  let (c, s) = (app.cursor, &mut app.scroll);
  if c.col < s.col {
    s.col = c.col;
  } else if c.col >= s.col + visible_cols {
    s.col = c.col + 1 - visible_cols;
  }
  if c.row < s.row {
    s.row = c.row;
  } else if c.row >= s.row + visible_rows {
    s.row = c.row + 1 - visible_rows;
  }

  let st = &app.styles;
  let hdr = |active: bool| if active { st.header_active } else { st.header };
  let (sel_lo, sel_hi) = app.selection();
  let mut lines = Vec::with_capacity(visible_rows as usize + 1);

  let mut header = vec![Span::styled(" ".repeat(ROW_HDR_WIDTH as usize), st.header)];
  for col in app.scroll.col..app.scroll.col + visible_cols {
    let label = format!("{:^w$}", col_to_letters(col), w = COL_WIDTH as usize);
    header.push(Span::styled(
      label,
      hdr((sel_lo.col..=sel_hi.col).contains(&col)),
    ));
  }
  lines.push(Line::from(header));

  for row in app.scroll.row..app.scroll.row + visible_rows {
    let mut spans = vec![Span::styled(
      format!("{:>4} ", row + 1),
      hdr((sel_lo.row..=sel_hi.row).contains(&row)),
    )];
    for col in app.scroll.col..app.scroll.col + visible_cols {
      let addr = CellAddr::new(col, row);
      let value = app.book.value(app.active_sheet, addr);
      let fmt = app.book.effective_format(app.active_sheet, addr);
      let mut style = apply_format(st.cell, &fmt, st);
      if matches!(value, Value::Error(_)) {
        style = style.patch(st.cell_error);
      }
      if addr == app.cursor {
        style = style.patch(st.cell_cursor);
      } else if app.is_selected(addr) {
        style = style.patch(st.cell_selected);
      }
      let text = cell_text(value, &fmt, &app.numbers, COL_WIDTH as usize);
      spans.push(Span::styled(text, style));
    }
    lines.push(Line::from(spans));
  }

  f.render_widget(Paragraph::new(lines).style(st.cell), area);
}

fn draw_tabs(f: &mut Frame, app: &App, area: Rect) {
  let st = &app.styles;
  let spans: Vec<Span> = app
    .book
    .sheets
    .iter()
    .enumerate()
    .map(|(i, s)| {
      let style = if i == app.active_sheet {
        st.tab_active
      } else {
        st.tabs
      };
      Span::styled(format!(" {} ", s.name), style)
    })
    .collect();
  f.render_widget(Paragraph::new(Line::from(spans)).style(st.tabs), area);
}

fn draw_status(f: &mut Frame, app: &App, area: Rect) {
  let style = app.styles.status;
  if let Mode::Prompt(kind) = app.mode {
    let label = kind.label();
    let text = format!(" {label}{}", app.prompt.as_string());
    f.render_widget(Paragraph::new(text).style(style), area);
    let x = area.x + 1 + label.chars().count() as u16 + app.prompt.cursor as u16;
    f.set_cursor_position(Position::new(x, area.y));
    return;
  }
  let file = app
    .path
    .as_ref()
    .map_or("[no file]".to_string(), |p| p.display().to_string());
  let modified = if app.is_modified() { " [+]" } else { "" };
  let tail = match (app.pending_help(), &app.message) {
    (Some(help), _) => help,
    (None, Some(msg)) => msg.clone(),
    (None, None) => key_hints(app),
  };
  let text = format!(" {} │ {file}{modified} │ {tail}", app.mode.label());
  f.render_widget(Paragraph::new(text).style(style), area);
}

/// Hints built from the current key bindings, so they stay right when keys are remapped.
fn key_hints(app: &App) -> String {
  [
    (Action::OpenMenu, "menu"),
    (Action::Save, "save"),
    (Action::Open, "open"),
    (Action::Undo, "undo"),
    (Action::Redo, "redo"),
    (Action::NewSheet, "new sheet"),
    (Action::Quit, "quit"),
  ]
  .iter()
  .filter_map(|(a, label)| app.hint(*a).map(|k| format!("{k} {label}")))
  .collect::<Vec<_>>()
  .join("  ")
}

/// Theme cell style with a cell format applied: colors, then attributes (explicit `false`
/// removes an attribute the theme may set).
fn apply_format(base: Style, f: &Format, st: &Styles) -> Style {
  let mut style = base;
  if let Some(c) = f.fg {
    style = style.fg(st.color(c));
  }
  if let Some(c) = f.bg {
    style = style.bg(st.color(c));
  }
  for (attr, m) in [
    (f.bold, Modifier::BOLD),
    (f.italic, Modifier::ITALIC),
    (f.underline, Modifier::UNDERLINED),
    (f.strikethrough, Modifier::CROSSED_OUT),
  ] {
    match attr {
      Some(true) => style = style.add_modifier(m),
      Some(false) => style = style.remove_modifier(m),
      None => {}
    }
  }
  style
}

/// Render a value into exactly `w` chars with a 1-char gap on the right: number format
/// (decimals, grouping, separators), then alignment. Text that does not fit is truncated,
/// numbers show `###`.
fn cell_text(v: &Value, f: &Format, numbers: &NumberSettings, w: usize) -> String {
  let inner = w.saturating_sub(1);
  let s = match v {
    Value::Number(n) => numbers.format_number(*n, f.decimals, f.thousands.unwrap_or(false)),
    v => v.display(),
  };
  let s = if s.chars().count() > inner {
    if matches!(v, Value::Number(_)) {
      "#".repeat(inner)
    } else {
      s.chars().take(inner).collect()
    }
  } else {
    s
  };
  let align = match f.align.unwrap_or(Align::General) {
    Align::General if matches!(v, Value::Number(_) | Value::Bool(_)) => Align::Right,
    Align::General => Align::Left,
    a => a,
  };
  match align {
    Align::Right => format!("{s:>inner$} "),
    Align::Center => format!("{s:^inner$} "),
    _ => format!("{s:<inner$} "),
  }
}
