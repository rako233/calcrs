# Function reference

Function names are not case-sensitive. `[x]` marks an optional argument, `...` that more
arguments of the same kind may follow. A wrong number of arguments gives `#VALUE!`, an
unknown name `#NAME?`.

## Math

| Function | Result |
|---|---|
| `SUM(number1, [number2], ...)` | sum; ranges allowed, text and empty cells in ranges are skipped |
| `AVERAGE(number1, ...)` | average (`#DIV/0!` without numbers) |
| `MIN(number1, ...)`, `MAX(number1, ...)` | smallest / largest (0 without numbers) |
| `COUNT(value1, ...)` | how many numbers |
| `ABS(number)` | absolute value |
| `ROUND(number, [digits])` | rounded half away from zero; negative digits round to tens, hundreds, ... |
| `INT(number)` | rounded down to a whole number |
| `MOD(number, divisor)` | remainder, with the sign of the divisor (`#DIV/0!` for 0) |
| `SQRT(number)` | square root |
| `POWER(number, power)` | power, like `^` |

## Logic

| Function | Result |
|---|---|
| `IF(condition, if_true, [if_false])` | one of two values; only the chosen one is calculated |
| `AND(logical1, ...)`, `OR(logical1, ...)` | TRUE if all / any are TRUE |
| `NOT(logical)` | the opposite |
| `IFERROR(value, value_if_error)` | `value`, or the fallback if it is an error |

## Text

| Function | Result |
|---|---|
| `CONCAT(text1, ...)` | joined text (also `&`) |
| `LEN(text)` | number of characters |
| `UPPER(text)`, `LOWER(text)` | in upper / lower case |
| `TRIM(text)` | without leading, trailing and double spaces |
| `LEFT(text, [count])`, `RIGHT(text, [count])` | the first / last characters (default 1) |
| `MID(text, start, count)` | `count` characters from position `start` (1 = first) |

## Conditional counting and sums

| Function | Result |
|---|---|
| `SUMIF(range, criteria, [sum_range])` | sum of the cells whose partner in `range` matches |
| `COUNTIF(range, criteria)` | how many cells match |
| `AVERAGEIF(range, criteria, [average_range])` | average of the matching cells |
| `COUNTA(value1, ...)` | how many non-empty values |

Criteria: a value (`5`, `"apple"`) or text with a comparison (`">=10"`, `"<>done"`). Text
matches without case and with wildcards: `*` any characters, `?` one character, `~*` a
real `*`. `""` matches empty cells.

```
=SUMIF(A2:A100, "Food", C2:C100)     sum of column C where column A is "Food"
=COUNTIF(B2:B100, ">1000")           how many values above 1000
=COUNTIF(A2:A100, "app*")            texts starting with "app"
```

## Lookup

| Function | Result |
|---|---|
| `VLOOKUP(value, table, column, [approximate])` | looks for `value` in the first column of `table` and returns the cell in column number `column` of that row |
| `HLOOKUP(value, table, row, [approximate])` | the same with the first row |
| `XLOOKUP(value, lookup_range, return_range, [if_not_found])` | exact match in a row/column, returns the matching cell of the other range |
| `MATCH(value, range, [match_type])` | position of `value` in a row/column |
| `INDEX(range, row, [column])` | the cell at a position |
| `NA()` | the error `#N/A` |

- `VLOOKUP`/`HLOOKUP` without 4th argument or with TRUE are *approximate*: the list must be
  sorted ascending and the largest value ≤ the searched one is found. Use `FALSE` for an
  exact match.
- `MATCH` type 1 (default): largest value ≤ in an ascending list; 0: exact; −1: smallest
  value ≥ in a descending list.
- Not found gives `#N/A`.

```
=VLOOKUP(E2, A2:C50, 3, FALSE)
=XLOOKUP(E2, A2:A50, C2:C50, "unknown")
=INDEX(C2:C50, MATCH(E2, A2:A50, 0))
```

## Information

| Function | Result |
|---|---|
| `ROW([reference])`, `COLUMN([reference])` | row / column number (of the formula's own cell without argument) |
| `ISEVEN(number)`, `ISODD(number)` | TRUE for even / odd numbers |
| `ISBLANK(value)` | TRUE for an empty cell |
| `ISERROR(value)` | TRUE for an error |
| `ISNUMBER(value)`, `ISTEXT(value)` | TRUE for a number / text |

## Date and time

| Function | Result |
|---|---|
| `DATE(year, month, day)` | a date; months and days roll over (`DATE(2026, 13, 1)` = 2027-01-01, day 0 = last day of the previous month) |
| `TODAY()` | today's date |
| `NOW()` | current date and time |
| `YEAR(date)`, `MONTH(date)`, `DAY(date)` | parts of a date |
| `WEEKDAY(date, [type])` | day of the week: type 1 (default) Sunday = 1 … Saturday = 7; type 2 Monday = 1 … Sunday = 7; type 3 Monday = 0 … Sunday = 6 |
| `HOUR(time)`, `MINUTE(time)`, `SECOND(time)` | parts of a time |

`TODAY` and `NOW` are recalculated with every change in the workbook.
