//! Rendering: menu line, edit line, table, sheet tabs, status line. All styles come from the theme.

use ratatui::{
  Frame,
  crossterm::event::{KeyCode, KeyModifiers},
  layout::{Constraint, Layout, Position, Rect},
  style::{Modifier, Style},
  text::{Line, Span},
  widgets::{Block, Clear, Paragraph},
};

use crate::{
  address::{CellAddr, MAX_COLS, MAX_ROWS, col_to_letters},
  app::{App, Mode, PromptKind, TableLayout, command_matches},
  chart::{COLOR_NAMES, ChartKind, ErrorBars, Grid, Stacking},
  conditional::RuleKind,
  dialog::{CUSTOM, ChartDialog, Field, Level},
  file::style_name,
  format::{
    ANSI_NAMES, Align, Color as FmtColor, Format, NumberKind, NumberSettings, display_value,
  },
  formula::help,
  graphics,
  keymap::{Action, Chord, KeyMode},
  menu::{CONTEXT, MENUS, Menu, SEPARATOR, plain_label, split_label},
  theme::Styles,
  transfer::DataFormat,
  value::Value,
};

/// Width of the row numbers (up to 9999; see `row_header_width`).
pub const ROW_HDR_WIDTH: u16 = 5;

pub fn draw(f: &mut Frame, app: &mut App) {
  app.refresh_heights();
  if app.mode == Mode::Navigate {
    app.snap_cursor();
  }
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
  let layout = draw_panes(f, app, table);
  draw_borders(f, app, &layout);
  draw_filter_marks(f, app, &layout);
  draw_note_marks(f, app, &layout);
  draw_fill_handle(f, app, &layout);
  // Painted images (Sixel, iTerm2) would cover menus and dialogs: hidden while one is open.
  let popup_open = !matches!(
    app.mode,
    Mode::Navigate | Mode::Edit | Mode::Prompt(_) | Mode::Chart { .. }
  );
  if !(popup_open && app.graphics.mode() == graphics::Mode::Image) {
    draw_charts(f, app, &layout);
  }
  // Kept for mouse hit testing.
  app.table_layout = layout;
  draw_tabs(f, app, tabs);
  draw_status(f, app, status);
  match app.mode {
    Mode::Menu { menu: m, item } => draw_dropdown(f, app, menu, m, item),
    Mode::Context { item, x, y } => draw_context(f, app, item, x, y),
    Mode::Dialog => draw_format_dialog(f, app),
    Mode::Ranges { item } => draw_range_manager(f, app, item),
    Mode::Sort => draw_sort_dialog(f, app),
    Mode::Conditional { item } => draw_conditional_manager(f, app, item),
    Mode::Rule => draw_rule_dialog(f, app),
    Mode::Settings => draw_settings_dialog(f, app),
    Mode::ChartDialog => draw_chart_dialog(f, app),
    Mode::Transfer { .. } => draw_transfer_dialog(f, app),
    Mode::Names { item } => draw_names(f, app, item),
    Mode::NameEdit => draw_name_dialog(f, app),
    Mode::Replace => draw_replace_dialog(f, app),
    Mode::Filter => draw_filter_dialog(f, app),
    Mode::Validation => draw_validation_dialog(f, app),
    Mode::Print => draw_print_dialog(f, app),
    Mode::Pivot => draw_pivot_dialog(f, app),
    Mode::Dedup => draw_dedup_dialog(f, app),
    Mode::Subtotal => draw_subtotal_dialog(f, app),
    Mode::Calc => draw_calc_dialog(f, app),
    Mode::TableEdit => draw_table_dialog(f, app),
    Mode::GoalSeek => draw_goal_dialog(f, app),
    Mode::Solver => draw_solver_dialog(f, app),
    Mode::Split => draw_split_dialog(f, app),
    Mode::Pick { item } => draw_pick(f, app, item),
    Mode::Help => draw_help(f, app),
    _ => {}
  }
}

/// A bordered popup centered on the screen; returns the inner area.
fn popup(f: &mut Frame, title: &str, w: u16, h: u16, style: Style) -> Rect {
  let screen = f.area();
  let (w, h) = (w.min(screen.width), h.min(screen.height));
  let rect = Rect::new(
    screen.x + (screen.width - w) / 2,
    screen.y + (screen.height - h) / 2,
    w,
    h,
  );
  f.render_widget(Clear, rect);
  let block = Block::bordered()
    .title(format!(" {title} "))
    .border_style(style)
    .style(style);
  let inner = block.inner(rect);
  f.render_widget(block, rect);
  inner
}

const DIALOG_LABEL_W: usize = 15;

/// Options of a choice field: the selected one in brackets (highlighted while focused).
fn choice_spans<'a>(opts: &[String], selected: usize, focused: bool, st: &Styles) -> Vec<Span<'a>> {
  let mut spans = Vec::new();
  for (i, o) in opts.iter().enumerate() {
    if i == selected {
      let style = if focused { st.menu_selected } else { st.menu };
      spans.push(Span::styled(format!("[{o}]"), style));
    } else {
      spans.push(Span::styled(format!(" {o} "), st.menu));
    }
  }
  spans
}

/// Swatches for ANSI colors `from..to` (choice indices `2 + i`), selected one in brackets.
fn swatch_spans<'a>(from: u8, to: u8, choice: usize, focused: bool, st: &Styles) -> Vec<Span<'a>> {
  let mut spans = Vec::new();
  for i in from..to {
    let sel = choice == 2 + i as usize;
    let bracket = if sel && focused {
      st.menu_selected
    } else {
      st.menu
    };
    let swatch = Style::new().fg(st.color(FmtColor::Ansi(i)));
    spans.push(Span::styled(if sel { "[" } else { " " }, bracket));
    spans.push(Span::styled("■", swatch));
    spans.push(Span::styled(if sel { "]" } else { " " }, bracket));
  }
  spans
}

fn draw_format_dialog(f: &mut Frame, app: &App) {
  let Some(d) = &app.dialog else { return };
  let st = &app.styles;
  let inner = popup(f, "Format", 66, 23, st.menu);
  let focused = d.focused();
  let tri = |v: Option<bool>| match v {
    None => 0,
    Some(true) => 1,
    Some(false) => 2,
  };
  let tri_opts: Vec<String> = ["inherit", "on", "off"].map(String::from).to_vec();
  let mut lines: Vec<Line> = Vec::new();
  let label = |field: Field| -> Vec<Span<'static>> {
    let (style, key) = if field == focused {
      (
        st.menu_selected,
        st.menu_selected.add_modifier(Modifier::UNDERLINED),
      )
    } else {
      (st.menu, st.menu_key)
    };
    let mut spans = label_spans(field.label(), style, key);
    let used = plain_label(field.label()).chars().count() + 2;
    spans.push(Span::styled(
      " ".repeat(DIALOG_LABEL_W.saturating_sub(used)),
      st.menu,
    ));
    spans
  };
  let indent = || Span::styled(" ".repeat(DIALOG_LABEL_W), st.menu);

  for field in Field::ALL {
    let is_focused = field == focused;
    let mut spans = label(field);
    match field {
      Field::ApplyTo if d.for_rule.is_some() => {
        let (lo, hi) = d.range;
        let text = format!("rule {lo}:{hi}: {}", d.for_rule.as_deref().unwrap_or(""));
        let text: String = text.chars().take(48).collect();
        spans.push(Span::styled(format!(" {text}"), st.menu));
        lines.push(Line::from(spans));
        lines.push(Line::from(""));
      }
      Field::ApplyTo => {
        let (lo, hi) = d.range;
        let range = if lo == hi {
          format!("Range {lo}")
        } else {
          format!("Range {lo}:{hi}")
        };
        let opts = vec!["Cells".to_string(), range, "Sheet".to_string()];
        let sel = Level::ALL.iter().position(|l| *l == d.level).unwrap_or(0);
        spans.extend(choice_spans(&opts, sel, is_focused, st));
        lines.push(Line::from(spans));
        lines.push(Line::from(""));
      }
      Field::Fg | Field::Bg => {
        let c = if field == Field::Fg { &d.fg } else { &d.bg };
        let first = ["inherit", "default"].map(String::from).to_vec();
        let sel = if c.choice < 2 { c.choice } else { usize::MAX };
        spans.extend(choice_spans(&first, sel, is_focused, st));
        spans.extend(swatch_spans(0, 8, c.choice, is_focused, st));
        lines.push(Line::from(spans));
        let mut row = vec![indent()];
        // Line up the second swatch row under the first.
        row.push(Span::styled(" ".repeat(18), st.menu));
        row.extend(swatch_spans(8, 16, c.choice, is_focused, st));
        if c.choice == CUSTOM {
          let hex = format!("custom #{:_<6}", c.hex);
          row.extend(choice_spans(&[hex], 0, is_focused, st));
        } else {
          if d.truecolor {
            row.push(Span::styled(" custom ", st.menu));
          }
          if (2..CUSTOM).contains(&c.choice) {
            row.push(Span::styled(
              format!(" {}", ANSI_NAMES[c.choice - 2]),
              st.menu,
            ));
          }
        }
        lines.push(Line::from(row));
      }
      Field::Bold
      | Field::Italic
      | Field::Underline
      | Field::Strike
      | Field::Thousands
      | Field::Wrap => {
        let v = match field {
          Field::Bold => d.format.bold,
          Field::Italic => d.format.italic,
          Field::Underline => d.format.underline,
          Field::Strike => d.format.strikethrough,
          Field::Wrap => d.format.wrap,
          _ => d.format.thousands,
        };
        spans.extend(choice_spans(&tri_opts, tri(v), is_focused, st));
        lines.push(Line::from(spans));
      }
      Field::Align => {
        let mut opts = vec!["inherit".to_string()];
        opts.extend(Align::ALL.iter().map(|a| a.name().to_string()));
        let sel = d.format.align.map_or(0, |a| 1 + a as usize);
        spans.extend(choice_spans(&opts, sel, is_focused, st));
        lines.push(Line::from(spans));
      }
      Field::Number => {
        let mut opts = vec!["inherit".to_string()];
        opts.extend(NumberKind::ALL.iter().map(|k| k.name().to_string()));
        let sel = d.format.number.map_or(0, |k| 1 + k as usize);
        spans.extend(choice_spans(&opts, sel, is_focused, st));
        lines.push(Line::from(spans));
      }
      Field::Decimals => {
        let v = d
          .format
          .decimals
          .map_or("inherit".to_string(), |n| n.to_string());
        spans.extend(choice_spans(&[format!("‹ {v} ›")], 0, is_focused, st));
        lines.push(Line::from(spans));
      }
      Field::Code => {
        let text = if d.code_text.is_empty() && !is_focused {
          Span::styled(" inherit (e.g. #,##0.00;[Red]-#,##0.00)", st.menu_disabled)
        } else {
          let cursor = if is_focused { "█" } else { "" };
          let style = if is_focused {
            st.menu_selected
          } else {
            st.menu
          };
          Span::styled(format!(" {}{cursor}", d.code_text), style)
        };
        spans.push(text);
        lines.push(Line::from(spans));
      }
      Field::Border => {
        let v = d
          .format
          .border
          .map_or("inherit".to_string(), crate::format::border::name);
        spans.extend(choice_spans(&[format!("‹ {v} ›")], 0, is_focused, st));
        lines.push(Line::from(spans));
      }
    }
  }

  // Preview: the cursor cell's value (or a sample number) with the resulting format.
  lines.push(Line::from(""));
  let mut spans = vec![Span::styled(
    format!(" {:<w$}", "Preview", w = DIALOG_LABEL_W - 1),
    st.menu,
  )];
  match d.result() {
    Ok(fmt) => {
      let sheet = &app.book.sheets[app.active_sheet];
      let eff = match d.level {
        Level::Cells => fmt.or(&app.book.inherited_format(app.active_sheet, app.cursor)),
        Level::Range => fmt.or(&sheet.format),
        Level::Sheet => fmt,
      };
      let sample = Value::Number(1234.5678);
      let value = match app.book.value(app.active_sheet, app.cursor) {
        Value::Empty => &sample,
        v => v,
      };
      let text = cell_text(value, &eff, &app.numbers, 21);
      spans.push(Span::styled(text, apply_format(st.cell, &eff, st)));
    }
    Err(e) => spans.push(Span::styled(e, st.menu)),
  }
  lines.push(Line::from(spans));

  let key = |a| app.keymap.key_for(KeyMode::Dialog, a).unwrap_or_default();
  let help = [
    format!(
      " {} OK  {} cancel  {} inherit  Space next value",
      key(Action::DialogOk),
      key(Action::DialogCancel),
      key(Action::DialogDelete),
    ),
    format!(
      " {}/{} change  {}/{} field  letter: jump to field",
      key(Action::DialogLeft),
      key(Action::DialogRight),
      key(Action::DialogPrev),
      key(Action::DialogNext),
    ),
  ];
  for h in help {
    lines.push(Line::from(Span::styled(h, st.menu_disabled)));
  }
  f.render_widget(Paragraph::new(lines).style(st.menu), inner);
}

fn draw_settings_dialog(f: &mut Frame, app: &App) {
  use crate::dialog::{
    CURRENCY_POSITIONS, DECIMAL_SEPARATORS, SettingsDialog as S, THOUSANDS_SEPARATORS,
  };
  let Some(d) = &app.settings_dialog else {
    return;
  };
  let st = &app.styles;
  let n = &d.config.number;
  let label = |text: &str, field: usize| {
    let style = if d.field == field {
      st.menu_selected
    } else {
      st.menu
    };
    Span::styled(format!(" {text:<18}"), style)
  };
  let input = |text: &str, field: usize| {
    let focused = d.field == field;
    let style = if focused { st.menu_selected } else { st.menu };
    let cursor = if focused { "█" } else { "" };
    // The currency symbol is quoted: its spaces matter.
    let text = if field == S::CURRENCY {
      format!("\"{text}\"")
    } else {
      text.to_string()
    };
    Span::styled(format!(" {text}{cursor}"), style)
  };
  let choices = |opts: &[&str], cur: &str, field: usize| {
    let opts: Vec<String> = opts.iter().map(|o| o.to_string()).collect();
    let sel = opts.iter().position(|o| o == cur).unwrap_or(0);
    choice_spans(&opts, sel, d.field == field, st)
  };
  let row = |mut spans: Vec<Span<'static>>, first: Span<'static>| {
    spans.insert(0, first);
    Line::from(spans)
  };
  let shown = |pairs: &[(&str, &str)], cur: &str| {
    pairs
      .iter()
      .find(|p| p.0 == cur)
      .map_or(cur.to_string(), |p| p.1.to_string())
  };
  let shown_list = |pairs: &[(&'static str, &'static str)]| -> Vec<&'static str> {
    pairs.iter().map(|p| p.1).collect()
  };
  let dates: Vec<&str> = crate::date::DateStyle::ALL
    .iter()
    .map(|s| s.name())
    .collect();
  let mut lines = vec![
    row(
      choice_spans(
        &[format!("‹ {} ›", d.config.theme)],
        0,
        d.field == S::THEME,
        st,
      ),
      label("Theme", S::THEME),
    ),
    Line::from(vec![
      label("Leader key", S::LEADER),
      input(&d.config.leader, S::LEADER),
    ]),
    Line::from(""),
    row(
      choices(
        &shown_list(&DECIMAL_SEPARATORS),
        &shown(&DECIMAL_SEPARATORS, &n.decimal_separator),
        S::DECIMAL,
      ),
      label("Decimal separator", S::DECIMAL),
    ),
    row(
      choices(
        &shown_list(&THOUSANDS_SEPARATORS),
        &shown(&THOUSANDS_SEPARATORS, &n.thousands_separator),
        S::THOUSANDS,
      ),
      label("Thousands", S::THOUSANDS),
    ),
    Line::from(vec![
      label("Currency symbol", S::CURRENCY),
      input(&n.currency_symbol, S::CURRENCY),
    ]),
    row(
      choices(&CURRENCY_POSITIONS, &n.currency_position, S::POSITION),
      label("Currency position", S::POSITION),
    ),
    row(
      choices(&dates, &n.date_format, S::DATE),
      label("Date format", S::DATE),
    ),
    Line::from(""),
    Line::from(vec![
      label("Undo steps", S::UNDO),
      input(&d.undo_text, S::UNDO),
    ]),
    Line::from(vec![
      label("Key timeout (ms)", S::TIMEOUT),
      input(&d.timeout_text, S::TIMEOUT),
    ]),
    row(
      choices(
        &["on", "off"],
        if d.config.system_clipboard {
          "on"
        } else {
          "off"
        },
        S::CLIPBOARD,
      ),
      label("System clipboard", S::CLIPBOARD),
    ),
    row(
      choices(
        &["on", "off"],
        if d.config.mouse { "on" } else { "off" },
        S::MOUSE,
      ),
      label("Mouse", S::MOUSE),
    ),
    row(
      choices(
        &["on", "off"],
        if d.config.autocomplete { "on" } else { "off" },
        S::AUTOCOMPLETE,
      ),
      label("Autocomplete", S::AUTOCOMPLETE),
    ),
    Line::from(vec![
      label("Autosave (min)", S::AUTOSAVE),
      input(&d.autosave_text, S::AUTOSAVE),
    ]),
    row(
      choices(
        &["on", "off"],
        if d.config.backup_on_save { "on" } else { "off" },
        S::BACKUP,
      ),
      label("Backup on save", S::BACKUP),
    ),
    Line::from(""),
  ];
  // Preview of the number settings, or what is wrong with them.
  let preview = NumberSettings::new(&n.decimal_separator, &n.thousands_separator)
    .and_then(|ns| {
      ns.with_currency_and_date(&n.currency_symbol, &n.currency_position, &n.date_format)
    })
    .map(|ns| {
      let f = |k| Format {
        number: Some(k),
        thousands: Some(true),
        decimals: Some(2),
        ..Default::default()
      };
      let show = |v: f64, k| display_value(&Value::Number(v), &f(k), &ns);
      format!(
        "{}   {}   {}",
        show(1234567.891, NumberKind::General),
        show(-1234.5, NumberKind::Currency),
        show(46365.0, NumberKind::Date),
      )
    });
  lines.push(match preview {
    Ok(p) => Line::from(vec![
      Span::styled(" Preview           ", st.menu),
      Span::styled(p, st.cell),
    ]),
    Err(e) => Line::from(Span::styled(format!(" {e}"), st.cell_error.patch(st.menu))),
  });
  lines.push(Line::from(""));
  if d.field == S::LEADER {
    lines.push(Line::from(Span::styled(
      " Leader: a ctrl/alt or special key, e.g. ctrl+space, ctrl+t, f9",
      st.menu_disabled,
    )));
  }
  let key = |a| app.keymap.key_for(KeyMode::Dialog, a).unwrap_or_default();
  lines.push(Line::from(Span::styled(
    format!(
      " {} save  {} cancel  {}/{} change  {}/{} field",
      key(Action::DialogOk),
      key(Action::DialogCancel),
      key(Action::DialogLeft),
      key(Action::DialogRight),
      key(Action::DialogPrev),
      key(Action::DialogNext),
    ),
    st.menu_disabled,
  )));
  let inner = popup(f, "Settings", 70, lines.len() as u16 + 2, st.menu);
  f.render_widget(Paragraph::new(lines).style(st.menu), inner);
}

