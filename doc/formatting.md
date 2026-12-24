# Formatting

## Quick commands

| Key | Action |
|---|---|
| `Ctrl+B` or `<leader> b` | bold on/off |
| `<leader> i` | italic on/off |
| `Ctrl+U` or `<leader> u` | underline on/off |
| `<leader> x` | clear the formatting of the selected cells |
| `<leader> f` | the Format dialog |
| `<leader> t o` / `t a` | border around the selection / around every cell |
| `<leader> t b` / `t t` / `t l` / `t r` | border on the bottom / top / left / right edge of the selection |
| `<leader> t n` | remove the borders of the selected cells |

They work on every selected cell. A toggle looks at the cursor cell: if it is bold, all
selected cells become not bold, and the other way round.

## The Format dialog

`<leader> f` (Format › Format…) edits everything at once:

| Field | Choices |
|---|---|
| Apply to | *Cells* (each selected cell), *Range* (a range format for the selection, see below), *Sheet* (the whole sheet) |
| Text color, Background | inherit, default, 16 colors; *custom* `#rrggbb` on 24 bit terminals |
| Bold, Italic, Underline, Strikethrough | inherit, on, off |
| Alignment | inherit, general (text left, numbers right), left, center, right |
| Number | inherit, general, percent, currency, scientific, date, time, datetime |
| Decimals | inherit, 0 … 15 |
| Thousands | inherit, on, off (digit grouping) |
| Format code | a number format code (see below); typed characters go into it |
| Border | inherit, none, all, bottom, top, left, right, top+bottom, left+right |
| Wrap text | inherit, on, off |

Keys: `Tab`/`Down` and `Shift+Tab`/`Up` move between fields, `Left`/`Right`/`Space` change
the value, the underlined letter jumps to a field, `Delete` sets a field back to *inherit*,
hex digits type a custom color, `Enter` applies, `Esc` cancels. A preview shows the result.

The 16 colors are drawn with your terminal's (or the theme's) palette, so they fit the color
scheme. Custom colors are shown with the nearest color on terminals without 24 bit color.

## Levels: cell, range, sheet

A format can be set on three levels. Every attribute is decided separately, the first level
that sets it wins:

```
conditional rule  →  cell  →  range  →  sheet  →  theme
```

Example: the sheet sets blue text, a range sets bold, a cell inside the range sets
`bold: off` and 2 decimals. The cell is blue, not bold, with 2 decimals.

*Inherit* means "not set on this level", so a value from a lower level shows through.

### Range formats

With *Apply to: Range* the format belongs to the rectangle, not to the cells: it stays when
cells are cleared or replaced, grows when rows are inserted inside it, and shrinks when rows
are deleted. Use it for table headers, input areas and similar.

`<leader> r` (Format › Ranges…) lists the range formats of the sheet with a preview:
`Enter` edits one, `Delete` removes it, `Shift+Up/Down` changes the priority (where ranges
overlap, the lower one in the list wins).

## Number formats

Numbers keep their full value; formats only change the display (`decimals: 2` shows 2.68
for 2.675, calculations use 2.675).

| Format | Example | Notes |
|---|---|---|
| general | `1234.5` | up to 10 decimals, very large or small numbers as `1e20` |
| decimals / thousands | `1,234.50` | separators from the settings |
| percent | `12.5%` | value × 100 |
| currency | `$1,234.50`, `-1.234,50 kr` | symbol and position from the settings; 2 decimals and grouping unless set |
| scientific | `1.23E+04` | 2 decimals unless set |
| date | `2026-12-09` or `09.12.2026` | date format from the settings |
| time | `14:30:00` | |
| datetime | `2026-12-09 14:30` | |

A number in General format (or a percentage without set decimals) that does not fit its column is shown with fewer decimals, rounded (`32775.8693612916` becomes `32775.87` or `32776`), then in scientific notation; only when even that does not fit, and for formats with fixed decimals (currency, `decimals`, format codes), the cell shows `###`. A date out of range shows `#####`.

Typing a date, time, percentage or amount with currency symbol gives the cell the matching
format automatically.

### Format codes

For anything the kinds above cannot show, the Format dialog's *Format code* takes a number
format code. It replaces Number, Decimals and Thousands.

| Code | 1234.5 | −3 | 0 |
|---|---|---|---|
| `0.00` | 1234.50 | -3.00 | 0.00 |
| `#,##0` | 1,235 | -3 | 0 |
| `0.0 "kg"` | 1234.5 kg | -3.0 kg | 0.0 kg |
| `#,##0.00;[Red](#,##0.00);"–"` | 1,234.50 | (3.00) in red | – |
| `0%` | 123450% | -300% | 0% |
| `0.00E+00` | 1.23E+03 | -3.00E+00 | 0.00E+00 |
| `#,##0,"k"` | 1k | 0k | 0k |
| `000-000` | 001-235 | -000-003 | 000-000 |

