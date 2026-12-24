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

## Subtotals

Data › Subtotals… (`<leader> d +`) adds subtotal rows to a list:

| Field | Meaning |
|---|---|
| At each change in | the column whose value starts a new group (preset with the cursor's column) |
| Use function | Sum, Count, Average, Max, Min, Product, Count numbers, StdDev, StdDevp, Var, Varp |
| Replace current subtotals | remove the old subtotal rows first (default on) |
| Add subtotal to | the columns that get a subtotal (preset with the columns holding numbers) |

The list is the selection or the region around the cursor; its first row is the header.
Below every run of equal values in the grouping column (sort by it first) a row is
inserted with `East Total` (`East Count`, …, in bold) and `=SUBTOTAL(9,B2:B3)` in each
chosen column; at the end a `Grand Total` row over the whole list (the nested subtotals do
not count twice). Rows are inserted, so everything below moves and formulas follow.
Outline groups are added: one over all rows, one for each group's details — collapse them
(`<leader> z -`) to see only the totals.

Data › Remove subtotals (`<leader> d -`) deletes the rows with `SUBTOTAL` formulas of the
list and its outline groups. Both are one undo step.

## Remove duplicates

Data › Remove duplicates… (`<leader> d u`) works on the selection, or on the table around
the cursor (its first row counts as a header when it looks like one). The dialog has the
header switch and a check box per column: rows whose values in the checked columns equal
an earlier row are removed (text without case), and the rows below move up within the
range; the freed rows at its bottom are cleared. `Space` toggles, `Enter` removes. The
status line says how many rows were removed; it is one undo step. Ranges with merged
cells are refused.

## Text to columns

Data › Text to columns… (`<leader> d t`) splits the cells of one column (the selection, or
the cursor's column of the table around it) into several columns:

| Field | Meaning |
|---|---|
| Delimiter | auto (the most frequent of `,` `;` tab), comma, semicolon, tab, space, or another character |
| Several as one | several delimiters in a row count as one (always for spaces) |
| Destination | top-left cell of the result (default: the column itself) |

Text in quotes may contain the delimiter (`"Oslo, Norway"`). Each piece is read like typed
input, so numbers, dates and percentages become values. A preview shows the first rows.
If cells to the right would be overwritten, the first `Enter` says how many and a second
one replaces them. One undo step.

## AutoFilter

An AutoFilter hides the rows of a table that do not match.

| Key | Action |
|---|---|
| `<leader> a a` (Data › AutoFilter on/off) | switch it on for the selection, or the table around the cursor; again switches it off |
| `<leader> a f` (Data › Filter column…) | filter the column the cursor is in |
| `<leader> a x` (Data › Clear filters) | show all rows again (the filter stays on) |

- The first row of the range is the header; its cells show `▾`, a filtered column `▼`.
- The column dialog lists the column's values (numbers first, then text, empty cells as
  `(empty)`), each with a check box: `Space` (or `Left`/`Right`) toggles, *(select all)*
  toggles all. The *Condition* line on top takes a comparison like the `COUNTIF` criteria:
  `>100`, `<=2026-06-30`, `<>done`, `app*`. A row is shown when its value is checked *and*
  meets the condition; `Enter` applies, and the status line says how many rows are shown.
- Several filtered columns all have to match. Filtered rows behave like hidden rows: the
  cursor skips them, formulas still use them.
- The filter is re-applied whenever values change. It moves with inserted/deleted rows and
  columns, is undoable and stored in the file.

## Pivot tables

A pivot table summarizes a table by the values of one column (and optionally another):
total sales per fruit, or per fruit and region.

| Key | Action |
|---|---|
| `<leader> j n` (Data › Pivot table…) | new pivot table for the selection or the table around the cursor |
| `<leader> j e` (Data › Edit pivot table…) | change the pivot table the cursor is in |
| `<leader> j r` (Data › Refresh pivot tables) | rebuild all pivot tables (new or removed categories) |
| `<leader> j d` (Data › Delete pivot table) | remove the pivot table the cursor is in, with its cells |

The dialog:

| Field | Meaning |
|---|---|
| Source | the table, with its field names in the first row (`A1:D100`, `Data!A1:D100`) |
| Rows | the field whose values become the rows |
| Columns | none, or a field whose values become the columns |
| Values 1–3 | fields to summarize, each with *sum*, *count*, *average*, *min* or *max* (with a column field only the first one) |
| Place at | where the table goes (`F2`, `Report!A1`); empty = a new sheet *Pivot* |

```
Sum of Sales   north   south   Total          Fruit   Sum of Sales   Count of Sales
apple            100       5     105          apple            105                2
fig                7       0       7          fig                7                1
pear               0      20      20          pear              20                1
Total            107      25     132          Total            132                4
```

- The rows and columns are the field's distinct values, sorted (numbers, then text without
  case, then TRUE/FALSE; empty cells as `(blank)` last). Header and total rows are bold.