/// The AutoFilter's header cells get `▾` in their last character (`▼` when filtered).
/// Cell borders in a character grid: a right border is `▕` in the cell's gap (its last
/// character), a left one in the gap of the column before; a bottom border underlines the
/// cell, a top one the row above it on screen. `▕` is at the right edge of its character,
/// where the underlines begin and end, so the corners close (`│` is in the middle).
fn draw_borders(f: &mut Frame, app: &App, layout: &TableLayout) {
  use crate::format::border::*;
  let (book, sheet) = (&app.book, app.active_sheet);
  if !book.has_borders(sheet) {
    return;
  }
  let buf = f.buffer_mut();
  let mut underline = |x: u16, w: u16, y: u16| {
    for cx in x..x + w {
      if let Some(cell) = buf.cell_mut((cx, y)) {
        cell.modifier.insert(Modifier::UNDERLINED);
      }
    }
  };
  let mut bars = Vec::new();
  let rows = &layout.rows;
  for (i, &(row, y)) in rows.iter().enumerate() {
    // Taller rows: the bottom border on the last line, the top one above the first.
    let first = i == 0 || rows[i - 1].0 != row;
    let last = i + 1 == rows.len() || rows[i + 1].0 != row;
    for &(col, x, w) in &layout.cols {
      let m = book
        .display_format(sheet, CellAddr::new(col, row))
        .border
        .unwrap_or(0);
      if m == 0 || w == 0 {
        continue;
      }
      if m & BOTTOM != 0 && last {
        underline(x, w, y);
      }
      if m & TOP != 0 && first && y > 0 {
        underline(x, w, y - 1);
      }
      if m & RIGHT != 0 {
        bars.push((x + w - 1, y));
      }
      if m & LEFT != 0 && x > 0 {
        bars.push((x - 1, y));
      }
    }
  }
  for (x, y) in bars {
    if let Some(cell) = buf.cell_mut((x, y)) {
      cell.set_symbol("▕");
    }
  }
}

/// Cells with a note get a red `◥` in their last character (the gap), like the usual triangle.
/// The fill handle `▗` in the last character of the selection's bottom-right cell (on its
/// last line): only while several cells are selected, in navigate mode with the mouse on;
/// remembered for mouse hits.
fn draw_fill_handle(f: &mut Frame, app: &App, layout: &TableLayout) {
  app.fill_handle.set(None);
  if !app.mouse || app.mode != Mode::Navigate || app.painting() || !app.has_range() {
    return;
  }
  let (_, hi) = app.selection();
  let hi = app
    .book
    .merge_at(app.active_sheet, hi)
    .map_or(hi, |(_, mhi)| mhi);
  let Some(&(_, x, w)) = layout.cols.iter().rev().find(|c| c.0 == hi.col) else {
    return;
  };
  let Some(&(_, y)) = layout.rows.iter().rev().find(|r| r.0 == hi.row) else {
    return;
  };
  if w == 0 {
    return;
  }
  let pos = (x + w - 1, y);
  if let Some(cell) = f.buffer_mut().cell_mut(pos) {
    cell.set_symbol("▗").set_style(app.styles.cell_cursor);
    app.fill_handle.set(Some(pos));
  }
}

fn draw_note_marks(f: &mut Frame, app: &App, layout: &TableLayout) {
  let notes = &app.book.sheets[app.active_sheet].notes;
  if notes.is_empty() {
    return;
  }
  let buf = f.buffer_mut();
  for &(row, y) in first_lines(layout) {
    for &(col, x, w) in &layout.cols {
      if w >= 2
        && notes.contains_key(&CellAddr::new(col, row))
        && let Some(cell) = buf.cell_mut((x + w - 1, y))
      {
        cell.set_symbol("◥").set_fg(ratatui::style::Color::Red);
      }
    }
  }
}

/// The first screen line of each shown row (taller rows have several entries).
fn first_lines(layout: &TableLayout) -> impl Iterator<Item = &(u32, u16)> {
  layout
    .rows
    .iter()
    .enumerate()
    .filter(|(i, (row, _))| *i == 0 || layout.rows[i - 1].0 != *row)
    .map(|(_, e)| e)
}

fn draw_filter_marks(f: &mut Frame, app: &App, layout: &TableLayout) {
  let Some(flt) = &app.book.sheets[app.active_sheet].filter else {
    return;
  };
  let Some(&(_, y)) = layout.rows.iter().find(|(r, _)| *r == flt.lo.row) else {
    return;
  };
  let buf = f.buffer_mut();
  for &(col, x, w) in &layout.cols {
    if !flt.has_column(col) || w < 2 {
      continue;
    }
    let mark = if flt.columns.contains_key(&col) {
      "▼"
    } else {
      "▾"
    };
    if let Some(cell) = buf.cell_mut((x + w - 1, y)) {
      cell.set_symbol(mark);
    }
  }
}

fn draw_validation_dialog(f: &mut Frame, app: &App) {
  use crate::dialog::ValidationDialog as V;
  use crate::validation::ValidationKind as K;
  let Some(d) = &app.validation_dialog else {
    return;
  };
  let st = &app.styles;
  let style = |field: usize| {
    if d.field == field {
      st.menu_selected
    } else {
      st.menu
    }
  };
  let label = |text: &str, field: usize| Span::styled(format!(" {text:<10}"), style(field));
  let input = |text: &str, field: usize| {
    let shown = if d.field == field {
      format!(" {text}█")
    } else {
      format!(" {text}")
    };
    Span::styled(shown, style(field))
  };
  let kind = match d.kind {
    None => "none (remove)",
    Some(K::List) => "list",
    Some(K::Whole) => "whole number",
    Some(K::Decimal) => "decimal",
    Some(K::Date) => "date",
    Some(K::TextLength) => "text length",
    Some(K::Custom) => "custom formula",
  };
  let mut lines = vec![
    Line::from(vec![label("Range", V::RANGE), input(&d.range, V::RANGE)]),
    Line::from(
      [label("Allow", V::TYPE)]
        .into_iter()
        .chain(choice_spans(
          &[format!("‹ {kind} ›")],
          0,
          d.field == V::TYPE,
          st,
        ))
        .collect::<Vec<_>>(),
    ),
  ];
  let (first, hint) = match d.kind {
    Some(K::List) => ("Values", " a,b,c or =A1:A9 (a range or name)"),
    Some(K::Custom) => ("Formula", " for the first cell of the range, e.g. =A2>B2"),
    Some(K::Date) => (
      "Minimum",
      " dates like 2026-12-31 or =formulas; empty = no bound",
    ),
    Some(_) => (
      "Minimum",
      " numbers (. as decimal point) or =formulas; empty = no bound",
    ),
    None => ("", ""),
  };
  if d.shows(V::VALUE) {
    lines.push(Line::from(vec![
      label(first, V::VALUE),
      input(&d.values[0], V::VALUE),
    ]));
  }
  if d.shows(V::VALUE2) {
    lines.push(Line::from(vec![
      label("Maximum", V::VALUE2),
      input(&d.values[1], V::VALUE2),
    ]));
  }
  if d.shows(V::ERROR) {
    lines.push(Line::from(
      [label("Invalid", V::ERROR)]
        .into_iter()
        .chain(choice_spans(
          &["refuse".to_string(), "warn".to_string()],
          (!d.stop) as usize,
          d.field == V::ERROR,
          st,
        ))
        .collect::<Vec<_>>(),
    ));
  }
  lines.push(Line::from(""));
  lines.push(Line::from(Span::styled(hint, st.menu_disabled)));
  let key = |a| app.keymap.key_for(KeyMode::Dialog, a).unwrap_or_default();
  lines.push(Line::from(Span::styled(
    format!(
      " {} OK  {} cancel  {}/{} change  {}/{} field",
      key(Action::DialogOk),
      key(Action::DialogCancel),
      key(Action::DialogLeft),
      key(Action::DialogRight),
      key(Action::DialogPrev),
      key(Action::DialogNext),
    ),
    st.menu_disabled,
  )));
  let inner = popup(f, "Data validation", 72, lines.len() as u16 + 2, st.menu);
  f.render_widget(Paragraph::new(lines).style(st.menu), inner);
}

fn draw_goal_dialog(f: &mut Frame, app: &App) {
  let Some(d) = &app.goal_dialog else { return };
  let st = &app.styles;
  let row = |label: &str, text: &str, field: usize| {
    let style = if d.field == field {
      st.menu_selected
    } else {
      st.menu
    };
    let cursor = if d.field == field { "█" } else { "" };
    Line::from(vec![
      Span::styled(format!(" {label:<14}"), style),
      Span::styled(format!(" {text}{cursor}"), style),
    ])
  };
  let key = |a| app.keymap.key_for(KeyMode::Dialog, a).unwrap_or_default();
  let lines = vec![
    row("Set cell", &d.target, 0),
    row("To value", &d.value, 1),
    row("By changing", &d.changing, 2),
    Line::from(""),
    Line::from(Span::styled(
      " Changes the cell until the formula cell has the value.",
      st.menu_disabled,
    )),
    Line::from(Span::styled(
      format!(
        " {} OK  {} cancel",
        key(Action::DialogOk),
        key(Action::DialogCancel)
      ),
      st.menu_disabled,
    )),
  ];
  let inner = popup(f, "Goal seek", 64, lines.len() as u16 + 2, st.menu);
  f.render_widget(Paragraph::new(lines).style(st.menu), inner);
}

fn draw_solver_dialog(f: &mut Frame, app: &App) {
  use crate::dialog::{SolveGoal, SolverDialog as S};
  let Some(d) = &app.solver_dialog else { return };
  let st = &app.styles;
  let style = |field: usize| {
    if d.field == field {
      st.menu_selected
    } else {
      st.menu
    }
  };
  let row = |label: &str, text: &str, field: usize, empty: &str| {
    let shown = if text.is_empty() && d.field != field {
      Span::styled(format!(" {empty}"), st.menu_disabled)
    } else {
      let cursor = if d.field == field { "█" } else { "" };
      Span::styled(format!(" {text}{cursor}"), style(field))
    };
    Line::from(vec![
      Span::styled(format!(" {label:<14}"), style(field)),
      shown,
    ])
  };
  let goal = match d.goal {
    SolveGoal::Max => "maximum",
    SolveGoal::Min => "minimum",
    SolveGoal::Value => "value of",
  };
  let mut goal_line = vec![Span::styled(format!(" {:<14}", "To"), style(S::GOAL))];
  goal_line.extend(choice_spans(
    &[format!("‹ {goal} ›")],
    0,
    d.field == S::GOAL,
    st,
  ));
  let mut lines = vec![
    row("Objective", &d.objective, S::OBJECTIVE, "a formula cell"),
    Line::from(goal_line),
  ];
  if d.shows(S::VALUE) {
    lines.push(row("Value", &d.value, S::VALUE, ""));
  }
  lines.push(row(
    "Changing",
    &d.variables,
    S::VARIABLES,
    "cells, e.g. B2:B5",
  ));
  for i in 0..4 {
    let hint = if i == 0 {
      "e.g. B2:B5 >= 0, C9 <= 100"
    } else {
      ""
    };
    lines.push(row(
      &format!("Constraint {}", i + 1),
      &d.constraints[i],
      S::CONSTRAINT + i,
      hint,
    ));
  }
  lines.push(Line::from(""));
  let key = |a| app.keymap.key_for(KeyMode::Dialog, a).unwrap_or_default();
  lines.push(Line::from(Span::styled(
    format!(
      " {} solve  {} cancel  {}/{} change",
      key(Action::DialogOk),
      key(Action::DialogCancel),
      key(Action::DialogLeft),
      key(Action::DialogRight)
    ),
    st.menu_disabled,
  )));
  let inner = popup(f, "Solver", 72, lines.len() as u16 + 2, st.menu);
  f.render_widget(Paragraph::new(lines).style(st.menu), inner);
}

fn draw_table_dialog(f: &mut Frame, app: &App) {
  use crate::dialog::TableDialog as T;
  let Some(d) = &app.table_dialog else { return };
  let st = &app.styles;
  let style = |field: usize| {
    if d.field == field {
      st.menu_selected
    } else {
      st.menu
    }
  };
  let label = |text: &str, field: usize| Span::styled(format!(" {text:<14}"), style(field));
  let input = |text: &str, field: usize| {
    let cursor = if d.field == field { "█" } else { "" };
    Span::styled(format!(" {text}{cursor}"), style(field))
  };
  let yes_no = |on: bool, field: usize| -> Vec<Span<'static>> {
    choice_spans(
      &["yes".to_string(), "no".to_string()],
      usize::from(!on),
      d.field == field,
      st,
    )
  };
  let mut totals = vec![label("Totals row", T::TOTALS)];
  totals.extend(yes_no(d.totals, T::TOTALS));
  let mut banded = vec![label("Banded rows", T::BANDED)];
  banded.extend(yes_no(d.banded, T::BANDED));
  let key = |a| app.keymap.key_for(KeyMode::Dialog, a).unwrap_or_default();
  let lines = vec![
    Line::from(vec![label("Range", T::RANGE), input(&d.range, T::RANGE)]),
    Line::from(vec![label("Name", T::NAME), input(&d.name, T::NAME)]),
    Line::from(totals),
    Line::from(banded),
    Line::from(""),
    Line::from(Span::styled(
      " The first row holds the column names. Formulas: Name[Column], Name[@Column].",
      st.menu_disabled,
    )),
    Line::from(Span::styled(
      format!(
        " {} OK  {} cancel",
        key(Action::DialogOk),
        key(Action::DialogCancel)
      ),
      st.menu_disabled,
    )),
  ];
  let title = if d.editing.is_some() {
    "Table"
  } else {
    "Format as table"
  };
  let inner = popup(f, title, 76, lines.len() as u16 + 2, st.menu);
  f.render_widget(Paragraph::new(lines).style(st.menu), inner);
}

fn draw_calc_dialog(f: &mut Frame, app: &App) {
  use crate::dialog::CalcDialog as C;
  let Some(d) = &app.calc_dialog else { return };
  let st = &app.styles;
  let style = |field: usize| {
    if d.field == field {
      st.menu_selected
    } else {
      st.menu
    }
  };
  let label = |text: &str, field: usize| Span::styled(format!(" {text:<20}"), style(field));
  let input = |text: &str, field: usize| {
    let cursor = if d.field == field { "█" } else { "" };
    Span::styled(format!(" {text}{cursor}"), style(field))
  };
  let mut row = vec![label("Iterative", C::ITERATIVE)];
  row.extend(choice_spans(
    &["on".to_string(), "off".to_string()],
    usize::from(!d.iterative),
    d.field == C::ITERATIVE,
    st,
  ));
  let key = |a| app.keymap.key_for(KeyMode::Dialog, a).unwrap_or_default();
  let lines = vec![
    Line::from(row),
    Line::from(vec![
      label("Maximum iterations", C::ITERATIONS),
      input(&d.iterations, C::ITERATIONS),
    ]),
    Line::from(vec![
      label("Maximum change", C::CHANGE),
      input(&d.change, C::CHANGE),
    ]),
    Line::from(""),
    Line::from(Span::styled(
      " On: circular references are calculated in turns until they change less",
      st.menu_disabled,
    )),
    Line::from(Span::styled(
      " than the maximum change. Off: they are #CIRC!.",
      st.menu_disabled,
    )),
    Line::from(Span::styled(
      format!(
        " {} OK  {} cancel",
        key(Action::DialogOk),
        key(Action::DialogCancel)
      ),
      st.menu_disabled,
    )),
  ];
  let inner = popup(
    f,
    "Calculation options",
    72,
    lines.len() as u16 + 2,
    st.menu,
  );
  f.render_widget(Paragraph::new(lines).style(st.menu), inner);
}

fn draw_subtotal_dialog(f: &mut Frame, app: &App) {
  use crate::dialog::SUBTOTAL_FUNCS;
  let Some(d) = &app.subtotal_dialog else {
    return;
  };
  let st = &app.styles;
  let style = |line: usize| {
    if d.cursor == line {
      st.menu_selected
    } else {
      st.menu
    }
  };
  let check = |on: bool| if on { "[x]" } else { "[ ]" };
  const LIST: usize = 12;
  let first = d.cursor.saturating_sub(3).saturating_sub(LIST - 1);
  let mut lines = vec![
    Line::from(Span::styled(
      format!(" At each change in:  ‹ {} ›", d.name(d.at)),
      style(0),
    )),
    Line::from(Span::styled(
      format!(" Use function:       ‹ {} ›", SUBTOTAL_FUNCS[d.func].0),
      style(1),
    )),
    Line::from(Span::styled(
      format!(" {} Replace current subtotals", check(d.replace)),
      style(2),
    )),
    Line::from(""),
    Line::from(Span::styled(" Add subtotal to:", st.menu_disabled)),
  ];
  for i in (0..d.cols.len()).skip(first).take(LIST) {
    let name: String = d.name(i).chars().take(50).collect();
    let mark = if i == d.at { "   (grouping)" } else { "" };
    lines.push(Line::from(Span::styled(
      format!("   {} {name}{mark}", check(d.cols[i].1 && i != d.at)),
      style(i + 3),
    )));
  }
  if d.cols.len() > first + LIST {
    lines.push(Line::from(Span::styled("   …", st.menu_disabled)));
  }
  lines.push(Line::from(""));
  lines.push(Line::from(Span::styled(
    " Groups are runs of equal values: sort by that column first.",
    st.menu_disabled,
  )));
  let key = |a| app.keymap.key_for(KeyMode::Dialog, a).unwrap_or_default();
  lines.push(Line::from(Span::styled(
    format!(
      " Left/right/space change  {} OK  {} cancel",
      key(Action::DialogOk),
      key(Action::DialogCancel)
    ),
    st.menu_disabled,
  )));
  let title = format!("Subtotals in {}:{}", d.lo, d.hi);
  let inner = popup(f, &title, 66, lines.len() as u16 + 2, st.menu);
  f.render_widget(Paragraph::new(lines).style(st.menu), inner);
}

