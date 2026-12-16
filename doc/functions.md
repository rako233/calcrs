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
| `PRODUCT(number1, ...)` | product (text and empty cells in ranges skipped) |
| `SUMPRODUCT(array1, [array2], ...)` | sum of the products of matching cells; the ranges must have the same shape (`#VALUE!` otherwise) |
| `ROUNDUP(number, [digits])`, `ROUNDDOWN(number, [digits])` | rounded away from / towards zero |
| `CEILING(number, [significance])`, `FLOOR(number, [significance])` | rounded up / down to a multiple (default 1) |
| `SIGN(number)` | 1, 0 or −1 |
| `PI()` | 3.14159… |
| `EXP(number)`, `LN(number)` | e to the power / natural logarithm |
| `LOG(number, [base])`, `LOG10(number)` | logarithm (default base 10) |
| `SUMSQ(number1, ...)` | sum of the squares |

## Statistics

| Function | Result |
|---|---|
| `MEDIAN(number1, ...)` | the middle value |
| `STDEV(number1, ...)`, `STDEV.S(...)` | standard deviation of a sample |
| `STDEVP(number1, ...)`, `STDEV.P(...)` | standard deviation of a population |
| `VAR(number1, ...)`, `VAR.S(...)`, `VARP(...)`, `VAR.P(...)` | variance of a sample / population |
| `LARGE(range, k)`, `SMALL(range, k)` | the k-th largest / smallest number (`#NUM!` when k is out of range) |
| `RANK(number, range, [ascending])` | the number's rank in the range (1 = largest; ascending when the 3rd argument is non-zero), `#N/A` when it is not in it |
| `CORREL(array1, array2)` | correlation coefficient of the pairs where both are numbers |
| `SLOPE(known_ys, known_xs)`, `INTERCEPT(...)`, `RSQ(...)` | slope, intercept and R² of the least squares line |
| `FORECAST(x, known_ys, known_xs)`, `FORECAST.LINEAR(...)` | the line's value at `x` |
| `COUNTBLANK(range)` | empty cells (and empty texts `""`) |

The paired functions need ranges of the same size (`#N/A` otherwise).

## Logic

| Function | Result |
|---|---|
| `IF(condition, if_true, [if_false])` | one of two values; only the chosen one is calculated |
| `AND(logical1, ...)`, `OR(logical1, ...)` | TRUE if all / any are TRUE |
| `NOT(logical)` | the opposite |
| `IFERROR(value, value_if_error)` | `value`, or the fallback if it is an error |
| `IFNA(value, value_if_na)` | the same, only for `#N/A` |
| `IFS(condition1, value1, ...)` | the value of the first TRUE condition (`#N/A` when none is) |
| `SWITCH(expression, value1, result1, ..., [default])` | the result of the first value equal to the expression, else the default (`#N/A` without one) |

## Text

| Function | Result |
|---|---|
| `CONCAT(text1, ...)` | joined text (also `&`) |
| `LEN(text)` | number of characters |
| `UPPER(text)`, `LOWER(text)` | in upper / lower case |
| `TRIM(text)` | without leading, trailing and double spaces |
| `LEFT(text, [count])`, `RIGHT(text, [count])` | the first / last characters (default 1) |
| `MID(text, start, count)` | `count` characters from position `start` (1 = first) |
| `TEXT(value, format)` | a number as text in an office format code: `0.00`, `#,##0`, `0%`, `0.0E+00`, text in quotes (`0 "pcs"`); dates and times with `yyyy`, `yy`, `mm`, `mmm`, `mmmm`, `dd`, `ddd`, `dddd`, `hh`, `mm`, `ss`, `AM/PM` (`TEXT(A1, "dddd, d mmmm yyyy")`) |
| `SUBSTITUTE(text, old, new, [instance])` | `old` replaced by `new` (all, or only the n-th occurrence) |
| `REPLACE(text, start, count, new)` | `count` characters from `start` replaced |
| `FIND(find, within, [start])` | position of a text (case-sensitive), `#VALUE!` when not found |
| `SEARCH(find, within, [start])` | the same without case, with wildcards `*` `?` |
| `REPT(text, times)` | the text repeated |
| `PROPER(text)` | First Letters Upper Case |
| `VALUE(text)` | a text read as a number (also dates, times, `12%`) |
| `TEXTJOIN(delimiter, ignore_empty, text1, ...)` | the texts joined with the delimiter; ranges allowed |
| `EXACT(text1, text2)` | TRUE when equal, case-sensitive |
| `CHAR(number)`, `CODE(text)` | character of a code 1…255 / code of the first character (Windows-1252, like common spreadsheets) |
| `UNICHAR(number)`, `UNICODE(text)` | the same with Unicode code points |
| `CLEAN(text)` | without control characters |

