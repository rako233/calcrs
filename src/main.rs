mod address;
mod app;
mod clipboard;
mod conditional;
mod config;
mod date;
mod dialog;
mod file;
mod format;
mod formula;
mod history;
mod keymap;
mod menu;
mod series;
mod theme;
mod ui;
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

fn main() -> anyhow::Result<()> {
  // Load before touching the terminal, so errors print normally.
  let mut app = App::new(Settings::load());
  if let Some(path) = std::env::args_os().nth(1) {
    app.open(Path::new(&path))?;
  }
  let mut terminal = ratatui::init();
  // Terminal paste (Ctrl+Shift+V, middle click) arrives as one event instead of keys.
  let _ = execute!(std::io::stdout(), EnableBracketedPaste);
  let result = run(&mut terminal, app);
  let _ = execute!(std::io::stdout(), DisableBracketedPaste);
  ratatui::restore();
  result
}

fn run(terminal: &mut ratatui::DefaultTerminal, mut app: App) -> anyhow::Result<()> {
  while !app.quit {
    terminal.draw(|f| ui::draw(f, &mut app))?;
    // While a key sequence is unfinished, wait only until it times out.
    if let Some(timeout) = app.timeout()
      && !event::poll(timeout)?
    {
      app.on_timeout();
      continue;
    }
    match event::read()? {
      Event::Key(key) if key.kind == KeyEventKind::Press => app.handle_key(Chord::from_event(key)),
      Event::Paste(text) => app.paste_text(&text),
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