fn draw_dedup_dialog(f: &mut Frame, app: &App) {
  let Some(d) = &app.dedup_dialog else { return };
  let st = &app.styles;
  let style = |line: usize| {
    if d.cursor == line {
      st.menu_selected
    } else {
      st.menu
    }
  };
  let check = |on: bool| if on { "[x]" } else { "[ ]" };
  const LIST: usize = 14;
  let first = d.cursor.saturating_sub(2).saturating_sub(LIST - 1);
  let mut lines = vec![
    Line::from(Span::styled(
      format!(" {} The first row is a header", check(d.header)),
      style(0),
    )),
    Line::from(""),
    Line::from(Span::styled(" Compare these columns:", st.menu_disabled)),
    Line::from(Span::styled(
      format!(" {} (select all)", check(d.cols.iter().all(|c| c.1))),
      style(1),
    )),
  ];
  for i in (0..d.cols.len()).skip(first).take(LIST) {
    let name: String = d.name(i).chars().take(50).collect();
    lines.push(Line::from(Span::styled(
      format!("   {} {name}", check(d.cols[i].1)),
      style(i + 2),
    )));
  }
  if d.cols.len() > first + LIST {
    lines.push(Line::from(Span::styled("   …", st.menu_disabled)));
  }
  lines.push(Line::from(""));
  lines.push(Line::from(Span::styled(
    " Rows equal in these columns to an earlier row are removed.",
    st.menu_disabled,
  )));
  let key = |a| app.keymap.key_for(KeyMode::Dialog, a).unwrap_or_default();
  lines.push(Line::from(Span::styled(
    format!(
      " Space toggle  {} remove  {} cancel",
      key(Action::DialogOk),
      key(Action::DialogCancel)
    ),
    st.menu_disabled,
  )));
  let title = format!("Remove duplicates in {}:{}", d.lo, d.hi);
  let inner = popup(f, &title, 66, lines.len() as u16 + 2, st.menu);
  f.render_widget(Paragraph::new(lines).style(st.menu), inner);
}

fn draw_split_dialog(f: &mut Frame, app: &App) {
  use crate::dialog::SplitDialog as S;
  let Some(d) = &app.split_dialog else { return };
  let st = &app.styles;
  let style = |field: usize| {
    if d.field == field {
      st.menu_selected
    } else {
      st.menu
    }
  };
  let label = |text: &str, field: usize| Span::styled(format!(" {text:<15}"), style(field));
  let mut row = vec![label("Delimiter", S::SPLIT)];
  row.extend(choice_spans(
    &[format!("‹ {} ›", d.split.name())],
    0,
    d.field == S::SPLIT,
    st,
  ));
  let mut lines = vec![Line::from(row)];
  if d.shows(S::OTHER) {
    let cursor = if d.field == S::OTHER { "█" } else { "" };
    lines.push(Line::from(vec![
      label("Character", S::OTHER),
      Span::styled(format!(" {}{cursor}", d.other), style(S::OTHER)),
    ]));
  }
  let mut row = vec![label("Several as one", S::MERGE)];
  row.extend(choice_spans(
    &["yes".to_string(), "no".to_string()],
    usize::from(!d.merge),
    d.field == S::MERGE,
    st,
  ));
  lines.push(Line::from(row));
  let cursor = if d.field == S::DEST { "█" } else { "" };
  lines.push(Line::from(vec![
    label("Destination", S::DEST),
    Span::styled(format!(" {}{cursor}", d.dest), style(S::DEST)),
  ]));
  lines.push(Line::from(""));
  lines.push(Line::from(Span::styled(" Preview:", st.menu_disabled)));
  // The first rows as they would be split.
  let sheet = app.active_sheet;
  for r in d.lo.row..=d.hi.row.min(d.lo.row + 3) {
    let text = app.book.value(sheet, CellAddr::new(d.lo.col, r)).display();
    let shown = match d.delimiter(&text) {
      Some(delim) => d.pieces(&text, delim).join(" │ "),
      None => "(type the delimiter)".into(),
    };
    let shown: String = shown.chars().take(66).collect();
    lines.push(Line::from(Span::styled(format!("  {shown}"), st.menu)));
  }
  lines.push(Line::from(""));
  let key = |a| app.keymap.key_for(KeyMode::Dialog, a).unwrap_or_default();
  lines.push(Line::from(Span::styled(
    format!(
      " {} split  {} cancel  {}/{} change  {}/{} field",
      key(Action::DialogOk),
      key(Action::DialogCancel),
      key(Action::DialogLeft),
      key(Action::DialogRight),
      key(Action::DialogPrev),
      key(Action::DialogNext),
    ),
    st.menu_disabled,
  )));
  let title = format!("Text to columns: {}:{}", d.lo, d.hi);
  let inner = popup(f, &title, 72, lines.len() as u16 + 2, st.menu);
  f.render_widget(Paragraph::new(lines).style(st.menu), inner);
}

fn draw_pivot_dialog(f: &mut Frame, app: &App) {
  use crate::dialog::PivotDialog as P;
  let Some(d) = &app.pivot_dialog else { return };
  let st = &app.styles;
  let style = |field: usize| {
    if d.field == field {
      st.menu_selected
    } else {
      st.menu
    }
  };
  let label = |text: &str, field: usize| Span::styled(format!(" {text:<14}"), style(field));
  let input = |text: &str, field: usize, empty: &str| {
    if text.is_empty() && d.field != field {
      return Span::styled(format!(" {empty}"), st.menu_disabled);
    }
    let cursor = if d.field == field { "█" } else { "" };
    Span::styled(format!(" {text}{cursor}"), style(field))
  };
  let name = |k: usize| d.names.get(k).cloned().unwrap_or_else(|| "?".into());
  let pick = |text: String, field: usize| -> Vec<Span<'static>> {
    choice_spans(&[format!("‹ {text} ›")], 0, d.field == field, st)
  };
  let mut lines = vec![Line::from(vec![
    label("Source", P::SOURCE),
    input(&d.source, P::SOURCE, ""),
  ])];
  if d.names.is_empty() {
    lines.push(Line::from(Span::styled(
      "                The source needs a header row and data below it",
      st.menu_disabled,
    )));
  } else {
    let mut row = vec![label("Rows", P::ROWS)];
    row.extend(pick(name(d.rows), P::ROWS));
    lines.push(Line::from(row));
    let mut row = vec![label("Columns", P::COLS)];
    row.extend(pick(d.cols.map_or("none".into(), name), P::COLS));
    lines.push(Line::from(row));
    for i in 0..3 {
      let (vf, ff) = (P::VALUE + 2 * i, P::VALUE + 2 * i + 1);
      if !d.shows(vf) {
        continue;
      }
      let mut row = vec![label(&format!("Values {}", i + 1), vf)];
      match d.values[i] {
        Some((k, agg)) => {
          row.extend(pick(name(k), vf));
          row.push(Span::styled(" ", st.menu));
          row.extend(pick(agg.name().to_string(), ff));
        }
        None => row.extend(pick("none".into(), vf)),
      }
      lines.push(Line::from(row));
    }
  }
  lines.push(Line::from(vec![
    label("Place at", P::PLACE),
    input(&d.place, P::PLACE, "a new sheet (or F2, Sheet2!A1)"),
  ]));
  lines.push(Line::from(""));
  lines.push(Line::from(Span::styled(
    " Numbers are live SUMIFS/COUNTIFS formulas; Refresh adds new categories.",
    st.menu_disabled,
  )));
  let key = |a| app.keymap.key_for(KeyMode::Dialog, a).unwrap_or_default();
  lines.push(Line::from(Span::styled(
    format!(
      " {} OK  {} cancel  {}/{} change  {}/{} field",
      key(Action::DialogOk),
      key(Action::DialogCancel),
      key(Action::DialogLeft),
      key(Action::DialogRight),
      key(Action::DialogPrev),
      key(Action::DialogNext),
    ),
    st.menu_disabled,
  )));
  let inner = popup(f, "Pivot table", 76, lines.len() as u16 + 2, st.menu);
  f.render_widget(Paragraph::new(lines).style(st.menu), inner);
}

fn draw_print_dialog(f: &mut Frame, app: &App) {
  use crate::dialog::PrintDialog as P;
  let Some(d) = &app.print_dialog else { return };
  let st = &app.styles;
  let style = |field: usize| {
    if d.field == field {
      st.menu_selected
    } else {
      st.menu
    }
  };
  let label = |text: &str, field: usize| Span::styled(format!(" {text:<15}"), style(field));
  let input = |text: &str, field: usize, empty: &str| {
    if text.is_empty() && d.field != field {
      return Span::styled(format!(" {empty}"), st.menu_disabled);
    }
    let cursor = if d.field == field { "█" } else { "" };
    Span::styled(format!(" {text}{cursor}"), style(field))
  };
  let choice = |opts: &[&str], sel: usize, field: usize| -> Vec<Span<'static>> {
    let opts: Vec<String> = opts.iter().map(|o| o.to_string()).collect();
    choice_spans(&opts, sel, d.field == field, st)
  };
  let yes_no = |on: bool| (!on) as usize;
  let s = &d.settings;
  let line = |mut first: Vec<Span<'static>>, rest: Vec<Span<'static>>| {
    first.extend(rest);
    Line::from(first)
  };
  let lines = vec![
    Line::from(vec![
      label("Area", P::AREA),
      input(&d.area, P::AREA, "the used area of the sheet"),
    ]),
    line(
      vec![label("Paper", P::PAPER)],
      choice(
        &["A4", "Letter", "Legal", "A3"],
        crate::pdf::Paper::ALL
          .iter()
          .position(|p| *p == s.paper)
          .unwrap_or(0),
        P::PAPER,
      ),
    ),
    line(
      vec![label("Orientation", P::ORIENTATION)],
      choice(
        &["auto", "portrait", "landscape"],
        crate::pdf::Orientation::ALL
          .iter()
          .position(|o| *o == s.orientation)
          .unwrap_or(0),
        P::ORIENTATION,
      ),
    ),
    line(
      vec![label("Fit to width", P::FIT)],
      choice(&["yes", "no"], yes_no(s.fit_width), P::FIT),
    ),
    Line::from(vec![
      label("Repeat rows", P::REPEAT),
      input(&d.repeat, P::REPEAT, "none (e.g. 1 or 1:2)"),
    ]),
    line(
      vec![label("Headings", P::HEADINGS)],
      choice(&["yes", "no"], yes_no(s.headings), P::HEADINGS),
    ),
    line(
      vec![label("Gridlines", P::GRID)],
      choice(&["yes", "no"], yes_no(s.gridlines), P::GRID),
    ),
    Line::from(vec![label("File", P::FILE), input(&d.file, P::FILE, "")]),
    Line::from(""),
    Line::from(Span::styled(
      " The page setup is kept with the sheet.",
      st.menu_disabled,
    )),
    Line::from(Span::styled(
      {
        let key = |a| app.keymap.key_for(KeyMode::Dialog, a).unwrap_or_default();
        format!(
          " {} print  {} cancel  {}/{} change  {}/{} field",
          key(Action::DialogOk),
          key(Action::DialogCancel),
          key(Action::DialogLeft),
          key(Action::DialogRight),
          key(Action::DialogPrev),
          key(Action::DialogNext),
        )
      },
      st.menu_disabled,
    )),
  ];
  let inner = popup(f, "Print to PDF", 72, lines.len() as u16 + 2, st.menu);
  f.render_widget(Paragraph::new(lines).style(st.menu), inner);
}

/// The help window: search line, matches and the text of the chosen one beside them (below
/// them in a narrow window), or the text alone while reading.
fn draw_help(f: &mut Frame, app: &mut App) {
  let hints = help_hints(app, app.help_view.as_ref().is_some_and(|v| v.reading));
  let st = &app.styles;
  let base = st.cell;
  let dim = base.add_modifier(Modifier::DIM);
  let chosen = base.patch(st.cell_cursor);
  let Some(v) = app.help_view.as_mut() else {
    return;
  };
  let screen = f.area();
  let w = screen.width.saturating_sub(4).min(130);
  let h = screen.height.saturating_sub(4);
  let inner = popup(f, "Help", w, h, base);
  // The keys on the lower border.
  if inner.height > 0 && inner.width > 4 {
    let line = Rect::new(inner.x + 1, inner.bottom(), inner.width - 2, 1);
    let hints: String = format!(" {hints} ")
      .chars()
      .take(line.width as usize)
      .collect();
    f.render_widget(Paragraph::new(hints).style(base), line.intersection(screen));
  }
  let count = format!("{} topics ", v.hits.len());
  let [search, rule, body] = Layout::vertical([
    Constraint::Length(1),
    Constraint::Length(1),
    Constraint::Min(0),
  ])
  .areas(inner);
  let line = vec![
    Span::styled(" Search: ", base.add_modifier(Modifier::BOLD)),
    Span::styled(format!("{}█", v.query), base),
  ];
  f.render_widget(Paragraph::new(Line::from(line)).style(base), search);
  let [_, right] = Layout::horizontal([
    Constraint::Min(0),
    Constraint::Length(count.chars().count() as u16),
  ])
  .areas(search);
  if w >= 60 {
    f.render_widget(Paragraph::new(count).style(dim), right);
  }
  let line = "─".repeat(rule.width as usize);
  f.render_widget(Paragraph::new(line).style(base), rule);

  let (list, text) = if v.reading {
    (Rect::ZERO, body)
  } else if body.width >= 90 {
    let [list, _, text] = Layout::horizontal([
      Constraint::Length(38),
      Constraint::Length(1),
      Constraint::Min(0),
    ])
    .areas(body);
    (list, text)
  } else {
    let [list, line, text] = Layout::vertical([
      Constraint::Length((body.height / 3).clamp(1, 8)),
      Constraint::Length(1),
      Constraint::Min(0),
    ])
    .areas(body);
    let rule = "─".repeat(line.width as usize);
    f.render_widget(Paragraph::new(rule).style(base), line);
    (list, text)
  };

  let rows = list.height as usize;
  let first = v.selected.saturating_sub(rows.saturating_sub(1));
  let topics = crate::manual::topics();
  let cut = |s: &str, n: usize| -> String {
    if s.chars().count() <= n {
      return format!("{s:<n$}");
    }
    let start: String = s.chars().take(n.saturating_sub(1)).collect();
    format!("{start}…")
  };
  let lines: Vec<Line> = v
    .hits
    .iter()
    .enumerate()
    .skip(first)
    .take(rows)
    .map(|(i, t)| {
      let t = &topics[*t];
      let room = (list.width as usize).saturating_sub(3);
      let kind = cut(&t.kind, t.kind.chars().count().min(room / 2));
      let title = cut(&t.title, room - kind.chars().count());
      if i == v.selected {
        return Line::from(Span::styled(format!(" {title} {kind} "), chosen));
      }
      Line::from(vec![
        Span::styled(format!(" {title} "), base),
        Span::styled(format!("{kind} "), dim),
      ])
    })
    .collect();
  f.render_widget(Paragraph::new(lines).style(base), list);

  // One column of space on both sides; lines longer than about 100 are hard to read.
  let width = (text.width as usize).saturating_sub(2).clamp(1, 100);
  let lines = match v.topic() {
    Some(t) => crate::manual::layout(t, width),
    None => vec![vec![(
      "Nothing found".to_string(),
      crate::manual::Look::Text,
    )]],
  };
  v.page = text.height as usize;
  v.lines = lines.len();
  v.scroll = v.scroll.min(v.lines.saturating_sub(v.page));
  let lines: Vec<Line> = lines
    .into_iter()
    .skip(v.scroll)
    .take(v.page)
    .map(|l| {
      let mut spans = vec![Span::styled(" ", base)];
      spans.extend(l.into_iter().map(|(t, look)| {
        use crate::manual::Look;
        let style = match look {
          Look::Text => base,
          Look::Strong => base.add_modifier(Modifier::BOLD),
          Look::Code => base.patch(st.help_code),
          Look::Heading => base.add_modifier(Modifier::BOLD | Modifier::UNDERLINED),
        };
        Span::styled(t, style)
      }));
      Line::from(spans)
    })
    .collect();
  f.render_widget(Paragraph::new(lines).style(base), text);
  // More text above or below.
  let edge = |y: u16| Rect::new(text.right().saturating_sub(1), y, 1, 1).intersection(text);
  if v.scroll > 0 {
    f.render_widget(Paragraph::new("▲").style(base), edge(text.y));
  }
  if v.scroll + v.page < v.lines {
    let last = text.bottom().saturating_sub(1);
    f.render_widget(Paragraph::new("▼").style(base), edge(last));
  }
}

fn draw_pick(f: &mut Frame, app: &App, selected: usize) {
  let st = &app.styles;
  const LIST: usize = 16;
  let first = selected.saturating_sub(LIST - 1);
  let mut lines: Vec<Line> = app
    .pick_items
    .iter()
    .enumerate()
    .skip(first)
    .take(LIST)
    .map(|(i, v)| {
      let style = if i == selected {
        st.menu_selected
      } else {
        st.menu
      };
      Line::from(Span::styled(format!(" {v:<30}"), style))
    })
    .collect();
  if app.pick_items.len() > first + LIST {
    lines.push(Line::from(Span::styled(" …", st.menu_disabled)));
  }
  let title = format!("Pick for {}", app.cursor);
  let inner = popup(f, &title, 36, lines.len() as u16 + 2, st.menu);
  f.render_widget(Paragraph::new(lines).style(st.menu), inner);
}

fn draw_filter_dialog(f: &mut Frame, app: &App) {
  let Some(d) = &app.filter_dialog else { return };
  let st = &app.styles;
  let style = |line: usize| {
    if d.cursor == line {
      st.menu_selected
    } else {
      st.menu
    }
  };
  let check = |on: bool| if on { "[x]" } else { "[ ]" };
  // A window of the value list that keeps the focused line visible.
  const LIST: usize = 14;
  let first = d.cursor.saturating_sub(2).saturating_sub(LIST - 1);
  let mut lines = Vec::new();
  let shown = if d.cursor == 0 {
    format!(" {}█", d.condition)
  } else {
    format!(" {}", d.condition)
  };
  lines.push(Line::from(vec![
    Span::styled(" Condition  ", style(0)),
    Span::styled(shown, style(0)),
  ]));
  lines.push(Line::from(Span::styled(
    "            e.g. >10, <>x, a* (like COUNTIF); empty = none",
    st.menu_disabled,
  )));
  let all = d.items.iter().all(|i| i.1);
  lines.push(Line::from(Span::styled(
    format!(" {} (select all)", check(all)),
    style(1),
  )));
  for (k, (v, on)) in d.items.iter().enumerate().skip(first).take(LIST) {
    let text = if v.is_empty() { "(empty)" } else { v.as_str() };
    let text: String = text.chars().take(60).collect();
    lines.push(Line::from(Span::styled(
      format!("   {} {text}", check(*on)),
      style(k + 2),
    )));
  }
  if d.items.len() > first + LIST {
    lines.push(Line::from(Span::styled("   …", st.menu_disabled)));
  }
  lines.push(Line::from(""));
  let key = |a| app.keymap.key_for(KeyMode::Dialog, a).unwrap_or_default();
  lines.push(Line::from(Span::styled(
    format!(
      " Space toggle  {} apply  {} cancel  {}/{} move",
      key(Action::DialogOk),
      key(Action::DialogCancel),
      key(Action::DialogPrev),
      key(Action::DialogNext),
    ),
    st.menu_disabled,
  )));
  let title = format!("Filter column {}", col_to_letters(d.col));
  let inner = popup(f, &title, 70, lines.len() as u16 + 2, st.menu);
  f.render_widget(Paragraph::new(lines).style(st.menu), inner);
}

