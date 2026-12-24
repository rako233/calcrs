# Function reference

Each entry shows the function's signature, what it does, its arguments and an example.

- In a signature `[x]` marks an argument that may be left out, and `...` means that more of the same
  kind may follow.
- Several names above one entry are the same function; the others are older names or the ones Python
  uses.
- Upper and lower case do not matter in function names. A wrong number of arguments gives `#VALUE!`,
  an unknown name `#NAME?`.
- An error in an argument becomes the result, unless the entry says otherwise.
- Most functions of single values work element by element on ranges: `=SIN(A1:A10)` spills ten
  sines.

More examples are in the `examples/functions-*.sheet.yaml` workbooks, which have a sheet for every
function (see [examples](../examples/README.md)). While you type a formula, the status line shows
the signature too (see [Formula help](formulas.md#formula-help-while-typing)).

## All functions

- **[Math](#math)**: [SUM](#sum), [AVERAGE](#average), [MIN](#min), [MAX](#max), [COUNT](#count),
  [ABS](#abs-fabs), [FABS](#abs-fabs), [ROUND](#round), [ROUNDUP](#roundup),
  [ROUNDDOWN](#rounddown), [INT](#int), [TRUNC](#trunc), [CEILING](#ceiling-ceil),
  [CEIL](#ceiling-ceil), [FLOOR](#floor), [MROUND](#mround), [EVEN](#even), [ODD](#odd),
  [SIGN](#sign), [MOD](#mod), [FMOD](#fmod), [REMAINDER](#remainder), [QUOTIENT](#quotient),
  [PRODUCT](#product-prod), [PROD](#product-prod), [SUMPRODUCT](#sumproduct-sumprod),
  [SUMPROD](#sumproduct-sumprod), [SUMSQ](#sumsq), [SQRT](#sqrt), [POWER](#power-pow),
  [POW](#power-pow), [EXP](#exp), [LN](#ln), [LOG](#log), [LOG10](#log10), [LOG2](#log2),
  [LOG1P](#log1p), [EXPM1](#expm1), [EXP2](#exp2), [CBRT](#cbrt), [SQRTPI](#sqrtpi),
  [ISQRT](#isqrt), [PI](#pi), [E](#e), [TAU](#tau), [HYPOT](#hypot), [DIST](#dist), [FSUM](#fsum),
  [FMA](#fma), [FACT](#fact-factorial), [FACTORIAL](#fact-factorial), [FACTDOUBLE](#factdouble),
  [COMBIN](#combin-comb), [COMB](#combin-comb), [COMBINA](#combina), [PERMUT](#permut-perm),
  [PERM](#permut-perm), [PERMUTATIONA](#permutationa), [GCD](#gcd), [LCM](#lcm),
  [COPYSIGN](#copysign), [LDEXP](#ldexp), [FREXP](#frexp), [MODF](#modf), [NEXTAFTER](#nextafter),
  [ULP](#ulp), [ISCLOSE](#isclose), [ERF](#erf-erfprecise), [ERF.PRECISE](#erf-erfprecise),
  [ERFC](#erfc-erfcprecise), [ERFC.PRECISE](#erfc-erfcprecise)
- **[Trigonometry](#trigonometry)**: [SIN](#sin), [COS](#cos), [TAN](#tan), [ASIN](#asin),
  [ACOS](#acos), [ATAN](#atan), [ATAN2](#atan2), [SEC](#sec), [CSC](#csc), [COT](#cot),
  [ACOT](#acot), [DEGREES](#degrees), [RADIANS](#radians), [SINH](#sinh), [COSH](#cosh),
  [TANH](#tanh), [ASINH](#asinh), [ACOSH](#acosh), [ATANH](#atanh), [SECH](#sech), [CSCH](#csch),
  [COTH](#coth), [ACOTH](#acoth)
- [Python's `math` module](#pythons-math-module)
- **[Statistics](#statistics)**: [MEDIAN](#median), [MODE.SNGL](#modesngl-mode),
  [MODE](#modesngl-mode), [GEOMEAN](#geomean), [HARMEAN](#harmean), [LARGE](#large),
  [SMALL](#small), [RANK](#rank), [PERCENTILE.INC](#percentileinc-percentile),
  [PERCENTILE](#percentileinc-percentile), [PERCENTILE.EXC](#percentileexc),
  [QUARTILE.INC](#quartileinc-quartile), [QUARTILE](#quartileinc-quartile),
  [QUARTILE.EXC](#quartileexc), [PERCENTRANK.INC](#percentrankinc-percentrank),
  [PERCENTRANK](#percentrankinc-percentrank), [PERCENTRANK.EXC](#percentrankexc),
  [STDEV.S](#stdevs-stdev), [STDEV](#stdevs-stdev), [STDEV.P](#stdevp-stdevp),
  [STDEVP](#stdevp-stdevp), [VAR.S](#vars-var), [VAR](#vars-var), [VAR.P](#varp-varp),
  [VARP](#varp-varp), [AVEDEV](#avedev), [DEVSQ](#devsq), [SKEW](#skew), [SKEW.P](#skewp),
  [KURT](#kurt), [STANDARDIZE](#standardize), [CORREL](#correl), [COVARIANCE.P](#covariancep-covar),
  [COVAR](#covariancep-covar), [COVARIANCE.S](#covariances), [SLOPE](#slope),
  [INTERCEPT](#intercept), [RSQ](#rsq), [FORECAST.LINEAR](#forecastlinear-forecast),
  [FORECAST](#forecastlinear-forecast), [TREND](#trend), [GROWTH](#growth), [GAMMA](#gamma),
  [GAMMALN](#gammaln-gammalnprecise-lgamma), [GAMMALN.PRECISE](#gammaln-gammalnprecise-lgamma),
  [LGAMMA](#gammaln-gammalnprecise-lgamma)
- **[Distributions](#distributions)**: [NORM.DIST](#normdist-normdist),
  [NORMDIST](#normdist-normdist), [NORM.S.DIST](#normsdist-normsdist),
  [NORMSDIST](#normsdist-normsdist), [NORM.INV](#norminv-norminv), [NORMINV](#norminv-norminv),
  [NORM.S.INV](#normsinv-normsinv), [NORMSINV](#normsinv-normsinv),
  [CONFIDENCE.NORM](#confidencenorm-confidence), [CONFIDENCE](#confidencenorm-confidence),
  [CONFIDENCE.T](#confidencet), [T.DIST](#tdist), [T.DIST.RT](#tdistrt), [T.DIST.2T](#tdist2t),
  [TDIST](#tdist-1), [T.INV](#tinv), [T.INV.2T](#tinv2t-tinv), [TINV](#tinv2t-tinv),
  [T.TEST](#ttest-ttest), [TTEST](#ttest-ttest), [CHISQ.DIST](#chisqdist),
  [CHISQ.DIST.RT](#chisqdistrt-chidist), [CHIDIST](#chisqdistrt-chidist), [CHISQ.INV](#chisqinv),
  [CHISQ.INV.RT](#chisqinvrt-chiinv), [CHIINV](#chisqinvrt-chiinv),
  [BINOM.DIST](#binomdist-binomdist), [BINOMDIST](#binomdist-binomdist),
  [BINOM.INV](#binominv-critbinom), [CRITBINOM](#binominv-critbinom),
  [POISSON.DIST](#poissondist-poisson), [POISSON](#poissondist-poisson),
  [EXPON.DIST](#expondist-expondist), [EXPONDIST](#expondist-expondist)
- **[Logic](#logic)**: [IF](#if), [IFS](#ifs), [SWITCH](#switch), [AND](#and), [OR](#or),
  [NOT](#not), [IFERROR](#iferror), [IFNA](#ifna)
- **[Text](#text)**: [CONCAT](#concat), [TEXTJOIN](#textjoin), [LEN](#len), [LEFT](#left),
  [RIGHT](#right), [MID](#mid), [UPPER](#upper), [LOWER](#lower), [PROPER](#proper), [TRIM](#trim),
  [CLEAN](#clean), [SUBSTITUTE](#substitute), [REPLACE](#replace), [FIND](#find), [SEARCH](#search),
  [EXACT](#exact), [REPT](#rept), [TEXT](#text-1), [VALUE](#value), [CHAR](#char), [CODE](#code),
  [UNICHAR](#unichar), [UNICODE](#unicode), [TEXTBEFORE](#textbefore), [TEXTAFTER](#textafter),
  [TEXTSPLIT](#textsplit), [REGEXTEST](#regextest), [REGEXEXTRACT](#regexextract),
  [REGEXREPLACE](#regexreplace)
- **[Conditional counting and sums](#conditional-counting-and-sums)**: [SUMIF](#sumif),
  [COUNTIF](#countif), [AVERAGEIF](#averageif), [SUMIFS](#sumifs), [COUNTIFS](#countifs),
  [AVERAGEIFS](#averageifs), [MAXIFS](#maxifs), [MINIFS](#minifs), [COUNTA](#counta),
  [COUNTBLANK](#countblank), [SUBTOTAL](#subtotal), [AGGREGATE](#aggregate)
- **[Lookup](#lookup)**: [XLOOKUP](#xlookup), [XMATCH](#xmatch), [VLOOKUP](#vlookup),
  [HLOOKUP](#hlookup), [LOOKUP](#lookup-1), [MATCH](#match), [INDEX](#index), [CHOOSE](#choose),
  [OFFSET](#offset), [INDIRECT](#indirect), [ROW](#row), [COLUMN](#column), [ROWS](#rows),
  [COLUMNS](#columns)
- **[Dynamic arrays](#dynamic-arrays)**: [SEQUENCE](#sequence), [TRANSPOSE](#transpose),
  [SORT](#sort), [SORTBY](#sortby), [FILTER](#filter), [UNIQUE](#unique), [TAKE](#take),
  [DROP](#drop), [CHOOSECOLS](#choosecols), [CHOOSEROWS](#chooserows), [VSTACK](#vstack),
  [HSTACK](#hstack), [TOCOL](#tocol), [TOROW](#torow)
- **[LET and LAMBDA](#let-and-lambda)**: [LET](#let), [LAMBDA](#lambda), [MAP](#map),
  [REDUCE](#reduce), [SCAN](#scan), [BYROW](#byrow), [BYCOL](#bycol), [MAKEARRAY](#makearray)
- **[Information](#information)**: [ISBLANK](#isblank), [ISNUMBER](#isnumber), [ISTEXT](#istext),
  [ISERROR](#iserror), [ISEVEN](#iseven), [ISODD](#isodd), [NA](#na)
- **[Date and time](#date-and-time)**: [TODAY](#today), [NOW](#now), [DATE](#date), [TIME](#time),
  [YEAR](#year), [MONTH](#month), [DAY](#day), [HOUR](#hour), [MINUTE](#minute), [SECOND](#second),
  [WEEKDAY](#weekday), [WEEKNUM](#weeknum), [ISOWEEKNUM](#isoweeknum), [EDATE](#edate),
  [EOMONTH](#eomonth), [DAYS](#days), [DATEDIF](#datedif), [NETWORKDAYS](#networkdays),
  [WORKDAY](#workday), [DATEVALUE](#datevalue), [TIMEVALUE](#timevalue)
- **[Finance](#finance)**: [PMT](#pmt), [IPMT](#ipmt), [PPMT](#ppmt), [CUMIPMT](#cumipmt),
  [CUMPRINC](#cumprinc), [FV](#fv), [PV](#pv), [RATE](#rate), [NPER](#nper), [NPV](#npv),
  [XNPV](#xnpv), [IRR](#irr), [XIRR](#xirr), [MIRR](#mirr), [EFFECT](#effect), [NOMINAL](#nominal),
  [RRI](#rri), [PDURATION](#pduration), [FVSCHEDULE](#fvschedule), [SLN](#sln), [SYD](#syd),
  [DB](#db), [DDB](#ddb)

## Example data

The examples use the cells of these two tables, which lie on the same sheet. F4 is empty.

|   | A | B | C | D | E | F |
|---|---|---|---|---|---|---|
| 1 | Name | Team | Start | Score | Hours | Bonus |
| 2 | Anna | East | 2024-03-01 | 72 | 5 | 100 |
| 3 | Ben | West | 2023-09-15 | 85 | 8 | 250 |
| 4 | Cleo | East | 2025-01-10 | 90 | 9 |  |
| 5 | Dan | North | 2022-06-20 | 64 | 3 | n/a |
| 6 | Eve | West | 2024-11-04 | 85 | 7 | 250 |
| 7 | Finn | East | 2023-02-28 | 78 | 6 | 150 |

|   | H | I |
|---|---|---|
| 1 | Cash flow | Date |
| 2 | -10000 | 2026-01-01 |
| 3 | 2750 | 2026-03-01 |
| 4 | 4250 | 2026-10-30 |
| 5 | 3250 | 2027-02-15 |
| 6 | 2750 | 2027-04-01 |

## Math

### SUM

```
SUM(number1, [number2], ...)
```

Adds numbers.

**Arguments**

- `number1`, `number2`, ...: numbers, cells or ranges. In ranges only numbers count: text,
  TRUE/FALSE and empty cells are skipped

**Example**

- `=SUM(E2:E7)` → `38` (all hours together)
- `=SUM(F2:F7)` → `750` (the empty cell and the text `n/a` are skipped)

### AVERAGE

```
AVERAGE(number1, [number2], ...)
```

The arithmetic mean: the sum divided by how many numbers there are. Without any number the result is
`#DIV/0!`.

**Arguments**

- `number1`, `number2`, ...: numbers, cells or ranges. In ranges only numbers count: text,
  TRUE/FALSE and empty cells are skipped

**Example**

- `=AVERAGE(D2:D7)` → `79` (the mean score)

### MIN

```
MIN(number1, [number2], ...)
```

The smallest number; 0 when there are no numbers.

**Arguments**

- `number1`, `number2`, ...: numbers, cells or ranges. In ranges only numbers count: text,
  TRUE/FALSE and empty cells are skipped

**Example**

- `=MIN(D2:D7)` → `64` (the lowest score)

### MAX

```
MAX(number1, [number2], ...)
```

The largest number; 0 when there are no numbers.

**Arguments**

- `number1`, `number2`, ...: numbers, cells or ranges. In ranges only numbers count: text,
  TRUE/FALSE and empty cells are skipped

**Example**

- `=MAX(D2:D7)` → `90` (the highest score)
- `=MAX(D2:D7, 100)` → `100` (ranges and single values can be mixed)

### COUNT

```
COUNT(value1, [value2], ...)
```

Counts the numbers. Dates and times are numbers too; text, TRUE/FALSE, errors and empty cells in
ranges do not count. To count everything that is not empty use `COUNTA`.

**Arguments**

- `value1`, `value2`, ...: values, cells or ranges

**Example**

- `=COUNT(F2:F7)` → `4` (six cells, but one is empty and one holds text)

### ABS, FABS

```
ABS(number)
FABS(number)
```

The absolute value: the number without its sign.

**Arguments**

- `number`: the number

**Example**

- `=ABS(-7.5)` → `7.5`

### ROUND

```
ROUND(number, [digits])
```

Rounds to a number of decimals. Halves go away from zero.

**Arguments**

- `number`: the number to round
- `digits` (optional): how many decimals to keep, default 0; negative values round to tens (-1),
  hundreds (-2) and so on

**Example**

- `=ROUND(2.675, 2)` → `2.68`
- `=ROUND(1234.5, -2)` → `1200` (to hundreds)

### ROUNDUP

```
ROUNDUP(number, [digits])
```

Rounds away from zero, however small the rest is.

**Arguments**

- `number`: the number to round
- `digits` (optional): how many decimals to keep, default 0; negative values round to tens,
  hundreds, ...

**Example**

- `=ROUNDUP(3.141, 2)` → `3.15`
- `=ROUNDUP(-3.141, 1)` → `-3.2` (away from zero, so further down)

### ROUNDDOWN

```
ROUNDDOWN(number, [digits])
```

Rounds towards zero: the digits that are not kept are cut off.

**Arguments**

- `number`: the number to round
- `digits` (optional): how many decimals to keep, default 0; negative values round to tens,
  hundreds, ...

**Example**

- `=ROUNDDOWN(3.149, 2)` → `3.14`
- `=ROUNDDOWN(1999, -3)` → `1000`

### INT

```
INT(number)
```

Rounds down to a whole number. Negative numbers go further down; `TRUNC` cuts towards zero instead.

**Arguments**

- `number`: the number to round

**Example**

- `=INT(8.9)` → `8`
- `=INT(-8.1)` → `-9`

### TRUNC

```
TRUNC(number, [digits])
```

Cuts digits off, towards zero.

**Arguments**

- `number`: the number to cut
- `digits` (optional): how many decimals to keep, default 0; may be negative

**Example**

- `=TRUNC(-8.97)` → `-8` (`INT` would give −9)
- `=TRUNC(3.14159, 2)` → `3.14`

### CEILING, CEIL

```
CEILING(number, [significance])
CEIL(number, [significance])
```

Rounds up to a multiple of a number.

**Arguments**

- `number`: the number to round
- `significance` (optional): the multiple, default 1. A negative one is only allowed for negative
  numbers (`#NUM!` otherwise) and rounds away from zero

**Example**

- `=CEILING(4.3)` → `5`
- `=CEILING(23, 5)` → `25` (the next multiple of 5)

### FLOOR

```
FLOOR(number, [significance])
```

Rounds down to a multiple of a number.

**Arguments**

- `number`: the number to round
- `significance` (optional): the multiple, default 1. A negative one is only allowed for negative
  numbers (`#NUM!` otherwise) and rounds towards zero

**Example**

- `=FLOOR(23, 5)` → `20`
- `=FLOOR(4.79, 0.25)` → `4.75` (down to a quarter)

### MROUND

```
MROUND(number, multiple)
```

Rounds to the nearest multiple; halves go away from zero.

**Arguments**

- `number`: the number to round
- `multiple`: the multiple; it needs the same sign as `number` (`#NUM!` otherwise)

**Example**

- `=MROUND(10, 3)` → `9`
- `=MROUND(7.38, 0.05)` → `7.4` (to five cents)

### EVEN

```
EVEN(number)
```

Rounds away from zero to the next even whole number.

**Arguments**

- `number`: the number to round

**Example**

- `=EVEN(1.5)` → `2`
- `=EVEN(3)` → `4`

### ODD

```
ODD(number)
```

Rounds away from zero to the next odd whole number.

**Arguments**

- `number`: the number to round

**Example**

- `=ODD(2)` → `3`

### SIGN

```
SIGN(number)
```

The sign of a number: 1 when it is positive, −1 when it is negative, 0 for zero.

**Arguments**

- `number`: the number

**Example**

- `=SIGN(-12)` → `-1`

### MOD

```
MOD(number, divisor)
```

The remainder of a division. The result has the sign of the divisor; `FMOD` keeps the sign of the
number.

**Arguments**

- `number`: the number to divide
- `divisor`: what to divide by (`#DIV/0!` for 0)

**Example**

- `=MOD(10, 3)` → `1`
- `=MOD(-10, 3)` → `2`

### FMOD

```
FMOD(x, y)
```

The remainder of a division with the sign of the first number.

**Arguments**

- `x`: the number to divide
- `y`: what to divide by (`#DIV/0!` for 0)

**Example**

- `=FMOD(-10, 3)` → `-1` (`MOD` would give 2)

### REMAINDER

```
REMAINDER(x, y)
```

The IEEE remainder: the distance from the nearest multiple, so it can be negative.

**Arguments**

- `x`: the number to divide
- `y`: what to divide by (`#DIV/0!` for 0)

**Example**

- `=REMAINDER(11, 3)` → `-1` (12 is the nearest multiple of 3)

### QUOTIENT

```
QUOTIENT(numerator, denominator)
```

The whole part of a division, without the remainder.

**Arguments**

- `numerator`: the number to divide
- `denominator`: what to divide by (`#DIV/0!` for 0)

**Example**

- `=QUOTIENT(17, 5)` → `3`

### PRODUCT, PROD

```
PRODUCT(number1, [number2], ...)
PROD(number1, [number2], ...)
```

Multiplies numbers.

**Arguments**

- `number1`, `number2`, ...: numbers, cells or ranges. In ranges only numbers count: text,
  TRUE/FALSE and empty cells are skipped

**Example**

- `=PRODUCT(2, 3, 4)` → `24`

### SUMPRODUCT, SUMPROD

```
SUMPRODUCT(array1, [array2], ...)
SUMPROD(array1, [array2], ...)
```

Multiplies the matching cells of several ranges and adds up the products. Text and empty cells count
as 0.

**Arguments**

- `array1`, `array2`, ...: ranges or arrays of the same shape (`#VALUE!` otherwise)

**Example**

- `=SUMPRODUCT(D2:D7, E2:E7)` → `3105` (score times hours, added up)
- `=SUMPRODUCT((B2:B7="East") * E2:E7)` → `20` (a condition gives 1 or 0, so only the hours of team East count)

### SUMSQ

```
SUMSQ(number1, [number2], ...)
```

Adds the squares of numbers.

**Arguments**

- `number1`, `number2`, ...: numbers, cells or ranges. In ranges only numbers count: text,
  TRUE/FALSE and empty cells are skipped

**Example**

- `=SUMSQ(3, 4)` → `25` (9 + 16)

### SQRT

```
SQRT(number)
```

The square root.

**Arguments**

- `number`: a number that is not negative (`#NUM!` otherwise)

**Example**

- `=SQRT(16)` → `4`

### POWER, POW

```
POWER(number, power)
POW(number, power)
```

Raises a number to a power, like the operator `^`.

**Arguments**

- `number`: the base
- `power`: the exponent; fractions give roots

**Example**

- `=POWER(2, 10)` → `1024`
- `=POWER(27, 1/3)` → `3` (the cube root)

### EXP

```
EXP(number)
```

e = 2.71828… raised to a power; the opposite of `LN`.

**Arguments**

- `number`: the exponent

**Example**

- `=EXP(1)` → `2.7182818285`

### LN

```
LN(number)
```

The natural logarithm (base e).

**Arguments**

- `number`: a positive number (`#NUM!` otherwise)

**Example**

- `=LN(10)` → `2.302585093`

### LOG

```
LOG(number, [base])
```

The logarithm to any base.

**Arguments**

- `number`: a positive number (`#NUM!` otherwise)
- `base` (optional): the base, default 10; positive and not 1

**Example**

- `=LOG(1000)` → `3`
- `=LOG(8, 2)` → `3`

### LOG10

```
LOG10(number)
```

The logarithm to base 10.

**Arguments**

- `number`: a positive number (`#NUM!` otherwise)

**Example**

- `=LOG10(0.01)` → `-2`

### LOG2

```
LOG2(number)
```

The logarithm to base 2.

**Arguments**

- `number`: a positive number (`#NUM!` otherwise)

**Example**

- `=LOG2(1024)` → `10`

### LOG1P

```
LOG1P(number)
```

The natural logarithm of 1 + x, exact also when x is tiny.

**Arguments**

- `number`: x, greater than −1 (`#NUM!` otherwise)

**Example**

- `=LOG1P(0.05)` → `0.0487901642`

### EXPM1

```
EXPM1(number)
```

e raised to a power, minus 1. For tiny exponents it is more exact than `EXP(x) - 1`.

**Arguments**

- `number`: the exponent

**Example**

- `=EXPM1(0.05)` → `0.0512710964`

### EXP2

```
EXP2(number)
```

2 raised to a power.

**Arguments**

- `number`: the exponent

**Example**

- `=EXP2(10)` → `1024`

### CBRT

```
CBRT(number)
```

The cube root, also of negative numbers.

**Arguments**

- `number`: the number

**Example**

- `=CBRT(-8)` → `-2`

### SQRTPI

```
SQRTPI(number)
```

The square root of a number multiplied by π.

**Arguments**

- `number`: a number that is not negative (`#NUM!` otherwise)

**Example**

- `=SQRTPI(1)` → `1.7724538509` (√π)

### ISQRT

```
ISQRT(number)
```

The square root rounded down to a whole number, without floating point errors.

**Arguments**

- `number`: a number that is not negative (`#NUM!` otherwise); decimals are cut off

**Example**

- `=ISQRT(10)` → `3`

### PI

```
PI()
```

The number π.

**Arguments:** none

**Example**

- `=PI() * 2^2` → `12.5663706144` (the area of a circle with radius 2)

### E

```
E()
```

Euler's number e.

**Arguments:** none

**Example**

- `=E()` → `2.7182818285`

### TAU

```
TAU()
```

τ = 2π, a full circle in radians.

**Arguments:** none

**Example**

- `=TAU()` → `6.2831853072`

### HYPOT

```
HYPOT(number1, [number2], ...)
```

The length of a vector: the square root of the sum of the squares. With two numbers it is the long
side of a right-angled triangle.

**Arguments**

- `number1`, `number2`, ...: numbers, cells or ranges. In ranges only numbers count: text,
  TRUE/FALSE and empty cells are skipped

**Example**

- `=HYPOT(3, 4)` → `5`

### DIST

```
DIST(p, q)
```

The straight distance between two points.

**Arguments**

- `p`: the coordinates of the first point: a range or an array
- `q`: the coordinates of the second point, as many as in `p` (`#VALUE!` otherwise)

**Example**

- `=DIST({0, 0}, {3, 4})` → `5`

### FSUM

```
FSUM(number1, [number2], ...)
```

Adds numbers with a single rounding at the end. `SUM` rounds at every step, so small numbers can get
lost beside huge ones.

**Arguments**

- `number1`, `number2`, ...: numbers, cells or ranges. In ranges only numbers count: text,
  TRUE/FALSE and empty cells are skipped

**Example**

- `=FSUM(1E+16, 1, -1E+16)` → `1` (`SUM` gives 0 here)

### FMA

```
FMA(x, y, z)
```

x · y + z, rounded only once.

**Arguments**

- `x`: the first factor
- `y`: the second factor
- `z`: the number to add

**Example**

- `=FMA(2, 3, 4)` → `10`

### FACT, FACTORIAL

```
FACT(number)
FACTORIAL(number)
```

The factorial n! = 1 · 2 · … · n: in how many orders n things can be arranged.

**Arguments**

- `number`: a number from 0 to 170 (`#NUM!` otherwise); decimals are cut off

**Example**

- `=FACT(5)` → `120`

### FACTDOUBLE

```
FACTDOUBLE(number)
```

The double factorial n!! = n · (n−2) · (n−4) · …

**Arguments**

- `number`: a number from −1 to 300 (`#NUM!` otherwise); decimals are cut off

**Example**

- `=FACTDOUBLE(7)` → `105` (7 · 5 · 3)

### COMBIN, COMB

```
COMBIN(number, number_chosen)
COMB(n, k)
```

Combinations: in how many ways k things can be chosen from n when the order does not matter.

**Arguments**

- `number`, `n`: how many things there are
- `number_chosen`, `k`: how many are chosen, at most as many as there are (`#NUM!` otherwise)

**Example**

- `=COMBIN(49, 6)` → `13983816` (six numbers out of 49)

### COMBINA

```
COMBINA(number, number_chosen)
```

Combinations with repetition: the same thing may be chosen more than once.

**Arguments**

- `number`: how many things there are
- `number_chosen`: how many are chosen

**Example**

- `=COMBINA(4, 3)` → `20`

### PERMUT, PERM

```
PERMUT(number, number_chosen)
PERM(n, [k])
```

Permutations: in how many ways k things can be chosen from n when the order matters.

**Arguments**

- `number`, `n`: how many things there are
- `number_chosen`, `k`: how many are chosen, at most as many as there are (`#NUM!` otherwise).
  `PERM` may leave it out: then all are chosen, which gives n!

**Example**

- `=PERMUT(10, 3)` → `720` (the first three places in a race of ten)
- `=PERM(4)` → `24`

### PERMUTATIONA

```
PERMUTATIONA(number, number_chosen)
```

Permutations with repetition: n to the power k.

**Arguments**

- `number`: how many things there are
- `number_chosen`: how many are chosen

**Example**

- `=PERMUTATIONA(10, 4)` → `10000` (the codes of a lock with four digits)

### GCD

```
GCD(number1, [number2], ...)
```

The greatest common divisor: the largest whole number that divides all the numbers.

**Arguments**

- `number1`, `number2`, ...: numbers, cells or ranges, not negative (`#NUM!` otherwise); decimals
  are cut off

**Example**

- `=GCD(24, 36, 60)` → `12`

### LCM

```
LCM(number1, [number2], ...)
```

The least common multiple: the smallest whole number that all the numbers divide.

**Arguments**

- `number1`, `number2`, ...: numbers, cells or ranges, not negative (`#NUM!` otherwise); decimals
  are cut off

**Example**

- `=LCM(4, 6, 10)` → `60`

### COPYSIGN

```
COPYSIGN(x, y)
```

A number with the sign of another one.

**Arguments**

- `x`: the number
- `y`: the number whose sign is taken

**Example**

- `=COPYSIGN(5, -0.1)` → `-5`

### LDEXP

```
LDEXP(x, i)
```

x multiplied by 2 to the power i; the opposite of `FREXP`.

**Arguments**

- `x`: the number
- `i`: the exponent, a whole number

**Example**

- `=LDEXP(0.75, 4)` → `12`

### FREXP

```
FREXP(x)
```

Splits a number into a mantissa m and an exponent e, so that x = m · 2ᵉ with m from 0.5 to 1. The
result takes two cells side by side.

**Arguments**

- `x`: the number

**Example**

- `=FREXP(12)` → `{0.75, 4}` (0.75 · 2⁴)

### MODF

```
MODF(x)
```

Splits a number into its fractional and its whole part, two cells side by side.

**Arguments**

- `x`: the number

**Example**

- `=MODF(3.75)` → `{0.75, 3}`

### NEXTAFTER

```
NEXTAFTER(x, y, [steps])
```

The next number the computer can store after x in the direction of y.

**Arguments**

- `x`: the start
- `y`: the direction
- `steps` (optional): how many numbers to go on, default 1; at most 1,000,000

**Example**

- `=NEXTAFTER(1, 2) - 1` → `2.220446049250313e-16` (the gap right after 1)

### ULP

```
ULP(x)
```

The distance from a number to the next larger one the computer can store.

**Arguments**

- `x`: the number

**Example**

- `=ULP(1)` → `2.220446049250313e-16`

### ISCLOSE

```
ISCLOSE(a, b, [rel_tol], [abs_tol])
```

TRUE when two numbers are equal within a tolerance. Useful for results of calculations with
decimals, which often differ in the last digits.

**Arguments**

- `a`: the first number
- `b`: the second number
- `rel_tol` (optional): the allowed difference relative to the larger number, default 1e-9
- `abs_tol` (optional): the smallest difference that is always allowed, default 0; needed for
  comparisons with 0

**Example**

- `=ISCLOSE(1/3, 0.3333, 0.001)` → `TRUE`

### ERF, ERF.PRECISE

```
ERF(lower_limit, [upper_limit])
ERF.PRECISE(x)
```

The error function, used in statistics and physics. With two limits: the difference between them.

**Arguments**

- `lower_limit`, `x`: the lower limit; with a single argument the integral goes from 0 to it
- `upper_limit` (optional): the upper limit (only `ERF`)

**Example**

- `=ERF(1)` → `0.8427007929`
- `=ERF(0.5, 1)` → `0.3222009151`

### ERFC, ERFC.PRECISE

```
ERFC(x)
ERFC.PRECISE(x)
```

The complementary error function 1 − `ERF(x)`, exact also for large x.

**Arguments**

- `x`: the lower limit of the integral

**Example**

- `=ERFC(1)` → `0.1572992071`

## Trigonometry

Angles are in radians: a full circle is 2π. `RADIANS` converts from degrees and `DEGREES` back.

### SIN

```
SIN(number)
```

The sine of an angle.

**Arguments**

- `number`: the angle in radians

**Example**

- `=SIN(RADIANS(30))` → `0.5`

### COS

```
COS(number)
```

The cosine of an angle.

**Arguments**

- `number`: the angle in radians

**Example**

- `=COS(RADIANS(60))` → `0.5`

### TAN

```
TAN(number)
```

The tangent of an angle.

**Arguments**

- `number`: the angle in radians

**Example**

- `=TAN(RADIANS(45))` → `1`

### ASIN

```
ASIN(number)
```

The arc sine: the angle with this sine, from −π/2 to π/2.

**Arguments**

- `number`: the sine, from −1 to 1 (`#NUM!` otherwise)

**Example**

- `=DEGREES(ASIN(0.5))` → `30`

### ACOS

```
ACOS(number)
```

The arc cosine: the angle with this cosine, from 0 to π.

**Arguments**

- `number`: the cosine, from −1 to 1 (`#NUM!` otherwise)

**Example**

- `=DEGREES(ACOS(0.5))` → `60`

### ATAN

```
ATAN(number)
```

The arc tangent: the angle with this tangent, from −π/2 to π/2.

**Arguments**

- `number`: the tangent

**Example**

- `=DEGREES(ATAN(1))` → `45`

### ATAN2

```
ATAN2(x_num, y_num)
```

The angle between the x axis and the line to a point, from −π to π. Note the order: x comes first,
while Python's `atan2` takes y first.

**Arguments**

- `x_num`: the x coordinate
- `y_num`: the y coordinate; both 0 gives `#DIV/0!`

**Example**

- `=DEGREES(ATAN2(-1, 1))` → `135` (up and to the left)

### SEC

```
SEC(number)
```

The secant 1 / cos.

**Arguments**

- `number`: the angle in radians

**Example**

- `=SEC(RADIANS(60))` → `2`

### CSC

```
CSC(number)
```

The cosecant 1 / sin.

**Arguments**

- `number`: the angle in radians (`#DIV/0!` for 0)

**Example**

- `=CSC(RADIANS(30))` → `2`

### COT

```
COT(number)
```

The cotangent cos / sin.

**Arguments**

- `number`: the angle in radians (`#DIV/0!` for 0)

**Example**

- `=COT(RADIANS(45))` → `1`

### ACOT

```
ACOT(number)
```

The arc cotangent: the angle with this cotangent, from 0 to π.

**Arguments**

- `number`: the cotangent

**Example**

- `=DEGREES(ACOT(1))` → `45`

### DEGREES

```
DEGREES(angle)
```

Converts an angle from radians to degrees.

**Arguments**

- `angle`: the angle in radians

**Example**

- `=DEGREES(PI())` → `180`

### RADIANS

```
RADIANS(angle)
```

Converts an angle from degrees to radians.

**Arguments**

- `angle`: the angle in degrees

**Example**

- `=RADIANS(180)` → `3.1415926536`

### SINH

```
SINH(number)
```

The hyperbolic sine.

**Arguments**

- `number`: any number

**Example**

- `=SINH(1)` → `1.1752011936`

### COSH

```
COSH(number)
```

The hyperbolic cosine, the shape of a hanging chain.

**Arguments**

- `number`: any number

**Example**

- `=COSH(1)` → `1.5430806348`

### TANH

```
TANH(number)
```

The hyperbolic tangent; the result lies between −1 and 1.

**Arguments**

- `number`: any number

**Example**

- `=TANH(0.5)` → `0.4621171573`

### ASINH

```
ASINH(number)
```

The inverse of the hyperbolic sine.

**Arguments**

- `number`: any number

**Example**

- `=ASINH(1)` → `0.881373587`

### ACOSH

```
ACOSH(number)
```

The inverse of the hyperbolic cosine.

**Arguments**

- `number`: a number of at least 1 (`#NUM!` otherwise)

**Example**

- `=ACOSH(2)` → `1.3169578969`

### ATANH

```
ATANH(number)
```

The inverse of the hyperbolic tangent.

**Arguments**

- `number`: a number between −1 and 1, without the ends (`#NUM!` otherwise)

**Example**

- `=ATANH(0.5)` → `0.5493061443`

### SECH

```
SECH(number)
```

The hyperbolic secant 1 / cosh.

**Arguments**

- `number`: any number

**Example**

- `=SECH(1)` → `0.6480542737`

### CSCH

```
CSCH(number)
```

The hyperbolic cosecant 1 / sinh.

**Arguments**

- `number`: any number but 0 (`#DIV/0!`)

**Example**

- `=CSCH(1)` → `0.8509181282`

### COTH

```
COTH(number)
```

The hyperbolic cotangent 1 / tanh.

**Arguments**

- `number`: any number but 0 (`#DIV/0!`)

**Example**

- `=COTH(1)` → `1.3130352855`

### ACOTH

```
ACOTH(number)
```

The inverse of the hyperbolic cotangent.

**Arguments**

- `number`: a number below −1 or above 1 (`#NUM!` otherwise)

**Example**

- `=ACOTH(2)` → `0.5493061443`

## Python's `math` module

Every function of Python's `math` module is there, mostly under the same name in capitals:

| Python | calcrs |
|---|---|
| `fabs`, `pow`, `ceil`, `prod`, `sumprod`, `lgamma`, `comb`, `perm`, `factorial` | the same names (`FABS`, `POW`, …), which are other names of `ABS`, `POWER`, `CEILING`, `PRODUCT`, `SUMPRODUCT`, `GAMMALN`, `COMBIN`, `PERMUT`, `FACT` |
| `log(x)` | `LN(x)` (`LOG(x)` is base 10 here, `LOG(x, base)` any base) |
| `atan2(y, x)` | `ATAN2(x, y)`: the arguments are swapped |
| `floor`, `trunc`, `sqrt`, `exp`, `log2`, `log10`, `gamma`, `erf`, ... | `FLOOR`, `TRUNC`, `SQRT`, `EXP`, `LOG2`, `LOG10`, `GAMMA`, `ERF`, ... |
| `pi`, `e`, `tau` | `PI()`, `E()`, `TAU()` |
| `inf`, `nan`, `isinf`, `isnan`, `isfinite` | not needed: a cell never holds infinity or NaN; an overflow or an undefined result is the error `#NUM!` |

## Statistics

### MEDIAN

```
MEDIAN(number1, [number2], ...)
```

The middle value: half of the numbers are smaller, half are larger. With an even count it is the
mean of the two in the middle. Single extreme values hardly change it.

**Arguments**

- `number1`, `number2`, ...: numbers, cells or ranges. In ranges only numbers count: text,
  TRUE/FALSE and empty cells are skipped

**Example**

- `=MEDIAN(D2:D7)` → `81.5`

### MODE.SNGL, MODE

```
MODE.SNGL(number1, [number2], ...)
MODE(number1, [number2], ...)
```

The number that appears most often. On a tie the one that comes first wins; `#N/A` when no number
repeats.

**Arguments**

- `number1`, `number2`, ...: numbers, cells or ranges. In ranges only numbers count: text,
  TRUE/FALSE and empty cells are skipped

**Example**

- `=MODE.SNGL(D2:D7)` → `85`

### GEOMEAN

```
GEOMEAN(number1, [number2], ...)
```

The geometric mean, the right average for growth factors.

**Arguments**

- `number1`, `number2`, ...: positive numbers or ranges of them (`#NUM!` otherwise)

**Example**

- `=GEOMEAN(1.1, 1.2, 0.9)` → `1.0591045006` (growth of 10 % and 20 % and a loss of 10 %: 5.9 % a year)

### HARMEAN

```
HARMEAN(number1, [number2], ...)
```

The harmonic mean, the right average for speeds over equal distances.

**Arguments**

- `number1`, `number2`, ...: positive numbers or ranges of them (`#NUM!` otherwise)

**Example**

- `=HARMEAN(40, 60)` → `48` (there at 40 km/h, back at 60 km/h)

### LARGE

```
LARGE(range, k)
```

The k-th largest number.

**Arguments**

- `range`: the numbers
- `k`: the place: 1 is the largest; `#NUM!` when there are fewer numbers

**Example**

- `=LARGE(D2:D7, 2)` → `85` (the second best score)

### SMALL

```
SMALL(range, k)
```

The k-th smallest number.

**Arguments**

- `range`: the numbers
- `k`: the place: 1 is the smallest; `#NUM!` when there are fewer numbers

**Example**

- `=SMALL(D2:D7, 2)` → `72`

### RANK

```
RANK(number, range, [ascending])
```

The place of a number in a list. Equal numbers share a place.

**Arguments**

- `number`: the number; `#N/A` when it is not in the list
- `range`: the list of numbers
- `ascending` (optional): FALSE (default): the largest number has rank 1; TRUE: the smallest one

**Example**

- `=RANK(D3, D2:D7)` → `2` (Ben shares the second place with Eve)
- `=RANK(D3, D2:D7, TRUE)` → `4` (counted from the lowest score)

### PERCENTILE.INC, PERCENTILE

```
PERCENTILE.INC(array, k)
PERCENTILE(array, k)
```

The value below which a given share of the numbers lies. Between two numbers it is interpolated.

**Arguments**

- `array`: the numbers
- `k`: the share, from 0 (the smallest number) to 1 (the largest)

**Example**

- `=PERCENTILE.INC(D2:D7, 0.9)` → `87.5`

### PERCENTILE.EXC

```
PERCENTILE.EXC(array, k)
```

Like `PERCENTILE.INC`, but treats the numbers as a sample whose ends are not the ends of the whole
population.

**Arguments**

- `array`: the numbers
- `k`: the share between 0 and 1; `#NUM!` when it is so close to 0 or 1 that it lies outside the
  data

**Example**

- `=PERCENTILE.EXC(D2:D7, 0.75)` → `86.25`

### QUARTILE.INC, QUARTILE

```
QUARTILE.INC(array, quart)
QUARTILE(array, quart)
```

The borders of the four quarters of the numbers.

**Arguments**

- `array`: the numbers
- `quart`: 0 the minimum, 1 the first quartile, 2 the median, 3 the third quartile, 4 the maximum

**Example**

- `=QUARTILE.INC(D2:D7, 1)` → `73.5` (the first quartile)

### QUARTILE.EXC

```
QUARTILE.EXC(array, quart)
```

The quartiles calculated like `PERCENTILE.EXC`.

**Arguments**

- `array`: the numbers
- `quart`: 1, 2 or 3 (`#NUM!` otherwise)

**Example**

- `=QUARTILE.EXC(D2:D7, 1)` → `70`

### PERCENTRANK.INC, PERCENTRANK

```
PERCENTRANK.INC(array, x, [significance])
PERCENTRANK(array, x, [significance])
```

The place of a value in a list as a share from 0 (the smallest) to 1 (the largest); the opposite of
`PERCENTILE.INC`.

**Arguments**

- `array`: the numbers
- `x`: the value; between two numbers it is interpolated, outside the list the result is `#N/A`
- `significance` (optional): how many decimals to keep, default 3; the rest is cut off

**Example**

- `=PERCENTRANK.INC(D2:D7, 78)` → `0.4`

### PERCENTRANK.EXC

```
PERCENTRANK.EXC(array, x, [significance])
```

The same without the ends 0 and 1, matching `PERCENTILE.EXC`.

**Arguments**

- `array`: the numbers
- `x`: the value; outside the list the result is `#N/A`
- `significance` (optional): how many decimals to keep, default 3; the rest is cut off

**Example**

- `=PERCENTRANK.EXC(D2:D7, 78)` → `0.428`

### STDEV.S, STDEV

```
STDEV.S(number1, [number2], ...)
STDEV(number1, [number2], ...)
```

The standard deviation when the numbers are a sample of a larger group: how far they typically lie
from the mean. At least two numbers are needed (`#DIV/0!` otherwise).

**Arguments**

- `number1`, `number2`, ...: numbers, cells or ranges. In ranges only numbers count: text,
  TRUE/FALSE and empty cells are skipped

**Example**

- `=STDEV.S(D2:D7)` → `9.674709298`

### STDEV.P, STDEVP

```
STDEV.P(number1, [number2], ...)
STDEVP(number1, [number2], ...)
```

The standard deviation when the numbers are the whole group.

**Arguments**

- `number1`, `number2`, ...: numbers, cells or ranges. In ranges only numbers count: text,
  TRUE/FALSE and empty cells are skipped

**Example**

- `=STDEV.P(D2:D7)` → `8.8317608663`

### VAR.S, VAR

```
VAR.S(number1, [number2], ...)
VAR(number1, [number2], ...)
```

The variance of a sample, the square of `STDEV.S`. At least two numbers are needed (`#DIV/0!`
otherwise).

**Arguments**

- `number1`, `number2`, ...: numbers, cells or ranges. In ranges only numbers count: text,
  TRUE/FALSE and empty cells are skipped

**Example**

- `=VAR.S(D2:D7)` → `93.6`

### VAR.P, VARP

```
VAR.P(number1, [number2], ...)
VARP(number1, [number2], ...)
```

The variance of a whole group, the square of `STDEV.P`.

**Arguments**

- `number1`, `number2`, ...: numbers, cells or ranges. In ranges only numbers count: text,
  TRUE/FALSE and empty cells are skipped

**Example**

- `=VAR.P(D2:D7)` → `78`

### AVEDEV

```
AVEDEV(number1, [number2], ...)
```

The mean distance of the numbers from their mean.

**Arguments**

- `number1`, `number2`, ...: numbers, cells or ranges. In ranges only numbers count: text,
  TRUE/FALSE and empty cells are skipped

**Example**

- `=AVEDEV(D2:D7)` → `7.6666666667`

### DEVSQ

```
DEVSQ(number1, [number2], ...)
```

The sum of the squared distances from the mean.

**Arguments**

- `number1`, `number2`, ...: numbers, cells or ranges. In ranges only numbers count: text,
  TRUE/FALSE and empty cells are skipped

**Example**

- `=DEVSQ(D2:D7)` → `468`

### SKEW

```
SKEW(number1, [number2], ...)
```

How lopsided the numbers are, as a sample: negative with a longer tail to small values, positive
with a longer tail to large ones. At least three numbers are needed (`#DIV/0!` otherwise).

**Arguments**

- `number1`, `number2`, ...: numbers, cells or ranges. In ranges only numbers count: text,
  TRUE/FALSE and empty cells are skipped

**Example**

- `=SKEW(D2:D7)` → `-0.6480019788`

### SKEW.P

```
SKEW.P(number1, [number2], ...)
```

The skewness when the numbers are the whole group.

**Arguments**

- `number1`, `number2`, ...: numbers, cells or ranges. In ranges only numbers count: text,
  TRUE/FALSE and empty cells are skipped

**Example**

- `=SKEW.P(D2:D7)` → `-0.4732337348`

### KURT

```
KURT(number1, [number2], ...)
```

The excess kurtosis of a sample: positive when extreme values are more frequent than in a normal
distribution, negative when they are rarer. At least four numbers are needed (`#DIV/0!` otherwise).

**Arguments**

- `number1`, `number2`, ...: numbers, cells or ranges. In ranges only numbers count: text,
  TRUE/FALSE and empty cells are skipped

**Example**

- `=KURT(D2:D7)` → `-0.6362316458`

### STANDARDIZE

```
STANDARDIZE(x, mean, standard_dev)
```

How many standard deviations a value lies above (positive) or below (negative) the mean.

**Arguments**

- `x`: the value
- `mean`: the mean
- `standard_dev`: the standard deviation, above 0 (`#NUM!` otherwise)

**Example**

- `=STANDARDIZE(90, 79, 10)` → `1.1`

### CORREL

```
CORREL(array1, array2)
```

The correlation coefficient of two lists: 1 when they rise together on a line, −1 when one falls as
the other rises, near 0 without a linear relation.

**Arguments**

- `array1`: the first list
- `array2`: the second list, of the same size (`#N/A` otherwise). Only pairs where both are numbers
  count

**Example**

- `=CORREL(D2:D7, E2:E7)` → `0.9856572155` (scores and hours belong together)

### COVARIANCE.P, COVAR

```
COVARIANCE.P(array1, array2)
COVAR(array1, array2)
```

The covariance of two lists that are the whole group.

**Arguments**

- `array1`: the first list
- `array2`: the second list, of the same size (`#N/A` otherwise). Only pairs where both are numbers
  count

**Example**

- `=COVARIANCE.P(D2:D7, E2:E7)` → `17.1666666667`

### COVARIANCE.S

```
COVARIANCE.S(array1, array2)
```

The covariance of two lists that are a sample.

**Arguments**

- `array1`: the first list
- `array2`: the second list, of the same size (`#N/A` otherwise). Only pairs where both are numbers
  count

**Example**

- `=COVARIANCE.S(D2:D7, E2:E7)` → `20.6`

### SLOPE

```
SLOPE(known_ys, known_xs)
```

The slope of the straight line that fits the points best (least squares).

**Arguments**

- `known_ys`: the y values
- `known_xs`: the x values, as many as y values (`#N/A` otherwise). Only pairs where both are
  numbers count

**Example**

- `=SLOPE(D2:D7, E2:E7)` → `4.4142857143` (points per additional hour)

### INTERCEPT

```
INTERCEPT(known_ys, known_xs)
```

Where the straight line that fits the points best crosses the y axis.

**Arguments**

- `known_ys`: the y values
- `known_xs`: the x values, as many as y values (`#N/A` otherwise). Only pairs where both are
  numbers count

**Example**

- `=INTERCEPT(D2:D7, E2:E7)` → `51.0428571429` (the expected score without any hours)

### RSQ

```
RSQ(known_ys, known_xs)
```

R², the share of the variation that the best straight line explains, from 0 to 1.

**Arguments**

- `known_ys`: the y values
- `known_xs`: the x values, as many as y values (`#N/A` otherwise). Only pairs where both are
  numbers count

**Example**

- `=RSQ(D2:D7, E2:E7)` → `0.9715201465`

### FORECAST.LINEAR, FORECAST

```
FORECAST.LINEAR(x, known_ys, known_xs)
FORECAST(x, known_ys, known_xs)
```

The y value at a new x on the straight line that fits the points best.

**Arguments**

- `x`: the new x value
- `known_ys`: the known y values
- `known_xs`: the known x values, as many as y values (`#N/A` otherwise)

**Example**

- `=FORECAST.LINEAR(10, D2:D7, E2:E7)` → `95.1857142857` (the expected score after 10 hours)

### TREND

```
TREND(known_ys, [known_xs], [new_xs], [const])
```

Values on the straight line that fits the points best, for several new x values at once. The result
spills in the shape of `new_xs`.

**Arguments**

- `known_ys`: the known y values
- `known_xs` (optional): the known x values, as many as y values (`#REF!` otherwise); default 1, 2,
  3, …
- `new_xs` (optional): where to calculate the line; default: at the known x values
- `const` (optional): FALSE forces the line through 0; default TRUE

**Example**

- `=TREND({3; 5; 7}, {1; 2; 3}, {4; 5})` → `{9; 11}` (the series goes on)

### GROWTH

```
GROWTH(known_ys, [known_xs], [new_xs], [const])
```

Like `TREND` with an exponential curve y = b · mˣ, for values that grow by a constant factor.

**Arguments**

- `known_ys`: the known y values, all above 0 (`#NUM!` otherwise)
- `known_xs` (optional): the known x values, as many as y values (`#REF!` otherwise); default 1, 2,
  3, …
- `new_xs` (optional): where to calculate the curve; default: at the known x values
- `const` (optional): FALSE forces b = 1; default TRUE

**Example**

- `=GROWTH({2; 4; 8}, {1; 2; 3}, {4; 5})` → `{16; 32}` (the doubling goes on)

### GAMMA

```
GAMMA(x)
```

The gamma function, which extends the factorial to all numbers: `GAMMA(n)` is (n − 1)!

**Arguments**

- `x`: a number other than 0, −1, −2, … (`#NUM!`)

**Example**

- `=GAMMA(5)` → `24` (4!)

### GAMMALN, GAMMALN.PRECISE, LGAMMA

```
GAMMALN(x)
GAMMALN.PRECISE(x)
LGAMMA(x)
```

The natural logarithm of the gamma function, for values where `GAMMA` would be too large.

**Arguments**

- `x`: a positive number (`#NUM!` otherwise)

**Example**

- `=GAMMALN(200)` → `857.9336698259`

## Distributions

Functions with the argument `cumulative` give the probability of a value up to x when it is TRUE.
When it is FALSE they give the density, or for the discrete distributions (binomial, Poisson) the
probability of exactly x.

Degrees of freedom and counts are cut to whole numbers. Impossible parameters, such as a standard
deviation of 0 or a probability above 1, give `#NUM!`.

### NORM.DIST, NORMDIST

```
NORM.DIST(x, mean, standard_dev, cumulative)
NORMDIST(x, mean, standard_dev, cumulative)
```

The normal distribution (bell curve).

**Arguments**

- `x`: the value
- `mean`: the mean of the distribution
- `standard_dev`: its standard deviation, above 0
- `cumulative`: TRUE: probability up to `x`; FALSE: density

**Example**

- `=NORM.DIST(115, 100, 15, TRUE)` → `0.8413447461` (the share of people with an IQ of at most 115)

### NORM.S.DIST, NORMSDIST

```
NORM.S.DIST(z, cumulative)
NORMSDIST(z)
```

The standard normal distribution, with mean 0 and standard deviation 1. The older name `NORMSDIST`
is always cumulative.

**Arguments**

- `z`: the value, in standard deviations
- `cumulative`: TRUE: probability up to `z`; FALSE: density (only `NORM.S.DIST`)

**Example**

- `=NORM.S.DIST(1.96, TRUE)` → `0.9750021049`

### NORM.INV, NORMINV

```
NORM.INV(probability, mean, standard_dev)
NORMINV(probability, mean, standard_dev)
```

The opposite of `NORM.DIST`: the value that a given share of the distribution stays below.

**Arguments**

- `probability`: the share, between 0 and 1
- `mean`: the mean of the distribution
- `standard_dev`: its standard deviation, above 0

**Example**

- `=NORM.INV(0.95, 100, 15)` → `124.6728044043` (95 % have a lower IQ)

### NORM.S.INV, NORMSINV

```
NORM.S.INV(probability)
NORMSINV(probability)
```

The opposite of `NORM.S.DIST`.

**Arguments**

- `probability`: the share, between 0 and 1

**Example**

- `=NORM.S.INV(0.975)` → `1.9599639845`

### CONFIDENCE.NORM, CONFIDENCE

```
CONFIDENCE.NORM(alpha, standard_dev, size)
CONFIDENCE(alpha, standard_dev, size)
```

Half the width of a confidence interval for a mean when the standard deviation is known: the
interval is the mean ± this value.

**Arguments**

- `alpha`: 1 minus the confidence level: 0.05 for 95 %
- `standard_dev`: the standard deviation, above 0
- `size`: how many values the sample has

**Example**

- `=CONFIDENCE.NORM(0.05, 2.5, 50)` → `0.6929519122`

### CONFIDENCE.T

```
CONFIDENCE.T(alpha, standard_dev, size)
```

The same with Student's t distribution, for a standard deviation estimated from the sample itself.

**Arguments**

- `alpha`: 1 minus the confidence level: 0.05 for 95 %
- `standard_dev`: the standard deviation of the sample, above 0
- `size`: how many values the sample has, at least 2 (`#DIV/0!` for 1)

**Example**

- `=CONFIDENCE.T(0.05, STDEV.S(D2:D7), 6)` → `10.1529847429` (the mean score is uncertain by this much)

### T.DIST

```
T.DIST(x, deg_freedom, cumulative)
```

Student's t distribution, counted from the left.

**Arguments**

- `x`: the t value
- `deg_freedom`: the degrees of freedom, at least 1
- `cumulative`: TRUE: probability up to `x`; FALSE: density

**Example**

- `=T.DIST(1.5, 10, TRUE)` → `0.9177463368`

### T.DIST.RT

```
T.DIST.RT(x, deg_freedom)
```

The probability of a t value above x (right tail).

**Arguments**

- `x`: the t value
- `deg_freedom`: the degrees of freedom, at least 1

**Example**

- `=T.DIST.RT(1.812, 10)` → `0.050037631`

### T.DIST.2T

```
T.DIST.2T(x, deg_freedom)
```

The probability of a t value further from 0 than x, on either side.

**Arguments**

- `x`: the t value, not negative (`#NUM!` otherwise)
- `deg_freedom`: the degrees of freedom, at least 1

**Example**

- `=T.DIST.2T(2.228, 10)` → `0.0500117718`

### TDIST

```
TDIST(x, deg_freedom, tails)
```

The older t distribution function with a choice of one or two tails.

**Arguments**

- `x`: the t value, not negative (`#NUM!` otherwise)
- `deg_freedom`: the degrees of freedom, at least 1
- `tails`: 1 like `T.DIST.RT`, 2 like `T.DIST.2T`

**Example**

- `=TDIST(2.228, 10, 2)` → `0.0500117718`

### T.INV

```
T.INV(probability, deg_freedom)
```

The opposite of `T.DIST`: the t value of a probability counted from the left.

**Arguments**

- `probability`: the probability, between 0 and 1
- `deg_freedom`: the degrees of freedom, at least 1

**Example**

- `=T.INV(0.975, 10)` → `2.228138852`

### T.INV.2T, TINV

```
T.INV.2T(probability, deg_freedom)
TINV(probability, deg_freedom)
```

The opposite of `T.DIST.2T`: the t value of a two-tailed probability.

**Arguments**

- `probability`: the probability, above 0 and at most 1
- `deg_freedom`: the degrees of freedom, at least 1

**Example**

- `=T.INV.2T(0.05, 10)` → `2.228138852`

### T.TEST, TTEST

```
T.TEST(array1, array2, tails, type)
TTEST(array1, array2, tails, type)
```

Student's t-test: the probability that two samples differ this much by chance although their means
are equal. A small result (often below 0.05) speaks for a real difference.

**Arguments**

- `array1`: the first sample
- `array2`: the second sample
- `tails`: 1 when only a difference in one direction matters, 2 for both directions
- `type`: 1 paired values (before and after), 2 equal variances, 3 unequal variances

**Example**

- `=T.TEST({3; 4; 5; 8}, {6; 7; 9; 14}, 2, 1)` → `0.010937657` (the same four people before and after)

### CHISQ.DIST

```
CHISQ.DIST(x, deg_freedom, cumulative)
```

The chi-squared distribution, counted from the left.

**Arguments**

- `x`: the value, not negative
- `deg_freedom`: the degrees of freedom, at least 1
- `cumulative`: TRUE: probability up to `x`; FALSE: density

**Example**

- `=CHISQ.DIST(0.5, 1, TRUE)` → `0.5204998778`

### CHISQ.DIST.RT, CHIDIST

```
CHISQ.DIST.RT(x, deg_freedom)
CHIDIST(x, deg_freedom)
```

The probability of a chi-squared value above x (right tail).

**Arguments**

- `x`: the value, not negative
- `deg_freedom`: the degrees of freedom, at least 1

**Example**

- `=CHISQ.DIST.RT(18.307, 10)` → `0.0500005891`

### CHISQ.INV

```
CHISQ.INV(probability, deg_freedom)
```

The opposite of `CHISQ.DIST`: the value of a probability counted from the left.

**Arguments**

- `probability`: the probability, from 0 and below 1
- `deg_freedom`: the degrees of freedom, at least 1

**Example**

- `=CHISQ.INV(0.95, 10)` → `18.3070380533`

### CHISQ.INV.RT, CHIINV

```
CHISQ.INV.RT(probability, deg_freedom)
CHIINV(probability, deg_freedom)
```

The opposite of `CHISQ.DIST.RT`: the value of a probability counted from the right.

**Arguments**

- `probability`: the probability, above 0 and at most 1
- `deg_freedom`: the degrees of freedom, at least 1

**Example**

- `=CHISQ.INV.RT(0.05, 10)` → `18.3070380533`

### BINOM.DIST, BINOMDIST

```
BINOM.DIST(number_s, trials, probability_s, cumulative)
BINOMDIST(number_s, trials, probability_s, cumulative)
```

The binomial distribution: how likely a number of successes is in a number of independent tries.

**Arguments**

- `number_s`: how many successes
- `trials`: how many tries, at least as many as successes
- `probability_s`: the probability of a success in one try
- `cumulative`: TRUE: at most that many successes; FALSE: exactly that many

**Example**

- `=BINOM.DIST(6, 10, 0.5, FALSE)` → `0.205078125` (exactly 6 heads in 10 tosses of a coin)
- `=BINOM.DIST(6, 10, 0.5, TRUE)` → `0.828125` (at most 6 heads)

### BINOM.INV, CRITBINOM

```
BINOM.INV(trials, probability_s, alpha)
CRITBINOM(trials, probability_s, alpha)
```

The smallest number of successes whose cumulative probability reaches a limit.

**Arguments**

- `trials`: how many tries
- `probability_s`: the probability of a success in one try
- `alpha`: the limit, between 0 and 1

**Example**

- `=BINOM.INV(100, 0.02, 0.95)` → `5` (with 2 % faulty parts, at least 95 % of the boxes of 100 have no more than this)

### POISSON.DIST, POISSON

```
POISSON.DIST(x, mean, cumulative)
POISSON(x, mean, cumulative)
```

The Poisson distribution: how likely a number of events is when a known number is expected on
average.

**Arguments**

- `x`: how many events
- `mean`: the expected number
- `cumulative`: TRUE: at most `x` events; FALSE: exactly `x`

**Example**

- `=POISSON.DIST(2, 5, TRUE)` → `0.1246520195` (at most 2 calls in an hour when 5 are usual)

### EXPON.DIST, EXPONDIST

```
EXPON.DIST(x, lambda, cumulative)
EXPONDIST(x, lambda, cumulative)
```

The exponential distribution: how long one waits for the next event.

**Arguments**

- `x`: the time, not negative
- `lambda`: the events per unit of time, above 0
- `cumulative`: TRUE: probability up to `x`; FALSE: density

**Example**

- `=EXPON.DIST(0.5, 2, TRUE)` → `0.6321205588` (with 2 buses an hour, one comes within half an hour)

## Logic

### IF

```
IF(condition, if_true, [if_false])
```

Gives one of two values, depending on a condition. Only the chosen one is calculated.

**Arguments**

- `condition`: TRUE or FALSE, usually a comparison; a number counts as TRUE unless it is 0
- `if_true`: the result when the condition holds
- `if_false` (optional): the result when it does not; default FALSE

**Example**

- `=IF(D2>=75, "pass", "fail")` → `fail` (Anna's score is 72)
- `=IF(D4>=90, "A", IF(D4>=75, "B", "C"))` → `A` (a second `IF` for more than two cases)

### IFS

```
IFS(condition1, value1, [condition2, value2], ...)
```

Checks several conditions in order and gives the value of the first one that holds; `#N/A` when none
does. A last condition `TRUE` catches everything else.

**Arguments**

- `condition1`, `condition2`: the conditions
- `value1`, `value2`, ...: the result for the condition before it

**Example**

- `=IFS(D3>=90, "A", D3>=75, "B", TRUE, "C")` → `B`

### SWITCH

```
SWITCH(expression, value1, result1, ..., [default])
```

Compares a value with a list of cases and gives the result of the first equal one.

**Arguments**

- `expression`: the value to compare
- `value1`, ...: a case
- `result1`, ...: the result for that case; more pairs may follow
- `default` (optional): the result when no case is equal; without it `#N/A`

**Example**

- `=SWITCH(B3, "East", 1, "West", 2, 0)` → `2`

### AND

```
AND(logical1, [logical2], ...)
```

TRUE when all conditions hold.

**Arguments**

- `logical1`, `logical2`, ...: conditions, cells or ranges; numbers count as TRUE unless they are 0.
  Text and empty cells in ranges are skipped

**Example**

- `=AND(D2>50, D2<80)` → `TRUE`
- `=AND(E2:E7>2)` → `TRUE` (also over a whole range)

### OR

```
OR(logical1, [logical2], ...)
```

TRUE when at least one condition holds.

**Arguments**

- `logical1`, `logical2`, ...: conditions, cells or ranges; numbers count as TRUE unless they are 0.
  Text and empty cells in ranges are skipped

**Example**

- `=OR(B2="West", B2="North")` → `FALSE`

### NOT

```
NOT(logical)
```

Turns TRUE into FALSE and the other way round.

**Arguments**

- `logical`: a condition

**Example**

- `=NOT(B2="West")` → `TRUE`

### IFERROR

```
IFERROR(value, value_if_error)
```

Replaces any error by another value. The replacement is only calculated when it is needed.

**Arguments**

- `value`: the calculation that may fail; its result when it works
- `value_if_error`: the result when it gives an error

**Example**

- `=IFERROR(D2/0, "no result")` → `no result`

### IFNA

```
IFNA(value, value_if_na)
```

Replaces only the error `#N/A`, which lookups give when they find nothing. Other errors stay
visible.

**Arguments**

- `value`: the calculation that may find nothing; its result when it works
- `value_if_na`: the result for `#N/A`

**Example**

- `=IFNA(MATCH("Zoe", A2:A7, 0), "not found")` → `not found`

## Text

Positions count from 1. A number given as a text argument is used as it would be typed.

### CONCAT

```
CONCAT(text1, [text2], ...)
```

Joins texts, like the operator `&`.

**Arguments**

- `text1`, `text2`, ...: texts, cells or ranges

**Example**

- `=CONCAT(A2, " (", B2, ")")` → `Anna (East)`

### TEXTJOIN

```
TEXTJOIN(delimiter, ignore_empty, text1, ...)
```

Joins texts with something between them.

**Arguments**

- `delimiter`: the text to put between, for example `", "`
- `ignore_empty`: TRUE leaves out empty cells and texts, FALSE keeps their place
- `text1`, ...: texts, cells or ranges

**Example**

- `=TEXTJOIN(", ", TRUE, A2:A7)` → `Anna, Ben, Cleo, Dan, Eve, Finn`

### LEN

```
LEN(text)
```

The number of characters, spaces included.

**Arguments**

- `text`: the text

**Example**

- `=LEN("calcrs")` → `6`

### LEFT

```
LEFT(text, [count])
```

The first characters of a text.

**Arguments**

- `text`: the text
- `count` (optional): how many characters, default 1

**Example**

- `=LEFT("2026-12-24", 4)` → `2026`

### RIGHT

```
RIGHT(text, [count])
```

The last characters of a text.

**Arguments**

- `text`: the text
- `count` (optional): how many characters, default 1

**Example**

- `=RIGHT("invoice.pdf", 3)` → `pdf`

### MID

```
MID(text, start, count)
```

Characters from the middle of a text.

**Arguments**

- `text`: the text
- `start`: the position of the first character, from 1
- `count`: how many characters

**Example**

- `=MID("2026-12-24", 6, 2)` → `12`

### UPPER

```
UPPER(text)
```

The text in capital letters.

**Arguments**

- `text`: the text

**Example**

- `=UPPER("total sum")` → `TOTAL SUM`

### LOWER

```
LOWER(text)
```

The text in small letters.

**Arguments**

- `text`: the text

**Example**

- `=LOWER("E-Mail")` → `e-mail`

### PROPER

```
PROPER(text)
```

The first letter of each word in upper case, the others in lower case.

**Arguments**

- `text`: the text

**Example**

- `=PROPER("anna-lena BERG")` → `Anna-Lena Berg`

### TRIM

```
TRIM(text)
```

Removes white space at the start and the end, and leaves a single space between words.

**Arguments**

- `text`: the text

**Example**

- `=TRIM("  too   many  spaces ")` → `too many spaces`

### CLEAN

```
CLEAN(text)
```

Removes control characters such as line breaks and tabs.

**Arguments**

- `text`: the text

**Example**

- `=CLEAN("two" & CHAR(10) & "lines")` → `twolines`

### SUBSTITUTE

```
SUBSTITUTE(text, old, new, [instance])
```

Replaces a part of a text wherever it appears. Upper and lower case matter.

**Arguments**

- `text`: the text
- `old`: the part to replace
- `new`: what to put there; `""` removes it
- `instance` (optional): which appearance to replace (1 = the first); default: all

**Example**

- `=SUBSTITUTE("a-b-c", "-", "/")` → `a/b/c`
- `=SUBSTITUTE("a-b-c", "-", "/", 2)` → `a-b/c`

### REPLACE

```
REPLACE(text, start, count, new)
```

Replaces characters at a known position.

**Arguments**

- `text`: the text
- `start`: the position of the first character to replace, from 1
- `count`: how many characters to replace; 0 only inserts
- `new`: what to put there

**Example**

- `=REPLACE("2026-12-24", 1, 4, "2027")` → `2027-12-24`

### FIND

```
FIND(find, within, [start])
```

The position of a text inside another one. Upper and lower case matter. `#VALUE!` when it is not
there.

**Arguments**

- `find`: the text to look for
- `within`: the text to look in
- `start` (optional): the position to start from, default 1

**Example**

- `=FIND("o", "Hello World")` → `5`
- `=FIND("o", "Hello World", 6)` → `8`

### SEARCH

```
SEARCH(find, within, [start])
```

Like `FIND`, but ignores upper and lower case and allows wildcards.

**Arguments**

- `find`: the text to look for; `*` stands for any characters, `?` for one, `~*` and `~?` for a real
  `*` or `?`
- `within`: the text to look in
- `start` (optional): the position to start from, default 1

**Example**

- `=SEARCH("w?rld", "Hello World")` → `7`

### EXACT

```
EXACT(text1, text2)
```

TRUE when two texts are equal, including upper and lower case. The operator `=` ignores case.

**Arguments**

- `text1`: the first text
- `text2`: the second text

**Example**

- `=EXACT("abc", "ABC")` → `FALSE`

### REPT

```
REPT(text, times)
```

Repeats a text.

**Arguments**

- `text`: the text
- `times`: how often, at most 32,767

**Example**

- `=REPT("*", E5)` → `***` (a small bar for Dan's hours)

### TEXT

```
TEXT(value, format)
```

A number or date as text in a given format.

**Arguments**

- `value`: the number or date
- `format`: a [number format code](formatting.md#number-formats): `0.00`, `#,##0`, `0%`, `0.0E+00`,
  dates with `yyyy`, `mm`, `mmmm`, `dd`, `dddd`, `hh`, `ss`, `AM/PM`; other text in quotes, which
  are doubled inside a formula

**Example**

- `=TEXT(1234.5, "#,##0.00")` → `1,234.50`
- `=TEXT(C2, "d mmmm yyyy")` → `1 March 2024`
- `=TEXT(42, "0 ""pcs""")` → `42 pcs`

### VALUE

```
VALUE(text)
```

Reads a text as a number; `#VALUE!` when it is none. Usually not needed, since calculations convert
such texts themselves.

**Arguments**

- `text`: the text: a number, a date, a time or a percentage

**Example**

- `=VALUE("12%")` → `0.12`

### CHAR

```
CHAR(number)
```

The character of a code in the Windows-1252 character set.

**Arguments**

- `number`: the code, 1 to 255 (`#VALUE!` otherwise); 10 is a line break, 9 a tab

**Example**

- `=CHAR(65)` → `A`

### CODE

```
CODE(text)
```

The Windows-1252 code of the first character; 63 (`?`) when that set does not have it.

**Arguments**

- `text`: the text, not empty

**Example**

- `=CODE("A")` → `65`

### UNICHAR

```
UNICHAR(number)
```

The character of a Unicode number.

**Arguments**

- `number`: the code point as a decimal number

**Example**

- `=UNICHAR(8364)` → `€`

### UNICODE

```
UNICODE(text)
```

The Unicode number of the first character.

**Arguments**

- `text`: the text, not empty

**Example**

- `=UNICODE("€")` → `8364`

### TEXTBEFORE

```
TEXTBEFORE(text, delimiter, [instance_num], [match_mode], [match_end], [if_not_found])
```

The part of a text before a delimiter.

**Arguments**

- `text`: the text, or a range of texts, which gives one result each
- `delimiter`: the delimiter; several ones as an array: `{",", ";"}`
- `instance_num` (optional): which appearance of the delimiter, default 1; negative numbers count
  from the end
- `match_mode` (optional): 0 (default) minds upper and lower case, 1 ignores it
- `match_end` (optional): 1 treats the end of the text as a delimiter, so a text without one is
  given back whole; default 0
- `if_not_found` (optional): the result when the delimiter is not there; default `#N/A`

**Example**

- `=TEXTBEFORE("name@host.org", "@")` → `name`
- `=TEXTBEFORE("a.b.c", ".", -1)` → `a.b` (before the last dot)

### TEXTAFTER

```
TEXTAFTER(text, delimiter, [instance_num], [match_mode], [match_end], [if_not_found])
```

The part of a text after a delimiter.

**Arguments**

- `text`: the text, or a range of texts, which gives one result each
- `delimiter`: the delimiter; several ones as an array: `{",", ";"}`
- `instance_num` (optional): which appearance of the delimiter, default 1; negative numbers count
  from the end
- `match_mode` (optional): 0 (default) minds upper and lower case, 1 ignores it
- `match_end` (optional): 1 treats the end of the text (its start when counting from the end) as a
  delimiter; default 0
- `if_not_found` (optional): the result when the delimiter is not there; default `#N/A`

**Example**

- `=TEXTAFTER("name@host.org", "@")` → `host.org`

### TEXTSPLIT

```
TEXTSPLIT(text, col_delimiter, [row_delimiter], [ignore_empty], [match_mode], [pad_with])
```

Splits a text at delimiters into columns, and into rows with a second delimiter. The pieces are
texts and spill into the neighbouring cells.

**Arguments**

- `text`: the text
- `col_delimiter`: what separates columns; several ones as an array: `{",", ";"}`. May be left empty
  when there is a row delimiter
- `row_delimiter` (optional): what separates rows
- `ignore_empty` (optional): TRUE leaves out empty pieces; default FALSE
- `match_mode` (optional): 0 (default) minds upper and lower case, 1 ignores it
- `pad_with` (optional): what fills up shorter rows; default `#N/A`

**Example**

- `=TEXTSPLIT("a,b;c,d", ",", ";")` → `{"a", "b"; "c", "d"}`

### REGEXTEST

```
REGEXTEST(text, pattern, [case_sensitivity])
```

TRUE when a regular expression matches somewhere in a text.

**Arguments**

- `text`: the text
- `pattern`: the regular expression
- `case_sensitivity` (optional): 0 (default) minds upper and lower case, 1 ignores it

**Example**

- `=REGEXTEST("order-1234", "\d{4}")` → `TRUE` (four digits in a row)

### REGEXEXTRACT

```
REGEXEXTRACT(text, pattern, [return_mode], [case_sensitivity])
```

The part of a text that matches a regular expression; `#N/A` without a match.

**Arguments**

- `text`: the text
- `pattern`: the regular expression
- `return_mode` (optional): 0 (default) the first match, 1 all matches below each other, 2 the
  groups in parentheses of the first match side by side
- `case_sensitivity` (optional): 0 (default) minds upper and lower case, 1 ignores it

**Example**

- `=REGEXEXTRACT("order-1234", "\d+")` → `1234`
- `=REGEXEXTRACT("2026-12-24", "(\d+)-(\d+)-(\d+)", 2)` → `{"2026", "12", "24"}`

### REGEXREPLACE

```
REGEXREPLACE(text, pattern, replacement, [occurrence], [case_sensitivity])
```

Replaces the parts of a text that match a regular expression.

**Arguments**

- `text`: the text
- `pattern`: the regular expression
- `replacement`: what to put there; `$1`, `$2`, … insert the groups in parentheses
- `occurrence` (optional): which match to replace: 0 (default) all, 1 the first, −1 the last
- `case_sensitivity` (optional): 0 (default) minds upper and lower case, 1 ignores it

**Example**

- `=REGEXREPLACE("Anna Berg", "(\w+) (\w+)", "$2, $1")` → `Berg, Anna`

Regular expressions use the syntax of Rust's `regex` crate, which is like that of Perl without
look-around and back-references. An invalid pattern gives `#VALUE!`.

## Conditional counting and sums

A **criterion** says which cells count:

- a value: `5`, `"apple"` or a cell such as `B2`. Upper and lower case do not matter;
- a comparison as text: `">=10"`, `"<>done"`. A value from a cell is joined to it: `">=" & D2`;
- a text with wildcards: `*` for any characters, `?` for one character, `~*` for a real `*`;
- `""` for empty cells.

### SUMIF

```
SUMIF(range, criteria, [sum_range])
```

Adds the numbers of the rows that meet a criterion.

**Arguments**

- `range`: the cells to check
- `criteria`: the criterion
- `sum_range` (optional): the cells to add, in the shape of `range`; default: `range` itself

**Example**

- `=SUMIF(B2:B7, "East", E2:E7)` → `20` (the hours of team East)
- `=SUMIF(D2:D7, ">=80")` → `260` (the sum of the scores from 80 on)

### COUNTIF

```
COUNTIF(range, criteria)
```

Counts the cells that meet a criterion.

**Arguments**

- `range`: the cells to check
- `criteria`: the criterion

**Example**

- `=COUNTIF(B2:B7, "East")` → `3`
- `=COUNTIF(A2:A7, "*n")` → `3` (names ending in n)

### AVERAGEIF

```
AVERAGEIF(range, criteria, [average_range])
```

The mean of the numbers in the rows that meet a criterion; `#DIV/0!` when there are none.

**Arguments**

- `range`: the cells to check
- `criteria`: the criterion
- `average_range` (optional): the cells to average, in the shape of `range`; default: `range` itself

**Example**

- `=AVERAGEIF(B2:B7, "West", D2:D7)` → `85`

### SUMIFS

```
SUMIFS(sum_range, criteria_range1, criteria1, ...)
```

Adds the numbers of the rows that meet all criteria. Note the order: the cells to add come first.

**Arguments**

- `sum_range`: the cells to add
- `criteria_range1`, ...: cells to check; all ranges need the same shape (`#VALUE!` otherwise)
- `criteria1`, ...: the criterion for them; more pairs of range and criterion may follow

**Example**

- `=SUMIFS(E2:E7, B2:B7, "East", D2:D7, ">75")` → `15`

### COUNTIFS

```
COUNTIFS(criteria_range1, criteria1, ...)
```

Counts the rows that meet all criteria.

**Arguments**

- `criteria_range1`, ...: cells to check; all ranges need the same shape (`#VALUE!` otherwise)
- `criteria1`, ...: the criterion for them; more pairs of range and criterion may follow

**Example**

- `=COUNTIFS(B2:B7, "East", C2:C7, ">=2024-01-01")` → `2` (team East, started in 2024 or later)

### AVERAGEIFS

```
AVERAGEIFS(average_range, criteria_range1, criteria1, ...)
```

The mean of the numbers in the rows that meet all criteria; `#DIV/0!` when there are none.

**Arguments**

- `average_range`: the cells to average
- `criteria_range1`, ...: cells to check; all ranges need the same shape (`#VALUE!` otherwise)
- `criteria1`, ...: the criterion for them; more pairs of range and criterion may follow

**Example**

- `=AVERAGEIFS(D2:D7, B2:B7, "East", E2:E7, ">5")` → `84`

### MAXIFS

```
MAXIFS(max_range, criteria_range1, criteria1, ...)
```

The largest number in the rows that meet all criteria; 0 when there are none.

**Arguments**

- `max_range`: the cells with the numbers
- `criteria_range1`, ...: cells to check; all ranges need the same shape (`#VALUE!` otherwise)
- `criteria1`, ...: the criterion for them; more pairs of range and criterion may follow

**Example**

- `=MAXIFS(D2:D7, B2:B7, "West")` → `85`

### MINIFS

```
MINIFS(min_range, criteria_range1, criteria1, ...)
```

The smallest number in the rows that meet all criteria; 0 when there are none.

**Arguments**

- `min_range`: the cells with the numbers
- `criteria_range1`, ...: cells to check; all ranges need the same shape (`#VALUE!` otherwise)
- `criteria1`, ...: the criterion for them; more pairs of range and criterion may follow

**Example**

- `=MINIFS(D2:D7, B2:B7, "East")` → `72`

### COUNTA

```
COUNTA(value1, [value2], ...)
```

Counts everything that is not empty: numbers, texts, TRUE/FALSE and errors.

**Arguments**

- `value1`, `value2`, ...: values, cells or ranges

**Example**

- `=COUNTA(F2:F7)` → `5` (Cleo's bonus is empty)

### COUNTBLANK

```
COUNTBLANK(range)
```

Counts the empty cells, and formulas that give an empty text.

**Arguments**

- `range`: the cells

**Example**

- `=COUNTBLANK(F2:F7)` → `1`

### SUBTOTAL

```
SUBTOTAL(function_num, ref1, [ref2], ...)
```

A sum, count or other summary that leaves out the rows hidden by the AutoFilter. Other `SUBTOTAL`
and `AGGREGATE` cells in the ranges are skipped, so subtotals are not counted twice. The totals row
of tables and Data › Subtotals use it.

**Arguments**

- `function_num`: 1 `AVERAGE`, 2 `COUNT`, 3 `COUNTA`, 4 `MAX`, 5 `MIN`, 6 `PRODUCT`, 7 `STDEV`, 8
  `STDEVP`, 9 `SUM`, 10 `VAR`, 11 `VARP`. 101 to 111 are the same, but also leave out rows hidden by
  hand or in a collapsed group
- `ref1`, `ref2`, ...: the ranges

**Example**

- `=SUBTOTAL(9, E2:E7)` → `38` (the sum of the hours that are shown)

### AGGREGATE

```
AGGREGATE(function_num, options, ref1, [ref2], ...)
```

Like `SUBTOTAL` with more functions, and it can skip errors.

**Arguments**

- `function_num`: 1 to 11 as for `SUBTOTAL`, 12 `MEDIAN`, 13 `MODE.SNGL`; with the number k as last
  argument: 14 `LARGE`, 15 `SMALL`, 16 `PERCENTILE.INC`, 17 `QUARTILE.INC`, 18 `PERCENTILE.EXC`, 19
  `QUARTILE.EXC`
- `options`: what to skip: 0 other subtotals, 1 also hidden rows, 2 also errors, 3 all three, 4
  nothing, 5 hidden rows, 6 errors, 7 hidden rows and errors
- `ref1`, `ref2`, ...: the ranges. For the functions 14 to 19 there is one range (or array),
  followed by k

**Example**

- `=AGGREGATE(9, 6, D2:D7 / (E2:E7>5))` → `338` (up to 5 hours the division by FALSE (0) gives an error, which is skipped: the scores with more than 5 hours)
- `=AGGREGATE(14, 6, D2:D7, 2)` → `85` (the second largest score)

## Lookup

Texts are compared without regard to upper and lower case. When nothing is found the result is
`#N/A`; `IFNA` can replace it.

### XLOOKUP

```
XLOOKUP(lookup_value, lookup_array, return_array, [if_not_found], [match_mode], [search_mode])
```

Finds a value in a list and gives the matching cell of another one. It searches in any direction,
needs no sorted data and is the best choice for new formulas.

**Arguments**

- `lookup_value`: the value to look for; several values (a range) give one result each
- `lookup_array`: where to look: one row or one column
- `return_array`: where the result comes from, as long as `lookup_array`. With several columns (or
  rows) the whole found row (column) is given and spills
- `if_not_found` (optional): the result when nothing is found; default `#N/A`
- `match_mode` (optional): 0 (default): exact. −1: exact or the next smaller value. 1: exact or the
  next larger one. 2: with the wildcards `*` and `?`
- `search_mode` (optional): 1 (default): from the first to the last. −1: from the last to the first,
  which finds the last match. 2 and −2: for sorted data (the same results)

**Example**

- `=XLOOKUP("Dan", A2:A7, D2:D7)` → `64` (Dan's score)
- `=XLOOKUP("Dan", A2:A7, D2:E7)` → `{64, 3}` (score and hours)
- `=XLOOKUP("Zoe", A2:A7, D2:D7, "unknown")` → `unknown`

### XMATCH

```
XMATCH(lookup_value, lookup_array, [match_mode], [search_mode])
```

Finds a value in a list and gives its position.

**Arguments**

- `lookup_value`: the value to look for
- `lookup_array`: where to look: one row or one column
- `match_mode` (optional): 0 (default): exact. −1: exact or the next smaller value. 1: exact or the
  next larger one. 2: with the wildcards `*` and `?`
- `search_mode` (optional): 1 (default): from the first to the last. −1: from the last to the first,
  which finds the last match. 2 and −2: for sorted data (the same results)

**Example**

- `=XMATCH("Dan", A2:A7)` → `4`

### VLOOKUP

```
VLOOKUP(value, table, column, [approximate])
```

Looks for a value in the first column of a table and gives a cell of the row where it is found.

**Arguments**

- `value`: the value to look for; with an exact search a text may hold the wildcards `*` and `?`
- `table`: the table; its first column is searched
- `column`: which column of the table to give, from 1 (`#REF!` when the table has fewer)
- `approximate` (optional): FALSE: exact search. TRUE (default): the largest value that is not above
  the searched one; the first column must be sorted ascending

**Example**

- `=VLOOKUP("Dan", A2:E7, 4, FALSE)` → `64`
- `=VLOOKUP(72, {0, "F"; 50, "D"; 65, "C"; 80, "B"}, 2)` → `C` (the grade for 72 points)

### HLOOKUP

```
HLOOKUP(value, table, row, [approximate])
```

Looks for a value in the first row of a table and gives a cell of the column where it is found.

**Arguments**

- `value`: the value to look for
- `table`: the table; its first row is searched
- `row`: which row of the table to give, from 1 (`#REF!` when the table has fewer)
- `approximate` (optional): FALSE: exact search. TRUE (default): the largest value that is not above
  the searched one; the first row must be sorted ascending

**Example**

- `=HLOOKUP("Score", A1:E7, 3, FALSE)` → `85` (the third row of the column Score)

### LOOKUP

```
LOOKUP(lookup_value, lookup_vector, [result_vector])
```

Looks for the largest value that is not above the searched one in a sorted list.

**Arguments**

- `lookup_value`: the value to look for
- `lookup_vector`: one row or column, sorted ascending
- `result_vector` (optional): where the result comes from, as long as `lookup_vector`. Without it
  `lookup_vector` may be a table: its first column is searched and the last one gives the result
  (first and last row when it is wider than tall)

**Example**

- `=LOOKUP(72, {0; 50; 65; 80}, {"F"; "D"; "C"; "B"})` → `C`

### MATCH

```
MATCH(value, range, [match_type])
```

The position of a value in a row or column.

**Arguments**

- `value`: the value to look for
- `range`: one row or one column
- `match_type` (optional): 0: exact, with the wildcards `*` and `?`. 1 (default): the largest value
  that is not above the searched one, list sorted ascending. −1: the smallest value that is not
  below it, list sorted descending

**Example**

- `=MATCH("Dan", A2:A7, 0)` → `4`

### INDEX

```
INDEX(range, row, [column])
```

The cell at a position of a range. Together with `MATCH` it looks up values in any column.

**Arguments**

- `range`: the range or array
- `row`: the row, from 1; for a single row or column this is the position in it
- `column` (optional): the column, from 1; needed when the range has several rows and columns

**Example**

- `=INDEX(A2:E7, 3, 4)` → `90`
- `=INDEX(A2:A7, MATCH(MAX(D2:D7), D2:D7, 0))` → `Cleo` (who has the best score)

### CHOOSE

```
CHOOSE(index, value1, [value2], ...)
```

The value at a position of a list of values. Only that one is calculated.

**Arguments**

- `index`: the position, from 1 (`#VALUE!` when there are fewer values)
- `value1`, `value2`, ...: the values; a range works too: `SUM(CHOOSE(2, A1:A9, B1:B9))`

**Example**

- `=CHOOSE(2, "red", "green", "blue")` → `green`

### OFFSET

```
OFFSET(reference, rows, columns, [height], [width])
```

A range that lies some rows and columns away from another one. It is recalculated with every change,
since the cells it reads are not known in advance.

**Arguments**

- `reference`: the cell or range to start from
- `rows`: how many rows down (negative: up)
- `columns`: how many columns to the right (negative: left)
- `height` (optional): how many rows the result has; default: as many as `reference`
- `width` (optional): how many columns the result has; default: as many as `reference`

**Example**

- `=OFFSET(A1, 2, 3)` → `85` (two rows down, three columns to the right)
- `=SUM(OFFSET(E1, 1, 0, 3, 1))` → `22` (the first three hours: `E2:E4`)

### INDIRECT

```
INDIRECT(reference_text, [a1])
```

The cell or range whose address is written in a text; `#REF!` when the text is no address. It is
recalculated with every change.

**Arguments**

- `reference_text`: the address, also with a sheet (`"Data!A1:A9"`), or a name
- `a1` (optional): only TRUE (default), addresses like `B7`; FALSE gives `#REF!`

**Example**

- `=INDIRECT("A" & 3)` → `Ben`

### ROW

```
ROW([reference])
```

The row number of a cell.

**Arguments**

- `reference` (optional): a cell or range (its first row counts); default: the cell with the formula

**Example**

- `=ROW(B5)` → `5`

### COLUMN

```
COLUMN([reference])
```

The column number of a cell.

**Arguments**

- `reference` (optional): a cell or range (its first column counts); default: the cell with the
  formula

**Example**

- `=COLUMN(C1)` → `3`

### ROWS

```
ROWS(range)
```

The number of rows of a range.

**Arguments**

- `range`: the range or array

**Example**

- `=ROWS(A2:E7)` → `6`

### COLUMNS

```
COLUMNS(range)
```

The number of columns of a range.

**Arguments**

- `range`: the range or array

**Example**

- `=COLUMNS(A2:E7)` → `5`

## Dynamic arrays

These functions give several values, which spill into the cells below and to the right of the
formula (see [Dynamic arrays](formulas.md#dynamic-arrays-and-spilling)). In the examples the results
are written as arrays: `,` separates columns and `;` rows.

### SEQUENCE

```
SEQUENCE(rows, [columns], [start], [step])
```

Numbers that count up by a constant step.

**Arguments**

- `rows`: how many rows
- `columns` (optional): how many columns, default 1; the numbers run along the rows
- `start` (optional): the first number, default 1
- `step` (optional): the difference between two numbers, default 1

**Example**

- `=SEQUENCE(4)` → `{1; 2; 3; 4}`
- `=SEQUENCE(2, 3, 10, 5)` → `{10, 15, 20; 25, 30, 35}`

### TRANSPOSE

```
TRANSPOSE(array)
```

Turns rows into columns and columns into rows.

**Arguments**

- `array`: the range or array

**Example**

- `=TRANSPOSE(A2:B4)` → `{"Anna", "Ben", "Cleo"; "East", "West", "East"}`

### SORT

```
SORT(array, [sort_index], [sort_order], [by_col])
```

Sorts rows by one of their columns. Numbers come before texts, then TRUE/FALSE and errors; empty
cells come last.

**Arguments**

- `array`: the range or array to sort
- `sort_index` (optional): the number of the column to sort by, default 1
- `sort_order` (optional): 1 ascending (default), −1 descending
- `by_col` (optional): TRUE sorts columns by one of their rows instead; default FALSE

**Example**

- `=SORT(A2:A7, 1, -1)` → `{"Finn"; "Eve"; "Dan"; "Cleo"; "Ben"; "Anna"}`
- `=SORT(HSTACK(A2:A7, D2:D7), 2)` → `{"Dan", 64; "Anna", 72; "Finn", 78; "Ben", 85; "Eve", 85; "Cleo", 90}` (names and scores, sorted by score)

### SORTBY

```
SORTBY(array, by_array1, [order1], ...)
```

Sorts rows by other cells that need not be part of the result, with several keys if needed.

**Arguments**

- `array`: the range or array to sort
- `by_array1`, ...: a column with as many cells as `array` has rows (`#VALUE!` otherwise)
- `order1`, ... (optional): 1 ascending (default), −1 descending; further pairs of column and order
  decide between equal rows

**Example**

- `=SORTBY(A2:A7, D2:D7, -1, E2:E7, 1)` → `{"Cleo"; "Eve"; "Ben"; "Finn"; "Anna"; "Dan"}` (the best score first, equal ones by hours)

### FILTER

```
FILTER(array, include, [if_empty])
```

The rows that meet a condition.

**Arguments**

- `array`: the range or array
- `include`: one TRUE or FALSE (or number) per row, usually a comparison such as `B2:B7="East"`.
  Conditions are combined with `*` (and) or `+` (or). A row of values as wide as `array` picks
  columns instead
- `if_empty` (optional): the result when nothing is left; default `#CALC!`

**Example**

- `=FILTER(A2:A7, B2:B7="East")` → `{"Anna"; "Cleo"; "Finn"}`
- `=FILTER(A2:A7, (B2:B7="East") * (D2:D7>75))` → `{"Cleo"; "Finn"}` (two conditions)

### UNIQUE

```
UNIQUE(array, [by_col], [exactly_once])
```

Each different row once, in the order of their first appearance. Upper and lower case do not matter.

**Arguments**

- `array`: the range or array
- `by_col` (optional): TRUE compares columns instead of rows; default FALSE
- `exactly_once` (optional): TRUE gives only the rows that appear a single time; default FALSE

**Example**

- `=UNIQUE(B2:B7)` → `{"East"; "West"; "North"}`
- `=UNIQUE(B2:B7, FALSE, TRUE)` → `North` (teams with one member)

### TAKE

```
TAKE(array, rows, [columns])
```

The first or last rows and columns.

**Arguments**

- `array`: the range or array
- `rows`: how many rows; negative numbers take them from the end
- `columns` (optional): how many columns, negative from the end; default: all

**Example**

- `=TAKE(A2:B7, 2)` → `{"Anna", "East"; "Ben", "West"}`
- `=TAKE(A2:A7, -2)` → `{"Eve"; "Finn"}`

### DROP

```
DROP(array, rows, [columns])
```

All but the first or last rows and columns; `#CALC!` when nothing is left.

**Arguments**

- `array`: the range or array
- `rows`: how many rows to leave out; negative numbers leave them out at the end
- `columns` (optional): how many columns to leave out, negative at the end; default: none

**Example**

- `=DROP(A2:A7, 4)` → `{"Eve"; "Finn"}`

### CHOOSECOLS

```
CHOOSECOLS(array, column1, [column2], ...)
```

Some columns, in any order.

**Arguments**

- `array`: the range or array
- `column1`, `column2`, ...: the column numbers, from 1; negative numbers count from the end

**Example**

- `=CHOOSECOLS(A2:D3, 4, 1)` → `{72, "Anna"; 85, "Ben"}` (the score, then the name)

### CHOOSEROWS

```
CHOOSEROWS(array, row1, [row2], ...)
```

Some rows, in any order.

**Arguments**

- `array`: the range or array
- `row1`, `row2`, ...: the row numbers, from 1; negative numbers count from the end

**Example**

- `=CHOOSEROWS(A2:B7, 1, -1)` → `{"Anna", "East"; "Finn", "East"}` (the first and the last row)

### VSTACK

```
VSTACK(array1, [array2], ...)
```

Puts arrays below each other. Narrower ones are filled up with `#N/A`.

**Arguments**

- `array1`, `array2`, ...: the ranges or arrays

**Example**

- `=VSTACK({1, 2}, {3, 4})` → `{1, 2; 3, 4}`

### HSTACK

```
HSTACK(array1, [array2], ...)
```

Puts arrays side by side. Shorter ones are filled up with `#N/A`.

**Arguments**

- `array1`, `array2`, ...: the ranges or arrays

**Example**

- `=HSTACK(A2:A3, D2:D3)` → `{"Anna", 72; "Ben", 85}`

### TOCOL

```
TOCOL(array, [ignore])
```

All values of a range in one column, row by row.

**Arguments**

- `array`: the range or array
- `ignore` (optional): what to leave out: 0 nothing (default), 1 empty cells, 2 errors, 3 both

**Example**

- `=TOCOL(A2:B3)` → `{"Anna"; "East"; "Ben"; "West"}`

### TOROW

```
TOROW(array, [ignore])
```

All values of a range in one row, row by row.

**Arguments**

- `array`: the range or array
- `ignore` (optional): what to leave out: 0 nothing (default), 1 empty cells, 2 errors, 3 both

**Example**

- `=TOROW(F2:F5, 1)` → `{100, 250, "n/a"}` (without the empty cell)

## LET and LAMBDA

More about both in [LET and LAMBDA](formulas.md#let-and-lambda).

### LET

```
LET(name1, value1, [name2, value2], ..., calculation)
```

Gives names to values, so that a long formula is easier to read and each part is calculated only
once.

**Arguments**

- `name1`, `name2`, ...: a name: letters, digits and `_`, but no cell address
- `value1`, `value2`, ...: its value, which may use the names before it; more pairs may follow
- `calculation`: the result, calculated with the names

**Example**

- `=LET(best, MAX(D2:D7), worst, MIN(D2:D7), best - worst)` → `26`

### LAMBDA

```
LAMBDA([parameter1], ..., calculation)
```

Makes a function of your own. Call it at once with values in parentheses, name it with `LET`, or
give it to one of the functions below. On its own in a cell it gives `#CALC!`.

**Arguments**

- `parameter1`, ... (optional): the names of the function's arguments
- `calculation`: the result, calculated with the parameters

**Example**

- `=LAMBDA(x, y, x * y + 1)(3, 4)` → `13`
- `=LET(square, LAMBDA(n, n * n), square(3) + square(4))` → `25`

### MAP

```
MAP(array1, [array2], ..., lambda)
```

Applies a function to every value and gives all the results.

**Arguments**

- `array1`, `array2`, ...: the values; with several arrays the function gets one value of each
- `lambda`: the function, with one parameter per array

**Example**

- `=MAP(D2:D7, LAMBDA(s, IF(s >= 80, "high", "low")))` → `{"low"; "high"; "high"; "low"; "high"; "low"}`

### REDUCE

```
REDUCE([initial], array, lambda)
```

Goes through all values and carries a result along; gives the last one.

**Arguments**

- `initial` (optional): the result to start with; default empty
- `array`: the values
- `lambda`: a function of two parameters: the result so far and the next value

**Example**

- `=REDUCE(0, E2:E7, LAMBDA(total, h, total + h^2))` → `264` (the sum of the squares)

### SCAN

```
SCAN([initial], array, lambda)
```

Like `REDUCE`, but gives the result after every value.

**Arguments**

- `initial` (optional): the result to start with; default empty
- `array`: the values
- `lambda`: a function of two parameters: the result so far and the next value

**Example**

- `=SCAN(0, E2:E7, LAMBDA(total, h, total + h))` → `{5; 13; 22; 25; 32; 38}` (a running total)

### BYROW

```
BYROW(array, lambda)
```

Applies a function to every row and gives one value per row.

**Arguments**

- `array`: the range or array
- `lambda`: a function whose parameter is the whole row; it must give a single value (`#VALUE!`
  otherwise)

**Example**

- `=BYROW(D2:E4, LAMBDA(r, SUM(r)))` → `{77; 93; 99}`

### BYCOL

```
BYCOL(array, lambda)
```

Applies a function to every column and gives one value per column.

**Arguments**

- `array`: the range or array
- `lambda`: a function whose parameter is the whole column; it must give a single value (`#VALUE!`
  otherwise)

**Example**

- `=BYCOL(D2:E7, LAMBDA(c, MAX(c)))` → `{90, 9}`

### MAKEARRAY

```
MAKEARRAY(rows, columns, lambda)
```

An array whose values are calculated from their row and column numbers.

**Arguments**

- `rows`: how many rows
- `columns`: how many columns
- `lambda`: a function of the row and the column number, both from 1

**Example**

- `=MAKEARRAY(3, 3, LAMBDA(r, c, r * c))` → `{1, 2, 3; 2, 4, 6; 3, 6, 9}` (a multiplication table)

## Information

### ISBLANK

```
ISBLANK(value)
```

TRUE for an empty cell. A formula that gives an empty text is not empty.

**Arguments**

- `value`: the cell

**Example**

- `=ISBLANK(F4)` → `TRUE`

### ISNUMBER

```
ISNUMBER(value)
```

TRUE for a number, which includes dates and times.

**Arguments**

- `value`: the value or cell

**Example**

- `=ISNUMBER(F5)` → `FALSE` (Dan's bonus is the text `n/a`)

### ISTEXT

```
ISTEXT(value)
```

TRUE for a text.

**Arguments**

- `value`: the value or cell

**Example**

- `=ISTEXT(F5)` → `TRUE`

### ISERROR

```
ISERROR(value)
```

TRUE for any error, such as `#DIV/0!` or `#N/A`.

**Arguments**

- `value`: the value or cell

**Example**

- `=ISERROR(D2/0)` → `TRUE`

### ISEVEN

```
ISEVEN(number)
```

TRUE for an even number.

**Arguments**

- `number`: the number; decimals are cut off

**Example**

- `=ISEVEN(E3)` → `TRUE`

### ISODD

```
ISODD(number)
```

TRUE for an odd number.

**Arguments**

- `number`: the number; decimals are cut off

**Example**

- `=ISODD(E3)` → `FALSE`

### NA

```
NA()
```

Gives the error `#N/A`, for example to mark a value as missing. Charts leave a gap there.

**Arguments:** none

**Example**

- `=NA()` → `#N/A`

## Date and time

A date is a number of days, a time the fraction of a day: noon is 0.5. So dates can be subtracted,
and `C2 + 7` is a week later. A date written in a formula needs `DATE(2026, 12, 24)` or a text such
as `"2026-12-24"`.

### TODAY

```
TODAY()
```

Today's date. It is recalculated with every change in the workbook.

**Arguments:** none

**Example**

- `=TODAY()` → for example `2026-12-24`

### NOW

```
NOW()
```

The current date and time. It is recalculated with every change in the workbook.

**Arguments:** none

**Example**

- `=NOW()` → for example `2026-12-24 14:30`

### DATE

```
DATE(year, month, day)
```

A date from its parts. Months and days beyond their range roll over to the next year or month.

**Arguments**

- `year`: the year; 0 to 1899 count from 1900 on (26 is 1926)
- `month`: the month, 1 to 12; 13 is January of the next year
- `day`: the day; 0 is the last day of the month before

**Example**

- `=DATE(2026, 12, 24)` → `2026-12-24`
- `=DATE(2026, 3, 0)` → `2026-02-28` (the last day of February)

### TIME

```
TIME(hour, minute, second)
```

A time from its parts. After 24 hours it starts again at 0.

**Arguments**

- `hour`: the hours
- `minute`: the minutes; more than 59 roll over
- `second`: the seconds; more than 59 roll over

**Example**

- `=TIME(14, 90, 0)` → `15:30:00`

### YEAR

```
YEAR(date)
```

The year of a date.

**Arguments**

- `date`: the date

**Example**

- `=YEAR(C2)` → `2024`

### MONTH

```
MONTH(date)
```

The month of a date, 1 to 12.

**Arguments**

- `date`: the date

**Example**

- `=MONTH(C2)` → `3`

### DAY

```
DAY(date)
```

The day of the month, 1 to 31.

**Arguments**

- `date`: the date

**Example**

- `=DAY(C4)` → `10`

### HOUR

```
HOUR(time)
```

The hour of a time, 0 to 23.

**Arguments**

- `time`: the time, or a date with a time

**Example**

- `=HOUR("14:30:15")` → `14`

### MINUTE

```
MINUTE(time)
```

The minute of a time, 0 to 59.

**Arguments**

- `time`: the time, or a date with a time

**Example**

- `=MINUTE("14:30:15")` → `30`

### SECOND

```
SECOND(time)
```

The second of a time, 0 to 59.

**Arguments**

- `time`: the time, or a date with a time

**Example**

- `=SECOND("14:30:15")` → `15`

### WEEKDAY

```
WEEKDAY(date, [type])
```

The day of the week as a number.

**Arguments**

- `date`: the date
- `type` (optional): 1 (default): Sunday 1 to Saturday 7. 2: Monday 1 to Sunday 7. 3: Monday 0 to
  Sunday 6

**Example**

- `=WEEKDAY("2026-12-24", 2)` → `4` (a Thursday)

### WEEKNUM

```
WEEKNUM(date, [type])
```

The number of the week in the year. Week 1 is the one with January 1.

**Arguments**

- `date`: the date
- `type` (optional): the first day of the week: 1 (default) Sunday, 2 Monday, 11 Monday to 17
  Sunday; 21 numbers like `ISOWEEKNUM`

**Example**

- `=WEEKNUM("2026-12-24", 2)` → `52`

### ISOWEEKNUM

```
ISOWEEKNUM(date)
```

The ISO week number used in most of Europe: weeks start on Monday, and week 1 is the one with the
first Thursday.

**Arguments**

- `date`: the date

**Example**

- `=ISOWEEKNUM("2027-01-01")` → `53` (still the last week of 2026)

### EDATE

```
EDATE(start, months)
```

The same day some months later. When that month is shorter, its last day.

**Arguments**

- `start`: the date
- `months`: how many months later; negative: earlier

**Example**

- `=EDATE("2026-01-31", 1)` → `2026-02-28`

### EOMONTH

```
EOMONTH(start, months)
```

The last day of a month.

**Arguments**

- `start`: a date
- `months`: how many months later; 0 is the month of `start`, negative numbers are earlier

**Example**

- `=EOMONTH("2026-12-24", 0)` → `2026-12-31`

### DAYS

```
DAYS(end, start)
```

The number of days between two dates. Note the order: the later date comes first.

**Arguments**

- `end`: the later date
- `start`: the earlier date

**Example**

- `=DAYS("2026-12-24", "2026-12-01")` → `23`

### DATEDIF

```
DATEDIF(start, end, unit)
```

The difference between two dates in whole years, months or days.

**Arguments**

- `start`: the earlier date
- `end`: the later date (`#NUM!` when it is before `start`)
- `unit`: `"Y"` years, `"M"` months, `"D"` days, `"YM"` months beyond the whole years, `"MD"` days
  beyond the whole months, `"YD"` days beyond the whole years

**Example**

- `=DATEDIF("1990-05-17", "2026-12-24", "Y")` → `36` (an age in years)
- `=DATEDIF("1990-05-17", "2026-12-24", "YM")` → `7` (and the months since the birthday)

### NETWORKDAYS

```
NETWORKDAYS(start, end, [holidays])
```

The number of working days, Monday to Friday, between two dates. Both dates count.

**Arguments**

- `start`: the first date
- `end`: the last date; when it is before `start` the result is negative
- `holidays` (optional): dates that do not count as working days

**Example**

- `=NETWORKDAYS("2026-12-01", "2026-12-31")` → `23`
- `=NETWORKDAYS("2026-12-01", "2026-12-31", DATE(2026, 12, 25))` → `22` (December 25 is a holiday)

### WORKDAY

```
WORKDAY(start, days, [holidays])
```

The date a number of working days, Monday to Friday, later. The start itself does not count.

**Arguments**

- `start`: the date
- `days`: how many working days later; negative: earlier
- `holidays` (optional): dates that do not count as working days

**Example**

- `=WORKDAY("2026-12-24", 5)` → `2026-12-31`

### DATEVALUE

```
DATEVALUE(date_text)
```

The date written in a text; `#VALUE!` when there is none.

**Arguments**

- `date_text`: the date as `yyyy-mm-dd`; a time after it is ignored

**Example**

- `=DATEVALUE("2026-12-24")` → `2026-12-24`

### TIMEVALUE

```
TIMEVALUE(time_text)
```

The time written in a text; `#VALUE!` when there is none.

**Arguments**

- `time_text`: the time as `hh:mm` or `hh:mm:ss`; a date before it is ignored

**Example**

- `=TIMEVALUE("18:45")` → `18:45:00`

## Finance

Money that is paid out is negative, money that is received positive. The rate and the number of
periods must fit together: for monthly payments divide the yearly rate by 12 and count months.

### PMT

```
PMT(rate, periods, present_value, [future_value], [type])
```

The constant payment per period for a loan or a savings plan.

**Arguments**

- `rate`: the interest rate per period
- `periods`: the number of periods
- `present_value`: the amount now: the loan. 0 for a savings plan
- `future_value` (optional): the amount at the end, default 0: the savings goal
- `type` (optional): when the payments are made: 0 at the end of each period (default), 1 at the
  start

**Example**

- `=PMT(5%/12, 360, 200000)` → `-$1,073.64` (a loan of 200,000 at 5 % for 30 years, paid monthly)
- `=PMT(4%/12, 120, 0, 50000)` → `-$339.56` (saving 50,000 in 10 years)

### IPMT

```
IPMT(rate, per, nper, pv, [fv], [type])
```

The interest in one payment of a loan. It shrinks from payment to payment.

**Arguments**

- `rate`: the interest rate per period
- `per`: which payment, from 1 to `nper`
- `nper`: the number of periods
- `pv`: the amount now: the loan
- `fv` (optional): the amount at the end, default 0
- `type` (optional): when the payments are made: 0 at the end of each period (default), 1 at the
  start

**Example**

- `=IPMT(5%/12, 1, 360, 200000)` → `-$833.33` (the interest of the first month)

### PPMT

```
PPMT(rate, per, nper, pv, [fv], [type])
```

The part of one payment that pays back the loan: `IPMT` and `PPMT` together are `PMT`.

**Arguments**

- `rate`: the interest rate per period
- `per`: which payment, from 1 to `nper`
- `nper`: the number of periods
- `pv`: the amount now: the loan
- `fv` (optional): the amount at the end, default 0
- `type` (optional): when the payments are made: 0 at the end of each period (default), 1 at the
  start

**Example**

- `=PPMT(5%/12, 1, 360, 200000)` → `-$240.31`

### CUMIPMT

```
CUMIPMT(rate, nper, pv, start_period, end_period, type)
```

The interest paid over several periods together.

**Arguments**

- `rate`: the interest rate per period, above 0
- `nper`: the number of periods
- `pv`: the loan, above 0
- `start_period`: the first period to count, from 1
- `end_period`: the last period to count
- `type`: when the payments are made: 0 at the end of each period, 1 at the start; it cannot be left
  out

**Example**

- `=CUMIPMT(5%/12, 360, 200000, 1, 12, 0)` → `-$9,932.99` (the interest of the first year)

### CUMPRINC

```
CUMPRINC(rate, nper, pv, start_period, end_period, type)
```

The part of a loan paid back over several periods together.

**Arguments**

- `rate`: the interest rate per period, above 0
- `nper`: the number of periods
- `pv`: the loan, above 0
- `start_period`: the first period to count, from 1
- `end_period`: the last period to count
- `type`: when the payments are made: 0 at the end of each period, 1 at the start; it cannot be left
  out

**Example**

- `=CUMPRINC(5%/12, 360, 200000, 1, 12, 0)` → `-$2,950.73` (paid back in the first year)

### FV

```
FV(rate, periods, payment, [present_value], [type])
```

The value of an investment at the end, with a constant payment per period.

**Arguments**

- `rate`: the interest rate per period
- `periods`: the number of periods
- `payment`: the payment per period, negative when it is paid in
- `present_value` (optional): the amount at the start, negative when it is paid in; default 0
- `type` (optional): when the payments are made: 0 at the end of each period (default), 1 at the
  start

**Example**

- `=FV(6%/12, 120, -200)` → `$32,775.87` (200 a month for 10 years)

### PV

```
PV(rate, periods, payment, [future_value], [type])
```

What future payments are worth today.

**Arguments**

- `rate`: the interest rate per period
- `periods`: the number of periods
- `payment`: the payment per period
- `future_value` (optional): an additional amount at the end, default 0
- `type` (optional): when the payments are made: 0 at the end of each period (default), 1 at the
  start

**Example**

- `=PV(8%/12, 240, 500)` → `-$59,777.15` (the price for 500 a month over 20 years)

### RATE

```
RATE(periods, payment, present_value, [future_value], [type], [guess])
```

The interest rate per period of a loan or savings plan. It is found by trial; `#NUM!` when no rate
fits.

**Arguments**

- `periods`: the number of periods
- `payment`: the payment per period
- `present_value`: the amount now
- `future_value` (optional): the amount at the end, default 0
- `type` (optional): when the payments are made: 0 at the end of each period (default), 1 at the
  start
- `guess` (optional): where the search starts, default 10 %; only needed when it fails

**Example**

- `=RATE(48, -200, 8000)` → `0.77%` (the monthly rate of a loan of 8,000 with 48 payments of 200)

### NPER

```
NPER(rate, payment, present_value, [future_value], [type])
```

The number of periods until a loan is paid back or a goal is reached; `#NUM!` when it never is.

**Arguments**

- `rate`: the interest rate per period
- `payment`: the payment per period
- `present_value`: the amount now
- `future_value` (optional): the amount at the end, default 0
- `type` (optional): when the payments are made: 0 at the end of each period (default), 1 at the
  start

**Example**

- `=NPER(1%, -100, -1000, 10000)` → `60.0821228538` (months until 1,000 plus 100 a month have grown to 10,000)

### NPV

```
NPV(rate, value1, [value2], ...)
```

The net present value: what future payments are worth today. The first one is one period away; a
payment made today is added separately.

**Arguments**

- `rate`: the interest rate per period
- `value1`, `value2`, ...: the payments at the end of each period, as values or ranges

**Example**

- `=NPV(10%, H3:H6) + H2` → `$332.46` (positive: the investment is worth it)

### XNPV

```
XNPV(rate, values, dates)
```

The net present value of payments on given dates.

**Arguments**

- `rate`: the interest rate per year
- `values`: the payments
- `dates`: their dates, as many as payments; none may be before the first one (`#NUM!` otherwise)

**Example**

- `=XNPV(9%, H2:H6, I2:I6)` → `$2,089.50`

### IRR

```
IRR(values, [guess])
```

The internal rate of return: the interest rate that payments in equal periods amount to.

**Arguments**

- `values`: the payments in order, the first one at the start; at least one must be negative and one
  positive (`#NUM!` otherwise)
- `guess` (optional): where the search starts, default 10 %; only needed when it fails

**Example**

- `=IRR(H2:H6)` → `11.54%`

### XIRR

```
XIRR(values, dates, [guess])
```

The internal rate of return per year of payments on given dates.

**Arguments**

- `values`: the payments; at least one must be negative and one positive (`#NUM!` otherwise)
- `dates`: their dates, as many as payments; none may be before the first one
- `guess` (optional): where the search starts, default 10 %; only needed when it fails

**Example**

- `=XIRR(H2:H6, I2:I6)` → `37.49%`

### MIRR

```
MIRR(values, finance_rate, reinvest_rate)
```

The modified internal rate of return, with separate rates for borrowed money and for returns that
are invested again.

**Arguments**

- `values`: the payments in equal periods; at least one must be negative and one positive (`#DIV/0!`
  otherwise)
- `finance_rate`: the interest rate paid for the money spent
- `reinvest_rate`: the interest rate earned on the returns

**Example**

- `=MIRR(H2:H6, 10%, 12%)` → `11.73%`

### EFFECT

```
EFFECT(nominal_rate, npery)
```

The effective yearly rate when interest is added several times a year.

**Arguments**

- `nominal_rate`: the nominal yearly rate, above 0
- `npery`: how often a year interest is added; decimals are cut off

**Example**

- `=EFFECT(5.25%, 4)` → `5.35%` (interest every quarter)

### NOMINAL

```
NOMINAL(effect_rate, npery)
```

The nominal yearly rate that belongs to an effective one; the opposite of `EFFECT`.

**Arguments**

- `effect_rate`: the effective yearly rate, above 0
- `npery`: how often a year interest is added; decimals are cut off

**Example**

- `=NOMINAL(5.35%, 4)` → `5.25%`

### RRI

```
RRI(nper, pv, fv)
```

The constant growth rate per period that leads from one value to another.

**Arguments**

- `nper`: the number of periods
- `pv`: the value at the start
- `fv`: the value at the end

**Example**

- `=RRI(10, 10000, 20000)` → `7.18%` (doubled in 10 years)

### PDURATION

```
PDURATION(rate, pv, fv)
```

How many periods a value needs to grow to another one.

**Arguments**

- `rate`: the growth rate per period, above 0
- `pv`: the value at the start, above 0
- `fv`: the value at the end, above 0

**Example**

- `=PDURATION(5%, 10000, 20000)` → `14.2066990829` (doubling at 5 %)

### FVSCHEDULE

```
FVSCHEDULE(principal, schedule)
```

The value of an amount after a series of different interest rates.

**Arguments**

- `principal`: the amount at the start
- `schedule`: the rates, one per period: a range or an array

**Example**

- `=FVSCHEDULE(1000, {0.05, 0.03, -0.02})` → `$1,059.87`

### SLN

```
SLN(cost, salvage, life)
```

Straight-line depreciation: the same amount every period.

**Arguments**

- `cost`: the price at the start
- `salvage`: the value at the end
- `life`: the number of periods in between

**Example**

- `=SLN(30000, 7500, 10)` → `$2,250.00`

### SYD

```
SYD(cost, salvage, life, per)
```

Depreciation by the sum of the years' digits: high at the start, falling by the same amount every
period.

**Arguments**

- `cost`: the price at the start
- `salvage`: the value at the end
- `life`: the number of periods in between
- `per`: which period, from 1 to `life`

**Example**

- `=SYD(30000, 7500, 10, 1)` → `$4,090.91` (the first year)

### DB

```
DB(cost, salvage, life, period, [month])
```

Fixed-declining balance depreciation: the same share of the remaining value every period. The share
is rounded to three decimals.

**Arguments**

- `cost`: the price at the start
- `salvage`: the value at the end
- `life`: the number of periods in between
- `period`: which period, from 1 to `life` (one more when the first year is not a full one)
- `month` (optional): how many months the first year has, default 12

**Example**

- `=DB(1000000, 100000, 6, 1, 7)` → `$186,083.33` (bought in June: 7 months in the first year)

### DDB

```
DDB(cost, salvage, life, period, [factor])
```

Double-declining balance depreciation: twice the straight-line share of the remaining value, never
below the salvage value.

**Arguments**

- `cost`: the price at the start
- `salvage`: the value at the end
- `life`: the number of periods in between
- `period`: which period, from 1 to `life`
- `factor` (optional): how fast the value falls, default 2

**Example**

- `=DDB(2400, 300, 10, 1)` → `$480.00`
