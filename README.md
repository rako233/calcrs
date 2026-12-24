# calcrs

A spreadsheet for the Linux terminal, written in Rust. Its layout is the familiar
spreadsheet one: a menu line, an edit line and the table. It stores workbooks as plain YAML text files.

```
 File  Edit  Sheet  Format  Data
 B4      │ =SUM(B1:B3)
         A         B         C
    1 Rent          1,200.00
    2 Food            450.00
    3 Travel          320.00
    4 Total         1,970.00
 Budget  Notes
 NAVIGATE │ budget.sheet.yaml [+] │ F10 menu  Ctrl+S save  Ctrl+O open
```

## Features

- **Formulas:** references (`A1`, `$A$1`, `Sheet2!B3`, ranges), operators, and more than 50
  functions, including `SUMIF`, `VLOOKUP`, `XLOOKUP`, `INDEX`/`MATCH`, `IF` and date
  functions. Only the cells that depend on a change are recalculated, and circular
  references are detected.
- **Formula help:** function names are completed with Tab, and the status line shows the
  arguments of the function being typed.
- **Workbooks:** several sheets, frozen panes, inserting and deleting rows and columns.
  References are adjusted automatically.
- **Editing:**
  - copy and paste; cut and paste moves cells, and the references to them follow;
  - copied cells also go to the system clipboard;
  - fill down and right, and fill series (numbers, dates, months, weekdays, `Item 1`, ...);
  - find, go to, sort with up to three keys, undo and redo.
- **Formatting:**
  - bold, italic, underline, strikethrough, colours and alignment;
  - number formats: decimals, thousands separator, percent, currency, scientific, date, time;
  - formats on three levels: cell, range and sheet.
- **Conditional formatting:**
  - rules on values, text and formulas;
  - odd/even rows and columns;
  - top/bottom N, above/below average, duplicate values;
  - colour scales, data bars and icon sets.
- **Charts:** line, column, bar, area, scatter, bubble, histogram, box plot, waterfall,
  pie, doughnut, radar and combo charts (also stacked, with a second value axis, log
  scales, data labels, trendlines, moving averages, error bars, step lines, gridlines, axis
  titles, legend positions, series colors, data from other sheets) in the style of
  matplotlib, with the cells' number formats. They float over the sheet, can be dragged and
  resized with the mouse or the keyboard, copied, duplicated and exported as PNG, and
  follow the data. They need a terminal with the Kitty graphics protocol (kitty, Ghostty)
  or Sixel/iTerm2, and also work inside tmux.
- **Mouse:** click cells, drag to select, scroll with the wheel.
- **Dates:** dates are serial numbers (days since 1899-12-30), so you can calculate with
  them. You can type dates in your own date format.
- **Files:** `.sheet.yaml` files are human-readable and work well with `diff` and git.
  Saving is atomic. Ranges and sheets can be imported and exported as CSV, YAML or JSON
  (values or formulas; YAML/JSON as rows or as records with the first row as keys).
- **Settings:** a Settings dialog, themes (`dark`, `light`, `tokyo-night` or your own), 24-bit
  colour with a fallback to 256 colours, and number separators, currency and date format.
- **Keys:** all key bindings can be changed, including key sequences. Most commands are under
  a leader key (`Ctrl+Space`), so they don't clash with the terminal, tmux or the window
  manager. A command line (`:`) runs any action by name.
- **Help:** `F1` or `:help word` searches the whole manual inside the app; misspelled words are
  found too.

## Installation

You need a Rust toolchain that supports edition 2024 (Rust 1.85 or newer).

```sh
git clone https://github.com/rako233/calcrs.git
cd calcrs
cargo install --path . --locked
```

This installs the `calcrs` binary into `~/.cargo/bin`, which must be in your `PATH`.
`--locked` builds with exactly the dependency versions in `Cargo.lock` (the ones calcrs is
tested with).

## Usage

```sh
calcrs                     # empty workbook
calcrs budget.sheet.yaml   # open a file; it is created on the first save if it does not exist
```

| Key | Action |
|---|---|
| arrows, `Tab` | move |
| type, `Enter`, `F2` | edit a cell (`=` starts a formula) |
| `F10`, `Alt+F/E/S/O/D` | menus |
| `Ctrl+Space` | leader key: the status line shows what can follow |
| `Ctrl+S` / `Ctrl+O` | save / open |
| `Ctrl+Z` / `Ctrl+Y` | undo / redo |
| `Ctrl+Space o` | settings |
| `Ctrl+Q` | quit |

Each menu item shows its key on the right.

## Documentation

The user documentation is in [`doc/`](doc/README.md), also as one PDF,
[`calcrs-manual.pdf`](doc/calcrs-manual.pdf) (made from the Markdown files):

- [Getting started](doc/getting-started.md)
- [Working with cells](doc/editing.md)
- [Formulas](doc/formulas.md) and the [function reference](doc/functions.md)
- [Formatting](doc/formatting.md) and [conditional formatting](doc/conditional-formatting.md)
- [Charts](doc/charts.md)
- [Data and files](doc/data-and-files.md)
- [Settings and themes](doc/settings.md)
- [Key reference](doc/keys.md) and [command reference](doc/commands.md)

## Configuration

Settings are in `~/.config/calcrs/config.yaml` (or `$XDG_CONFIG_HOME/calcrs/`). The file is
created with comments on the first start. Themes are in `~/.config/calcrs/themes/`. The
easiest way to change settings is the Settings dialog (`Ctrl+Space o`). Key bindings are
edited in `config.yaml`; see [Settings and themes](doc/settings.md).

`CALCRS_CONFIG_DIR=/some/dir` uses another config folder. Debug builds (`cargo run`) use
`dev-config/` in the source folder, so development never touches your real configuration.

## Development

```sh
cargo run -- file.sheet.yaml   # debug build, config in dev-config/
cargo fmt
cargo clippy --all-targets
cargo test
```

Run the format, clippy and test commands before each commit. The design decisions and the
module overview are in [`CLAUDE.md`](CLAUDE.md), which is the specification of the project.

Crates: `ratatui` (with its crossterm backend), `serde` and `serde_norway` (YAML), `chrono`,
`anyhow` and `dirs`.

## License

calcrs is released under the [MIT License](LICENSE). The bundled chart font
(`assets/fonts/DejaVuSans.ttf`) has its own license, next to the font file.
