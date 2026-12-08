mod address;
mod app;
mod file;
mod formula;
mod history;
mod ui;
mod value;
mod workbook;

use ratatui::crossterm::event::{self, Event, KeyEventKind};

use std::path::Path;

use app::App;

fn main() -> anyhow::Result<()> {
  // Load before touching the terminal, so errors print normally.
  let app = match std::env::args_os().nth(1) {
    Some(path) => App::open(Path::new(&path))?,
    None => App::new(),
  };
  let mut terminal = ratatui::init();
  let result = run(&mut terminal, app);
  ratatui::restore();
  result
}

fn run(terminal: &mut ratatui::DefaultTerminal, mut app: App) -> anyhow::Result<()> {
  while !app.quit {
    terminal.draw(|f| ui::draw(f, &mut app))?;
    if let Event::Key(key) = event::read()?
      && key.kind == KeyEventKind::Press
    {
      app.handle_key(key);
    }
  }
  Ok(())
}
