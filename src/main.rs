mod address;
mod app;
mod chart;
mod clipboard;
mod conditional;
mod config;
mod date;
mod dialog;
mod file;
mod filter;
mod format;
mod formula;
mod graphics;
mod history;
mod keymap;
mod manual;
mod menu;
mod numfmt;
mod pdf;
mod pivot;
mod series;
mod solver;
mod table;
mod theme;
mod transfer;
mod ui;
mod validation;
mod value;
mod workbook;

use std::io::Write;
use std::path::Path;

use ratatui::crossterm::event::{
  self, DisableBracketedPaste, EnableBracketedPaste, Event, KeyEventKind,
};
use ratatui::crossterm::execute;

use app::App;
use config::Settings;
use keymap::Chord;

/// Formulas are parsed and evaluated recursively. The limits of the parser and of LAMBDA calls
/// (`parser::MAX_NODES`, `eval::MAX_DEPTH`) are made for this stack (reserved, not used memory).
const STACK: usize = 512 << 20;

fn main() -> anyhow::Result<()> {
  let app = std::thread::Builder::new()
    .stack_size(STACK)
    .spawn(run_app)?;
  match app.join() {
    Ok(result) => result,
    // The panic message is already printed.
    Err(panic) => std::panic::resume_unwind(panic),
  }
}

fn run_app() -> anyhow::Result<()> {
  // Load before touching the terminal, so errors print normally.
  let mut app = App::new(Settings::load());
  if let Some(path) = std::env::args_os().nth(1) {
    app.open(Path::new(&path))?;
  }
  // Autosaved changes left by a crash: say so.
  app.check_recovery();
  let mut terminal = ratatui::init();
  // Terminal paste (Ctrl+Shift+V, middle click) arrives as one event instead of keys.
  let _ = execute!(std::io::stdout(), EnableBracketedPaste);
  // Ask the terminal for Kitty graphics (charts) before any input is read.
  app.graphics = graphics::Graphics::detect();
  if app.mouse {
    let _ = write_out(&app::mouse_sequence(true));
  }
  let result = run(&mut terminal, &mut app);
  // Remove this process's chart images from the terminal.
  app.graphics.clear();
  let _ = write_out(&app.graphics.take_output());
  let _ = write_out(&app::mouse_sequence(false));
  let _ = execute!(std::io::stdout(), DisableBracketedPaste);
  ratatui::restore();
  result
}

fn write_out(s: &str) -> std::io::Result<()> {
  if s.is_empty() {
    return Ok(());
  }
  let mut out = std::io::stdout();
  out.write_all(s.as_bytes())?;
  out.flush()
}

fn run(terminal: &mut ratatui::DefaultTerminal, app: &mut App) -> anyhow::Result<()> {
  while !app.quit {
    // Chart images go to the terminal before the frame that shows their placeholders.
    app.graphics.begin_frame();
    app.prepare_charts();
    app.graphics.end_frame();
    write_out(&app.graphics.take_output())?;
    terminal.draw(|f| ui::draw(f, app))?;
    // Sixel/iTerm2 images stay on the screen until painted over: when charts moved, clear
    // the screen and draw again.
    if app.graphics.placements_changed() {
      terminal.clear()?;
      terminal.draw(|f| ui::draw(f, app))?;
      app.graphics.placements_changed();
    }
    // Autosave when due; wait at most until the next autosave or key sequence timeout.
    app.tick();
    if let Some(timeout) = app.timeout()
      && !event::poll(timeout)?
    {
      if app.sequence_timed_out() {
        app.on_timeout();
      }
      continue;
    }
    match event::read()? {
      Event::Key(key) if key.kind == KeyEventKind::Press => app.handle_key(Chord::from_event(key)),
      Event::Paste(text) => app.paste_text(&text),
      Event::Mouse(m) => app.handle_mouse(m.kind, m.column, m.row),
      _ => {}
    }
    // Escape sequences for the terminal (system clipboard).
    if !app.outbox.is_empty() {
      let mut out = std::io::stdout();
      for seq in app.outbox.drain(..) {
        out.write_all(seq.as_bytes())?;
      }
      out.flush()?;
    }
  }
  Ok(())
}