fn draw_replace_dialog(f: &mut Frame, app: &App) {
  use crate::dialog::{ReplaceDialog as R, ReplaceScope};
  let Some(d) = &app.replace_dialog else { return };
  let st = &app.styles;
  let style = |field: usize| {
    if d.field == field {
      st.menu_selected
    } else {
      st.menu
    }
  };
  let label = |text: &str, field: usize| Span::styled(format!(" {text:<13}"), style(field));
  let input = |text: &str, field: usize| {
    let shown = if d.field == field {
      format!(" {text}█")
    } else {
      format!(" {text}")
    };
    Span::styled(shown, style(field))
  };
  let choice = |name: &str, field: usize, opts: &[&str], sel: usize| {
    let opts: Vec<String> = opts.iter().map(|o| o.to_string()).collect();
    let mut spans = vec![label(name, field)];
    spans.extend(choice_spans(&opts, sel, d.field == field, st));
    Line::from(spans)
  };
  let sel_text = d.selection.map_or("selection".to_string(), |(lo, hi)| {
    format!("selection {lo}:{hi}")
  });
  let mut scopes = vec!["sheet".to_string()];
  if d.selection.is_some() {
    scopes.push(sel_text);
  }
  scopes.push("all sheets".into());
  let scope_i = match d.scope {
    ReplaceScope::Sheet => 0,
    ReplaceScope::Selection => 1,
    ReplaceScope::Workbook => scopes.len() - 1,
  };
  let scope_refs: Vec<&str> = scopes.iter().map(String::as_str).collect();
  let key = |a| app.keymap.key_for(KeyMode::Dialog, a).unwrap_or_default();
  let lines = vec![
    Line::from(vec![label("Find", R::FIND), input(&d.find, R::FIND)]),
    Line::from(vec![
      label("Replace with", R::WITH),
      input(&d.with, R::WITH),
    ]),
    choice("Match case", R::CASE, &["no", "yes"], d.match_case as usize),
    choice(
      "Whole cell",
      R::WHOLE,
      &["no", "yes"],
      d.whole_cell as usize,
    ),
    choice("In", R::SCOPE, &scope_refs, scope_i),
    choice(
      "Replace",
      R::MODE,
      &["all at once", "one by one"],
      d.one_by_one as usize,
    ),
    Line::from(""),
    Line::from(Span::styled(
      " Searches the cell contents (formulas as typed), not the shown values",
      st.menu_disabled,
    )),
    Line::from(Span::styled(
      format!(
        " {} {}  {} close  {}/{} change  {}/{} field",
        key(Action::DialogOk),
        if d.one_by_one {
          if d.at_match {
            "replace, next"
          } else {
            "find next"
          }
        } else {
          "replace all"
        },
        key(Action::DialogCancel),
        key(Action::DialogLeft),
        key(Action::DialogRight),
        key(Action::DialogPrev),
        key(Action::DialogNext),
      ),
      st.menu_disabled,
    )),
  ];
  let inner = popup(f, "Find & Replace", 76, lines.len() as u16 + 2, st.menu);
  f.render_widget(Paragraph::new(lines).style(st.menu), inner);
}

fn draw_names(f: &mut Frame, app: &App, selected: usize) {
  let st = &app.styles;
  let names = &app.book.names;
  let inner = popup(
    f,
    "Named ranges",
    72,
    names.len().max(1) as u16 + 4,
    st.menu,
  );
  let mut lines: Vec<Line> = Vec::new();
  if names.is_empty() {
    lines.push(Line::from(" No names. Press n to name the selection."));
  }
  for (i, n) in names.iter().enumerate() {
    let style = if i == selected {
      st.menu_selected
    } else {
      st.menu
    };
    lines.push(Line::from(Span::styled(
      format!(" {:<24} {:<44}", n.name, n.refers_to()),
      style,
    )));
  }
  lines.push(Line::from(""));
  let key = |a| app.keymap.key_for(KeyMode::Dialog, a).unwrap_or_default();
  lines.push(Line::from(Span::styled(
    format!(
      " n/{} new  {} edit  {} remove  {} close   Use in formulas: =SUM(Name)",
      key(Action::DialogNew),
      key(Action::DialogOk),
      key(Action::DialogDelete),
      key(Action::DialogCancel),
    ),
    st.menu_disabled,
  )));
  f.render_widget(Paragraph::new(lines).style(st.menu), inner);
}

fn draw_name_dialog(f: &mut Frame, app: &App) {
  let Some(d) = &app.name_dialog else { return };
  let st = &app.styles;
  let row = |label: &str, text: &str, focused: bool| {
    let style = if focused { st.menu_selected } else { st.menu };
    let shown = if focused {
      format!(" {text}█")
    } else {
      format!(" {text}")
    };
    Line::from(vec![
      Span::styled(format!(" {label:<11}"), style),
      Span::styled(shown, style),
    ])
  };
  let key = |a| app.keymap.key_for(KeyMode::Dialog, a).unwrap_or_default();
  let lines = vec![
    row("Name", &d.name, d.field == 0),
    row("Refers to", &d.refers, d.field == 1),
    Line::from(""),
    Line::from(Span::styled(
      " A name: letters, digits, _ and . (not like a cell address); a range like B2:B13",
      st.menu_disabled,
    )),
    Line::from(Span::styled(
      format!(
        " {} OK  {} cancel  {}/{} field",
        key(Action::DialogOk),
        key(Action::DialogCancel),
        key(Action::DialogPrev),
        key(Action::DialogNext),
      ),
      st.menu_disabled,
    )),
  ];
  let title = if d.index.is_some() {
    "Edit name"
  } else {
    "New name"
  };
  let inner = popup(f, title, 76, lines.len() as u16 + 2, st.menu);
  f.render_widget(Paragraph::new(lines).style(st.menu), inner);
}

fn draw_transfer_dialog(f: &mut Frame, app: &App) {
  use crate::dialog::TransferField as F;
  let Some(d) = &app.transfer_dialog else {
    return;
  };
  let st = &app.styles;
  let current = d.current();
  let style = |focused: bool| if focused { st.menu_selected } else { st.menu };
  let label = |text: &str, field: F| Span::styled(format!(" {text:<10}"), style(current == field));
  let choice = |name: &str, field: F, opts: &[&str], sel: usize| {
    let opts: Vec<String> = opts.iter().map(|o| o.to_string()).collect();
    let mut spans = vec![label(name, field)];
    spans.extend(choice_spans(&opts, sel, current == field, st));
    Line::from(spans)
  };
  let mut lines = Vec::new();
  for field in d.fields() {
    lines.push(match field {
      F::Format if d.export => {
        let sel = DataFormat::ALL
          .iter()
          .position(|x| Some(*x) == d.format)
          .unwrap_or(0);
        choice("Format", field, &["csv", "yaml", "json"], sel)
      }
      F::Format => {
        let auto = match DataFormat::of_path(&d.path) {
          Some(x) => format!("auto ({})", x.name()),
          None => "auto".into(),
        };
        let sel = match d.format {
          None => 0,
          Some(x) => 1 + DataFormat::ALL.iter().position(|y| *y == x).unwrap_or(0),
        };
        choice("Format", field, &[&auto, "csv", "yaml", "json"], sel)
      }
      F::Scope => {
        let sel = format!("selection {}", d.selection.clone().unwrap_or_default());
        choice(
          "Export",
          field,
          &[&sel, "whole sheet"],
          (!d.scope_selection) as usize,
        )
      }
      F::Content => choice(
        "Content",
        field,
        &["values", "formulas"],
        d.formulas as usize,
      ),
      F::Layout => choice(
        "Layout",
        field,
        &["rows (lists)", "records (1st row = keys)"],
        d.records as usize,
      ),
      F::File => {
        let focused = current == field;
        let shown = if focused {
          format!(" {}█", d.path)
        } else {
          format!(" {}", d.path)
        };
        Line::from(vec![
          label("File", field),
          Span::styled(shown, style(focused)),
        ])
      }
      F::Into => {
        let at = format!("at the cursor ({})", d.at);
        choice("Into", field, &[&at, "a new sheet"], d.new_sheet as usize)
      }
      F::Delimiter => {
        let sel = crate::dialog::DELIMITERS
          .iter()
          .position(|x| *x == d.delimiter)
          .unwrap_or(0);
        choice("Delimiter", field, &["auto", ",", ";", "tab"], sel)
      }
    });
  }
  lines.push(Line::from(""));
  let hint = if d.export {
    " Values: numbers, text, TRUE/FALSE; dates as ISO text; empty cells as null"
  } else {
    " Fields are read like typed input; YAML/JSON: a list of rows or of objects"
  };
  lines.push(Line::from(Span::styled(hint, st.menu_disabled)));
  let key = |a| app.keymap.key_for(KeyMode::Dialog, a).unwrap_or_default();
  lines.push(Line::from(Span::styled(
    format!(
      " {} {}  {} cancel  {}/{} change  {}/{} field",
      key(Action::DialogOk),
      if d.export { "export" } else { "import" },
      key(Action::DialogCancel),
      key(Action::DialogLeft),
      key(Action::DialogRight),
      key(Action::DialogPrev),
      key(Action::DialogNext),
    ),
    st.menu_disabled,
  )));
  let title = if d.export { "Export" } else { "Import" };
  let inner = popup(f, title, 76, lines.len() as u16 + 2, st.menu);
  f.render_widget(Paragraph::new(lines).style(st.menu), inner);
}

fn draw_chart_dialog(f: &mut Frame, app: &App) {
  let Some(d) = &app.chart_dialog else { return };
  let st = &app.styles;
  let title = if d.index.is_some() {
    "Edit chart"
  } else {
    "New chart"
  };
  let focus = |field: usize| d.field == field;
  let style = |focused: bool| if focused { st.menu_selected } else { st.menu };
  let label = |text: &str, focused: bool| Span::styled(format!(" {text:<15}"), style(focused));
  let input = |text: &str, focused: bool| {
    let shown = if focused {
      format!(" {text}█")
    } else {
      format!(" {text}")
    };
    Span::styled(shown, style(focused))
  };
  let text_line = |name: &str, field: usize, text: &str| {
    Line::from(vec![label(name, focus(field)), input(text, focus(field))])
  };
  let c = &d.chart;
  let choice = |name: &str, field: usize, opts: &[&str], sel: usize| {
    let opts: Vec<String> = opts.iter().map(|o| o.to_string()).collect();
    let mut spans = vec![label(name, focus(field))];
    spans.extend(choice_spans(&opts, sel, focus(field), st));
    Line::from(spans)
  };
  // Min and max of one axis on one line; empty shows as "auto" (dimmed) unless focused.
  let bounds_line = |name: &str, min_field: usize| {
    let mut spans = vec![label(name, focus(min_field) || focus(min_field + 1))];
    for (k, which) in ["min", "max"].iter().enumerate() {
      let field = min_field + k;
      let text = &d.bounds[field - ChartDialog::VALUE_MIN];
      spans.push(Span::styled(format!(" {which}"), st.menu));
      spans.push(if text.is_empty() && !focus(field) {
        Span::styled(" auto     ", st.menu_disabled)
      } else {
        input(&format!("{text:<8}"), focus(field))
      });
    }
    Line::from(spans)
  };
  // A number field; empty shows its default (dimmed) unless focused.
  let number_line = |name: &str, field: usize, text: &str, default: &str| {
    let focused = focus(field);
    Line::from(vec![
      label(name, focused),
      if text.is_empty() && !focused {
        Span::styled(format!(" {default}"), st.menu_disabled)
      } else {
        input(text, focused)
      },
    ])
  };
  let kinds: Vec<&str> = ChartKind::ALL.iter().map(|k| k.name()).collect();
  let kind = ChartKind::ALL
    .iter()
    .position(|k| *k == c.kind)
    .unwrap_or(0);
  let (first_line, first_col) = if c.by_rows {
    ("first column", "first row")
  } else {
    ("first row", "first column")
  };
  let labels_hint = if c.kind.numeric_x() {
    format!("{first_col} (x values)")
  } else {
    first_col.to_string()
  };
  let combo = c.kind == ChartKind::Combo;
  let value_axis = match c.kind {
    ChartKind::Bar => "Value axis (x)",
    ChartKind::Combo => "Left axis",
    _ => "Value axis",
  };
  // (field the line belongs to, line); lines of hidden fields are left out.
  let mut rows: Vec<(usize, Line)> = vec![
    (
      ChartDialog::TYPE,
      // Too many types for one line: the current one, cycled with left/right.
      choice(
        "Type",
        ChartDialog::TYPE,
        &[&format!(
          "‹ {} ›  {} of {}",
          kinds[kind],
          kind + 1,
          kinds.len()
        )],
        0,
      ),
    ),
    (
      ChartDialog::DATA,
      text_line("Data", ChartDialog::DATA, &d.range),
    ),
    (
      ChartDialog::SERIES_IN,
      choice(
        "Series in",
        ChartDialog::SERIES_IN,
        &["columns", "rows"],
        c.by_rows as usize,
      ),
    ),
    (
      ChartDialog::HEADER,
      choice(
        "Names in",
        ChartDialog::HEADER,
        &[first_line, "none"],
        (!c.header) as usize,
      ),
    ),
    (
      ChartDialog::LABELS,
      choice(
        "Labels in",
        ChartDialog::LABELS,
        &[&labels_hint, "none"],
        (!c.labels) as usize,
      ),
    ),
    (
      ChartDialog::TITLE,
      text_line("Title", ChartDialog::TITLE, &c.title),
    ),
    (
      ChartDialog::X_TITLE,
      text_line("X axis title", ChartDialog::X_TITLE, &c.x_title),
    ),
    (
      ChartDialog::Y_TITLE,
      text_line(
        if combo {
          "Left axis title"
        } else {
          "Y axis title"
        },
        ChartDialog::Y_TITLE,
        &c.y_title,
      ),
    ),
    (
      ChartDialog::Y2_TITLE,
      text_line("Right axis title", ChartDialog::Y2_TITLE, &c.y2_title),
    ),
    (
      ChartDialog::LEGEND,
      choice(
        "Legend",
        ChartDialog::LEGEND,
        &[&format!(
          "‹ {} ›",
          if c.legend {
            c.legend_pos.name().replace('_', " ")
          } else {
            "no".to_string()
          }
        )],
        0,
      ),
    ),
    (
      ChartDialog::GRID,
      choice(
        "Gridlines",
        ChartDialog::GRID,
        &["none", "value axis", "both axes"],
        Grid::ALL.iter().position(|g| *g == c.grid).unwrap_or(0),
      ),
    ),
    (
      ChartDialog::DATA_LABELS,
      choice(
        "Data labels",
        ChartDialog::DATA_LABELS,
        &["no", "yes"],
        c.data_labels as usize,
      ),
    ),
    (
      ChartDialog::STACKING,
      choice(
        "Stacking",
        ChartDialog::STACKING,
        &["none", "stacked", "100%"],
        Stacking::ALL
          .iter()
          .position(|s| *s == c.stacking)
          .unwrap_or(0),
      ),
    ),
    (
      ChartDialog::MARKERS,
      choice(
        if combo { "Line markers" } else { "Markers" },
        ChartDialog::MARKERS,
        &["no", "yes"],
        c.markers as usize,
      ),
    ),
    (
      ChartDialog::STEPS,
      choice(
        "Step lines",
        ChartDialog::STEPS,
        &["no", "yes"],
        c.steps as usize,
      ),
    ),
    (
      ChartDialog::LINES,
      choice(
        "Lines",
        ChartDialog::LINES,
        &["no", "yes"],
        c.lines as usize,
      ),
    ),
    (
      ChartDialog::TREND,
      choice(
        "Trendline",
        ChartDialog::TREND,
        &[&format!("‹ {} ›", c.trend.name())],
        0,
      ),
    ),
    (
      ChartDialog::TREND_EQUATION,
      choice(
        "Equation, R²",
        ChartDialog::TREND_EQUATION,
        &["no", "yes"],
        c.trend_equation as usize,
      ),
    ),
    (
      ChartDialog::PERIOD,
      number_line("Period", ChartDialog::PERIOD, &d.period_text, "2"),
    ),
    (
      ChartDialog::ERRORS,
      choice(
        "Error bars",
        ChartDialog::ERRORS,
        &[&format!("‹ {} ›", c.error_bars.name())],
        0,
      ),
    ),
    (
      ChartDialog::ERROR_AMOUNT,
      number_line(
        if c.error_bars == ErrorBars::Percent {
          "Error amount %"
        } else {
          "Error amount"
        },
        ChartDialog::ERROR_AMOUNT,
        &d.error_text,
        &c.error_bars.default_amount().to_string(),
      ),
    ),
    (
      ChartDialog::LOG,
      choice(
        if combo { "Log scale (y)" } else { "Log scale" },
        ChartDialog::LOG,
        &["no", "yes"],
        c.log_scale as usize,
      ),
    ),
    (
      ChartDialog::X_LOG,
      choice(
        "Log scale (x)",
        ChartDialog::X_LOG,
        &["no", "yes"],
        c.x_log as usize,
      ),
    ),
    (
      ChartDialog::BIN_WIDTH,
      number_line("Bin width", ChartDialog::BIN_WIDTH, &d.bin_text, "auto"),
    ),
    (
      ChartDialog::VALUE_MIN,
      bounds_line(value_axis, ChartDialog::VALUE_MIN),
    ),
    (
      ChartDialog::VALUE2_MIN,
      bounds_line("Right axis", ChartDialog::VALUE2_MIN),
    ),
    (
      ChartDialog::X_MIN,
      bounds_line("X axis", ChartDialog::X_MIN),
    ),
  ];
  // One row per series: combo style and color (as the type allows).
  for (i, name) in d.series_names.iter().enumerate() {
    let style_f = ChartDialog::SERIES0 + 2 * i;
    let color_f = style_f + 1;
    let (show_style, show_color) = (d.shows(style_f), d.shows(color_f));
    if !show_style && !show_color {
      continue;
    }
    let short: String = name.chars().take(14).collect();
    let mut spans = vec![label(&short, focus(style_f) || focus(color_f))];
    if show_style {
      let st_i = c.combo.get(i).copied().unwrap_or_default();
      spans.extend(choice_spans(
        &[format!("‹ {} ›", st_i.label())],
        0,
        focus(style_f),
        st,
      ));
    }
    if show_color {
      let col = c.series_colors.get(i).copied().flatten();
      let text = col.map_or("auto", |k| COLOR_NAMES[k as usize % COLOR_NAMES.len()]);
      spans.extend(choice_spans(
        &[format!("‹ {text} ›")],
        0,
        focus(color_f),
        st,
      ));
      if let Some(k) = col {
        let (r, g, b) = crate::chart::color_rgb(k);
        spans.push(Span::styled(
          " ■",
          Style::new().fg(ratatui::style::Color::Rgb(r, g, b)),
        ));
      }
    }
    // The row belongs to whichever of its fields is shown first.
    rows.push((
      if show_style { style_f } else { color_f },
      Line::from(spans),
    ));
  }
  let mut lines = Vec::new();
  let mut focused_line = 0;
  for (field, line) in rows {
    if !d.shows(field) {
      continue;
    }
    // A bounds line holds two fields, a series row its style and color.
    let pair = matches!(
      field,
      ChartDialog::VALUE_MIN | ChartDialog::VALUE2_MIN | ChartDialog::X_MIN
    ) || (field >= ChartDialog::SERIES0
      && (field - ChartDialog::SERIES0).is_multiple_of(2));
    if d.field == field || (pair && d.field == field + 1) {
      focused_line = lines.len();
    }
    lines.push(line);
  }
  // How the data is used, for types that read it in a special way.
  let hint = match c.kind {
    ChartKind::Pie => Some("A pie shows the first series (positive values only)"),
    ChartKind::Doughnut => Some("Each series is a ring, the first one inside"),
    ChartKind::Bubble => Some("Series come in pairs: values, then bubble sizes"),
    ChartKind::BoxPlot => Some("One box per series: quartiles, whiskers (1.5 IQR), outliers"),
    ChartKind::Waterfall => {
      Some("First series: changes; categories named ...total... show the sum")
    }
    ChartKind::Radar => Some("Categories are the spokes, each series an outline"),
    _ => None,
  };
  if let Some(h) = hint {
    lines.push(Line::from(Span::styled(format!(" {h}"), st.menu_disabled)));
  }
  lines.extend([Line::from(""), {
    let key = |a| app.keymap.key_for(KeyMode::Dialog, a).unwrap_or_default();
    Line::from(Span::styled(
      format!(
        " {} OK  {} cancel  {}/{} change  {}/{} field",
        key(Action::DialogOk),
        key(Action::DialogCancel),
        key(Action::DialogLeft),
        key(Action::DialogRight),
        key(Action::DialogPrev),
        key(Action::DialogNext),
      ),
      st.menu_disabled,
    ))
  }]);
  let inner = popup(f, title, 76, lines.len() as u16 + 2, st.menu);
  // Taller than the screen: scroll so the focused field stays visible.
  let scroll = (focused_line as u16 + 1).saturating_sub(inner.height);
  f.render_widget(
    Paragraph::new(lines).style(st.menu).scroll((scroll, 0)),
    inner,
  );
}