- The numbers are ordinary formulas (`=SUMIFS(Data!$C$2:$C$5, Data!$A$2:$A$5, "=apple")`,
  totals `=SUM(...)`), so they change at once when the source changes and can be used in
  other formulas. A new category (a new fruit) needs *Refresh*; so does a source that
  grew beyond its range (edit the pivot table and change *Source*).
- The pivot table never overwrites other cells: if the place is not free, the dialog says
  which cell is in the way.
- Its source follows a renamed sheet and inserted or deleted rows and columns. Create,
  edit, refresh and delete are one undo step each. Pivot tables are saved with the
  workbook.

## Tables

A table is a named range with a header row: banded rows, a
bold header, an optional totals row, and names for its columns in formulas
(`=SUM(Sales[Amount])`, see [Tables in formulas](formulas.md#tables-in-formulas)).

- Data › Format as table… (`<leader> d b`): Range (preset with the selection or the region
  around the cursor; the first row holds the column names), Name (`Table1`, ...: a letter
  or `_` first, then letters, digits, `_`, `.`; unique in the workbook, not a cell
  address), Totals row, Banded rows. On a cell of an existing table the dialog edits that
  table.
- The **totals row** is added below the data: `Total` in the first column and
  `=SUBTOTAL(109,Sales[Amount])` under every column with numbers (change them to any
  formula). Switching it off removes that row.
- Typing in the row right below a table without totals row, or right of its header, makes
  the table bigger; formulas with its names follow. Inserting rows inside it too.
- Renaming a table rewrites the formulas that use its name; changing a header text renames
  the column for new formulas (formulas with the old column name give `#REF!`).
- Data › Convert table to range (`<leader> d n`) removes the table but keeps the cells and
  their values; formulas that use its name then give `#NAME?`.
- Tables may not overlap each other. Each change is one undo step; tables are stored in
  the file.

## Goal seek

Data › Goal seek… (`<leader> d g`) finds the value of one cell that makes a formula give a
wanted result: *Set cell* (a formula cell; preset with the cursor cell when it holds a
formula), *To value*, *By changing* (a cell with a number, not a formula; it does not need
to be used directly by the formula, only somehow). `Enter` searches (secant steps, then
bisection over a widening interval) and writes the found value into the changing cell (one
undo step); when nothing is found, the dialog stays open with a message and nothing
changes.

```
B1: =A1*A1+3        Set cell B1, to value 52, by changing A1  ->  A1 = 7
```

## Solver

Data › Solver… (`<leader> d o`) changes several cells to make a formula as large or as
small as possible, or equal to a value, under conditions:

- *Objective*: a formula cell. *To*: maximum, minimum or value of (with a *Value* field).
- *Changing*: the variable cells, a range like `B2:B5` (numbers, not formulas; at most 200).
- *Constraint 1..4*: `cell or range` `<=`, `>=` or `=` `number or cell`, e.g. `B2:B5 >= 0`,
  `C9 <= 100`, `C10 = D1`. A range must hold for every cell. Empty lines are ignored.

`Enter` solves. The method works on any formulas (no derivatives needed): a Nelder–Mead
search on the objective with growing penalties for broken constraints. The result is
written as one undo step; if no values meeting all constraints are found, nothing changes
and the status line says so. Like every numeric search it finds a *local* optimum: start
values close to the answer help with difficult models. The dialog keeps its fields for the
next use.

## Data validation

Rules for what may be entered into cells.

`<leader> d v` (Data › Validation…) opens the rule of the cursor cell, or a new rule for the
selection:

| Allow | Values |
|---|---|
| list | `red, green, blue`, or `=$E$1:$E$9` / `=Colors` (a range or name) |
| whole number | minimum and/or maximum |
| decimal | minimum and/or maximum |
| date | minimum and/or maximum date (`2026-01-01`) |
| text length | minimum and/or maximum number of characters |
| custom formula | a formula for the range's first cell that must be TRUE, e.g. `=B2>A2` (relative references move with the cell, like in conditional formatting) |
| none | removes the rule |

Bounds are numbers, dates or `=formulas`; an empty bound means no limit. *Invalid* chooses
what happens to a wrong entry: *refuse* (the value is not taken and editing goes on, with a
message saying what is allowed) or *warn* (the value is taken, the status line warns).

- Checked when a cell is edited; empty cells are always allowed. Pasting and importing are
  not checked.
- On a cell with a rule the status line shows what is allowed. For a list, `<leader> d l`
  (Data › Pick from list…) opens the values to choose from (`Up`/`Down`, `Enter`).
- Rules move with inserted/deleted rows and columns, are undoable and stored in the file.

## Saving and opening

| Key | Action |
|---|---|
| `Ctrl+S` (`<leader> w`) | save (asks for a name the first time) |
| `F12` | save as |
| `Ctrl+O` | open |
| `Ctrl+N` | new empty workbook |
| `Ctrl+Q` | quit |

- File names: `~/` is understood, a name without extension gets `.sheet.yaml`.
- Save as asks before it replaces another existing file: `Enter` again overwrites it, `Esc`
  cancels.
- With unsaved changes, quit, open and new warn first; pressing the same key again directly
  afterwards discards the changes.
- Saving is safe: the file is written to a temporary file first and then renamed, so a
  crash never leaves a half-written file.
- With the setting `backup_on_save` (Settings dialog: Backup on save), the previous version
  is kept as `<file>.bak`.

### Autosave and recovery

Unsaved changes are saved automatically every few minutes (setting `autosave_minutes`,
default 5; 0 switches it off) — **not into your workbook**, but into a recovery file in the
`autosave` folder of the configuration directory (see [Settings](settings.md)). Saving,
quitting (also when discarding changes) and opening another file remove it, so it only
stays when calcrs ended unexpectedly (crash, killed terminal, power loss).

When you then open the workbook again (or start calcrs without a file, for unsaved new
workbooks), the status line says that autosaved changes were found. File › Recover autosave
(`<leader> e r`) opens them in place of the file's content, still unsaved: save to keep
them, or quit without saving to drop them.

## Printing to PDF

File › Print to PDF… (`<leader> e p`) opens the Print dialog:

| Field | Meaning |
|---|---|
| Area | what to print, e.g. `A1:F40` (preset with the selection); empty = the used area of the sheet with its charts |
| Paper | A4, Letter, Legal, A3 |
| Orientation | auto (landscape when the columns are wider than a portrait page), portrait, landscape |
| Fit to width | scale the page down so all columns fit its width |
| Repeat rows | rows printed on top of every page, e.g. `1` or `1:2` |
| Headings | row numbers and column letters |
| Gridlines | light lines between the cells |
| File | the PDF file |

`Enter` prints. The settings (all but the file) are kept with the sheet and saved in the
workbook; changing them is one undo step. The
command `print_pdf file` prints right away: the selection, else the sheet's area, else the
used area, with the sheet's settings.

- Columns that do not fit the page width continue on further pages (down first, then
  across).
- Each page has the sheet name on top and `Page 1 of 3` at the bottom.
- Values look as on screen: number formats, bold, italic, underline, strikethrough, colors
  (also from conditional formatting), alignment, text spilling into empty cells, numbers that do
  not fit with fewer decimals or `###` (like on screen). Hidden and filtered rows and hidden columns are left out.
- Charts are printed as images where they are anchored (in black on white).
- Borders are printed as lines.
- The suggested name is `<workbook>-<sheet>.pdf`; an existing file needs a second `Enter`
  (`print_pdf! file` overwrites directly).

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
cursor. `:export! file` overwrites an existing file. See the entries [`export`](commands.md#export)
and [`import`](commands.md#import) in the command reference.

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
  weight: { format: '0.0 "kg"', border: all }    # a format code, borders
  note: { wrap: true }                          # wrapped text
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
- Further optional parts:

```yaml
names:                                  # named ranges of the workbook
  Costs: Budget!$B$2:$B$13
calculation:                            # iterative calculation (only when switched on)
  iterative: true
  max_iterations: 100
  max_change: 0.001
sheets:
  - name: Budget
    hidden_rows: [4, 5]                 # row numbers
    hidden_columns: [D]
    filter:                             # AutoFilter: range, then filters by column
      range: A1:C20
      columns:
        A: { values: [Food, Rent] }     # shown values ('' = empty cells)
        C: { condition: '>100' }
    print: { paper: letter, orientation: landscape, fit_width: true, repeat_rows: '1',
             headings: true, gridlines: false, area: A1:F40 }
    row_heights: { 4: 3 }                # set by hand, in lines (row 4)
    merges: [A1:D1, F2:F5]              # merged cells
    pivots:
      - { source: Data!A1:C100, rows: A, columns: B, values: [{ field: C, function: sum }],
          anchor: A1, output: A1:D6 }
    tables:                             # tables (totals, banded: false when set)
      - { name: Sales, range: A1:C21, totals: true }
    row_groups: ['2:4', '3:3-']         # outline groups; '-' = collapsed
    column_groups: [B:C]
    validation:
      - { range: B2:B20, type: list, value: 'red, green, blue' }
      - { range: C2:C20, type: whole, value: '1', value2: '10', error: warning }
    cells:
      A2: { value: Rent, note: Paid on the 1st }
```

  Validation types: `list`, `whole`, `decimal`, `date`, `text_length`, `custom`; `error` is
  `stop` (default) or `warning`.