## Conditional counting and sums

| Function | Result |
|---|---|
| `SUMIF(range, criteria, [sum_range])` | sum of the cells whose partner in `range` matches |
| `COUNTIF(range, criteria)` | how many cells match |
| `AVERAGEIF(range, criteria, [average_range])` | average of the matching cells |
| `COUNTA(value1, ...)` | how many non-empty values |
| `SUMIFS(sum_range, criteria_range1, criteria1, ...)` | sum where *all* criteria match |
| `COUNTIFS(criteria_range1, criteria1, ...)` | how many rows match all criteria |
| `AVERAGEIFS(average_range, criteria_range1, criteria1, ...)` | average where all criteria match |
| `MAXIFS(max_range, ...)`, `MINIFS(min_range, ...)` | largest / smallest where all criteria match (0 when nothing does) |

In the `*IFS` functions all ranges must have the same shape (`#VALUE!` otherwise).

Criteria: a value (`5`, `"apple"`) or text with a comparison (`">=10"`, `"<>done"`). Text
matches without case and with wildcards: `*` any characters, `?` one character, `~*` a
real `*`. `""` matches empty cells.

```
=SUMIF(A2:A100, "Food", C2:C100)     sum of column C where column A is "Food"
=COUNTIF(B2:B100, ">1000")           how many values above 1000
=COUNTIF(A2:A100, "app*")            texts starting with "app"
=SUMIFS(C2:C100, A2:A100, "Food", B2:B100, ">=2026-01-01")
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
| `CHOOSE(index, value1, ...)` | the index-th value (only that one is calculated; a chosen range works as a range: `SUM(CHOOSE(2, A1:A9, B1:B9))`) |
| `OFFSET(reference, rows, columns, [height], [width])` | the range moved by rows/columns, with another size if given: `SUM(OFFSET(A1, 0, 0, COUNT(A:A), 1))` |
| `INDIRECT(text)` | the reference written in a text: `INDIRECT("B" & 5)`, `INDIRECT("Data!A1:A9")`, a name |
| `ROWS(range)`, `COLUMNS(range)` | number of rows / columns |
| `SUBTOTAL(function, range1, ...)` | an aggregate that leaves out rows hidden by the AutoFilter: function 1 `AVERAGE`, 2 `COUNT`, 3 `COUNTA`, 4 `MAX`, 5 `MIN`, 6 `PRODUCT`, 7 `STDEV`, 8 `STDEVP`, 9 `SUM`, 10 `VAR`, 11 `VARP`; 101–111 the same, also leaving out rows hidden by hand or in a collapsed group. Other `SUBTOTAL`s in the ranges are skipped, so subtotals do not count twice. Table totals rows use it. |

`OFFSET` and `INDIRECT` are recalculated with every change (common spreadsheets do the same), since the
cells they read are not known in advance. A reference outside the sheet or text that is no
reference gives `#REF!`.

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

## Dynamic arrays