fn draw_sort_dialog(f: &mut Frame, app: &App) {
  let Some(d) = &app.sort_dialog else { return };
  let st = &app.styles;
  let range = format!("{}:{}", d.lo, d.hi);
  let inner = popup(f, &format!("Sort {range}"), 64, 10, st.menu);
  // Column name: letter, plus the header text if the first row is a header.
  let col_name = |col: u32| {
    let letters = col_to_letters(col);
    if d.header {
      let head = app
        .book
        .value(app.active_sheet, CellAddr::new(col, d.lo.row))
        .display();
      if !head.is_empty() {
        return format!("{letters} ({})", head.chars().take(10).collect::<String>());
      }
    }
    letters
  };
  let label = |text: &str, focused: bool| {
    let style = if focused { st.menu_selected } else { st.menu };
    Span::styled(format!(" {text:<12}"), style)
  };
  let mut lines = Vec::new();
  let mut header = vec![label("Header row", d.field == 0)];
  let yes_no = ["yes".to_string(), "no".to_string()];
  header.extend(choice_spans(
    &yes_no,
    (!d.header) as usize,
    d.field == 0,
    st,
  ));
  lines.push(Line::from(header));
  lines.push(Line::from(""));
  for (k, key) in d.keys.iter().enumerate() {
    let col_field = 1 + 2 * k;
    let focused_row = d.field == col_field || d.field == col_field + 1;
    let mut spans = vec![label(
      if k == 0 { "Sort by" } else { "Then by" },
      focused_row,
    )];
    let name = key.map_or("none".to_string(), |key| col_name(key.col));
    spans.extend(choice_spans(
      &[format!("‹ {name:<14} ›")],
      0,
      d.field == col_field,
      st,
    ));
    if let Some(key) = key {
      let orders = ["ascending".to_string(), "descending".to_string()];
      spans.extend(choice_spans(
        &orders,
        key.descending as usize,
        d.field == col_field + 1,
        st,
      ));
    }
    lines.push(Line::from(spans));
  }
  lines.push(Line::from(""));
  let key = |a| app.keymap.key_for(KeyMode::Dialog, a).unwrap_or_default();
  let help = [
    format!(
      " {} sort  {} cancel  {} remove key  Space next value",
      key(Action::DialogOk),
      key(Action::DialogCancel),
      key(Action::DialogDelete),
    ),
    format!(
      " {}/{} change  {}/{} field",
      key(Action::DialogLeft),
      key(Action::DialogRight),
      key(Action::DialogPrev),
      key(Action::DialogNext),
    ),
  ];
  for h in help {
    lines.push(Line::from(Span::styled(h, st.menu_disabled)));
  }
  f.render_widget(Paragraph::new(lines).style(st.menu), inner);
}

fn draw_conditional_manager(f: &mut Frame, app: &App, selected: usize) {
  let st = &app.styles;
  let rules = &app.book.sheets[app.active_sheet].conditional;
  let rows = rules.len().max(1) as u16;
  let inner = popup(
    f,
    "Conditional formats (first matching rule wins)",
    72,
    rows + 4,
    st.menu,
  );
  let mut lines: Vec<Line> = Vec::new();
  if rules.is_empty() {
    lines.push(Line::from(
      " No rules. Select cells and press n to add one.",
    ));
  }
  for (i, r) in rules.iter().enumerate() {
    let style = if i == selected {
      st.menu_selected
    } else {
      st.menu
    };
    let rect = format!("{}:{}", r.lo, r.hi);
    let preview = cell_text(&Value::Text("Sample".into()), &r.format, &app.numbers, 9);
    let what: String = r.describe().chars().take(40).collect();
    lines.push(Line::from(vec![
      Span::styled(format!(" {:>2}  {rect:<10} ", i + 1), style),
      Span::styled(preview, apply_format(st.cell, &r.format, st)),
      Span::styled(format!(" {what:<46}"), style),
    ]));
  }
  lines.push(Line::from(""));
  let key = |a| app.keymap.key_for(KeyMode::Dialog, a).unwrap_or_default();
  let help = format!(
    " n/{} new  {} edit  {} remove  {}/{} priority  {} close",
    key(Action::DialogNew),
    key(Action::DialogOk),
    key(Action::DialogDelete),
    key(Action::DialogMoveUp),
    key(Action::DialogMoveDown),
    key(Action::DialogCancel),
  );
  lines.push(Line::from(Span::styled(help, st.menu_disabled)));
  f.render_widget(Paragraph::new(lines).style(st.menu), inner);
}

fn draw_rule_dialog(f: &mut Frame, app: &App) {
  let Some(d) = &app.rule_dialog else { return };
  let st = &app.styles;
  let title = if d.index.is_some() {
    "Edit conditional rule"
  } else {
    "New conditional rule"
  };
  let label = |text: &str, focused: bool| {
    let style = if focused { st.menu_selected } else { st.menu };
    Span::styled(format!(" {text:<10}"), style)
  };
  // A text field: content plus a cursor block when focused.
  let input = |text: &str, focused: bool| {
    let style = if focused { st.menu_selected } else { st.menu };
    let shown = if focused {
      format!(" {text}█")
    } else {
      format!(" {text}")
    };
    Span::styled(shown, style)
  };
  let mut lines = vec![
    Line::from(vec![
      label("Range", d.field == 0),
      input(&d.range, d.field == 0),
    ]),
    Line::from(
      [label("Rule", d.field == 1)]
        .into_iter()
        .chain(choice_spans(
          &[format!("‹ {} ›", d.kind.label())],
          0,
          d.field == 1,
          st,
        ))
        .collect::<Vec<_>>(),
    ),
  ];
  let n = d.kind.values();
  let names = d.kind.value_labels();
  for (i, name) in names.iter().enumerate().take(n) {
    lines.push(Line::from(vec![
      label(name, d.field == 2 + i),
      input(&d.values[i], d.field == 2 + i),
    ]));
  }
  lines.push(Line::from(""));
  let hint = match d.kind {
    RuleKind::Formula => " A formula for the first cell of the range, e.g. =$C2>100",
    RuleKind::TopN | RuleKind::BottomN => " How many of the largest / smallest numbers",
    RuleKind::TopPercent | RuleKind::BottomPercent => " Share of the numbers in %, 1..100",
    RuleKind::ColorScale => " 2 or 3 colors from low to high: names or #rrggbb",
    RuleKind::DataBar => " Bar color: a name or #rrggbb",
    RuleKind::IconSet => " arrows, triangles or circles (top, middle, bottom third)",
    _ if d.kind.is_visual() => "",
    _ if n > 0 => " A value (. as decimal point) or =formula, e.g. =$F$1",
    _ => "",
  };
  lines.push(Line::from(Span::styled(hint, st.menu_disabled)));
  if !d.kind.is_visual() {
    lines.push(Line::from(vec![
      Span::styled(" Format    ", st.menu),
      Span::styled(
        cell_text(&Value::Text("Sample".into()), &d.format, &app.numbers, 9),
        apply_format(st.cell, &d.format, st),
      ),
    ]));
  }
  lines.push(Line::from(""));
  let key = |a| app.keymap.key_for(KeyMode::Dialog, a).unwrap_or_default();
  let ok = if d.kind.is_visual() {
    "save"
  } else {
    "choose format…"
  };
  lines.push(Line::from(Span::styled(
    format!(
      " {} {ok}  {} cancel  {}/{} rule  {}/{} field",
      key(Action::DialogOk),
      key(Action::DialogCancel),
      key(Action::DialogLeft),
      key(Action::DialogRight),
      key(Action::DialogPrev),
      key(Action::DialogNext),
    ),
    st.menu_disabled,
  )));
  let inner = popup(f, title, 66, lines.len() as u16 + 2, st.menu);
  f.render_widget(Paragraph::new(lines).style(st.menu), inner);
}

fn draw_range_manager(f: &mut Frame, app: &App, selected: usize) {
  let st = &app.styles;
  let ranges = &app.book.sheets[app.active_sheet].ranges;
  let rows = ranges.len().max(1) as u16;
  let inner = popup(
    f,
    "Range formats (later entries win)",
    66,
    rows + 4,
    st.menu,
  );
  let mut lines: Vec<Line> = Vec::new();
  if ranges.is_empty() {
    lines.push(Line::from(
      " No range formats. Select cells, open Format… and apply to Range.",
    ));
  }
  for (i, r) in ranges.iter().enumerate() {
    let style = if i == selected {
      st.menu_selected
    } else {
      st.menu
    };
    let rect = if r.lo == r.hi {
      r.lo.to_string()
    } else {
      format!("{}:{}", r.lo, r.hi)
    };
    let preview = cell_text(&Value::Text("Sample".into()), &r.format, &app.numbers, 9);
    lines.push(Line::from(vec![
      Span::styled(format!(" {:>2}  {rect:<12} ", i + 1), style),
      Span::styled(preview, apply_format(st.cell, &r.format, st)),
      Span::styled(format!(" {:<w$}", style_name(&r.format), w = 40), style),
    ]));
  }
  lines.push(Line::from(""));
  let key = |a| app.keymap.key_for(KeyMode::Dialog, a).unwrap_or_default();
  let help = format!(
    " {} edit  {} remove  {}/{} move  {} close",
    key(Action::DialogOk),
    key(Action::DialogDelete),
    key(Action::DialogMoveUp),
    key(Action::DialogMoveDown),
    key(Action::DialogCancel),
  );
  lines.push(Line::from(Span::styled(help, st.menu_disabled)));
  f.render_widget(Paragraph::new(lines).style(st.menu), inner);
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
  let mut titles = Vec::new();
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
    titles.push((area.x + used, area.x + used + title_width(m.title)));
    used += title_width(m.title);
  }
  *app.menu_titles.borrow_mut() = (area.y, titles);
  let rest = area.width.saturating_sub(used) as usize;
  spans.push(Span::styled(" ".repeat(rest), st.menu));
  f.render_widget(Paragraph::new(Line::from(spans)), area);
}

/// The open menu, drawn below its title over the table.
fn draw_dropdown(f: &mut Frame, app: &App, bar: Rect, menu: usize, selected: usize) {
  let x: u16 = bar.x
    + MENUS[..menu]
      .iter()
      .map(|m| title_width(m.title))
      .sum::<u16>();
  let (rect, offset) = draw_menu_box(f, app, &MENUS[menu], menu, (x, bar.y + 1), selected);
  app
    .menu_box
    .set(Some((rect.x, rect.y, rect.width, rect.height, offset)));
}

/// The context menu: below the clicked line, or above it when there is no room (and
/// moved left at the right edge). The UI remembers where it is for mouse clicks.
fn draw_context(f: &mut Frame, app: &App, selected: usize, x: u16, y: u16) {
  let screen = f.area();
  let h = CONTEXT.items.len() as u16 + 2;
  // The status line stays visible.
  let bottom = screen.height.saturating_sub(1);
  let top = if y + 1 + h <= bottom {
    y + 1
  } else {
    y.saturating_sub(h).max(1)
  };
  let (rect, offset) = draw_menu_box(f, app, &CONTEXT, usize::MAX, (x, top), selected);
  app
    .context_box
    .set(Some((rect.x, rect.y, rect.width, rect.height, offset)));
}

/// A menu box at `(x, top)` (kept on screen; scrolls when taller than the space down to
/// the status line). `key` tells menus apart for the remembered scroll offset. Returns the
/// box and the first item shown.
fn draw_menu_box(
  f: &mut Frame,
  app: &App,
  m: &Menu,
  key: usize,
  (x, top): (u16, u16),
  selected: usize,
) -> (Rect, usize) {
  let st = &app.styles;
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
  // Down to the line above the status line, which stays visible.
  let h = (m.items.len() as u16 + 2).min(screen.height.saturating_sub(top + 1));
  let x = x.min(screen.width.saturating_sub(w));
  let rect = Rect::new(x, top, w, h);

  // Too tall for the screen: show a window that keeps the selected item visible.
  let visible = h.saturating_sub(2) as usize;
  let (last_menu, offset) = app.menu_scroll.get();
  let offset = menu_offset(
    if last_menu == key { offset } else { 0 },
    selected,
    visible,
    m.items.len(),
  );
  app.menu_scroll.set((key, offset));

  let lines: Vec<Line> = m
    .items
    .iter()
    .zip(&hints)
    .enumerate()
    .skip(offset)
    .take(visible)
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
  let buf = f.buffer_mut();
  for (i, it) in m.items.iter().enumerate().skip(offset).take(visible) {
    let y = inner.y + (i - offset) as u16;
    if it.label == SEPARATOR {
      buf[(rect.x, y)].set_symbol("├");
      buf[(rect.right() - 1, y)].set_symbol("┤");
    }
  }
  // Arrows on the border mark hidden items above/below.
  if rect.width > 2 {
    let ax = rect.right() - 2;
    if offset > 0 {
      buf[(ax, rect.y)].set_symbol("▲");
    }
    if offset + visible < m.items.len() && rect.height > 1 {
      buf[(ax, rect.bottom() - 1)].set_symbol("▼");
    }
  }
  (rect, offset)
}

/// First visible item of a drop-down with `visible` rows: the previous offset, moved just
/// enough to show `selected`, and never past the end.
fn menu_offset(offset: usize, selected: usize, visible: usize, len: usize) -> usize {
  if visible == 0 || len <= visible {
    return 0;
  }
  let offset = if selected < offset {
    selected
  } else if selected >= offset + visible {
    selected + 1 - visible
  } else {
    offset
  };
  offset.min(len - visible)
}

fn draw_edit_line(f: &mut Frame, app: &App, area: Rect) {
  let st = &app.styles;
  // The address box shows the selected range, or the cursor cell.
  let label = if let Some(home) = app.edit_home() {
    // Pointing at another sheet: the edited cell, with its sheet.
    let cell = app.edit_home_cell().unwrap_or(app.cursor);
    format!("{}!{cell}", app.book.sheets[home].name)
  } else if app.has_range() {
    let (lo, hi) = app.selection();
    format!("{lo}:{hi}")
  } else {
    app.cursor.to_string()
  };
  let addr = format!(" {label:<8}│ ");
  let prefix_len = addr.chars().count() as u16;
  let content = match app.mode {
    Mode::Edit => app.edit.as_string(),
    _ => app.current_display_raw(),
  };
  // A spilled cell shows the array formula it comes from, dimmed (like common spreadsheets).
  let spill = (app.mode != Mode::Edit && content.is_empty())
    .then(|| app.book.spill_anchor(app.active_sheet, app.cursor))
    .flatten();
  let body = match spill {
    Some(anchor) => Span::styled(
      format!(
        "{}   (spilled from {anchor})",
        app.book.raw(app.active_sheet, anchor)
      ),
      st.edit_content.add_modifier(Modifier::DIM),
    ),
    None => Span::raw(content),
  };
  let mut spans = vec![Span::styled(addr, st.edit_address), body];
  // The autocomplete suggestion after the typed text, dimmed.
  if app.mode == Mode::Edit
    && let Some(full) = &app.suggestion
  {
    let rest: String = full.chars().skip(app.edit.text.len()).collect();
    spans.push(Span::styled(
      rest,
      st.edit_content.add_modifier(Modifier::DIM),
    ));
  }
  let line = Line::from(spans);
  f.render_widget(Paragraph::new(line).style(st.edit_content), area);
  if app.mode == Mode::Edit {
    f.set_cursor_position(Position::new(
      area.x + prefix_len + app.edit.cursor as u16,
      area.y,
    ));
  }
}

/// The width of the row numbers with `lines` rows on screen: enough for the largest number
/// shown (the same in all split panes, whose columns share their screen positions).
fn row_header_width(app: &App, lines: u32) -> u16 {
  let (top, cursor) = (app.scroll.row, app.cursor.row);
  // The active part scrolls to the cursor when it is drawn.
  let top = if cursor < top {
    cursor
  } else {
    top.max((cursor + 1).saturating_sub(lines))
  };
  let other = app.split.map_or(0, |s| match (s.top, s.active.0) {
    (None, _) => 0,
    (Some(_), active) => s.rows[1 - active],
  });
  let last = (top.max(other) + lines).min(MAX_ROWS);
  ROW_HDR_WIDTH.max(last.to_string().len() as u16 + 1)
}

