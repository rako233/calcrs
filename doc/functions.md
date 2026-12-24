# Function reference

Every function has a sheet with live examples in the `examples/functions-*.sheet.yaml`
workbooks (see [examples](../examples/README.md)).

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
| `E()`, `TAU()` | e = 2.71828…, τ = 2π |
| `CBRT(number)` | cube root (also of negative numbers) |
| `EXP2(number)` | 2 to the power |
| `EXPM1(number)`, `LOG1P(number)` | eˣ − 1 and ln(1 + x), exact also for tiny x |
| `LOG2(number)` | logarithm to base 2 |
| `SQRTPI(number)` | √(x · π) |
| `ISQRT(number)` | integer square root, rounded down |
| `HYPOT(number1, ...)` | length of a vector: √(x₁² + x₂² + …) |
| `DIST(p, q)` | distance between two points given as ranges of coordinates |
| `FSUM(number1, ...)` | exactly rounded sum (`FSUM(1E+16, 1, -1E+16)` is 1, `SUM` gives 0) |
| `FMA(x, y, z)` | x · y + z rounded once |
| `FACT(number)`, `FACTDOUBLE(number)` | n! and n!! = n (n−2) (n−4) … |
| `COMBIN(n, k)`, `COMBINA(n, k)` | combinations without / with repetition |
| `PERMUT(n, k)`, `PERMUTATIONA(n, k)` | permutations without / with repetition |
| `GCD(number1, ...)`, `LCM(number1, ...)` | greatest common divisor / least common multiple |
| `TRUNC(number, [digits])` | cut off towards zero |
| `QUOTIENT(numerator, denominator)` | integer part of a division |
| `MROUND(number, multiple)` | rounded to the nearest multiple |
| `EVEN(number)`, `ODD(number)` | rounded away from zero to an even / odd integer |
| `FMOD(x, y)` | remainder with the sign of x (`MOD` takes the divisor's sign) |
| `REMAINDER(x, y)` | IEEE remainder: x minus the nearest multiple of y |
| `COPYSIGN(x, y)` | x with the sign of y |
| `LDEXP(x, i)` | x · 2ⁱ |
| `FREXP(x)`, `MODF(x)` | mantissa and exponent / fractional and integer part, two cells side by side |
| `NEXTAFTER(x, y, [steps])`, `ULP(x)` | the next floating point number towards y / the gap to the next one |
| `ISCLOSE(a, b, [rel_tol], [abs_tol])` | equal within a tolerance (default 1e-9 relative) |
| `ERF(lower, [upper])`, `ERFC(x)`, `ERF.PRECISE(x)`, `ERFC.PRECISE(x)` | error function, complementary error function |

### Trigonometry

Angles are in radians; `DEGREES` and `RADIANS` convert.

| Function | Result |
|---|---|
| `SIN(x)`, `COS(x)`, `TAN(x)` | sine, cosine, tangent |
| `ASIN(x)`, `ACOS(x)`, `ATAN(x)` | arc sine, arc cosine, arc tangent (`#NUM!` outside −1…1 for `ASIN`/`ACOS`) |
| `ATAN2(x, y)` | the angle of the point (x, y), −π…π — **x first** (Python's `atan2` takes y first) |
| `SEC(x)`, `CSC(x)`, `COT(x)`, `ACOT(x)` | secant, cosecant, cotangent, arc cotangent |
| `SINH(x)`, `COSH(x)`, `TANH(x)`, `ASINH(x)`, `ACOSH(x)`, `ATANH(x)` | hyperbolic functions and their inverses |
| `SECH(x)`, `CSCH(x)`, `COTH(x)`, `ACOTH(x)` | hyperbolic secant, cosecant, cotangent, inverse cotangent |
| `DEGREES(angle)`, `RADIANS(angle)` | radians to degrees and back |

### Python's `math` module

Every function of Python's `math` module is there, mostly under the same name in capitals.
Some have a common spreadsheet name; the Python name works too where noted:

| Python | calcrs |
|---|---|
| `fabs`, `pow`, `ceil`, `prod`, `sumprod`, `lgamma`, `comb`, `perm`, `factorial` | the same names (`FABS`, `POW`, …) as aliases of `ABS`, `POWER`, `CEILING`, `PRODUCT`, `SUMPRODUCT`, `GAMMALN`, `COMBIN`, `PERMUT`, `FACT` |
| `log(x)` | `LN(x)` (`LOG(x)` is base 10 here, `LOG(x, base)` any base) |
| `atan2(y, x)` | `ATAN2(x, y)` — the arguments are swapped |
| `floor`, `trunc`, `sqrt`, `exp`, `log2`, `log10`, `gamma`, `erf`, ... | `FLOOR`, `TRUNC`, `SQRT`, `EXP`, `LOG2`, `LOG10`, `GAMMA`, `ERF`, ... |
| `pi`, `e`, `tau` | `PI()`, `E()`, `TAU()` |
| `inf`, `nan`, `isinf`, `isnan`, `isfinite` | not needed: a cell never holds infinity or NaN — an overflow or an undefined result is the error `#NUM!` |

Functions of one number work element by element on arrays: `=SIN(A1:A10)` spills ten sines.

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
| `TREND(known_ys, [known_xs], [new_xs], [const])` | values on the least squares line at `new_xs` (default: the known x), spilling in the shape of `new_xs`; known x default 1, 2, 3, …; `const` FALSE: the line goes through 0 — `=TREND(B2:B5, A2:A5, A6:A8)` extrapolates three values |
| `GROWTH(known_ys, [known_xs], [new_xs], [const])` | the same with the exponential curve y = b·mˣ (all y > 0, else `#NUM!`); `const` FALSE: b = 1 |
| `COUNTBLANK(range)` | empty cells (and empty texts `""`) |
| `PERCENTILE(array, k)`, `PERCENTILE.INC(...)` | the k-th percentile (0 ≤ k ≤ 1), interpolated |
| `PERCENTILE.EXC(array, k)` | the same without the ends (`#NUM!` when k is too close to 0 or 1 for the data) |
| `QUARTILE(array, quart)`, `QUARTILE.INC(...)` | quartile 0 (minimum) … 4 (maximum) |
| `QUARTILE.EXC(array, quart)` | quartile 1 … 3 like `PERCENTILE.EXC` |
| `PERCENTRANK(array, x, [significance])`, `PERCENTRANK.INC(...)`, `PERCENTRANK.EXC(...)` | the rank of `x` as a fraction (interpolated between data values), cut to `significance` digits (default 3); `#N/A` outside the data |
| `MODE(number1, ...)`, `MODE.SNGL(...)` | the most frequent number (the first one on ties); `#N/A` when none repeats |
| `GEOMEAN(number1, ...)`, `HARMEAN(...)` | geometric / harmonic mean (all numbers > 0) |
| `AVEDEV(number1, ...)` | mean absolute deviation from the mean |
| `DEVSQ(number1, ...)` | sum of squared deviations from the mean |
| `SKEW(number1, ...)`, `SKEW.P(...)` | skewness of a sample / population |
| `KURT(number1, ...)` | kurtosis (excess) of a sample |
| `COVARIANCE.P(array1, array2)`, `COVAR(...)`, `COVARIANCE.S(...)` | covariance of a population / sample |
| `STANDARDIZE(x, mean, standard_dev)` | `(x - mean) / standard_dev` |
| `GAMMA(x)`, `GAMMALN(x)`, `GAMMALN.PRECISE(x)` | the gamma function / its logarithm |

The paired functions need ranges of the same size (`#N/A` otherwise).

### Distributions

`cumulative` TRUE gives the distribution function (probability up to x), FALSE the density
(or the probability of exactly x for the discrete ones). The old names without dots
(`NORMDIST`, `NORMINV`, `NORMSINV`, `TDIST`, `TINV`, `CHIDIST`, `CHIINV`, `BINOMDIST`, `CRITBINOM`,
`POISSON`, `EXPONDIST`, `CONFIDENCE`, `TTEST`) work too.

| Function | Result |
|---|---|
| `NORM.DIST(x, mean, standard_dev, cumulative)` | normal distribution |
| `NORM.S.DIST(z, cumulative)` | standard normal distribution (`NORMSDIST(z)` cumulative) |
| `NORM.INV(probability, mean, standard_dev)`, `NORM.S.INV(probability)` | the x of a cumulative probability |
| `T.DIST(x, deg_freedom, cumulative)` | Student's t distribution (left tail) |
| `T.DIST.2T(x, deg_freedom)`, `T.DIST.RT(x, deg_freedom)` | two-tailed / right-tailed probability |
| `T.INV(probability, deg_freedom)`, `T.INV.2T(probability, deg_freedom)` | the t of a left-tailed / two-tailed probability |
| `T.TEST(array1, array2, tails, type)` | probability of Student's t-test; type 1 paired, 2 equal variances, 3 unequal variances; tails 1 or 2 |
| `CHISQ.DIST(x, deg_freedom, cumulative)`, `CHISQ.DIST.RT(x, deg_freedom)` | chi-squared distribution / right tail |
| `CHISQ.INV(probability, deg_freedom)`, `CHISQ.INV.RT(probability, deg_freedom)` | the x of a left / right tail probability |
| `BINOM.DIST(successes, trials, probability, cumulative)` | binomial distribution |
| `BINOM.INV(trials, probability, alpha)` | the smallest number of successes whose cumulative probability is at least alpha |
| `POISSON.DIST(x, mean, cumulative)` | Poisson distribution |
| `EXPON.DIST(x, lambda, cumulative)` | exponential distribution |
| `CONFIDENCE.NORM(alpha, standard_dev, size)`, `CONFIDENCE.T(...)` | half width of a confidence interval for the mean (normal / t distribution) |

Degrees of freedom and counts are cut to whole numbers. Invalid parameters (a standard
deviation ≤ 0, a probability outside 0…1, ...) give `#NUM!`.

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
| `TEXT(value, format)` | a number as text in a number format code: `0.00`, `#,##0`, `0%`, `0.0E+00`, text in quotes (`0 "pcs"`); dates and times with `yyyy`, `yy`, `mm`, `mmm`, `mmmm`, `dd`, `ddd`, `dddd`, `hh`, `mm`, `ss`, `AM/PM` (`TEXT(A1, "dddd, d mmmm yyyy")`) |
| `SUBSTITUTE(text, old, new, [instance])` | `old` replaced by `new` (all, or only the n-th occurrence) |
| `REPLACE(text, start, count, new)` | `count` characters from `start` replaced |
| `FIND(find, within, [start])` | position of a text (case-sensitive), `#VALUE!` when not found |
| `SEARCH(find, within, [start])` | the same without case, with wildcards `*` `?` |
| `REPT(text, times)` | the text repeated |
| `PROPER(text)` | First Letters Upper Case |
| `VALUE(text)` | a text read as a number (also dates, times, `12%`) |
| `TEXTJOIN(delimiter, ignore_empty, text1, ...)` | the texts joined with the delimiter; ranges allowed |
| `EXACT(text1, text2)` | TRUE when equal, case-sensitive |
| `CHAR(number)`, `CODE(text)` | character of a code 1…255 / code of the first character (Windows-1252) |
| `UNICHAR(number)`, `UNICODE(text)` | the same with Unicode code points |
| `CLEAN(text)` | without control characters |
| `TEXTSPLIT(text, col_delimiter, [row_delimiter], [ignore_empty], [match_mode], [pad_with])` | the text split into columns (and rows) — spills: `TEXTSPLIT("a,b;c,d", ",", ";")` is a 2 × 2 array; several delimiters as an array `{",",";"}`; `ignore_empty` TRUE drops empty pieces; `match_mode` 1 ignores case; short rows are padded with `pad_with` (default `#N/A`) |
| `TEXTBEFORE(text, delimiter, [instance], [match_mode], [match_end], [if_not_found])` | the text before the n-th delimiter (negative n counts from the end); `match_end` 1 treats the end of the text as a delimiter; not found: `if_not_found` or `#N/A` |
| `TEXTAFTER(text, delimiter, [instance], [match_mode], [match_end], [if_not_found])` | the same after the delimiter: `TEXTAFTER("name@host.org", "@")` is `host.org` |
| `REGEXTEST(text, pattern, [case_sensitivity])` | TRUE when the regular expression matches somewhere |
| `REGEXEXTRACT(text, pattern, [return_mode], [case_sensitivity])` | the first match (mode 0), all matches in a column (1, spills), or the capture groups of the first match in a row (2); `#N/A` without a match |
| `REGEXREPLACE(text, pattern, replacement, [occurrence], [case_sensitivity])` | the matches replaced (all, or only the n-th; negative counts from the end); `$1` inserts a group: `REGEXREPLACE(A1, "(\w+) (\w+)", "$2, $1")` |

Regular expressions use the syntax of Rust's `regex` crate (like Perl/PCRE without
look-around and back-references); `case_sensitivity` 1 ignores case; an invalid pattern
gives `#VALUE!`. `TEXTBEFORE`, `TEXTAFTER`, `REGEXTEST` and `REGEXREPLACE` work element by
element on an array of texts.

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
| `XLOOKUP(value, lookup_array, return_array, [if_not_found], [match_mode], [search_mode])` | finds the value in a row/column and returns the matching cell — or the whole row (column) of a wider return array, which spills; several lookup values give one result each |
| `XMATCH(value, lookup_array, [match_mode], [search_mode])` | the position of the value, with the same modes |
| `LOOKUP(value, lookup_vector, [result_vector])` | approximate lookup in an ascending list; without result vector in an array: its first row (if wider than tall, else column) is searched, the last returned |
| `MATCH(value, range, [match_type])` | position of `value` in a row/column |
| `INDEX(range, row, [column])` | the cell at a position |
| `NA()` | the error `#N/A` |
| `CHOOSE(index, value1, ...)` | the index-th value (only that one is calculated; a chosen range works as a range: `SUM(CHOOSE(2, A1:A9, B1:B9))`) |
| `OFFSET(reference, rows, columns, [height], [width])` | the range moved by rows/columns, with another size if given: `SUM(OFFSET(A1, 0, 0, COUNT(A:A), 1))` |
| `INDIRECT(text)` | the reference written in a text: `INDIRECT("B" & 5)`, `INDIRECT("Data!A1:A9")`, a name |
| `ROWS(range)`, `COLUMNS(range)` | number of rows / columns |
| `SUBTOTAL(function, range1, ...)` | an aggregate that leaves out rows hidden by the AutoFilter: function 1 `AVERAGE`, 2 `COUNT`, 3 `COUNTA`, 4 `MAX`, 5 `MIN`, 6 `PRODUCT`, 7 `STDEV`, 8 `STDEVP`, 9 `SUM`, 10 `VAR`, 11 `VARP`; 101–111 the same, also leaving out rows hidden by hand or in a collapsed group. Other `SUBTOTAL`s (and `AGGREGATE`s) in the ranges are skipped, so subtotals do not count twice. Table totals rows and Data › Subtotals use it. |
| `AGGREGATE(function, options, range1, ...)`, `AGGREGATE(function, options, array, k)` | like `SUBTOTAL` with more functions and choices: 1–13 `AVERAGE`, `COUNT`, `COUNTA`, `MAX`, `MIN`, `PRODUCT`, `STDEV.S`, `STDEV.P`, `SUM`, `VAR.S`, `VAR.P`, `MEDIAN`, `MODE.SNGL`; 14–19 `LARGE`, `SMALL`, `PERCENTILE.INC`, `QUARTILE.INC`, `PERCENTILE.EXC`, `QUARTILE.EXC` with `k`. Options: 0 skip nested `SUBTOTAL`/`AGGREGATE`, 1 also hidden rows, 2 also errors, 3 all three, 4 nothing, 5 hidden rows only, 6 errors only, 7 hidden rows and errors: `AGGREGATE(9, 6, B2:B99)` sums past errors |

`OFFSET` and `INDIRECT` are recalculated with every change, since the
cells they read are not known in advance. A reference outside the sheet or text that is no
reference gives `#REF!`.

- `VLOOKUP`/`HLOOKUP` without 4th argument or with TRUE are *approximate*: the list must be
  sorted ascending and the largest value ≤ the searched one is found. Use `FALSE` for an
  exact match.
- `MATCH` type 1 (default): largest value ≤ in an ascending list; 0: exact; −1: smallest
  value ≥ in a descending list.
- `XLOOKUP`/`XMATCH` match mode 0 (default): exact, without wildcards; −1: exact or the
  next smaller value; 1: exact or the next larger; 2: wildcards `*` `?` (`~` escapes). The
  list need not be sorted. Search mode 1 (default): first to last; −1: last to first (the
  last match); 2 / −2: binary search in sorted data (gives the same results here).
- Text is compared without case. Not found gives `#N/A` (`XLOOKUP`: `if_not_found`).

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
| `XIRR(values, dates, [guess])` | internal rate of return of payments on given dates (days / 365) |
| `MIRR(values, finance_rate, reinvest_rate)` | modified internal rate of return: payments financed at one rate, returns reinvested at the other |
| `IPMT(rate, period, periods, present_value, [future_value], [type])` | the interest part of the payment in `period` |
| `PPMT(rate, period, periods, present_value, [future_value], [type])` | the principal part of that payment (`IPMT + PPMT = PMT`) |
| `CUMIPMT(rate, periods, present_value, start, end, type)`, `CUMPRINC(...)` | interest / principal paid from period `start` to `end` |
| `SLN(cost, salvage, life)` | straight-line depreciation per period |
| `SYD(cost, salvage, life, period)` | sum-of-years' digits depreciation |
| `DB(cost, salvage, life, period, [months])` | fixed-declining balance depreciation (the first year has `months` months, default 12) |
| `DDB(cost, salvage, life, period, [factor])` | double-declining balance depreciation (or another `factor`), never below the salvage value |
| `EFFECT(nominal_rate, periods_per_year)`, `NOMINAL(effective_rate, periods_per_year)` | effective ↔ nominal annual interest rate |
| `RRI(periods, present_value, future_value)` | the interest rate for growth from one value to another |
| `PDURATION(rate, present_value, future_value)` | the periods needed for that growth |
| `FVSCHEDULE(principal, rates)` | the principal grown by a series of rates |

Money paid out is negative: `=PMT(5%/12, 360, 200000)` is −1073.64. `type` 1
means payments at the start of each period.

`TODAY` and `NOW` are recalculated with every change in the workbook.
