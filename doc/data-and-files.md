# Data and files

## Sorting

| Key | Action |
|---|---|
| `<leader> d a` | sort ascending by the cursor's column |
| `<leader> d d` | sort descending |
| `<leader> d s` | the Sort dialog |

- With a selection exactly its rows are sorted. Without one, the table around the cursor
  (all filled cells connected to it) is sorted, and its first row stays on top when it looks
  like a header (text above numbers, or bold above not bold). The status line says what was
  sorted.
- Order: numbers, then text (not case-sensitive), then TRUE/FALSE, then errors; empty cells
  always last. Rows with equal values keep their order.
- Whole rows move, with formats; formulas in them are adjusted like copies.

**Sort dialog**: *Header row* yes/no (preset with the guess), then up to three sort keys,
each a column and ascending/descending. Later keys decide between rows that are equal in the
earlier ones; `none` switches a key off (`Delete` removes it). `Left`/`Right`/`Space` change,
`Tab`/arrows move, `Enter` sorts.

## Saving and opening

| Key | Action |
|---|---|
| `Ctrl+S` (`<leader> w`) | save (asks for a name the first time) |
| `F12` | save as |
| `Ctrl+O` | open |
| `Ctrl+N` | new empty workbook |
| `Ctrl+Q` | quit |

- File names: `~/` is understood, a name without extension gets `.sheet.yaml`.
- With unsaved changes, quit, open and new warn first; pressing the same key again directly
  afterwards discards the changes.
- Saving is safe: the file is written to a temporary file first and then renamed, so a
  crash never leaves a half-written file.

## Import and export

File › Export… (`<leader> e e`) and File › Import… (`<leader> e i`) exchange data with other
programs as **CSV, YAML or JSON**, for a range or a whole sheet.

### Export

| Field | Choices |
|---|---|
| Format | `csv`, `yaml`, `json` (the file name's extension follows) |
| Export | the selection (when there is one) or the whole sheet (A1 to the last filled cell) |
| Content | `values` (computed results) or `formulas` (the cells as typed: `=SUM(B2:B9)`) |
| Layout | YAML/JSON: `rows` (a list of rows, each a list of values) or `records` (the first row holds the keys, each other row becomes an object) |
| File | suggested `<workbook>-<sheet>.<ext>` next to the workbook |

Numbers stay numbers, `TRUE`/`FALSE` booleans, empty cells `null` (YAML/JSON) or empty
fields (CSV); cells shown as dates or times are written as ISO text (`2026-12-15`), errors as
text. An existing file is overwritten only after pressing `Enter` again.

```yaml
# records                    # rows
- Item: Rent                 - - Item
  Cost: 1200                   - Cost
- Item: Food                 - - Rent
  Cost: 300                    - 1200
```

### Import

| Field | Choices |
|---|---|
| File | the file to read (`~/` works) |
| Format | `auto` (by the extension: `.csv`, `.yaml`/`.yml`, `.json`), or chosen |
| Into | at the cursor, or a new sheet named after the file |
| Delimiter | CSV: `auto` (`,`, `;` or tab, whichever the first line uses), or chosen |

- YAML/JSON: a list of rows (lists), or a list of objects (the keys become a header row, in
  the order they first appear); a list of single values is one column. Nested lists or
  objects are kept as their JSON text.
- Every field is read like typed input: `2026-12-15` becomes a date, `12%` a percentage,
  `=SUM(A1:A3)` a formula, `'text` text. Numbers written with `.` (`1.5`) are always
  numbers, whatever decimal separator you use.
- The data replaces what is there (empty fields clear cells); the imported area is selected,
  and one undo removes all of it (with the new sheet).

### Command line

`:export file` and `:import file` run directly: the format comes from the extension, export
writes the selection (or the sheet) as values (YAML/JSON as rows), import goes to the
cursor. `:export! file` overwrites an existing file.

## CSV export (quick)

`<leader> e c` (File › Export CSV…) writes the **values** of the active sheet as CSV, for other
programs:

- From A1 to the last used row and column; computed values, no formulas, no formatting.
- Numbers plainly with `.` as decimal point (12.5% is written as `0.125`); cells shown as
  dates or times as `2026-12-09`, `14:30:00`, `2026-12-09 14:30`.
- Fields are separated by `,`; fields containing `,`, quotes or line breaks are quoted.
- The suggested name is `<workbook>-<sheet>.csv` next to the workbook. An existing file is
  only overwritten after a second confirmation.

## The file format

Workbooks are YAML text files, extension `.sheet.yaml`. They can be read, compared with
`diff` and kept in git. Only content is stored; results are recalculated on loading.

```yaml
format_version: 1
styles:
  bold: { bold: true }
  money: { number: currency }
sheets:
  - name: Budget
    freeze: A2
    column_widths: { A: 20 }
    ranges:
      - { range: A1:B1, style: bold }
    conditional:
      - { range: A2:B20, rule: even_rows, style: band }
      - { range: B2:B20, rule: data_bar, value: blue }
    cells:
      A1: { value: Item }
      B1: { value: Cost }
      A2: { value: Rent }
      B2: { value: '1200', style: money }
      B3: { value: =SUM(B2:B2), style: money }
  - name: Notes
    cells: {}
```

- Cells are stored as typed; formulas with their source text.
- Formats are kept as named styles (`styles:`) that cells, ranges, sheets and rules refer to.
- Files can be edited by hand. On errors (an unknown style, an invalid cell address, ...) the
  file is not opened and the message says what is wrong.
- Dates are always stored as ISO dates and numbers with `.`, so files are the same on every
  machine regardless of the configured formats.
- Charts are stored per sheet under `charts:` (see [Charts](charts.md#in-the-file)).
