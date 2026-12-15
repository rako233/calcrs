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
  value when it is one cell (a range where one value is expected is `#VALUE!`). An unknown
  name gives `#NAME?`.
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

## Values and conversion

A value is a number, text, TRUE/FALSE, empty, or an error.

- An empty cell counts as 0 in arithmetic and as empty text in text functions.
- Text that looks like a number (or a date like `2026-12-09`) is converted in arithmetic;
  other text gives `#VALUE!`.
- Comparisons work like common spreadsheets: numbers < text < TRUE/FALSE, text is compared without case.
- `SUM`, `AVERAGE`, `MIN`, `MAX`, `COUNT` skip text and empty cells in ranges.

## Errors

Errors are shown in the cell and flow on through formulas that use it.

| Error | Cause |
|---|---|
| `#DIV/0!` | division by zero, average of nothing |
| `#VALUE!` | wrong type (text in arithmetic), wrong number of arguments, a range where one value is expected |
| `#REF!` | reference to a deleted cell or sheet, or moved off the sheet |
| `#NAME?` | unknown function |
| `#NUM!` | invalid number: `SQRT(-1)`, overflow, a date out of range |
| `#N/A` | a lookup found nothing, `NA()` |
| `#CIRC!` | circular reference (a formula that depends on itself) |
| `#PARSE!` | the formula cannot be read (typo) |

`IFERROR(formula, fallback)` replaces an error with a value of your choice.

## Dates and times

Dates are numbers like in common spreadsheets: the number of days since 1899-12-30 (so 2026-12-09 is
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

The numbers are the same as common spreadsheets, including the fictitious 1900-02-29 (serial 60).

## Formats that formulas take over

A formula shows its result in a fitting number format unless the cell has its own:

- `=B2` takes the format of B2 (date, percent, currency, ...)
- date + number → date, date − date → number of days, date + time → date and time
- `x%` → percent; `TODAY()`, `DATE(...)` → date; `NOW()` → date and time
- `SUM`, `MIN`, `MAX`, `AVERAGE`, `ROUND` → the format of their first argument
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