These functions give arrays, which spill into the cells below and right of the formula
(see [Dynamic arrays](formulas.md#dynamic-arrays-and-spilling)).

| Function | Result |
|---|---|
| `SEQUENCE(rows, [columns], [start], [step])` | numbers counting up: `SEQUENCE(3, 2, 10, 5)` = 10, 15 / 20, 25 / 30, 35 |
| `TRANSPOSE(array)` | rows become columns |
| `UNIQUE(array, [by_column], [exactly_once])` | the distinct rows (columns with `by_column` TRUE) in order of first appearance; text without case; `exactly_once` TRUE: only those that appear once |
| `SORT(array, [sort_index], [order], [by_column])` | sorted by the column (row) number `sort_index` (default 1); order 1 ascending (default), −1 descending; numbers < text < TRUE/FALSE < errors, empty last |
| `SORTBY(array, by_array1, [order1], ...)` | sorted by other rows/columns of the same length, several keys |
| `FILTER(array, include, [if_empty])` | the rows (or columns) where `include` is TRUE or non-zero: `FILTER(A2:C9, B2:B9="x")`; nothing left: `if_empty`, else `#CALC!` |
| `VSTACK(array1, ...)`, `HSTACK(array1, ...)` | arrays put below / beside each other (missing cells `#N/A`) |
| `TAKE(array, rows, [columns])`, `DROP(array, rows, [columns])` | the first rows/columns (negative: the last), or all but them |
| `CHOOSECOLS(array, n1, ...)`, `CHOOSEROWS(array, n1, ...)` | the columns / rows with these numbers (negative counts from the end) |
| `TOCOL(array, [ignore], [by_column])`, `TOROW(...)` | all values in one column / row; `ignore` 1 skips empty cells, 2 errors, 3 both |

### LET and LAMBDA

| Function | Result |
|---|---|
| `LET(name1, value1, ..., calculation)` | names values for the calculation |
| `LAMBDA(parameter1, ..., body)` | a function (see [LET and LAMBDA](formulas.md#let-and-lambda)) |
| `MAP(array1, ..., lambda)` | the lambda applied to each value (of several arrays side by side) |
| `REDUCE(initial, array, lambda(acc, value))` | one value accumulated over the array |
| `SCAN(initial, array, lambda(acc, value))` | each intermediate value of `REDUCE` |
| `BYROW(array, lambda(row))`, `BYCOL(array, lambda(column))` | one value per row / column |
| `MAKEARRAY(rows, columns, lambda(r, c))` | an array calculated from row and column numbers |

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
| `EDATE(start, months)` | the date months later (earlier when negative); the day is clamped to the month's end |
| `EOMONTH(start, months)` | the last day of the month that many months later |
| `DAYS(end, start)` | days between two dates |
| `DATEDIF(start, end, unit)` | difference in `"Y"` years, `"M"` months, `"D"` days, `"YM"` months without years, `"MD"` days without months, `"YD"` days without years (`#NUM!` when start is after end) |
| `NETWORKDAYS(start, end, [holidays])` | working days (Monday to Friday) from start to end, both included, without the holiday dates |
| `WORKDAY(start, days, [holidays])` | the date that many working days later (earlier when negative) |
| `TIME(hour, minute, second)` | a time (wraps after 24 hours) |
| `DATEVALUE(text)`, `TIMEVALUE(text)` | the date / time in a text (`DATEVALUE("2026-12-24")`) |
| `WEEKNUM(date, [type])` | week number; week 1 contains January 1; type 1 (default) weeks start on Sunday, 2 Monday, 11–17 Monday…Sunday, 21 ISO |
| `ISOWEEKNUM(date)` | ISO week number |

## Finance

| Function | Result |
|---|---|
| `PMT(rate, periods, present_value, [future_value], [type])` | payment per period of a loan or savings plan |
| `FV(rate, periods, payment, [present_value], [type])` | future value |
| `PV(rate, periods, payment, [future_value], [type])` | present value |
| `NPV(rate, value1, ...)` | net present value of payments at the end of each period |
| `RATE(periods, payment, present_value, [future_value], [type], [guess])` | interest rate per period |
| `NPER(rate, payment, present_value, [future_value], [type])` | number of periods |
| `IRR(values, [guess])` | internal rate of return of payments in equal periods (the first at time 0) |
| `XNPV(rate, values, dates)` | net present value of payments on given dates |

Like common spreadsheets, money paid out is negative: `=PMT(5%/12, 360, 200000)` is −1073.64. `type` 1
means payments at the start of each period.

`TODAY` and `NOW` are recalculated with every change in the workbook.
