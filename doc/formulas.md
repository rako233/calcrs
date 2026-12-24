# Formulas

A cell content starting with `=` is a formula. The cell shows the result, the edit line the
formula. Results update automatically when the cells they use change.

```
=A1+A2
=SUM(B2:B20)*1.25
=IF(C2>100, "high", "low")
=Prices!B3*Amounts!C3
```

Numbers in formulas always use `.` as decimal point and `,` between function arguments,
whatever separators you configured for display.

## References

| Form | Meaning |
|---|---|
| `B7` | one cell: column letters, row number (`AA100` after `Z`) |
| `A1:C5` | a range (rectangle) |
| `$A$1`, `A$1`, `$A1` | absolute parts: they stay when the formula is copied |
| `Data!B2` | a cell on another sheet |
| `'My Sheet'!A1:B3` | quotes when the sheet name has spaces or special characters |
| `D2#` | the whole spilled result of the formula in D2 (see [Dynamic arrays](#dynamic-arrays-and-spilling)) |
| `Sales[Amount]` | a column of a table (see [Tables in formulas](#tables-in-formulas)) |
| `[budget.sheet.yaml]Costs!B4` | a cell in another workbook file (see [Links to other workbooks](#links-to-other-workbooks)) |

Sheet names are not case-sensitive. When a sheet is renamed, formulas are rewritten; when
it is deleted, references to it become `#REF!`.

## Named ranges

A name stands for a cell or range: `=SUM(Costs)` instead of `=SUM(Sheet1!$B$2:$B$13)`.

- Data › Define name… (`<leader> y n`) defines a name for the selection: type the name, the
  range is preset (`Sheet1!B2:B13`, `B2:B13` for the active sheet; `$` is optional).
- Data › Names… (`<leader> y y`) lists all names: `enter` edits, `delete` removes, `n` adds
  one, `esc` closes.
- A name starts with a letter or `_`, then letters, digits, `_` or `.`; it must not look like
  a cell (`AB12`) or be `TRUE`/`FALSE`. Names are unique, not case-sensitive, and belong to
  the workbook (not to a sheet).
- In formulas a name works like its range: in functions that take ranges, or as a single
  value when it is one cell (`=Costs` on its own spills the range). An unknown name gives
  `#NAME?`.
- `Ctrl+G` (Go to) accepts names and selects their range.
- Names follow their range: when rows/columns are inserted or deleted, when the cells are
  cut and pasted elsewhere, and when the sheet is renamed. If the sheet or the whole range
  is deleted the name refers to `#REF!` and gives that error.

## Operators

From lowest to highest precedence:

| Operators | Meaning |
|---|---|
| `=` `<>` `<` `<=` `>` `>=` | comparison, result TRUE/FALSE |
| `&` | joins text: `="Total: "&B5` |
| `+` `-` | addition, subtraction |
| `*` `/` | multiplication, division |
| `^` | power (`2^3^2` = `2^9`) |
| `-` `+` (in front) | sign |
| `%` (after) | percent: `50%` = 0.5 |

Parentheses group as usual.

## Dynamic arrays and spilling

A formula can give more than one value. The result then **spills**: it fills the cells
right and below of the formula's cell.

```
=SEQUENCE(5)               1 to 5 in five cells downwards
=A2:A10*B2:B10             nine products, one per row
=SORT(UNIQUE(A2:A100))     the distinct values of A2:A100, sorted
=FILTER(A2:C100, C2:C100>1000)
={1,2,3;4,5,6}             an array constant: `,` between columns, `;` between rows
```

- Only the formula's own cell holds the formula. The other cells show the values; on them
  the edit line shows the formula dimmed with "(spilled from D2)". Typing into a spilled
  cell is allowed; the formula then shows `#SPILL!` until the cell is empty again.
- `#SPILL!` also appears when the result would run into other filled cells or off the
  sheet. Clear the cells in the way and the result appears.
- `D2#` stands for the whole spilled result of D2, whatever its size:
  `=SUM(D2#)`, `=COUNTA(D2#)`, `=SORT(D2#, 1, -1)`.
- Operators and most functions of one value work element by element on arrays (`=A1:A5*2`,
  `=UPPER(A1:A5)`, `=IF(B2:B9>0, "yes", "no")`); a single value or a one-row/one-column
  array is repeated to the other's size. Functions that take ranges (`SUM`, `COUNTIF`, ...)
  take arrays too.
- A range on its own spills: `=A1:A3` shows the three values. Where one value is needed (a
  condition, a name in `IF`) an array of more than one cell is `#VALUE!`.
- `#CALC!` is the error of an empty array (`FILTER` that keeps nothing, without the
  `if_empty` argument).

The array functions are listed in the [function reference](functions.md#dynamic-arrays).

## LET and LAMBDA

`LET` names parts of a formula, so they are written (and calculated) once:

```
=LET(x, A1*1.25, y, B1-x, IF(y>0, y, 0))
=LET(r, FILTER(A2:C100, C2:C100>0), ROWS(r))
```

`LAMBDA(parameters..., body)` makes a function. Call it right away, give it a name with
`LET`, or hand it to the helpers below.

```
=LAMBDA(x, x*2)(21)                          42
=LET(tax, LAMBDA(p, p*0.25), tax(B2)+tax(B3))
=MAP(A2:A10, LAMBDA(v, IF(v>0, v, 0)))       each value, negatives as 0
=REDUCE(0, A2:A10, LAMBDA(acc, v, acc+v*v))  sum of squares
=SCAN(0, A2:A10, LAMBDA(acc, v, acc+v))      running total (spills)
=BYROW(A2:C10, LAMBDA(r, MAX(r)))            the largest value of each row
=BYCOL(A2:C10, LAMBDA(c, SUM(c)))            the sum of each column
=MAKEARRAY(3, 4, LAMBDA(r, c, r*c))          a 3 x 4 multiplication table
```

A lambda sees the `LET` names around it. A lambda called with the wrong number of arguments
gives `#VALUE!`; a lambda left as the result of a cell is `#CALC!`.

## Tables in formulas

A table (Data › Format as table…, see [Tables](data-and-files.md#tables)) gives names to its
parts:

| Form | Meaning |
|---|---|
| `Sales` | the data rows (without header and totals) |
| `Sales[Amount]` | the data of the column with the header `Amount` |
| `Sales[#All]`, `Sales[#Headers]`, `Sales[#Totals]`, `Sales[#Data]` | the whole table, the header row, the totals row, the data rows |
| `Sales[[#Totals],[Amount]]` | the totals cell of `Amount` |
| `Sales[[Jan]:[Mar]]` | the columns from `Jan` to `Mar` |
| `Sales[@Amount]`, `[@Amount]` | the `Amount` cell in the formula's own row (`[@Amount]` inside the table) |

```
=SUM(Sales[Amount])
=AVERAGEIFS(Sales[Amount], Sales[Region], "North")
=[@Price]*[@Quantity]
```

Table and column names are not case-sensitive. The references grow with the table, and
follow when the table is renamed. An unknown column gives `#REF!`, an unknown table
`#NAME?`.

## Links to other workbooks

`[file]Sheet!A1` reads a cell (or range) from another workbook file:

```
=[budget.sheet.yaml]Costs!B4
=SUM('[other year.sheet.yaml]Sales'!B2:B13)
```

- The file name is relative to the folder of the workbook (or absolute, `~/` allowed);
  quotes are needed when the name has spaces.
- The other file is read when the workbook is opened and its values are calculated there;
  it is not opened for editing. Data › Refresh links (`<leader> d x`) reads all linked
  files again (after you changed them).
- A missing file, a sheet that does not exist there or a file that cannot be read gives
  `#REF!`.

## Iterative calculation

Normally a formula that depends on itself shows `#CIRC!`. Data › Calculation options…
(`<leader> d c`) can switch on **iterative calculation**: cells in a cycle
are calculated over and over (starting from 0) until no value changes by more than the
*maximum change* (default 0.001), at most *maximum iterations* times (default 100). Use it
for formulas that converge, like `=1+A1/2` in A1 (gives 2) or interest that depends on a
balance that depends on the interest. The setting is saved with the workbook; one undo
step.

## Values and conversion

A value is a number, text, TRUE/FALSE, empty, or an error.

- An empty cell counts as 0 in arithmetic and as empty text in text functions.
- Text that looks like a number (or a date like `2026-12-09`) is converted in arithmetic;
  other text gives `#VALUE!`.
- Comparisons: numbers < text < TRUE/FALSE, text is compared without case.
- `SUM`, `AVERAGE`, `MIN`, `MAX`, `COUNT` skip text and empty cells in ranges.

## Errors

Errors are shown in the cell and flow on through formulas that use it.

| Error | Cause |
|---|---|
| `#DIV/0!` | division by zero, average of nothing |
| `#VALUE!` | wrong type (text in arithmetic), wrong number of arguments, an array where one value is expected |
| `#REF!` | reference to a deleted cell or sheet, or moved off the sheet |
| `#NAME?` | unknown function |
| `#NUM!` | invalid number: `SQRT(-1)`, overflow, a date out of range |
| `#N/A` | a lookup found nothing, `NA()` |
| `#CIRC!` | circular reference (a formula that depends on itself; see [Iterative calculation](#iterative-calculation)) |
| `#SPILL!` | an array result cannot spill: cells in the way, or the sheet's edge |
| `#CALC!` | an empty array, or a `LAMBDA` left as a result |
| `#PARSE!` | the formula cannot be read (typo) |

`IFERROR(formula, fallback)` replaces an error with a value of your choice.

## Dates and times

Dates are numbers: the number of days since 1899-12-30 (so 2026-12-09 is
46365), the time of day is the fraction (0.5 = noon). That means you can calculate with them:

```
=B2+30            a date 30 days later
=C2-B2            days between two dates
=TODAY()-B2       age in days
=B2+C2            with a time in C2: a date and time
```

Type dates as `2026-12-09` or in your configured date format, times as `14:30` or
`14:30:15`. Use `DATE`, `YEAR`, `MONTH`, `DAY`, `WEEKDAY`, `HOUR`, `MINUTE`, `SECOND`,
`TODAY`, `NOW` (see the [function reference](functions.md#date-and-time)).

The numbering is the one spreadsheets commonly use, including the fictitious 1900-02-29
(serial 60), so the numbers match those of other spreadsheet programs.

## Formats that formulas take over

A formula shows its result in a fitting number format unless the cell has its own:

- `=B2` takes the format of B2 (date, percent, currency, ...)
- date + number → date, date − date → number of days, date + time → date and time
- `x%` → percent; `TODAY()`, `DATE(...)` → date; `NOW()` → date and time
- amounts of money from finance functions (`PMT`, `IPMT`, `PPMT`, `PV`, `FV`, `NPV`,
  `XNPV`, `CUMIPMT`, `CUMPRINC`, `SLN`, `SYD`, `DB`, `DDB`, `FVSCHEDULE`) → currency (2
  decimals); interest rates (`RATE`, `IRR`, `XIRR`, `MIRR`, `EFFECT`, `NOMINAL`, `RRI`) →
  percent with 2 decimals
- `SUM`, `MIN`, `MAX`, `AVERAGE`, `ROUND` → the format of their first argument
- `SORT`, `FILTER`, `UNIQUE`, `TAKE`, ... → the format of their first argument (all cells
  of the spilled result)
- `IF`, `IFERROR` → the format of their result
- currency × or ÷ a number → currency

Set the number format to `general` to switch this off for a cell.

## Formula help while typing

While you type a formula, the status line helps:

- Typing a function name lists the matching functions: `=su` shows `SUM  SUMIF`. **`Tab`
  inserts the first one** (bold) with its `(`.
- Inside a function call it shows the arguments, with the one you are typing in bold:
  `ROUND(number, `**`[digits]`**`)`. Arguments in `[...]` are optional, `...` means more
  may follow.

When no function name is being typed, `Tab` confirms the cell as usual.

## Limits

| What | Limit | Beyond it |
|---|---|---|
| Size of a sheet | 1,048,576 rows, 16,384 columns (last cell `XFD1048576`) | `#REF!` for shifted references; pasting or inserting over the edge is refused |
| Operators, parentheses and calls in one formula | 8192 | `#PARSE!` |
| Nested `LAMBDA` calls (recursion) | about 700 for a small function | `#NUM!` |
| Cells of one range or array | about 33.5 million | `#NUM!`; `SUM`, `AVERAGE`, `COUNT` and others that skip empty cells only count the used part of the sheet |
| Cells an array spills into | about 2 million | `#SPILL!` |