/// The table, or its split panes: each pane is a table of its own (column header and row
/// numbers); the active one follows the cursor and is drawn first, so panes sharing its
/// rows or columns follow it. The layouts are joined: panes side by side show the same
/// rows and panes above each other the same columns, so every (column, row) pair of the
/// joined layout is a cell on screen (mouse, borders and charts work unchanged).
fn draw_panes(f: &mut Frame, app: &mut App, area: Rect) -> TableLayout {
  app.table_area = area;
  app.row_hdr_width = row_header_width(app, area.height.into());
  let Some(mut s) = app.split else {
    app.pane_rects.clear();
    return draw_table(f, app, area, true);
  };
  let top = s
    .top
    .map(|t| t.clamp(2, area.height.saturating_sub(2).max(2)));
  let left = s.left.map(|w| {
    w.clamp(
      app.row_hdr_width + 1,
      area
        .width
        .saturating_sub(app.row_hdr_width + 1)
        .max(app.row_hdr_width + 1),
    )
  });
  let rect = |(r, c): (usize, usize)| {
    let (y, h) = match (top, r) {
      (None, _) => (area.y, area.height),
      (Some(t), 0) => (area.y, t),
      (Some(t), _) => (area.y + t, area.height - t),
    };
    let (x, w) = match (left, c) {
      (None, _) => (area.x, area.width),
      (Some(l), 0) => (area.x, l),
      (Some(l), _) => (area.x + l, area.width - l),
    };
    Rect::new(x, y, w, h)
  };
  let (ar, ac) = s.active;
  s.rows[ar] = app.scroll.row;
  s.cols[ac] = app.scroll.col;
  let mut order = s.panes();
  order.sort_by_key(|p| *p != s.active);
  let mut joined = TableLayout {
    cols: Vec::new(),
    rows: Vec::new(),
  };
  let page = app.page_rows;
  let mut active_page = page;
  app.pane_rects.clear();
  for pane in order {
    let r = rect(pane);
    let follow = pane == s.active;
    app.scroll = CellAddr::new(s.cols[pane.1], s.rows[pane.0]);
    let layout = draw_table(f, app, r, follow);
    if follow {
      s.rows[pane.0] = app.scroll.row;
      s.cols[pane.1] = app.scroll.col;
      active_page = app.page_rows;
    }
    app.pane_rects.push((pane, r));
    for c in layout.cols {
      if !joined.cols.iter().any(|(_, x, _)| *x == c.1) {
        joined.cols.push(c);
      }
    }
    for row in layout.rows {
      if !joined.rows.iter().any(|(_, y)| *y == row.1) {
        joined.rows.push(row);
      }
    }
  }
  joined.cols.sort_by_key(|c| c.1);
  joined.rows.sort_by_key(|r| r.1);
  app.page_rows = active_page;
  app.scroll = CellAddr::new(s.cols[ac], s.rows[ar]);
  app.split = Some(s);
  // The active pane's corner is marked in the header style.
  if s.panes().len() > 1 {
    let r = rect(s.active);
    if let Some(cell) = f.buffer_mut().cell_mut((r.x, r.y)) {
      cell.set_symbol("▪").set_style(app.styles.header_active);
    }
  }
  joined
}

fn draw_table(f: &mut Frame, app: &mut App, area: Rect, follow: bool) -> TableLayout {
  let avail = area.width.saturating_sub(app.row_hdr_width);
  let visible_rows = area.height.saturating_sub(1).max(1) as u32;
  let sheet = app.active_sheet;
  // Hidden columns take no room (and hidden rows none either, see below).
  let width = |app: &App, col: u32| {
    if app.book.col_hidden(sheet, col) {
      0
    } else {
      app.book.col_width(sheet, col)
    }
  };
  let freeze = app.book.sheets[sheet].freeze;

  // Frozen columns (as many as fit) and rows always show; the rest scrolls.
  let mut frozen_cols: Vec<(u32, u16)> = Vec::new();
  let mut used = 0;
  for col in 0..freeze.col {
    if app.book.col_hidden(sheet, col) {
      continue;
    }
    let w = width(app, col).min(avail - used);
    if w == 0 {
      break;
    }
    frozen_cols.push((col, w));
    used += w;
  }
  let avail_s = avail - used;
  // Rows are as tall as `row_height` lines; frozen rows first, as many as fit.
  let height = |app: &App, row: u32| u32::from(app.book.row_height(sheet, row));
  let mut frozen: Vec<u32> = Vec::new();
  let mut frozen_lines = 0;
  for r in (0..freeze.row).filter(|r| !app.book.row_hidden(sheet, *r)) {
    if frozen_lines + height(app, r) > visible_rows {
      break;
    }
    frozen_lines += height(app, r);
    frozen.push(r);
  }
  let scroll_rows = visible_rows - frozen_lines;

  // Keep the cursor visible in the scrolling part: scroll to it, or right until it fits.
  // (Not in split panes other than the active one.)
  let c = app.cursor;
  let s = &mut app.scroll;
  s.col = s.col.max(freeze.col);
  s.row = s.row.max(freeze.row);
  if follow && c.col >= freeze.col {
    if c.col < app.scroll.col {
      app.scroll.col = c.col;
    }
    // The first column from which the cursor's still fits: walk left from the cursor.
    let mut first = c.col;
    let mut used = u32::from(width(app, first));
    while first > app.scroll.col {
      used += u32::from(width(app, first - 1));
      if used > u32::from(avail_s) {
        break;
      }
      first -= 1;
    }
    app.scroll.col = first;
  }
  if follow && c.row >= freeze.row {
    if c.row < app.scroll.row {
      app.scroll.row = c.row;
    } else if scroll_rows > 0 {
      // Scroll down until the cursor row fits in the `scroll_rows` lines.
      let lines_between = |app: &App, from: u32| {
        (from..=c.row)
          .filter(|r| !app.book.row_hidden(sheet, *r))
          .map(|r| height(app, r))
          .sum::<u32>()
      };
      if lines_between(app, app.scroll.row) > scroll_rows {
        // Jump close first (rows hidden or not), then step.
        if c.row + 1 > scroll_rows && c.row + 1 - scroll_rows > app.scroll.row {
          app.scroll.row = c.row + 1 - scroll_rows;
        }
        while app.scroll.row < c.row && lines_between(app, app.scroll.row) > scroll_rows {
          app.scroll.row += 1;
        }
      }
    }
  }

  // Scrolling columns that fit completely (at least one, cut off if it is wider than the
  // space left).
  let mut cols: Vec<(u32, u16)> = Vec::new();
  if avail_s > 0 {
    for col in app.scroll.col..MAX_COLS {
      if app.book.col_hidden(sheet, col) {
        continue;
      }
      let w = width(app, col);
      if used + w > avail {
        if cols.is_empty() {
          cols.push((col, avail_s));
          used += avail_s;
        }
        break;
      }
      cols.push((col, w));
      used += w;
    }
  }
  let rest = " ".repeat(avail.saturating_sub(used) as usize);
  // The scrolling part's last column is cut off when it is wider than the space left.
  let cut_off = cols.last().is_some_and(|&(col, w)| w < width(app, col));
  let parts = [frozen_cols, cols];

  let st = &app.styles;
  let hdr = |active: bool| if active { st.header_active } else { st.header };
  let (sel_lo, sel_hi) = app.selection();
  let mut lines = Vec::with_capacity(visible_rows as usize + 1);

  let mut header = vec![Span::styled(
    " ".repeat(app.row_hdr_width as usize),
    st.header,
  )];
  for &(col, w) in parts.iter().flatten() {
    let mut label = format!("{:^w$}", col_to_letters(col), w = w as usize);
    // `+` after a collapsed column group.
    if app.book.after_collapsed(sheet, col, false) && w > 1 {
      label.replace_range(0..1, "+");
    }
    header.push(Span::styled(
      label,
      hdr((sel_lo.col..=sel_hi.col).contains(&col)),
    ));
  }
  header.push(Span::styled(rest.clone(), st.header));
  lines.push(Line::from(header));

  let mut layout = TableLayout {
    cols: Vec::new(),
    rows: Vec::new(),
  };
  let mut x = area.x + app.row_hdr_width;
  for &(col, w) in parts.iter().flatten() {
    layout.cols.push((col, x, w));
    x += w;
  }
  // Scrolling rows while lines are left (the last one may be cut off).
  let mut scrolling: Vec<u32> = Vec::new();
  let mut left = scroll_rows;
  for r in (app.scroll.row..MAX_ROWS).filter(|r| !app.book.row_hidden(sheet, *r)) {
    if left == 0 {
      break;
    }
    scrolling.push(r);
    left = left.saturating_sub(height(app, r));
  }
  app.page_rows = (scrolling.len() as u32).max(1);
  let rows: Vec<(u32, u32)> = frozen
    .into_iter()
    .map(|r| (r, height(app, r)))
    .chain(scrolling.into_iter().map(|r| (r, height(app, r))))
    .collect();
  let mut y = area.y + 1;
  for (row, h) in rows {
    let h = h.min(u32::from(area.y + area.height - y)) as usize;
    let mut row_lines: Vec<Vec<(char, Style)>> = vec![Vec::new(); h];
    let mut spans: Vec<Span> = vec![Span::styled(
      {
        // Outline markers: `+` after a collapsed group, `│` beside grouped rows.
        let mark = if app.book.after_collapsed(sheet, row, true) {
          '+'
        } else if app.book.group_depth(sheet, row, true) > 0 {
          '│'
        } else {
          ' '
        };
        if row < 999 {
          format!(
            "{mark}{:>w$} ",
            row + 1,
            w = usize::from(app.row_hdr_width) - 2
          )
        } else {
          format!("{:>w$} ", row + 1, w = usize::from(app.row_hdr_width) - 1)
        }
      },
      hdr((sel_lo.row..=sel_hi.row).contains(&row)),
    )];
    // Characters of the row; frozen and scrolling columns are laid out separately (they are
    // not neighbours, so text does not spill across the freeze line).
    let mut chars = Vec::new();
    for (i, part) in parts.iter().enumerate() {
      // A merged area is one cell as wide as its visible columns (with its top-left's
      // content on its first row).
      let mut cells: Vec<RowCell> = Vec::new();
      let mut k = 0;
      while k < part.len() {
        let (col, w) = part[k];
        match app.book.merge_at(sheet, CellAddr::new(col, row)) {
          Some((lo, hi)) => {
            let mut total = 0;
            while k < part.len() && part[k].0 <= hi.col {
              total += part[k].1;
              k += 1;
            }
            cells.push(merged_cell(app, row, lo, total));
          }
          None => {
            cells.push(row_cell(app, row, col, w));
            k += 1;
          }
        }
      }
      // Text from cells scrolled out of view spills in too (not into the frozen part).
      let (mut hidden_left, mut hidden_right) = (Vec::new(), Vec::new());
      if i == 1 && !part.is_empty() {
        let first = part[0].0;
        hidden_left = hidden_spill_sources(app, row, (freeze.col..first).rev(), true);
        if !cut_off {
          let last = part[part.len() - 1].0;
          hidden_right = hidden_spill_sources(app, row, last + 1..MAX_COLS, false);
        }
      }
      let skip: usize = hidden_left.iter().map(|c: &RowCell| c.w).sum();
      let shown: usize = cells.iter().map(|c| c.w).sum();
      // Lines below the first: wrapped text goes on, other cells are blank.
      for (k, line) in row_lines.iter_mut().enumerate().skip(1) {
        for c in &cells {
          line.extend(c.line(k));
        }
      }
      hidden_left.reverse();
      hidden_left.append(&mut cells);
      hidden_left.append(&mut hidden_right);
      chars.extend(layout_row(&hidden_left).into_iter().skip(skip).take(shown));
    }
    if let Some(first) = row_lines.first_mut() {
      *first = chars;
    }
    for (k, line) in row_lines.into_iter().enumerate() {
      layout.rows.push((row, y));
      y += 1;
      // Group characters of equal style into spans.
      let mut row_spans: Vec<Span> = Vec::new();
      for (c, style) in line {
        match row_spans.last_mut() {
          Some(last) if last.style == style => last.content.to_mut().push(c),
          _ => row_spans.push(Span::styled(c.to_string(), style)),
        }
      }
      let head = if k == 0 {
        std::mem::take(&mut spans)
      } else {
        vec![Span::styled(
          " ".repeat(app.row_hdr_width as usize),
          hdr((sel_lo.row..=sel_hi.row).contains(&row)),
        )]
      };
      let mut all = head;
      all.extend(row_spans);
      all.push(Span::styled(rest.clone(), st.cell));
      lines.push(Line::from(all));
    }
  }

  f.render_widget(Paragraph::new(lines).style(st.cell), area);
  layout
}

/// Charts float over the table: each covered screen cell gets a Kitty placeholder for its
/// part of the chart image (so charts clip at the edges and split at frozen panes). Without
/// graphics a box says so. The cursor cell stays visible through a chart, except in chart
/// mode, where the selected chart gets a highlighted frame.
fn draw_charts(f: &mut Frame, app: &mut App, layout: &TableLayout) {
  let sheet = app.active_sheet;
  let charts = &app.book.sheets[sheet].charts;
  if charts.is_empty() {
    return;
  }
  let st = &app.styles;
  let selected = match app.mode {
    Mode::Chart { item } => Some(item),
    _ => None,
  };
  // Screen x of each visible column, counted from column A.
  let col_x: Vec<u64> = layout
    .cols
    .iter()
    .map(|&(col, _, _)| app.book.col_x(sheet, col))
    .collect();
  const NO_GRAPHICS: &str = "Not working in this terminal";
  let image_mode = app.graphics.mode() == graphics::Mode::Image;
  // Image mode: per chart the covered cells (screen x, y, image column, row), placed after.
  // (screen x, screen y, image column, image row)
  type Covered = Vec<(u16, u16, u16, u16)>;
  let mut pictures: Vec<(u32, Covered)> = Vec::new();
  let buf = f.buffer_mut();
  for (i, c) in charts.iter().enumerate() {
    let mut cells: Vec<(u16, u16, u16, u16)> = Vec::new();
    let image = app.chart_images.get(i).copied().flatten();
    let is_selected = selected == Some(i);
    let x0 = app.book.col_x(sheet, c.anchor.col) as i64;
    let y0 = app.book.row_y(sheet, c.anchor.row) as i64;
    let (w, h) = (c.width as i64, c.height as i64);
    // The frame of the selected chart lies one cell outside it.
    let ring = i64::from(is_selected);
    let mut line_in_row = 0;
    for (li, &(row, y)) in layout.rows.iter().enumerate() {
      line_in_row = if li > 0 && layout.rows[li - 1].0 == row && layout.rows[li - 1].1 + 1 == y {
        line_in_row + 1
      } else {
        0
      };
      // Charts are sized in screen lines: the line's place counted from the anchor's top.
      let r = app.book.row_y(sheet, row) as i64 + line_in_row - y0;
      if r < -ring || r >= h + ring {
        continue;
      }
      for (k, &(col, x, cw)) in layout.cols.iter().enumerate() {
        let left = col_x[k] as i64 - x0;
        if left + cw as i64 <= -ring || left >= w + ring {
          continue;
        }
        let addr = CellAddr::new(col, row);
        for dx in 0..cw {
          let ic = left + dx as i64;
          if ic < -ring || ic >= w + ring {
            continue;
          }
          let Some(cell) = buf.cell_mut((x + dx, y)) else {
            continue;
          };
          let inside = (0..w).contains(&ic) && (0..h).contains(&r);
          if !inside {
            // Frame around the selected chart.
            let ch = match (ic < 0, ic >= w, r < 0, r >= h) {
              (true, _, true, _) => "┌",
              (_, true, true, _) => "┐",
              (true, _, _, true) => "└",
              (_, true, _, true) => "┘",
              (_, _, true, _) | (_, _, _, true) => "─",
              _ => "│",
            };
            cell.set_symbol(ch).set_style(st.cell_selected);
            continue;
          }
          if image_mode {
            cells.push((x + dx, y, ic as u16, r as u16));
            continue;
          }
          if selected.is_none() && addr == app.cursor {
            continue;
          }
          match image {
            Some(id) => graphics::set_placeholder(cell, id, r as u16, ic as u16),
            None => {
              // A box with a note in the middle.
              let mid = h / 2;
              let ch = match (ic, r) {
                (0, 0) => "┌".to_string(),
                (0, r) if r == h - 1 => "└".to_string(),
                (ic, 0) if ic == w - 1 => "┐".to_string(),
                (ic, r) if ic == w - 1 && r == h - 1 => "┘".to_string(),
                (0, _) => "│".to_string(),
                (ic, _) if ic == w - 1 => "│".to_string(),
                (_, 0) => "─".to_string(),
                (_, r) if r == h - 1 => "─".to_string(),
                (ic, r) if r == mid => {
                  let start = (w - NO_GRAPHICS.chars().count() as i64).max(2) / 2;
                  NO_GRAPHICS
                    .chars()
                    .nth((ic - start).max(-1) as usize)
                    .filter(|_| ic >= start && ic < w - 1)
                    .map_or(" ".to_string(), |ch| ch.to_string())
                }
                (ic, r) if r == mid - 1 && !c.title.is_empty() => {
                  let n = c.title.chars().count() as i64;
                  let start = (w - n).max(2) / 2;
                  c.title
                    .chars()
                    .nth((ic - start).max(0) as usize)
                    .filter(|_| ic >= start && ic < w - 1)
                    .map_or(" ".to_string(), |ch| ch.to_string())
                }
                _ => " ".to_string(),
              };
              cell.set_symbol(&ch).set_style(st.cell.patch(st.chart));
            }
          }
        }
      }
    }
    if image_mode
      && let Some(id) = image
      && !cells.is_empty()
    {
      pictures.push((id, cells));
    }
  }
  // Image mode: the visible part of each chart as one image. Of a chart split by frozen
  // panes the larger part is shown (the cells whose screen offset to the image is the most
  // common one).
  for (id, cells) in pictures {
    let mut counts: std::collections::HashMap<(i32, i32), usize> = Default::default();
    for &(x, y, ic, r) in &cells {
      *counts
        .entry((x as i32 - ic as i32, y as i32 - r as i32))
        .or_default() += 1;
    }
    let Some((&off, _)) = counts.iter().max_by_key(|(_, n)| **n) else {
      continue;
    };
    let part: Vec<_> = cells
      .iter()
      .filter(|&&(x, y, ic, r)| (x as i32 - ic as i32, y as i32 - r as i32) == off)
      .collect();
    let (x0, y0) = (
      part.iter().map(|c| c.0).min(),
      part.iter().map(|c| c.1).min(),
    );
    let (x1, y1) = (
      part.iter().map(|c| c.0).max(),
      part.iter().map(|c| c.1).max(),
    );
    let (Some(x0), Some(y0), Some(x1), Some(y1)) = (x0, y0, x1, y1) else {
      continue;
    };
    let first = (
      part.iter().map(|c| c.2).min().unwrap_or(0),
      part.iter().map(|c| c.3).min().unwrap_or(0),
    );
    let rect = (x0, y0, x1 - x0 + 1, y1 - y0 + 1);
    if let Some(p) = app.graphics.protocol(id, rect, first) {
      let area = Rect::new(rect.0, rect.1, rect.2, rect.3);
      f.render_widget(ratatui_image::Image::new(p), area);
    }
  }
}

