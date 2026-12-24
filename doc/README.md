# calcrs – user documentation

`calcrs` is a spreadsheet for the Linux terminal: formulas, formatting, conditional
formatting, charts, pivot tables, several sheets per workbook, AutoFilter, data validation,
notes, undo/redo, themes and configurable keys. Files are plain YAML (`.sheet.yaml`), so
they are readable and work well with git, and sheets can be printed to PDF.

## Contents

1. [Getting started](getting-started.md): installing, starting, the screen, modes
2. [Working with cells](editing.md): moving, selecting, editing, copy and paste, fill,
   find and replace, autocomplete, notes, rows and columns (hiding, grouping), sheets,
   frozen panes, undo
3. [Formulas](formulas.md): references, named ranges, operators, dynamic arrays and
   spilling, LET and LAMBDA, tables, links to other workbooks, iterative calculation,
   errors, dates and times, formula help
4. [Function reference](functions.md): every function with its signature,
   description, arguments and examples
5. [Formatting](formatting.md): text attributes, colors, number formats, merged cells,
   wrapped text, borders, column widths,
   the Format dialog, range formats
6. [Conditional formatting](conditional-formatting.md): rules, banding, top N, color
   scales, data bars, icon sets
7. [Charts](charts.md): line, column, bar and scatter charts over the sheet (Kitty graphics)
8. [Data and files](data-and-files.md): sorting, removing duplicates, text to columns,
   AutoFilter, pivot tables, tables, goal seek, solver, data validation, saving and
   opening, printing to PDF, import/export, the file format
9. [Settings and themes](settings.md): the Settings dialog, `config.yaml`, themes, own key
   bindings
10. [Key reference](keys.md): all default keys and menus
11. [Command reference](commands.md): every command of the command line with its arguments and
    an example

Example workbooks are in [`examples/`](../examples/README.md): every chart type in
`examples/charts.sheet.yaml`, and every function with examples (one sheet per function,
one file per theme) in `examples/functions-*.sheet.yaml`.

## Quick start

```sh
cargo install --path . --locked   # from the source folder; installs `calcrs` into ~/.cargo/bin
calcrs budget.sheet.yaml      # open (or create) a workbook
```

- Arrow keys move, typing writes into the cell, `Enter` confirms.
- `=` starts a formula: `=SUM(B2:B10)`.
- `F10` or `Alt+F` opens the menu; `Ctrl+Space` is the *leader key* for all other
  commands: press it and the status line shows what can follow.
- `Ctrl+S` saves, `Ctrl+Z` undoes, `Ctrl+Q` quits.
