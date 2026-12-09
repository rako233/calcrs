mod address;
mod app;
mod config;
mod dialog;
mod file;
mod format;
mod formula;
mod history;
mod keymap;
mod menu;
mod theme;
mod ui;
mod value;
mod workbook;

use std::path::Path;

use ratatui::crossterm::event::{self, Event, KeyEventKind};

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
  let result = run(&mut terminal, app);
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
    if let Event::Key(key) = event::read()?
      && key.kind == KeyEventKind::Press
    {
      app.handle_key(Chord::from_event(key));
    }
  }
  Ok(())
}