/// Columns of a row outside the view whose text may spill into it: the empty cells in `cols`
/// (walking away from the view) up to the first filled one, if that one spills towards the
/// view (`towards_right`: left/general/center aligned text); otherwise nothing. Gives up
/// after `MAX_HIDDEN_SPILL` columns.
fn hidden_spill_sources(
  app: &App,
  row: u32,
  cols: impl Iterator<Item = u32>,
  towards_right: bool,
) -> Vec<RowCell> {
  const MAX_HIDDEN_SPILL: usize = 256;
  let sheet = app.active_sheet;
  // Find the first filled cell cheaply; only build cells when its text reaches the view.
  let mut passed = Vec::new();
  for col in cols.take(MAX_HIDDEN_SPILL) {
    if app.book.raw(sheet, CellAddr::new(col, row)).is_empty() {
      passed.push(col);
      continue;
    }
    if !matches!(
      app.book.value(sheet, CellAddr::new(col, row)),
      Value::Text(_)
    ) {
      break;
    }
    let source = row_cell(app, row, col, app.book.col_width(sheet, col));
    let spills = match &source.spill {
      Some((_, Align::Center)) => true,
      Some((_, Align::Right)) => !towards_right,
      Some(_) => towards_right,
      None => false,
    };
    if !spills {
      break;
    }
    let mut out: Vec<RowCell> = passed
      .into_iter()
      .map(|c| row_cell(app, row, c, app.book.col_width(sheet, c)))
      .collect();
    out.push(source);
    return out;
  }
  Vec::new()
}

/// A table cell with its text, styles and spill information.
/// The cell of a merged area on one row: the top-left cell drawn across `w` columns (on
/// the area's further rows blank in its style).
fn merged_cell(app: &App, row: u32, lo: CellAddr, w: u16) -> RowCell {
  let mut c = row_cell(app, lo.row, lo.col, w);
  if row != lo.row {
    c.chars = vec![(' ', c.style); w as usize];
    c.more.clear();
  }
  c
}

fn row_cell(app: &App, row: u32, col: u32, w: u16) -> RowCell {
  let st = &app.styles;
  let sheet = app.active_sheet;
  let addr = CellAddr::new(col, row);
  let value = app.book.value(sheet, addr);
  let fmt = app.book.display_format(sheet, addr);
  let mut base = apply_format(st.cell, &fmt, st);
  // Banded table rows (unless the cell has its own background).
  if fmt.bg.is_none() && app.book.table_band(sheet, addr) {
    base = base.patch(st.table_band);
  }
  if matches!(value, Value::Error(_)) {
    base = base.patch(st.cell_error);
  }
  // While pointing at another sheet, its cursor is not the edited cell: not highlighted.
  let style = if addr == app.cursor && app.edit_home().is_none() {
    base.patch(st.cell_cursor)
  } else if app.is_selected(addr) || app.is_pointed(addr) {
    base.patch(st.cell_selected)
  } else {
    base
  };
  // Text wider than its column may spill into empty neighbours; wrapped text breaks into
  // lines instead (the row is as tall as needed).
  let wrapped = fmt.wrap == Some(true) && matches!(value, Value::Text(_));
  let spill = match value {
    Value::Text(t) if !wrapped && t.chars().count() >= w as usize => {
      Some((t.clone(), fmt.align.unwrap_or(Align::General)))
    }
    _ => None,
  };
  let mut more = Vec::new();
  if wrapped {
    let inner = (w as usize).saturating_sub(1);
    let text = display_value(value, &fmt, &app.numbers);
    let mut parts = crate::format::wrap_lines(&text, inner).into_iter();
    let first = parts.next().unwrap_or_default();
    more = parts
      .map(|p| align_line(&p, inner, fmt.align.unwrap_or(Align::General)))
      .collect();
    let chars: Vec<(char, Style)> = align_line(&first, inner, fmt.align.unwrap_or(Align::General))
      .chars()
      .map(|c| (c, style))
      .collect();
    return RowCell {
      w: w as usize,
      chars,
      style,
      base,
      highlighted: style != base,
      empty: false,
      spill: None,
      more,
    };
  }
  // Icon sets put the icon before the value; data bars fill the cell's background.
  let wu = w as usize;
  let decor = app.book.decor(sheet, addr);
  let mut chars: Vec<(char, Style)> = Vec::with_capacity(wu);
  let mut text_w = wu;
  if let Some((icon, color)) = decor.icon
    && wu >= 4
  {
    chars.push((icon, style.fg(st.color(color))));
    chars.push((' ', style));
    text_w -= 2;
  }
  chars.extend(
    cell_text(value, &fmt, &app.numbers, text_w)
      .chars()
      .map(|c| (c, style)),
  );
  if let Some((t, color)) = decor.bar
    && style == base
  {
    let filled = (t * (wu - 1) as f64).round() as usize;
    for p in chars.iter_mut().take(filled) {
      p.1 = p.1.bg(st.color(color));
    }
  }
  RowCell {
    w: wu,
    chars,
    style,
    base,
    highlighted: style != base,
    // Merged cells neither spill nor take spilled text.
    empty: app.book.raw(sheet, addr).is_empty()
      && app.book.merge_at(sheet, addr).is_none()
      && !app.book.is_spilled(sheet, addr),
    spill: spill.filter(|_| app.book.merge_at(sheet, addr).is_none()),
    more,
  }
}

/// One table cell of a row, ready for layout.
struct RowCell {
  w: usize,
  /// Own rendered text (exactly `w` chars) with their styles.
  chars: Vec<(char, Style)>,
  /// Style including cursor/selection highlight.
  style: Style,
  /// Style of the cell's format, without highlight.
  base: Style,
  highlighted: bool,
  /// No content: text from a neighbour may spill into it.
  empty: bool,
  /// Full text and alignment, if it is text wider than the cell.
  spill: Option<(String, Align)>,
  /// Wrapped text: the cell's lines after the first (already aligned to `w`).
  more: Vec<String>,
}

impl RowCell {
  /// The cell's characters on line `k` (> 0) of a taller row.
  fn line(&self, k: usize) -> Vec<(char, Style)> {
    match self.more.get(k - 1) {
      Some(text) => text.chars().map(|c| (c, self.style)).collect(),
      None => vec![(' ', self.style); self.w],
    }
  }
}

/// Characters and styles of a row. Text that is too wide spills like common spreadsheets into empty
/// neighbour cells: to the right for left/general alignment, to the left for right alignment,
/// to both sides for center. Spilled characters keep the source's style, except on highlighted
/// neighbours (cursor, selection), which keep their highlight.
fn layout_row(cells: &[RowCell]) -> Vec<(char, Style)> {
  let mut buf: Vec<(char, Style)> = Vec::new();
  let mut owner = Vec::new();
  let mut start = Vec::with_capacity(cells.len());
  for (i, c) in cells.iter().enumerate() {
    start.push(buf.len());
    buf.extend(c.chars.iter().copied());
    owner.resize(buf.len(), i);
  }
  for (i, c) in cells.iter().enumerate() {
    let Some((text, align)) = &c.spill else {
      continue;
    };
    let (mut first, mut last) = (i, i);
    let right = matches!(align, Align::General | Align::Left | Align::Center);
    let left = matches!(align, Align::Right | Align::Center);
    while right && last + 1 < cells.len() && cells[last + 1].empty {
      last += 1;
    }
    while left && first > 0 && cells[first - 1].empty {
      first -= 1;
    }
    if first == i && last == i {
      continue;
    }
    let from = start[first];
    let to = start[last] + cells[last].w - 1; // keep the gap after the text
    let room = to - from;
    let chars: Vec<char> = text.chars().take(room).collect();
    let pos = match align {
      Align::Right => to - chars.len(),
      Align::Center => from + (room - chars.len()) / 2,
      _ => from,
    };
    for p in from..to {
      let ch = if (pos..pos + chars.len()).contains(&p) {
        chars[p - pos]
      } else {
        ' '
      };
      let o = &cells[owner[p]];
      let style = if owner[p] == i || o.highlighted {
        o.style
      } else {
        c.base
      };
      buf[p] = (ch, style);
    }
  }
  buf
}

/// The sheet tabs. When they do not fit, they start at a later tab so the active one is
/// shown, with `‹` / `›` marks where tabs are left out. The tab positions are kept for
/// mouse clicks (`App.sheet_tabs`).
fn draw_tabs(f: &mut Frame, app: &App, area: Rect) {
  let st = &app.styles;
  let labels: Vec<String> = app
    .book
    .sheets
    .iter()
    .map(|s| format!(" {} ", s.name))
    .collect();
  let width = |s: &String| s.chars().count() as u16;
  const MARK: u16 = 2;
  let fits = |first: usize, last: usize| {
    let marks = if first > 0 { MARK } else { 0 } + if last + 1 < labels.len() { MARK } else { 0 };
    labels[first..=last].iter().map(width).sum::<u16>() + marks <= area.width
  };
  // The first shown tab: as early as possible with the active tab still on screen.
  let mut first = 0;
  while first < app.active_sheet && !fits(first, app.active_sheet) {
    first += 1;
  }
  let mut spans = Vec::new();
  let mut tabs = Vec::new();
  let mut x = area.x;
  if first > 0 {
    spans.push(Span::styled("‹ ", st.tabs));
    tabs.push((usize::MAX, x, x + MARK));
    x += MARK;
  }
  let mut last = first;
  for (i, label) in labels.iter().enumerate().skip(first) {
    let more = i + 1 < labels.len();
    let room = area.x + area.width - x;
    if width(label) + if more { MARK } else { 0 } > room && i > app.active_sheet {
      break;
    }
    let style = if i == app.active_sheet {
      st.tab_active
    } else {
      st.tabs
    };
    spans.push(Span::styled(label.clone(), style));
    tabs.push((i, x, x + width(label)));
    x += width(label);
    last = i;
  }
  if last + 1 < labels.len() {
    let gap = (area.x + area.width).saturating_sub(x + MARK);
    spans.push(Span::styled(" ".repeat(gap as usize), st.tabs));
    spans.push(Span::styled(" ›", st.tabs));
    tabs.push((usize::MAX - 1, x + gap, x + gap + MARK));
  }
  f.render_widget(Paragraph::new(Line::from(spans)).style(st.tabs), area);
  *app.sheet_tabs.borrow_mut() = (area.y, tabs);
}

fn draw_status(f: &mut Frame, app: &App, area: Rect) {
  let style = app.styles.status;
  if let Mode::Prompt(kind) = app.mode {
    let label = kind.label();
    let input = app.prompt.as_string();
    let mut spans = vec![Span::styled(format!(" {label}{input}"), style)];
    // Command line: the names matching the typed word.
    if kind == PromptKind::Command && !input.contains(char::is_whitespace) {
      let names: Vec<&str> = command_matches(&input).iter().map(|(n, _)| *n).collect();
      if !names.is_empty() && !(names.len() == 1 && names[0] == input) {
        spans.push(Span::styled(
          format!("   {}", names.join("  ")),
          style.add_modifier(Modifier::DIM),
        ));
      }
    }
    f.render_widget(Paragraph::new(Line::from(spans)).style(style), area);
    let x = area.x + 1 + label.chars().count() as u16 + app.prompt.cursor as u16;
    f.set_cursor_position(Position::new(x, area.y));
    return;
  }
  let file = app
    .path
    .as_ref()
    .map_or("[no file]".to_string(), |p| p.display().to_string());
  let modified = if app.is_modified() { " [+]" } else { "" };
  if app.mode == Mode::Edit
    && app.pending_help().is_none()
    && let Some(help) = formula_help(app, style)
  {
    let mut spans = vec![Span::styled(format!(" {} │ ", app.mode.label()), style)];
    spans.extend(help);
    f.render_widget(Paragraph::new(Line::from(spans)).style(style), area);
    return;
  }
  let tail = match (app.pending_help(), &app.message) {
    (Some(help), _) => help,
    (None, Some(msg)) => msg.clone(),
    (None, None) if app.painting() => {
      let key = |a| app.keymap.key_for(KeyMode::Navigate, a).unwrap_or_default();
      format!(
        "select the target: {} paints, {} cancels",
        key(Action::EditCell),
        key(Action::ClearSelection)
      )
    }
    (None, None) => key_hints(app),
  };
  let label = if app.painting() {
    "PAINTER"
  } else {
    app.mode.label()
  };
  let text = format!(" {label} │ {file}{modified} │ {tail}");
  f.render_widget(Paragraph::new(text).style(style), area);
}

/// Help while typing a formula: the function names matching the word before the cursor (the
/// first, which `tab` inserts, bold), otherwise the argument list of the call the cursor is
/// in with the current argument bold.
fn formula_help(app: &App, style: Style) -> Option<Vec<Span<'static>>> {
  let bold = style.add_modifier(Modifier::BOLD);
  let (text, cursor) = (&app.edit.text, app.edit.cursor);
  if let Some((_, names)) = help::completions(text, cursor) {
    let mut spans = vec![Span::styled(names[0], bold)];
    for n in &names[1..] {
      spans.push(Span::styled(format!("  {n}"), style));
    }
    if let Some(key) = app.edit_hint(Action::CommitRight) {
      spans.push(Span::styled(
        format!("   ({key} inserts)"),
        style.add_modifier(Modifier::DIM),
      ));
    }
    return Some(spans);
  }
  let (name, arg) = help::current_call(text, cursor)?;
  let (params, current) = help::call_hint(name, arg)?;
  let mut spans = vec![Span::styled(format!("{name}("), style)];
  for (i, p) in params.iter().enumerate() {
    if i > 0 {
      spans.push(Span::styled(", ", style));
    }
    spans.push(Span::styled(*p, if i == current { bold } else { style }));
  }
  spans.push(Span::styled(")", style));
  Some(spans)
}