- Placeholders: `0` a digit (padded with 0), `#` a digit if needed, `?` a digit or a space;
  `.` the decimal point and `,` grouping (shown with the separators from the settings); a
  `,` after the last digit divides by 1000; `%` multiplies by 100; `E+00` scientific (`##0.0E+0`
  engineering).
- Text: `"in quotes"`, `\x` for one character, `_x` a space as wide as x; `*x` is ignored.
  `[$€-407]` writes `€`.
- Up to four sections `positive;negative;zero;text`: the negative section gets the number
  without sign; `@` in the text section is the text (`;;;"<"@">"`). Without a text section,
  text is shown as usual.
- Colors `[Black]`, `[Red]`, `[Green]`, `[Yellow]`, `[Blue]`, `[Magenta]`, `[Cyan]`,
  `[White]` color the value (conditional formats still win); conditions like
  `[>=1000][Green]0;[<0][Red]0;0` choose the section.
- Dates and times: `yyyy` `yy` `m` `mm` `mmm` `mmmm` `d` `dd` `ddd` `dddd` `h` `hh` `mm`
  (minutes after `h` or before `s`) `ss` `AM/PM`: `ddd, d mmm yyyy` gives `Wed, 9 Dec 2026`.
  `[h]` is shown like `h` (no elapsed hours).
- A code that is not valid (an open quote, an unknown `[...]`, more than four sections) is
  refused with a message.

## Wrapped text and row heights

| Key | Action |
|---|---|
| `<leader> c w` (Format › Wrap text) | wrap text on/off for the selected cells |
| `<leader> c t` / `c s` (Row taller / Row shorter) | the selected rows one line taller / shorter |
| `<leader> c a` (Auto row height) | the selected rows back to their automatic height |

- Wrapped text breaks into lines at spaces within its column (longer words are cut) and
  does not spill into neighbours. Only text wraps; numbers still show `###`.
- A row is as tall as its wrapped text needs (up to 20 lines). This follows every change:
  typing, column widths, formats. Other cells of a tall row show on its first line.
- A height set by hand (taller/shorter) stays until *Auto row height*; it is saved with
  the workbook, the automatic ones are not (they are recomputed).
- Wrapped text and row heights are printed too.

## Merged cells

| Key | Action |
|---|---|
| `<leader> l m` (Format › Merge cells) | merge the selection into one cell |
| `<leader> l c` (Format › Merge and center) | the same, with the text centered |
| `<leader> l u` (Format › Unmerge cells) | split merged cells in the selection again |

- Only the top-left value stays (the status line says how many others were
  removed). The merged cell shows it across the whole area, with the top-left cell's
  format; text does not spill out of it or into it.
- The cursor stands on the top-left cell: moving onto the area selects it, moving on
  leaves it on the other side; clicking any part of it selects it.
- Merged areas move and grow with inserted and deleted rows and columns, are saved with
  the workbook and print as one cell. Merging across an existing merged area is refused
  (unmerge it first), so is sorting or removing duplicates in a range with merged cells.
  Copy and paste do not carry merges.

## Borders

Borders are a format attribute like the others (cell, range, sheet level, or from a
conditional rule): each cell can have a line on its top, bottom, left and right side.

- In the terminal a right or left border is a thin line (`▕`) in the space between the
  columns, a bottom border underlines the cell and a top border underlines the row above.
  So a bottom border and underlined text look the same on screen.
- If the side lines stick out a little below the bottom line, your terminal draws underlines
  above the lower edge of the characters. calcrs cannot change that, but some terminals can.
  In Ghostty, add `adjust-underline-position = 2` to `~/.config/ghostty/config` (`2` fits
  JetBrainsMono at 12 pt; with another font or size try `1` or `3`). It moves the underlines
  in all Ghostty windows.
- In PDFs they are real thin lines.
- The quick commands add sides to what the cells already show (outline: only the outer
  edges of the selection); `<leader> t n` removes all of them.

## Column widths

| Key | Action |
|---|---|
| `<leader> c l` | wider (by one character) |
| `<leader> c h` | narrower |
| `<leader> c f` | fit to the widest value |

They work on all columns of the selection. Text wider than its column flows into the empty
cells next to it (right-aligned text to the left, centered text to both sides); numbers are
never cut: they lose decimals to fit, or show `###` (see above).
