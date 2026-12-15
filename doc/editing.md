# Working with cells

## Moving

| Key | Moves |
|---|---|
| arrows, `Tab` / `Shift+Tab` | one cell |
| `PageUp` / `PageDown` | one screen |
| `Home` | to column A of the row |
| `Ctrl+Home` | to A1 |
| `Ctrl+G` | **Go to**: type `B7`, a range `A1:C5` (gets selected), or a cell on another sheet `Data!B2`, `'My Sheet'!A1:B3` |
| click | the clicked cell |
| mouse wheel | three rows |

## Selecting

`Shift+arrows` start or extend a selection (the rectangle between where you started and the
cursor). Any plain move or `Esc` ends it. Commands like delete, bold, fill, copy and sort
work on the selection; the address box shows its range. With the mouse, drag over the cells.

While the mouse is on (setting `mouse`, default on), the terminal's own text selection and
middle-click paste work with `Shift` held down.

## Editing a cell

- Just **type**: the content is replaced by what you type (like common spreadsheets).
- `Enter` or `F2`: edit the existing content.
- In the edit line: arrows, `Home`/`End`, `Ctrl+Left/Right` (word jump), `Backspace`,
  `Delete`. `Enter` confirms and moves down, `Tab` confirms and moves right, `Esc` cancels.
- `Delete` in navigate mode clears the contents of the selection (formats stay).

What you type becomes:

| Input | Result |
|---|---|
| `42`, `-1.5`, `1,234.5` | a number (with your configured separators) |
| `TRUE`, `false` | a boolean |
| `=A1*2` | a formula (see [Formulas](formulas.md)) |
| `2026-12-09`, `09.12.2026` (in your date format), `2026-12-09 14:30`, `14:30` | a date / date and time / time; the cell gets a date or time format |
| `12.5%` | the number 0.125 shown as percentage |
| `$1,234.50` (your currency symbol) | the number 1234.5 shown as currency |
| `'00123` | text: a leading `'` forces text |
| anything else | text |

A date or amount that does not fit widens its column automatically.

## Copy, cut and paste

| Key | Action |
|---|---|
| `Ctrl+C` | copy the selection |
| `Ctrl+X` | cut |
| `Ctrl+V` | paste content and format at the cursor |
| `<leader> v c` | paste content only |
| `<leader> v f` | paste format only |

- Formulas are adjusted like in common spreadsheets: `=A1*2` copied one row down becomes `=A2*2`; parts
  with `$` stay (`=$A$1`).
- A single copied cell pasted into a selection fills the whole selection.
- **Cut and paste moves** the cells: formulas anywhere in the workbook that point to them
  follow, even to another sheet. Formats, range formats and conditional rules go along.
- Copy and cut also put the cells (as tab-separated text) on the system clipboard, so you can
  paste them into other programs. This uses the OSC 52 terminal feature; in tmux it needs
  `set -g set-clipboard on`. Can be switched off in the settings.
- Pasting text from outside (`Ctrl+Shift+V`, or `Shift`+middle click while the mouse is on) fills cells
  from the cursor on: tabs separate columns, lines separate rows. Each field is read like
  typed input.

## Fill

| Key | Action |
|---|---|
| `Ctrl+D` | **Fill down**: the first row of the selection is copied into the rest (one selected row: copy from the row above) |
| `Ctrl+R` | **Fill right**: the same with columns |
| `<leader> n d` | **Fill down by series** |
| `<leader> n r` | **Fill right by series** |

Fill by series continues the values at the start of each column (row) of the selection:

| Start values | Continues with |
|---|---|
| `1` | 2, 3, 4, ... |
| `1`, `3` | 5, 7, ... (the trend of the start values) |
| `2026-01-15` | the following days |
| `2026-01-31`, `2026-02-28` | month ends: 2026-03-31, 2026-04-30, ... |
| `2026-01-15`, `2026-04-15` | every three months |
| `08:00` | 09:00, 10:00 (hours); `08:00`, `08:30` gives half hours |
| `10%` | 11%, 12%, ... |
| `Mon` / `Monday` / `Jan` / `January` | the following days / months, in the same capitalization |
| `Item 1`, `Q01` | Item 2, Item 3 / Q02, Q03 |
| anything else, formulas | repeated (formulas adjusted like copies) |

Select the start values *and* the empty cells to fill, then use the command.

## Find

- `Ctrl+F` asks for a text and jumps to the first cell containing it (in the content or the
  shown value, not case-sensitive), searching row by row from the cursor.
- `F3` / `Shift+F3` find the next / previous match. The status line shows `"text": 2 of 5`.

## Rows and columns

| Key | Action |
|---|---|
| `<leader> + r` / `<leader> + c` | insert as many rows / columns as are selected, before the selection |
| `<leader> - r` / `<leader> - c` | delete the selected rows / columns |

Formulas are adjusted everywhere; a reference to a deleted cell becomes `#REF!`. Formats,
range formats, conditional rules and column widths move along.

Column widths: see [Formatting](formatting.md#column-widths).

## Sheets

A workbook has one or more sheets, shown as tabs below the table.

| Key | Action |
|---|---|
| `Shift+F11` or `<leader> s n` | new sheet |
| `Ctrl+PageDown` / `Ctrl+PageUp` (`<leader> s l` / `s h`) | next / previous sheet |
| `<leader> s r` | rename (formulas using the old name are updated) |
| `<leader> s d` | delete (no question asked; undo brings it back) |
| `Ctrl+Shift+PageUp/PageDown` (`<leader> s H` / `s L`) | move the sheet left / right |

Each sheet remembers its own cursor position.

## Frozen panes

Keep header rows or columns on screen while scrolling:

| Key | Action |
|---|---|
| `<leader> s t` | freeze the top row |
| `<leader> s c` | freeze the first column |
| `<leader> s f` | freeze everything above and left of the cursor; again to unfreeze |

## Undo and redo

`Ctrl+Z` undoes, `Ctrl+Y` redoes. Every command is one step (a paste of 100 cells is undone
at once), and the cursor returns to where the change happened. 1000 steps are kept (see
[Settings](settings.md)). Undoing back to the saved state removes the `[+]` marker.