/// Hints built from the current key bindings, so they stay right when keys are remapped.
fn key_hints(app: &App) -> String {
  if let Mode::Chart { item } = app.mode {
    return chart_hints(app, item);
  }
  // A note on the cursor cell.
  if let Some(note) = app.book.sheets[app.active_sheet].notes.get(&app.cursor) {
    return format!("Note: {note}");
  }
  // A validated cell: what it allows.
  if let Some(rule) = app.book.validation_at(app.active_sheet, app.cursor) {
    let pick = if rule.kind == crate::validation::ValidationKind::List {
      app
        .hint(Action::PickFromList)
        .map_or(String::new(), |k| format!("  ({k} picks)"))
    } else {
      String::new()
    };
    return format!("Allowed: {}{pick}", rule.describe());
  }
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

/// The help window: its keys.
fn help_hints(app: &App, reading: bool) -> String {
  let key = |a| app.keymap.key_for(KeyMode::Dialog, a).unwrap_or_default();
  // The arrows rather than `tab`, unless they are bound to something else.
  let arrow = |code, a| {
    let chord = Chord::new(code, KeyModifiers::NONE);
    if app.keymap.lookup(KeyMode::Dialog, &[chord]).exact == Some(a) {
      chord.to_string()
    } else {
      key(a)
    }
  };
  let up = arrow(KeyCode::Up, Action::DialogPrev);
  let down = arrow(KeyCode::Down, Action::DialogNext);
  let (ok, esc) = (key(Action::DialogOk), key(Action::DialogCancel));
  let pages = format!(
    "{}/{}",
    key(Action::DialogPageUp),
    key(Action::DialogPageDown)
  )
  .replace("PageUp/PageDown", "PageUp/Down");
  if reading {
    format!("{up}/{down}, {pages} scroll  {esc} back to the list")
  } else {
    format!("type: search  {up}/{down} choose  {pages} scroll  {ok} read  {esc} close")
  }
}

/// Chart mode: which chart, its size, and the keys.
fn chart_hints(app: &App, item: usize) -> String {
  let charts = &app.book.sheets[app.active_sheet].charts;
  let Some(c) = charts.get(item) else {
    return String::new();
  };
  let key = |a| app.keymap.key_for(KeyMode::Chart, a).unwrap_or_default();
  let which = if charts.len() > 1 {
    format!("chart {} of {}, ", item + 1, charts.len())
  } else {
    String::new()
  };
  let group = |actions: [Action; 4], default: &str| {
    let keys: Vec<String> = actions.into_iter().map(key).collect();
    let arrows = ["Left", "Right", "Up", "Down"];
    let prefixed = |p: &str| {
      keys
        .iter()
        .zip(arrows)
        .all(|(k, a)| *k == format!("{p}{a}"))
    };
    match default {
      "" if prefixed("") => "arrows".to_string(),
      "shift" if prefixed("Shift+") => "Shift+arrows".to_string(),
      _ => keys.join("/"),
    }
  };
  let moves = group(
    [
      Action::ChartLeft,
      Action::ChartRight,
      Action::ChartUp,
      Action::ChartDown,
    ],
    "",
  );
  let sizes = group(
    [
      Action::ChartNarrower,
      Action::ChartWider,
      Action::ChartShorter,
      Action::ChartTaller,
    ],
    "shift",
  );
  format!(
    "{which}{} x {} at {}  {moves} move  {sizes} size  {} edit  {} delete  {} copy  {} duplicate  {} export  {} next  {} done",
    c.width,
    c.height,
    c.anchor,
    key(Action::ChartEdit),
    key(Action::ChartDelete),
    key(Action::ChartCopy),
    key(Action::ChartDuplicate),
    key(Action::ChartExport),
    key(Action::ChartNext),
    key(Action::ChartDone),
  )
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
/// A line of wrapped text in `inner` characters plus the gap (general = left).
fn align_line(s: &str, inner: usize, align: Align) -> String {
  match align {
    Align::Right => format!("{s:>inner$} "),
    Align::Center => format!("{s:^inner$} "),
    _ => format!("{s:<inner$} "),
  }
}

fn cell_text(v: &Value, f: &Format, numbers: &NumberSettings, w: usize) -> String {
  let inner = w.saturating_sub(1);
  let s = display_value(v, f, numbers);
  let s = if s.chars().count() > inner {
    if matches!(v, Value::Number(_)) {
      // General numbers lose decimals to fit (like common spreadsheets); others show `#`s.
      crate::format::fit_number(v, f, numbers, |t| t.chars().count() <= inner)
        .unwrap_or_else(|| "#".repeat(inner))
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

/// The screen as text lines (for tests of other modules).
#[cfg(test)]
pub fn tests_screen(app: &mut App, w: u16, h: u16) -> Vec<String> {
  let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(w, h)).unwrap();
  term.draw(|f| draw(f, app)).unwrap();
  let buf = term.backend().buffer();
  (0..h)
    .map(|y| (0..w).map(|x| buf[(x, y)].symbol()).collect::<String>())
    .collect()
}

#[cfg(test)]
mod tests {
  use super::*;

  fn cell(text: &str, w: usize, empty: bool, spill: Option<Align>) -> RowCell {
    let own = if spill.is_some() {
      text.chars().take(w - 1).collect::<String>()
    } else {
      text.to_string()
    };
    RowCell {
      w,
      chars: format!("{own:<w$}", w = w)
        .chars()
        .map(|c| (c, Style::new()))
        .collect(),
      style: Style::new(),
      base: Style::new(),
      highlighted: false,
      empty,
      spill: spill.map(|a| (text.to_string(), a)),
      more: Vec::new(),
    }
  }

  fn row(cells: &[RowCell]) -> String {
    layout_row(cells).into_iter().map(|(c, _)| c).collect()
  }

  /// Render the whole screen into lines of text.
  fn screen(app: &mut App, w: u16, h: u16) -> Vec<String> {
    let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(w, h)).unwrap();
    term.draw(|f| draw(f, app)).unwrap();
    let buf = term.backend().buffer();
    (0..h)
      .map(|y| (0..w).map(|x| buf[(x, y)].symbol()).collect::<String>())
      .collect()
  }

  #[test]
  fn merged_cells_are_one_cell() {
    let mut app = App::new(crate::config::Settings::default());
    app
      .book
      .set_cell(0, CellAddr::new(0, 0), "a centered title");
    app.book.set_cell(0, CellAddr::new(3, 0), "D1");
    app.book.set_cell(0, CellAddr::new(0, 1), "below");
    app.book.sheets[0]
      .merges
      .push((CellAddr::new(0, 0), CellAddr::new(2, 1)));
    app.book.set_format(
      0,
      CellAddr::new(0, 0),
      crate::format::Format {
        align: Some(Align::Center),
        ..crate::format::Format::default()
      },
    );
    app.cursor = CellAddr::new(3, 2);
    let lines = screen(&mut app, 50, 8);
    // A1:C2 is one cell 30 wide: the title centered in it, D1 right after; row 2 blank.
    assert!(
      lines[3].starts_with("   1       a centered title        D1"),
      "{lines:#?}"
    );
    assert!(
      lines[4].starts_with("   2                               "),
      "{lines:#?}"
    );
  }

  #[test]
  fn menus_react_to_clicks() {
    use ratatui::crossterm::event::{MouseButton as B, MouseEventKind as K};
    let mut app = App::new(crate::config::Settings::default());
    app.cursor = CellAddr::new(2, 2);
    screen(&mut app, 60, 30);
    // " File  Edit  Sheet ...": Edit spans x 6..12 on line 0.
    app.handle_mouse(K::Down(B::Left), 8, 0);
    assert_eq!(app.mode, Mode::Menu { menu: 1, item: 0 });
    // Clicking the same title closes it, another one switches.
    app.handle_mouse(K::Down(B::Left), 8, 0);
    assert_eq!(app.mode, Mode::Navigate);
    app.handle_mouse(K::Down(B::Left), 2, 0);
    assert_eq!(app.mode, Mode::Menu { menu: 0, item: 0 });
    app.handle_mouse(K::Down(B::Left), 8, 0);
    assert!(matches!(app.mode, Mode::Menu { menu: 1, .. }));
    // A click on an item runs it: Edit › Go to first cell.
    let lines = screen(&mut app, 60, 50);
    let y = lines
      .iter()
      .position(|l| l.contains("Go to first cell"))
      .unwrap() as u16;
    let line = &lines[y as usize];
    let x = line[..line.find("Go to first cell").unwrap()]
      .chars()
      .count() as u16;
    app.handle_mouse(K::Down(B::Left), x, y);
    assert_eq!(app.mode, Mode::Navigate);
    assert_eq!(app.cursor, CellAddr::new(0, 0));
    // A click elsewhere closes an open menu without doing anything.
    app.handle_mouse(K::Down(B::Left), 2, 0);
    screen(&mut app, 60, 30);
    app.handle_mouse(K::Down(B::Left), 50, 20);
    assert_eq!(app.mode, Mode::Navigate);
    assert_eq!(
      app.cursor,
      CellAddr::new(0, 0),
      "the click only closed the menu"
    );
  }

  #[test]
  fn context_menu_below_or_above() {
    let mut app = App::new(crate::config::Settings::default());
    app.mode = Mode::Context {
      item: 0,
      x: 8,
      y: 3,
    };
    let lines = screen(&mut app, 60, 40);
    assert_eq!(lines[4].chars().nth(8), Some('┌'), "{lines:#?}");
    assert!(lines[5].contains("│ Cut"), "{lines:#?}");
    assert_eq!(app.context_box.get().map(|b| (b.0, b.1)), Some((8, 4)));
    // Near the bottom it opens above the clicked line; at the right edge it moves left.
    app.mode = Mode::Context {
      item: 0,
      x: 58,
      y: 35,
    };
    screen(&mut app, 60, 40);
    let (x, y, w, h, _) = app.context_box.get().unwrap();
    assert_eq!(y + h, 35, "ends above the clicked line");
    assert_eq!(x + w, 60, "kept on screen");
  }

  #[test]
  fn wrapped_text_makes_rows_taller() {
    use crate::format::Format;
    let mut app = App::new(crate::config::Settings::default());
    app
      .book
      .set_cell(0, CellAddr::new(0, 0), "one two three four");
    app.book.set_cell(0, CellAddr::new(1, 0), "x");
    app.book.set_cell(0, CellAddr::new(0, 1), "next");
    app.book.set_format(
      0,
      CellAddr::new(0, 0),
      Format {
        wrap: Some(true),
        ..Format::default()
      },
    );
    app.book.sheets[0].row_heights.insert(2, 2);
    let lines = screen(&mut app, 40, 12);
    // Row 1 takes three lines (9 characters each), B1 stays on the first one.
    assert!(lines[3].starts_with("   1 one two   x"), "{lines:#?}");
    assert!(lines[4].starts_with("     three  "), "{lines:#?}");
    assert!(lines[5].starts_with("     four  "), "{lines:#?}");
    assert!(lines[6].starts_with("   2 next"), "{lines:#?}");
    // Row 3 is two lines tall by hand.
    assert!(lines[7].starts_with("   3 "), "{lines:#?}");
    assert!(lines[8].trim().is_empty(), "{lines:#?}");
    assert!(lines[9].starts_with("   4 "), "{lines:#?}");
  }

  #[test]
  fn borders_in_the_table() {
    use crate::format::{Format, border};
    let mut app = App::new(crate::config::Settings::default());
    app.book.set_cell(0, CellAddr::new(0, 0), "x");
    app.book.set_format(
      0,
      CellAddr::new(1, 1),
      Format {
        border: Some(border::ALL),
        ..Format::default()
      },
    );
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(40, 8)).unwrap();
    terminal.draw(|f| draw(f, &mut app)).unwrap();
    let buf = terminal.backend().buffer().clone();
    // Row 2 is on screen line 4, column B at x 15..25 (gap at 24), A's gap at 14.
    assert_eq!(buf[(24, 4)].symbol(), "▕", "right");
    assert_eq!(buf[(14, 4)].symbol(), "▕", "left: A's gap");
    // Closed corners: the lines go from the edge right of A's gap to that of B's.
    for y in [3, 4] {
      let line: Vec<u16> = (0..40)
        .filter(|x| buf[(*x, y)].modifier.contains(Modifier::UNDERLINED))
        .collect();
      assert_eq!(line, (15..25).collect::<Vec<u16>>());
    }
    assert!(
      buf[(18, 4)].modifier.contains(Modifier::UNDERLINED),
      "bottom"
    );
    assert!(
      buf[(18, 3)].modifier.contains(Modifier::UNDERLINED),
      "top: row above"
    );
    assert!(!buf[(18, 5)].modifier.contains(Modifier::UNDERLINED));
  }

  #[test]
  fn hidden_rows_and_columns_are_left_out() {
    let mut app = App::new(crate::config::Settings::default());
    app.book.set_cell(0, CellAddr::new(0, 0), "one");
    app.book.set_cell(0, CellAddr::new(2, 2), "three");
    app.book.sheets[0].hidden_cols.insert(1);
    app.book.sheets[0].hidden_rows.insert(1);
    let lines = screen(&mut app, 40, 8);
    assert!(
      lines[2].starts_with("         A         C         D"),
      "{lines:#?}"
    );
    assert!(lines[3].starts_with("   1 one"), "{lines:#?}");
    assert!(lines[4].starts_with("   3           three"), "{lines:#?}");
  }

  #[test]
  fn charts_float_over_the_table() {
    let mut app = App::new(crate::config::Settings::default());
    let mut c = crate::chart::Chart::new(CellAddr::new(0, 0), CellAddr::new(0, 2), |_| {
      crate::chart::CellKind::Number
    });
    c.anchor = CellAddr::new(1, 1); // B2
    c.width = 34;
    c.height = 5;
    app.book.sheets[0].charts = vec![c];
    // Without graphics: a box with a note.
    app.chart_images = vec![None];
    let lines = screen(&mut app, 60, 14);
    // Table rows start at screen row 3 (menu, edit line, header); B2 is row 4, x 15.
    assert!(lines[4][..].contains("┌"), "{lines:#?}");
    assert!(
      lines[6].contains("Not working in this terminal"),
      "{lines:#?}"
    );
    // With an image: placeholders naming row and column; the cursor cell stays visible.
    app.chart_images = vec![Some(0x1500_0007)];
    app.cursor = CellAddr::new(2, 2); // C3
    let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(60, 14)).unwrap();
    term.draw(|f| draw(f, &mut app)).unwrap();
    let buf = term.backend().buffer();
    let first = buf[(15, 4)].symbol().chars().collect::<Vec<_>>();
    assert_eq!(first[0], '\u{10EEEE}');
    assert_eq!(buf[(15, 4)].fg, ratatui::style::Color::Rgb(0, 0, 7));
    assert!(buf[(48, 8)].symbol().starts_with('\u{10EEEE}'), "last cell");
    assert!(
      !buf[(49, 8)].symbol().starts_with('\u{10EEEE}'),
      "past the width"
    );
    assert!(
      !buf[(25, 5)].symbol().starts_with('\u{10EEEE}'),
      "cursor cell C3"
    );
    // Chart mode: a frame around the selected chart, no cursor hole.
    app.mode = Mode::Chart { item: 0 };
    let lines = screen(&mut app, 60, 14);
    let frame: String = lines[3].chars().skip(14).take(2).collect();
    assert_eq!(frame, "┌─", "{lines:#?}");
  }

  #[test]
  fn menu_offset_follows_selection() {
    assert_eq!(menu_offset(0, 5, 10, 8), 0, "fits");
    assert_eq!(menu_offset(0, 3, 4, 10), 0);
    assert_eq!(menu_offset(0, 4, 4, 10), 1, "scroll down by one");
    assert_eq!(menu_offset(1, 2, 4, 10), 1, "stays while visible");
    assert_eq!(menu_offset(5, 0, 4, 10), 0, "wrapped to the top");
    assert_eq!(menu_offset(0, 9, 4, 10), 6, "wrapped to the bottom");
    assert_eq!(menu_offset(9, 9, 4, 10), 6, "never past the end");
  }

  #[test]
  fn long_menu_scrolls() {
    let mut app = App::new(crate::config::Settings::default());
    // Edit menu on a 12 line screen: the drop-down gets lines 1..=10, 8 items.
    app.mode = Mode::Menu { menu: 1, item: 0 };
    let lines = screen(&mut app, 60, 12);
    assert!(lines[10].contains('▼'), "more below:\n{lines:#?}");
    assert!(
      lines[11].starts_with(" MENU"),
      "status line visible:\n{lines:#?}"
    );
    assert!(!lines[1].contains('▲'), "{lines:#?}");
    // Select the last item: the window scrolls to the end.
    let last = crate::menu::MENUS[1].items.len() - 1;
    app.mode = Mode::Menu {
      menu: 1,
      item: last,
    };
    let lines = screen(&mut app, 60, 12);
    assert!(
      lines.iter().any(|l| l.contains("Go to first cell")),
      "{lines:#?}"
    );
    assert!(lines[1].contains('▲'), "more above:\n{lines:#?}");
    assert!(!lines[10].contains('▼'), "{lines:#?}");
    // Back to the first item.
    app.mode = Mode::Menu { menu: 1, item: 0 };
    let lines = screen(&mut app, 60, 12);
    assert!(lines.iter().any(|l| l.contains("Undo")), "{lines:#?}");
  }

  #[test]
  fn formula_help_in_the_status_line() {
    let mut app = App::new(crate::config::Settings::default());
    let type_ = |app: &mut App, s: &str| {
      for c in s.chars() {
        app.handle_key(crate::keymap::Chord::parse(&c.to_string()).unwrap());
      }
    };
    type_(&mut app, "=1+sumi");
    let lines = screen(&mut app, 80, 8);
    assert!(
      lines[7].contains("SUMIF  SUMIFS   (Tab inserts)"),
      "{lines:#?}"
    );
    type_(&mut app, "f(A1, ");
    let lines = screen(&mut app, 80, 8);
    assert!(
      lines[7].contains("SUMIF(range, criteria, [sum_range])"),
      "{lines:#?}"
    );
  }

  #[test]
  fn icons_and_data_bars() {
    use crate::conditional::{CondFormat, RuleKind};
    let mut app = App::new(crate::config::Settings::default());
    for (r, v) in ["1", "5", "10"].iter().enumerate() {
      app.book.set_cell(0, CellAddr::new(0, r as u32), v);
    }
    let rule = |kind, v: &str| {
      CondFormat::new(
        CellAddr::new(0, 0),
        CellAddr::new(0, 2),
        kind,
        [v.into(), String::new()],
        Format::default(),
      )
    };
    app.book.sheets[0].conditional = vec![rule(RuleKind::IconSet, "triangles")];
    app.cursor = CellAddr::new(1, 3);
    let lines = screen(&mut app, 40, 10);
    assert!(lines[3].starts_with("   1 ▼       1"), "{lines:#?}");
    assert!(lines[5].starts_with("   3 ▲      10"), "{lines:#?}");
    app.book.sheets[0].conditional = vec![rule(RuleKind::DataBar, "blue")];
    let mut term = ratatui::Terminal::new(ratatui::backend::TestBackend::new(40, 10)).unwrap();
    term.draw(|f| draw(f, &mut app)).unwrap();
    let buf = term.backend().buffer();
    let blue = |x: u16, y: u16| buf[(x, y)].bg == app.styles.color(FmtColor::Ansi(4));
    // Row 3 (10): the whole cell but the gap; row 2 (5): half of it.
    assert!((5..14).all(|x| blue(x, 5)) && !blue(14, 5));
    assert!(blue(5, 4) && blue(9, 4) && !blue(10, 4));
  }

  #[test]
  fn text_spills_in_from_columns_out_of_view() {
    let mut app = App::new(crate::config::Settings::default());
    let text = "0123456789abcdefghijklmnopqrstu";
    app.book.set_cell(0, CellAddr::new(0, 0), text);
    app.book.set_cell(0, CellAddr::new(4, 1), text);
    let right = Format {
      align: Some(Align::Right),
      ..Default::default()
    };
    app.book.set_format(0, CellAddr::new(4, 1), right);
    app.book.set_cell(0, CellAddr::new(0, 2), text);
    app.book.set_cell(0, CellAddr::new(1, 2), "x");
    app.cursor = CellAddr::new(2, 5);
    // 20 columns for cells: B and C are shown.
    let lines = screen(&mut app, 25, 12);
    assert!(lines[2].starts_with("         B         C"), "{lines:#?}");
    assert_eq!(&lines[3][..25], "   1 abcdefghijklmnopqrs ", "{lines:#?}");
    assert_eq!(&lines[4][..25], "   2         0123456789ab", "{lines:#?}");
    assert_eq!(&lines[5][..25], "   3 x                   ", "blocked");
  }

  #[test]
  fn large_row_numbers_stay_aligned() {
    let mut app = App::new(crate::config::Settings::default());
    app.cursor = CellAddr::new(MAX_COLS - 1, MAX_ROWS - 1);
    app.book.set_cell(0, app.cursor, "x");
    let lines = screen(&mut app, 45, 14);
    assert!(lines[2].contains("XFD"), "{}", lines[2]);
    let row = lines.iter().find(|l| l.starts_with("1048576 ")).unwrap();
    // The value is under its column's letters.
    let letters = lines[2].find("XFD").unwrap();
    let x = row.find('x').unwrap();
    assert!((x..x + 10).contains(&letters), "{lines:#?}");
    // Rows up to 9999 keep the narrow header.
    app.cursor = CellAddr::new(0, 0);
    let lines = screen(&mut app, 45, 14);
    assert!(lines[3].starts_with("   1 "), "{}", lines[3]);
  }

  #[test]
  fn frozen_rows_and_columns_stay_in_place() {
    let mut app = App::new(crate::config::Settings::default());
    for r in 0..40 {
      for c in 0..12 {
        let text = format!("{}{}", col_to_letters(c), r + 1);
        app.book.set_cell(0, CellAddr::new(c, r), &text);
      }
    }
    app.book.sheets[0].freeze = CellAddr::new(1, 1);
    app.cursor = CellAddr::new(10, 30);
    let lines = screen(&mut app, 45, 14);
    let table: Vec<&String> = lines.iter().skip(2).take(10).collect();
    // Header: frozen A, then the columns scrolled to the cursor.
    assert!(
      table[0].starts_with("         A         I         J         K"),
      "{lines:#?}"
    );
    assert!(
      table[1].starts_with("   1 A1        I1        J1        K1"),
      "{lines:#?}"
    );
    assert!(table[2].starts_with("  24 A24       I24"), "{lines:#?}");
    assert!(
      table[9].starts_with("  31 A31       I31       J31       K31"),
      "{lines:#?}"
    );
    // Cursor back in the frozen corner: the scrolling part stays where it is.
    app.cursor = CellAddr::new(0, 0);
    let lines = screen(&mut app, 45, 14);
    assert!(lines[3].starts_with("   1 A1        I1"), "{lines:#?}");
    // Moving down from the frozen row continues with the first scrolling row.
    app.cursor = CellAddr::new(1, 1);
    let lines = screen(&mut app, 45, 14);
    assert!(lines[4].starts_with("   2 A2        B2"), "{lines:#?}");
  }

  #[test]
  fn text_spills_into_empty_neighbours() {
    let long = "a long text here";
    let r = row(&[
      cell(long, 5, false, Some(Align::General)),
      cell("", 5, true, None),
      cell("", 5, true, None),
    ]);
    assert_eq!(r, "a long text he ");
    let r = row(&[
      cell(long, 5, false, Some(Align::General)),
      cell("", 5, true, None),
      cell("x", 5, false, None),
    ]);
    assert_eq!(r, "a long te x    ", "stops at a filled cell");
    let r = row(&[
      cell("", 5, true, None),
      cell("abcdefgh", 5, false, Some(Align::Right)),
    ]);
    assert_eq!(r, " abcdefgh ", "right aligned spills left");
    let r = row(&[
      cell("abcdefgh", 5, false, Some(Align::General)),
      cell("y", 5, false, None),
    ]);
    assert_eq!(r, "abcd y    ", "no room: truncated in its own cell");
  }
}
