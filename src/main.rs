mod address;
mod app;
mod formula;
mod ui;
mod value;
mod workbook;

use ratatui::crossterm::event::{self, Event, KeyEventKind};

use app::App;

fn main() -> anyhow::Result<()> {
  let mut terminal = ratatui::init();
  let result = run(&mut terminal);
  ratatui::restore();
  result
}

fn run(terminal: &mut ratatui::DefaultTerminal) -> anyhow::Result<()> {
  let mut app = App::new();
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
