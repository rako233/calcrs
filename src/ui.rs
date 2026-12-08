//! Rendering: menu line, edit line, table, sheet tabs, status line.

use ratatui::{
  Frame,
  layout::{Constraint, Layout, Position, Rect},
  style::{Modifier, Style, Stylize},
  text::{Line, Span},
  widgets::Paragraph,
};

use crate::{
  address::{CellAddr, col_to_letters},
  app::{App, Mode},
  value::Value,
};

const COL_WIDTH: u16 = 10;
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

  draw_menu(f, menu);
  draw_edit_line(f, app, edit);
  draw_table(f, app, table);
  draw_tabs(f, app, tabs);
  draw_status(f, app, status);
}

fn draw_menu(f: &mut Frame, area: Rect) {
  let spans: Vec<Span> = MENU
    .iter()
    .flat_map(|m| {
      let (first, rest) = m.split_at(1);
      [
        Span::raw(" "),
        Span::raw(first).underlined(),
        Span::raw(rest),
        Span::raw(" "),
      ]
    })
    .collect();
  f.render_widget(Paragraph::new(Line::from(spans)).reversed(), area);
}

fn draw_edit_line(f: &mut Frame, app: &App, area: Rect) {
  let addr = format!(" {:<8}│ ", app.cursor.to_string());
  let prefix_len = addr.chars().count() as u16;
  let content = match app.mode {
    Mode::Edit => app.edit.as_string(),
    Mode::Navigate | Mode::Prompt(_) => app.current_raw().to_string(),
  };
  f.render_widget(
    Paragraph::new(Line::from(vec![Span::raw(addr).bold(), Span::raw(content)])),
    area,
  );
  if app.mode == Mode::Edit {
    f.set_cursor_position(Position::new(
      area.x + prefix_len + app.edit.cursor as u16,
      area.y,
    ));
  }
}

fn draw_table(f: &mut Frame, app: &mut App, area: Rect) {
  let row_hdr_w: u16 = 5;
  let visible_cols = ((area.width.saturating_sub(row_hdr_w)) / COL_WIDTH).max(1) as u32;
  let visible_rows = area.height.saturating_sub(1).max(1) as u32;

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

  let hdr = Style::new().add_modifier(Modifier::REVERSED);
  let mut lines = Vec::with_capacity(visible_rows as usize + 1);

  let mut header = vec![Span::styled(" ".repeat(row_hdr_w as usize), hdr)];
  for col in app.scroll.col..app.scroll.col + visible_cols {
    let style = if col == app.cursor.col {
      hdr.bold()
    } else {
      hdr
    };
    header.push(Span::styled(
      center(&col_to_letters(col), COL_WIDTH as usize),
      style,
    ));
  }
  lines.push(Line::from(header));

  for row in app.scroll.row..app.scroll.row + visible_rows {
    let style = if row == app.cursor.row {
      hdr.bold()
    } else {
      hdr
    };
    let mut spans = vec![Span::styled(format!("{:>4} ", row + 1), style)];
    for col in app.scroll.col..app.scroll.col + visible_cols {
      let addr = CellAddr::new(col, row);
      let text = cell_text(app.book.value(app.active_sheet, addr), COL_WIDTH as usize);
      let span = if addr == app.cursor {
        Span::raw(text).reversed()
      } else {
        Span::raw(text)
      };
      spans.push(span);
    }
    lines.push(Line::from(spans));
  }

  f.render_widget(Paragraph::new(lines), area);
}

fn draw_tabs(f: &mut Frame, app: &App, area: Rect) {
  let spans: Vec<Span> = app
    .book
    .sheets
    .iter()
    .enumerate()
    .map(|(i, s)| {
      let label = format!(" {} ", s.name);
      if i == app.active_sheet {
        Span::raw(label).reversed().bold()
      } else {
        Span::raw(label)
      }
    })
    .collect();
  f.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn draw_status(f: &mut Frame, app: &App, area: Rect) {
  if let Mode::Prompt(kind) = app.mode {
    let label = kind.label();
    let text = format!(" {label}{}", app.prompt.as_string());
    f.render_widget(Paragraph::new(text).reversed(), area);
    let x = area.x + 1 + label.chars().count() as u16 + app.prompt.cursor as u16;
    f.set_cursor_position(Position::new(x, area.y));
    return;
  }
  let file = app
    .path
    .as_ref()
    .map_or("[no file]".to_string(), |p| p.display().to_string());
  let modified = if app.is_modified() { " [+]" } else { "" };
  let tail = app
    .message
    .as_deref()
    .unwrap_or("Ctrl+S save  Ctrl+O open  Ctrl+Z/Y undo/redo  Shift+F11 new sheet  Ctrl+Q quit");
  let text = format!(" {} │ {file}{modified} │ {tail}", app.mode.label());
  f.render_widget(Paragraph::new(text).reversed(), area);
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

fn center(s: &str, w: usize) -> String {
  format!("{s:^w$}")
}
