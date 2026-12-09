# Formatting

## Quick commands

| Key | Action |
|---|---|
| `Ctrl+B` or `<leader> b` | bold on/off |
| `<leader> i` | italic on/off |
| `Ctrl+U` or `<leader> u` | underline on/off |
| `<leader> x` | clear the formatting of the selected cells |
| `<leader> f` | the Format dialog |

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

A number that does not fit its column shows `###`, a date out of range `#####`.

Typing a date, time, percentage or amount with currency symbol gives the cell the matching
format automatically.

## Column widths

| Key | Action |
|---|---|
| `<leader> c l` | wider (by one character) |
| `<leader> c h` | narrower |
| `<leader> c f` | fit to the widest value |

They work on all columns of the selection. Text wider than its column flows into the empty
cells next to it (right-aligned text to the left, centered text to both sides); numbers are
never cut and show `###` instead.
