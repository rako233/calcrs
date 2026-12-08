//! Rendering: menu line, edit line, table, sheet tabs, status line. All styles come from the theme.

use ratatui::{
  Frame,
  layout::{Constraint, Layout, Position, Rect},
  text::{Line, Span},
  widgets::Paragraph,
};

use crate::{
  address::{CellAddr, col_to_letters},
  app::{App, Mode},
  keymap::Action,
  value::Value,
};

const COL_WIDTH: u16 = 10;
const ROW_HDR_WIDTH: u16 = 5;
const MENU: &[&str] = &["File", "Edit", "Format", "Data"];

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
}

fn draw_menu(f: &mut Frame, app: &App, area: Rect) {
  let st = &app.styles;
  let spans: Vec<Span> = MENU
    .iter()
    .flat_map(|m| {
      let (first, rest) = m.split_at(1);
      [
        Span::raw(" "),
        Span::styled(first, st.menu_key),
        Span::raw(rest),
        Span::raw(" "),
      ]
    })
    .collect();
  f.render_widget(Paragraph::new(Line::from(spans)).style(st.menu), area);
}

fn draw_edit_line(f: &mut Frame, app: &App, area: Rect) {
  let st = &app.styles;
  let addr = format!(" {:<8}│ ", app.cursor.to_string());
  let prefix_len = addr.chars().count() as u16;
  let content = match app.mode {
    Mode::Edit => app.edit.as_string(),
    Mode::Navigate | Mode::Prompt(_) => app.current_raw().to_string(),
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
  let mut lines = Vec::with_capacity(visible_rows as usize + 1);

  let mut header = vec![Span::styled(" ".repeat(ROW_HDR_WIDTH as usize), st.header)];
  for col in app.scroll.col..app.scroll.col + visible_cols {
    let label = format!("{:^w$}", col_to_letters(col), w = COL_WIDTH as usize);
    header.push(Span::styled(label, hdr(col == app.cursor.col)));
  }
  lines.push(Line::from(header));

  for row in app.scroll.row..app.scroll.row + visible_rows {
    let mut spans = vec![Span::styled(
      format!("{:>4} ", row + 1),
      hdr(row == app.cursor.row),
    )];
    for col in app.scroll.col..app.scroll.col + visible_cols {
      let addr = CellAddr::new(col, row);
      let value = app.book.value(app.active_sheet, addr);
      let mut style = st.cell;
      if matches!(value, Value::Error(_)) {
        style = style.patch(st.cell_error);
      }
      if addr == app.cursor {
        style = style.patch(st.cell_cursor);
      }
      spans.push(Span::styled(cell_text(value, COL_WIDTH as usize), style));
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
  let tail = match (&app.pending_keys(), &app.message) {
    (Some(keys), _) => format!("{keys} …"),
    (None, Some(msg)) => msg.clone(),
    (None, None) => key_hints(app),
  };
  let text = format!(" {} │ {file}{modified} │ {tail}", app.mode.label());
  f.render_widget(Paragraph::new(text).style(style), area);
}

/// Hints built from the current key bindings, so they stay right when keys are remapped.
fn key_hints(app: &App) -> String {
  [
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

/// Render a value into exactly `w` chars with a 1-char gap on the right. Text is left aligned
/// and truncated; numbers and booleans are right aligned, numbers too wide show `###`.
fn cell_text(v: &Value, w: usize) -> String {
  let inner = w.saturating_sub(1);
  let s = v.display();
  let right = matches!(v, Value::Number(_) | Value::Bool(_));
  let s = if s.chars().count() > inner {
    if matches!(v, Value::Number(_)) {
      "#".repeat(inner)
    } else {
      s.chars().take(inner).collect()
    }
  } else {
    s
  };
  if right {
    format!("{s:>inner$} ")
  } else {
    format!("{s:<inner$} ")
  }
}
