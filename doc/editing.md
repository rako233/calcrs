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

## Context menu

A right click on a cell opens a menu with the common commands. Clicked inside the
selection, they work on the whole selection; clicked elsewhere, the cursor moves to that
cell first. Without the mouse: `Shift+F10` or `<leader> .` opens it at the
cursor.

Cut, Copy, Paste, Paste format only, Format painter · Bold, Italic, Underline, Wrap text, Merge and
center, Unmerge cells · Border outline,
Borders all, Border bottom, No borders · Format…, Clear formatting, Add conditional rule… ·
Insert rows, Insert columns, Delete rows, Delete columns · Edit note…

Click an item, or use `Up`/`Down` and `Enter`, or its underlined letter; `Esc` or a click
elsewhere closes it. *Format…* opens the Format dialog, where *Apply to* chooses cells, a
range or the sheet. While the mouse is on, the terminal's own right-click menu needs
`Shift` (e.g. `Shift`+right click).

## Editing a cell

- Just **type**: the content is replaced by what you type. Only `:` opens the
  [command line](commands.md) instead; for a text that starts with it, press `Enter` first.
- `Enter` or `F2`: edit the existing content.
- In the edit line: arrows, `Home`/`End`, `Ctrl+Left/Right` (word jump), `Backspace`,
  `Delete`. `Enter` confirms and moves down, `Tab` confirms and moves right, `Esc` cancels.
- A **click on another cell** while editing confirms the entry and moves there — except
  while writing a formula where a reference can go (see below).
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

### Clicking cells into a formula

While you write a formula, a click on a cell puts its reference into the formula, where
the text cursor is — if a reference can go there: right after `=`, `(`, `,`, an operator
(`+ - * / ^ & < >`) or `:`.

- **Drag** over cells to put in a range: `=SUM(` then drag from B2 to B9 gives `=SUM(B2:B9`.
- **Click again** (before typing anything) to replace the reference, e.g. after a wrong
  click.
- The pointed cells are highlighted. Type on (`)`, `+`, ...) to continue the formula.
- A merged cell is put in as its whole area (`D4:E5`).
- **Other sheets:** click a sheet tab to show that sheet while you keep writing; clicked
  cells there are put in with the sheet's name (`Data!B2`, `'My Data'!B2:B9`). The edit
  line keeps showing the edited cell (`Sheet1!A1`). Click your own tab to point at its
  cells again. `Enter`, `Tab` or `Esc` go back to the edited cell's sheet, and the formula
  is stored there. (When you are typing plain text, a tab click confirms it and switches
  sheets.)
- Where no reference can go (e.g. right after `)`), the click confirms the formula and
  moves to the clicked cell.

### Autocomplete

While you type text, the edit line suggests the rest of a matching text from the same
column (dimmed after what you typed): `Ap` in a column with
`Apricot` shows `Ap`*`ricot`*. `Enter` or `Tab` take the suggestion (in the spelling of the
existing entry), `Backspace` drops it, typing on narrows it.

- The values come from the filled cells right above and below the cursor, up to the first
  empty cell (the list the cell belongs to).
- A suggestion appears only when all matching values complete to the same text (`Ap` in a
  column with `Apple` and `Apricot` shows nothing until `Apr`).
- Not for formulas, numbers, or with the cursor inside the text. Switch it off with the
  setting `autocomplete` (Settings dialog).

## Copy, cut and paste

| Key | Action |
|---|---|
| `Ctrl+C` | copy the selection |
| `Ctrl+X` | cut |
| `Ctrl+V` | paste content and format at the cursor |
| `<leader> v c` | paste content only |
| `<leader> v f` | paste format only |
| `<leader> v p` | **format painter**: take the selection's formats, then apply them to the next cell or selection |

- Formulas are adjusted: `=A1*2` copied one row down becomes `=A2*2`; parts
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

### Format painter

Edit › Format painter (`<leader> v p`, also in the context menu) copies formats without
touching the clipboard or any content:

1. Select the cells whose look you want (one cell or a block) and start the format painter.
   The status line says `PAINTER`.
2. Move to the target and press `Enter` (or select a range first), or click the target
   cell / drag over the target range with the mouse.

The formats are applied once, as one undo step; the painted area is selected. A block is
applied from the target's top-left in its own size, or repeated over a larger selected
range. `Esc` cancels. The formats are those you see (cell, range and sheet levels),
stored as cell formats, like *Paste format only*.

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

### Fill handle

When several cells are selected (and the mouse is on), the selection has a small `▗` in its
bottom-right corner, the **fill handle**. Drag it:

- **down or right** — the selection grows while you drag; on release the new cells continue
  the selected ones like *Fill series* (`1, 3` → `5, 7, 9`; dates; `Item 1` → `Item 2`;
  formulas are shifted like copies);
- **up or left** — the series continues backwards (`10, 20` dragged up → `0, -10`).

The selected cells are exactly the start values: cells already filled in the dragged area
are overwritten. One undo step; the whole area is selected afterwards. Released inside the
selection, nothing happens.

## Find

- `Ctrl+F` asks for a text and jumps to the first cell containing it (in the content or the
  shown value, not case-sensitive), searching row by row from the cursor and then **through
  the following sheets** of the workbook, wrapping around to the first.
- `F3` / `Shift+F3` find the next / previous match, switching sheets as needed. The status
  line shows `"text": 2 of 5 (Sheet2)` (the sheet name only when there are several).
- Spilled values of array formulas are found too.

## Find and replace

`<leader> /` (Edit › Replace…) opens a dialog:

| Field | Meaning |
|---|---|
| Find | the text to look for in cell contents (formula sources too) |
| Replace with | its replacement (may be empty) |
| Match case | off: `abc` also finds `ABC` |
| Whole cell | on: only cells whose whole content is the text |
| Look in | the sheet, the selection, or all sheets of the workbook |
| Mode | `all at once`, or `one by one` |

`Enter` runs it. *All at once* replaces every occurrence in one undo step and reports how
many cells changed. *One by one* jumps to the next match; `Enter` again replaces it and
goes to the next one, `Esc` stops. The replaced text becomes the cell's content as it is
(a formula stays a formula).

## Notes

A note (comment) is a text attached to a cell. Cells with a note show a red `◥` in their
right corner; on the cursor cell the status line shows the note.

| Key | Action |
|---|---|
| `<leader> k e` (Edit › Edit note…) | add or edit the note of the cursor cell (a prompt; empty removes it) |
| `<leader> k d` (Edit › Delete note) | delete it |

Notes move with inserted and deleted rows and columns; copy, paste, cut and sort leave them
where they are. Both are undoable.

## Rows and columns

| Key | Action |
|---|---|
| `<leader> + r` / `<leader> + c` | insert as many rows / columns as are selected, before the selection |
| `<leader> - r` / `<leader> - c` | delete the selected rows / columns |

Formulas are adjusted everywhere; a reference to a deleted cell becomes `#REF!`. Formats,
range formats, conditional rules, notes, validation rules, the AutoFilter, hidden rows and
columns, and column widths move along.

### Hiding rows and columns

| Key | Action |
|---|---|
| `<leader> z r` (Format › Hide rows) | hide the selected rows |
| `<leader> z c` (Format › Hide columns) | hide the selected columns |
| `<leader> z u` (Format › Unhide) | show the hidden rows and columns inside the selection (select across them, e.g. rows 3 to 7 to show 4 to 6) |
| `<leader> z a` (Format › Unhide all) | show all of them |

Hidden rows and columns are left out of the table; the cursor skips them, and the row
numbers / column letters jump. Formulas still use their cells. They are stored in the file
and printed without them.

### Grouping rows and columns (outline)

Groups fold away detail rows or columns (an outline):

| Key | Action |
|---|---|
| `<leader> z g` (Data › Group rows) | group the selected rows |
| `<leader> z G` (Data › Group columns) | group the selected columns |
| `<leader> z -` (Data › Collapse group) | collapse the innermost group at the cursor (rows first, then columns); the cursor goes to the row / column after it |
| `<leader> z +` (Data › Expand group) | expand the collapsed group that ends right before the cursor's row (or column) |
| `<leader> z x` / `z X` (Data › Ungroup rows / columns) | remove the innermost group at the cursor |

- Groups may be nested (up to 7 levels) or apart, but not partly overlapping.
- Grouped rows have a `│` in front of their number; the row (column) after a collapsed
  group shows a `+` in its header: **click it to expand** the group.
- Collapsed rows and columns are hidden like hidden rows; formulas still use them,
  `SUBTOTAL(109, ...)` leaves them out. Expanding an outer group keeps inner collapsed
  groups collapsed.
- Groups move with inserted and deleted rows/columns, are undoable (one step each) and
  stored in the file.

Column widths: see [Formatting](formatting.md#column-widths).

## Sheets

A workbook has one or more sheets, shown as tabs below the table.

| Key | Action |
|---|---|
| `Shift+F11` or `<leader> s n` | new sheet |
| `Ctrl+PageDown` / `Ctrl+PageUp` (`<leader> s l` / `s h`) | next / previous sheet |
| click on a tab | that sheet |
| `<leader> s r` | rename (formulas using the old name are updated) |
| `<leader> s d` | delete (no question asked; undo brings it back) |
| `Ctrl+Shift+PageUp/PageDown` (`<leader> s H` / `s L`) | move the sheet left / right |

Each sheet remembers its own cursor position. When the tabs do not fit on the line, they
scroll so that the active one is shown; `‹` / `›` at the ends mark hidden tabs (a click on
them goes to the previous / next sheet).

## Frozen panes

Keep header rows or columns on screen while scrolling:

| Key | Action |
|---|---|
| `<leader> s t` | freeze the top row |
| `<leader> s c` | freeze the first column |
| `<leader> s f` | freeze everything above and left of the cursor; again to unfreeze |

## Split panes

Sheet › Split/unsplit panes (`<leader> s s`) divides the window into two or four panes
that scroll on their own, to compare distant parts of a sheet.

- The split goes above and left of the cursor cell. With the cursor in the first shown row
  the window is split left/right only, in the first shown column top/bottom only; at the
  top-left cell it is split in the middle both ways. The same command removes the split.
- Each pane shows its own column letters and row numbers. Panes side by side scroll their
  rows together, panes above each other their columns.
- One pane is active (marked `▪` in its corner); the cursor moves and scrolls in it. `F6` /
  `Shift+F6` (Sheet › Next pane / Previous pane) switch panes, a click into a pane activates
  it. Each pane remembers its own cursor.
- Splitting and freezing exclude each other: unfreeze before splitting, unsplit before
  freezing.
- The split belongs to the sheet's view: every sheet has its own; it is not saved in the
  file and not undone.

## Undo and redo

`Ctrl+Z` undoes, `Ctrl+Y` redoes. Every command is one step (a paste of 100 cells is undone
at once), and the cursor returns to where the change happened. 1000 steps are kept (see
[Settings](settings.md)). Undoing back to the saved state removes the `[+]` marker.
