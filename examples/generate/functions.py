#!/usr/bin/env python3
"""Generate the function example workbooks `examples/functions-*.sheet.yaml`.

One file per theme, one sheet per function (aliases share a sheet: its title names all of
them). Every sheet: the name(s) in A1, the argument list (taken from `SIGNATURES` in
`src/formula/functions.rs`) in A2, a description in A3, then from row 5 the examples:
column A the formula as text, B what it does, C the live formula (array results spill to
the right and down); example data from column H. A test (`app::tests::example_files`)
checks that every function has a sheet and that results are errors only where the note
names that error.

Run from anywhere: `python3 examples/generate/functions.py`.
"""

import pathlib
import re

ROOT = pathlib.Path(__file__).resolve().parents[2]
SRC = (ROOT / "src/formula/functions.rs").read_text()
SIG = dict(re.findall(r'^\s*\("([A-Z0-9.]+)", "(.*)"\),$', SRC, re.M))


def col(i):
    s = ""
    i += 1
    while i:
        i, r = divmod(i - 1, 26)
        s = chr(65 + r) + s
    return s


def q(v):
    """A YAML scalar: always a single-quoted string."""
    return "'" + str(v).replace("'", "''") + "'"


def t(v):
    """Content that stays text (a leading ' forces text: no numbers, dates or formulas)."""
    return "'" + str(v)


class Sheet:
    def __init__(self, names, desc, data=None, ex=(), styles=None):
        self.names = names if isinstance(names, list) else [names]
        self.desc = desc
        self.data = data or []  # rows from H5, the first one is a header
        self.ex = list(ex)  # (formula, note[, rows the result needs])
        self.styles = styles or {}  # data cell -> style


FILES = {}


def file(name, title, intro, sheets):
    FILES[name] = (title, intro, sheets)


S = Sheet

# ---------------------------------------------------------------- math
amounts = [["Amount"], [12.5], [20], [7.5], ["n/a"], [10]]
file("math", "Math functions", "Sums, rounding, powers and logarithms.", [
    S("SUM", "Adds numbers. In ranges only numbers count: text and empty cells are skipped.",
      amounts, [("=SUM(H6:H10)", "the numbers of the column; 'n/a' is skipped: 50"),
                ("=SUM(H6:H7, 100)", "ranges and single values mixed: 132.5"),
                ("=SUM(1, \"2\")", "a number in quotes given directly is converted: 3")]),
    S("AVERAGE", "The arithmetic mean of the numbers (text and empty cells in ranges skipped).",
      amounts, [("=AVERAGE(H6:H10)", "50 / 4 numbers: 12.5"),
                ("=AVERAGE(H6:H7)", "(12.5 + 20) / 2: 16.25")]),
    S("MIN", "The smallest number.", amounts,
      [("=MIN(H6:H10)", "7.5"), ("=MIN(H6:H10, 5)", "a further value: 5")]),
    S("MAX", "The largest number.", amounts,
      [("=MAX(H6:H10)", "20"), ("=MAX(H6:H10, 100)", "100")]),
    S("COUNT", "How many numbers there are (text, booleans and empty cells in ranges do not count).",
      amounts, [("=COUNT(H6:H10)", "4 numbers, 'n/a' is text"),
                ("=COUNT(H6:H10, 1)", "plus one value: 5")]),
    S(["ABS", "FABS"], "The absolute value (without sign). FABS is Python's name.", amounts,
      [("=ABS(-7.5)", "7.5"), ("=ABS(H6-H7)", "12.5 - 20 = -7.5, without sign: 7.5"),
       ("=FABS(-2)", "the Python name: 2")]),
    S("ROUND", "Rounds to a number of digits, halves away from zero (negative digits: tens, hundreds).",
      None, [("=ROUND(2.675, 2)", "2.68 (decimal rounding)"),
             ("=ROUND(1234.5678, -2)", "to hundreds: 1200"),
             ("=ROUND(-2.5, 0)", "halves go away from zero: -3")]),
    S("ROUNDUP", "Rounds away from zero.", None,
      [("=ROUNDUP(3.141, 2)", "3.15"), ("=ROUNDUP(-3.141, 1)", "-3.2")]),
    S("ROUNDDOWN", "Rounds towards zero (cuts digits off).", None,
      [("=ROUNDDOWN(3.149, 2)", "3.14"), ("=ROUNDDOWN(1999, -3)", "1000")]),
    S("INT", "Rounds down to a whole number.", None,
      [("=INT(8.9)", "8"), ("=INT(-8.1)", "down, not towards zero: -9")]),
    S("MOD", "The remainder of a division; it has the sign of the divisor.", None,
      [("=MOD(10, 3)", "1"), ("=MOD(-10, 3)", "2"), ("=MOD(10, 0)", "division by zero: #DIV/0!")]),
    S("SQRT", "The square root.", None,
      [("=SQRT(16)", "4"), ("=SQRT(-1)", "no real root: #NUM!")]),
    S(["POWER", "POW"], "A number raised to a power (the same as ^). POW is Python's name.", None,
      [("=POWER(2, 10)", "1024"), ("=POWER(27, 1/3)", "cube root: 3"),
       ("=POW(2, 0.5)", "the Python name: the square root of 2")]),
    S(["PRODUCT", "PROD"], "Multiplies numbers. PROD is Python's name.", amounts,
      [("=PRODUCT(2, 3, 4)", "24"), ("=PRODUCT(H6:H7)", "12.5 x 20 = 250"),
       ("=PROD(2, 3)", "the Python name: 6")]),
    S(["SUMPRODUCT", "SUMPROD"], "Multiplies ranges element by element and adds the products. SUMPROD is Python's name.",
      [["Price", "Qty"], [2.5, 10], [4, 3], [1.2, 25]],
      [("=SUMPRODUCT(H6:H8, I6:I8)", "25 + 12 + 30 = 67 (the order's total)"),
       ("=SUMPRODUCT((I6:I8>5)*H6:H8)", "prices of lines with more than 5 pieces: 3.7"),
       ("=SUMPROD(H6:H8, I6:I8)", "the Python name: 67")]),
    S(["CEILING", "CEIL"], "Rounds up to a multiple (default 1). CEIL is Python's name.", None,
      [("=CEILING(4.3)", "5"), ("=CEILING(23, 5)", "25"), ("=CEILING(1.234, 0.05)", "1.25"),
       ("=CEIL(7.01)", "the Python name: 8")]),
    S("FLOOR", "Rounds down to a multiple (default 1).", None,
      [("=FLOOR(4.7)", "4"), ("=FLOOR(23, 5)", "20")]),
    S("SIGN", "1 for positive, -1 for negative numbers, 0 for zero.", None,
      [("=SIGN(-12)", "-1"), ("=SIGN(0)", "0")]),
    S("PI", "The number pi.", None,
      [("=PI()", "3.14159265358979"), ("=PI()*2^2", "the area of a circle with radius 2")]),
    S("EXP", "e raised to a power.", None,
      [("=EXP(1)", "e = 2.718..."), ("=EXP(LN(5))", "EXP undoes LN: 5")]),
    S("LN", "The natural logarithm.", None,
      [("=LN(EXP(2))", "2"), ("=LN(0)", "not defined: #NUM!")]),
    S("LOG", "The logarithm to a base (default 10).", None,
      [("=LOG(1000)", "3"), ("=LOG(8, 2)", "3")]),
    S("LOG10", "The logarithm to base 10.", None,
      [("=LOG10(0.01)", "-2")]),
    S("SUMSQ", "The sum of the squares.", None,
      [("=SUMSQ(3, 4)", "9 + 16 = 25")]),
    S("CBRT", "The cube root (also of negative numbers).", None,
      [("=CBRT(27)", "3"), ("=CBRT(-8)", "-2")]),
    S("EXP2", "2 raised to a power.", None, [("=EXP2(10)", "1024")]),
    S("EXPM1", "e^x - 1, exact also for tiny x.", None,
      [("=EXPM1(1E-10)", "1.00000000005E-10, all digits right"), ("=EXP(1E-10) - 1", "the plain way loses digits")]),
    S("LOG1P", "ln(1 + x), exact also for tiny x.", None, [("=LOG1P(1E-10)", "9.9999999995E-11, all digits right")]),
    S("LOG2", "The logarithm to base 2.", None,
      [("=LOG2(1024)", "10"), ("=LOG2(0)", "not defined: #NUM!")]),
    S("SQRTPI", "The square root of x times pi.", None, [("=SQRTPI(1)", "1.7724538509")]),
    S("ISQRT", "The integer square root (rounded down, exact).", None,
      [("=ISQRT(10)", "3"), ("=ISQRT(-1)", "#NUM! for negative numbers")]),
    S("FMA", "x * y + z, rounded only once.", None, [("=FMA(2, 3, 4)", "10")]),
    S("LDEXP", "x * 2^i.", None, [("=LDEXP(0.75, 4)", "12")]),
    S("FREXP", "Mantissa and exponent: x = m * 2^e with 0.5 <= m < 1 (two cells).", None,
      [("=FREXP(8)", "0.5 and 4")]),
    S("MODF", "The fractional and the integer part (two cells).", None,
      [("=MODF(3.75)", "0.75 and 3")]),
    S("HYPOT", "The length of a vector: the square root of the sum of squares.", None,
      [("=HYPOT(3, 4)", "5"), ("=HYPOT(1, 2, 2)", "3")]),
    S("DIST", "The distance between two points given as ranges.", [["x", "y"], [0, 0], [3, 4]],
      [("=DIST(H6:I6, H7:I7)", "from (0, 0) to (3, 4): 5")]),
    S("FSUM", "An exactly rounded sum.", None,
      [("=FSUM(1E+16, 1, -1E+16)", "1"), ("=SUM(1E+16, 1, -1E+16)", "a plain sum loses the 1: 0")]),
    S(["FACT", "FACTORIAL"], "The factorial n! (FACTORIAL: Python's name).", None,
      [("=FACT(5)", "120"), ("=FACTORIAL(10)", "3628800"), ("=FACT(171)", "too large: #NUM!")]),
    S("FACTDOUBLE", "The double factorial n!! = n (n-2) (n-4) ...", None,
      [("=FACTDOUBLE(7)", "7 * 5 * 3 = 105"), ("=FACTDOUBLE(6)", "6 * 4 * 2 = 48")]),
    S(["COMBIN", "COMB"], "Combinations: ways to choose k of n without order (COMB: Python's name).",
      None, [("=COMBIN(49, 6)", "lottery: 13983816"), ("=COMB(5, 2)", "10")]),
    S("COMBINA", "Combinations with repetition.", None, [("=COMBINA(4, 3)", "20")]),
    S(["PERMUT", "PERM"], "Permutations: ordered ways to pick k of n (PERM without k: n!).", None,
      [("=PERMUT(10, 3)", "720"), ("=PERM(4)", "4! = 24")]),
    S("PERMUTATIONA", "Permutations with repetition: n^k.", None, [("=PERMUTATIONA(3, 2)", "9")]),
    S("GCD", "The greatest common divisor.", None, [("=GCD(24, 36, 60)", "12")]),
    S("LCM", "The least common multiple.", None, [("=LCM(4, 6, 10)", "60")]),
    S("TRUNC", "Cuts off decimals (towards zero).", None,
      [("=TRUNC(8.97)", "8"), ("=TRUNC(-8.97)", "-8 (INT gives -9)"), ("=TRUNC(3.14159, 2)", "3.14")]),
    S("QUOTIENT", "The integer part of a division.", None,
      [("=QUOTIENT(17, 5)", "3"), ("=QUOTIENT(-17, 5)", "-3")]),
    S("MROUND", "Rounds to the nearest multiple.", None,
      [("=MROUND(10, 3)", "9"), ("=MROUND(-10, -3)", "-9"), ("=MROUND(5, -2)", "different signs: #NUM!")]),
    S("EVEN", "Rounds away from zero to an even integer.", None,
      [("=EVEN(1.5)", "2"), ("=EVEN(3)", "4"), ("=EVEN(-1)", "-2")]),
    S("ODD", "Rounds away from zero to an odd integer.", None,
      [("=ODD(1.5)", "3"), ("=ODD(2)", "3"), ("=ODD(0)", "1")]),
    S("FMOD", "The remainder with the sign of x (MOD takes the sign of the divisor).", None,
      [("=FMOD(-10, 3)", "-1"), ("=MOD(-10, 3)", "2")]),
    S("REMAINDER", "The IEEE remainder: x minus the nearest multiple of y.", None,
      [("=REMAINDER(10, 3)", "1"), ("=REMAINDER(11, 3)", "-1")]),
    S("COPYSIGN", "x with the sign of y.", None, [("=COPYSIGN(5, -0.1)", "-5")]),
    S("NEXTAFTER", "The next floating point number after x towards y.", None,
      [("=NEXTAFTER(1, 2) - 1", "the gap above 1: 2.22E-16")]),
    S("ULP", "The gap to the next floating point number.", None, [("=ULP(1)", "2.22E-16")]),
    S("ISCLOSE", "Whether two numbers are equal within a tolerance (default 1e-9 relative).", None,
      [("=ISCLOSE(0.1 + 0.2, 0.3)", "TRUE"), ("=0.1 + 0.2 = 0.3", "exact comparison: FALSE")]),
    S(["ERF", "ERF.PRECISE"], "The error function (ERF with two arguments: between two limits).", None,
      [("=ERF(1)", "0.8427007929"), ("=ERF(0, 1)", "the same"), ("=ERF.PRECISE(0.5)", "0.5204998778")]),
    S(["ERFC", "ERFC.PRECISE"], "The complementary error function 1 - ERF.", None,
      [("=ERFC(1)", "0.1572992071"), ("=ERFC.PRECISE(0)", "1")]),
    S("E", "Euler's number e.", None, [("=E()", "2.7182818285"), ("=LN(E())", "1")]),
    S("TAU", "2 pi.", None, [("=TAU()", "6.2831853072")]),
])

# ---------------------------------------------------------------- trigonometry
file("trigonometry", "Trigonometric and hyperbolic functions",
     "Angles are in radians; DEGREES and RADIANS convert.", [
    S("SIN", "The sine.", None, [("=SIN(PI()/6)", "0.5"), ("=SIN(RADIANS(90))", "1")]),
    S("COS", "The cosine.", None, [("=COS(0)", "1"), ("=COS(PI())", "-1")]),
    S("TAN", "The tangent.", None, [("=TAN(PI()/4)", "1")]),
    S("ASIN", "The arc sine (-pi/2 .. pi/2).", None,
      [("=DEGREES(ASIN(0.5))", "30"), ("=ASIN(2)", "outside -1..1: #NUM!")]),
    S("ACOS", "The arc cosine (0 .. pi).", None, [("=ACOS(-1)", "pi")]),
    S("ATAN", "The arc tangent (-pi/2 .. pi/2).", None, [("=4 * ATAN(1)", "pi")]),
    S("ATAN2", "The angle of the point (x, y), -pi .. pi; x comes first (Python's atan2 takes y first).",
      None, [("=ATAN2(1, 1)", "pi/4"), ("=ATAN2(-1, 0)", "pi"), ("=ATAN2(0, 0)", "no angle: #DIV/0!")]),
    S("SEC", "The secant 1 / cos.", None, [("=SEC(0)", "1")]),
    S("CSC", "The cosecant 1 / sin.", None,
      [("=CSC(PI()/2)", "1"), ("=CSC(0)", "sin 0 is 0: #DIV/0!")]),
    S("COT", "The cotangent cos / sin.", None,
      [("=COT(PI()/4)", "1"), ("=COT(0)", "#DIV/0!")]),
    S("ACOT", "The arc cotangent (0 .. pi).", None, [("=ACOT(1)", "pi/4"), ("=ACOT(-1)", "3 pi/4")]),
    S("DEGREES", "Radians to degrees.", None, [("=DEGREES(PI())", "180")]),
    S("RADIANS", "Degrees to radians.", None, [("=RADIANS(180)", "pi")]),
    S("SINH", "The hyperbolic sine.", None, [("=SINH(1)", "1.1752011936")]),
    S("COSH", "The hyperbolic cosine.", None, [("=COSH(0)", "1")]),
    S("TANH", "The hyperbolic tangent.", None, [("=TANH(0.5)", "0.4621171573")]),
    S("ASINH", "The inverse hyperbolic sine.", None, [("=ASINH(1)", "0.881373587")]),
    S("ACOSH", "The inverse hyperbolic cosine (x >= 1).", None,
      [("=ACOSH(1)", "0"), ("=ACOSH(0.5)", "below 1: #NUM!")]),
    S("ATANH", "The inverse hyperbolic tangent (-1 < x < 1).", None,
      [("=ATANH(0.5)", "0.5493061443"), ("=ATANH(1)", "#NUM!")]),
    S("SECH", "The hyperbolic secant 1 / cosh.", None, [("=SECH(0)", "1")]),
    S("CSCH", "The hyperbolic cosecant 1 / sinh.", None,
      [("=CSCH(1)", "0.8509181282"), ("=CSCH(0)", "#DIV/0!")]),
    S("COTH", "The hyperbolic cotangent 1 / tanh.", None, [("=COTH(1)", "1.3130352855")]),
    S("ACOTH", "The inverse hyperbolic cotangent (|x| > 1).", None,
      [("=ACOTH(2)", "0.5493061443"), ("=ACOTH(0.5)", "#NUM!")]),
])

# ---------------------------------------------------------------- statistics
scores = [["Score", "Hours"], [72, 5], [85, 8], [90, 9], [64, 3], [85, 7], [78, 6], [95, 10],
          [70, 4]]
R = "H6:H13"
file("statistics", "Statistics functions",
     "Averages, spread, ranks, percentiles and regression. Data: scores and study hours.", [
    S("MEDIAN", "The middle value (the mean of the two middle ones for an even count).", scores,
      [(f"=MEDIAN({R})", "(78 + 85) / 2 = 81.5"), ("=MEDIAN(1, 2, 3, 100)", "2.5: not pulled up by 100")]),
    S(["STDEV.S", "STDEV"], "The standard deviation of a sample (n - 1). STDEV is the older name.",
      scores, [(f"=STDEV.S({R})", "spread of the scores"), (f"=STDEV({R})", "the same")]),
    S(["STDEV.P", "STDEVP"], "The standard deviation of a whole population (n).", scores,
      [(f"=STDEV.P({R})", "a bit smaller than STDEV.S"), (f"=STDEVP({R})", "the same")]),
    S(["VAR.S", "VAR"], "The variance of a sample (n - 1).", scores,
      [(f"=VAR.S({R})", "STDEV.S squared"), (f"=VAR({R})", "the same")]),
    S(["VAR.P", "VARP"], "The variance of a population (n).", scores,
      [(f"=VAR.P({R})", "STDEV.P squared"), (f"=VARP({R})", "the same")]),
    S("LARGE", "The k-th largest number.", scores,
      [(f"=LARGE({R}, 1)", "95"), (f"=LARGE({R}, 2)", "90"),
       (f"=LARGE({R}, 9)", "only 8 numbers: #NUM!")]),
    S("SMALL", "The k-th smallest number.", scores,
      [(f"=SMALL({R}, 1)", "64"), (f"=SMALL({R}, 3)", "72")]),
    S("RANK", "The rank of a number in a list: 1 = largest (ascending when the 3rd argument is not 0).",
      scores, [(f"=RANK(90, {R})", "2nd largest"), (f"=RANK(85, {R})", "ties share a rank: 3"),
               (f"=RANK(90, {R}, 1)", "ascending: 7")]),
    S(["PERCENTILE.INC", "PERCENTILE"], "The k-th percentile (0 <= k <= 1), interpolated.", scores,
      [(f"=PERCENTILE.INC({R}, 0.9)", "90 % of the scores are below: 91.5"),
       (f"=PERCENTILE({R}, 0.5)", "the median: 81.5")]),
    S("PERCENTILE.EXC", "The k-th percentile without the ends (k must leave room at both ends).",
      scores, [(f"=PERCENTILE.EXC({R}, 0.25)", "70.5"),
               (f"=PERCENTILE.EXC({R}, 0.05)", "too close to 0 for 8 values: #NUM!")]),
    S(["QUARTILE.INC", "QUARTILE"], "Quartile 0 (minimum) to 4 (maximum).", scores,
      [(f"=QUARTILE.INC({R}, 1)", "the first quartile: 71.5"), (f"=QUARTILE({R}, 4)", "the maximum: 95")]),
    S("QUARTILE.EXC", "Quartile 1 to 3, computed like PERCENTILE.EXC.", scores,
      [(f"=QUARTILE.EXC({R}, 3)", "88.75")]),
    S(["PERCENTRANK.INC", "PERCENTRANK"], "The rank of x as a fraction of the list, interpolated between values.",
      scores, [(f"=PERCENTRANK.INC({R}, 85)", "4 of 7 gaps below: 0.571"),
               (f"=PERCENTRANK({R}, 80, 2)", "between 78 and 85, two digits: 0.46")]),
    S("PERCENTRANK.EXC", "The rank of x as a fraction, without the ends: (below + 1) / (n + 1).",
      scores, [(f"=PERCENTRANK.EXC({R}, 85)", "5 / 9: 0.555")]),
    S(["MODE.SNGL", "MODE"], "The most frequent number.", scores,
      [(f"=MODE.SNGL({R})", "85 appears twice"), ("=MODE(1, 2, 3)", "nothing repeats: #N/A")]),
    S("GEOMEAN", "The geometric mean (all numbers > 0), e.g. for growth rates.", scores,
      [("=GEOMEAN(2, 8)", "4"), ("=GEOMEAN(1.05, 1.10, 0.95)", "the average growth factor")]),
    S("HARMEAN", "The harmonic mean, e.g. for average speeds.", None,
      [("=HARMEAN(40, 60)", "the average speed over equal distances at 40 and 60 km/h: 48")]),
    S("AVEDEV", "The mean absolute deviation from the mean.", scores, [(f"=AVEDEV({R})", "")]),
    S("DEVSQ", "The sum of squared deviations from the mean.", scores, [(f"=DEVSQ({R})", "")]),
    S("SKEW", "The skewness of a sample: negative = longer tail to the left.", scores,
      [(f"=SKEW({R})", "")]),
    S("SKEW.P", "The skewness of a population.", scores, [(f"=SKEW.P({R})", "")]),
    S("KURT", "The excess kurtosis of a sample: positive = heavier tails than the normal distribution.",
      scores, [(f"=KURT({R})", "")]),
    S(["COVARIANCE.P", "COVAR"], "The covariance of two lists (population).", scores,
      [("=COVARIANCE.P(H6:H13, I6:I13)", "positive: scores rise with hours"),
       ("=COVAR(H6:H13, I6:I13)", "the same")]),
    S("COVARIANCE.S", "The covariance of two lists (sample).", scores,
      [("=COVARIANCE.S(H6:H13, I6:I13)", "")]),
    S("CORREL", "The correlation coefficient (-1 .. 1).", scores,
      [("=CORREL(H6:H13, I6:I13)", "close to 1: a strong linear relation")]),
    S("SLOPE", "The slope of the least squares line through (x, y).", scores,
      [("=SLOPE(H6:H13, I6:I13)", "points per extra hour")]),
    S("INTERCEPT", "Where the least squares line crosses x = 0.", scores,
      [("=INTERCEPT(H6:H13, I6:I13)", "score with no hours")]),
    S("RSQ", "R squared of the least squares line.", scores,
      [("=RSQ(H6:H13, I6:I13)", "share of the variation explained by the hours")]),
    S(["FORECAST.LINEAR", "FORECAST"], "The value of the least squares line at x.", scores,
      [("=FORECAST.LINEAR(12, H6:H13, I6:I13)", "expected score for 12 hours"),
       ("=FORECAST(0, H6:H13, I6:I13)", "at 0 hours: the intercept")]),
    S("TREND", "Values on the least squares line through known points, at new x values (spills).",
      [["x", "y", "new x"], [1, 3, 5], [2, 5, 6], [3, 7.5, 7], [4, 9, None]],
      [("=TREND(I6:I9, H6:H9, J6:J8)", "y at x = 5, 6, 7", 3),
       ("=TREND(I6:I9)", "without x (1, 2, 3, ...): the fitted values", 4)]),
    S("GROWTH", "Values on the exponential curve through known points, at new x values (spills).",
      [["x", "y", "new x"], [1, 2, 5], [2, 4, 6], [3, 8, None], [4, 16, None]],
      [("=GROWTH(I6:I9, H6:H9, J6:J7)", "doubling goes on: 32, 64", 2),
       ("=GROWTH(I6:I9, H6:H9, 4.5)", "between the points: 22.6")]),
    S("STANDARDIZE", "(x - mean) / standard deviation: how many deviations x is from the mean.",
      scores, [(f"=STANDARDIZE(95, AVERAGE({R}), STDEV.S({R}))", "")]),
    S("GAMMA", "The gamma function: GAMMA(n) = (n - 1)!", None,
      [("=GAMMA(5)", "4! = 24"), ("=GAMMA(0.5)", "the square root of pi"),
       ("=GAMMA(0)", "not defined: #NUM!")]),
    S(["GAMMALN", "GAMMALN.PRECISE", "LGAMMA"], "The natural logarithm of the gamma function (LGAMMA: Python's name).", None,
      [("=GAMMALN(10)", "ln(9!) = 12.80"), ("=GAMMALN.PRECISE(10)", "the same"),
       ("=LGAMMA(10)", "the same, Python's name")]),
])

# ---------------------------------------------------------------- distributions
groups = [["Before", "After"], [3, 6], [4, 19], [5, 3], [8, 2], [9, 14], [1, 4], [2, 5], [4, 17],
          [5, 1]]
file("distributions", "Probability distributions",
     "Normal, t, chi-squared, binomial, Poisson and exponential distributions, tests and confidence intervals.", [
    S(["NORM.DIST", "NORMDIST"], "The normal distribution: TRUE = probability up to x, FALSE = density.",
      None, [("=NORM.DIST(42, 40, 1.5, TRUE)", "P(X <= 42) for mean 40, sd 1.5: 0.909"),
             ("=NORM.DIST(42, 40, 1.5, FALSE)", "the density there: 0.109"),
             ("=NORMDIST(42, 40, 1.5, TRUE)", "the older name")]),
    S(["NORM.S.DIST", "NORMSDIST"], "The standard normal distribution (mean 0, sd 1); NORMSDIST is cumulative.",
      None, [("=NORM.S.DIST(1.96, TRUE)", "0.975"), ("=NORMSDIST(-1)", "0.159")]),
    S(["NORM.INV", "NORMINV"], "The x of a cumulative probability of the normal distribution.", None,
      [("=NORM.INV(0.95, 100, 15)", "the IQ that 95 % stay below: 124.7"),
       ("=NORM.INV(1, 0, 1)", "the probability must be below 1: #NUM!")]),
    S(["NORM.S.INV", "NORMSINV"], "The z of a cumulative probability of the standard normal distribution.",
      None, [("=NORM.S.INV(0.975)", "1.96"), ("=NORMSINV(0.5)", "0")]),
    S(["CONFIDENCE.NORM", "CONFIDENCE"], "Half the width of a confidence interval for a mean (normal distribution).",
      None, [("=CONFIDENCE.NORM(0.05, 2.5, 50)", "95 % interval of 50 values with sd 2.5: mean +- 0.693")]),
    S("CONFIDENCE.T", "Half the width of a confidence interval for a mean (t distribution, small samples).",
      None, [("=CONFIDENCE.T(0.05, 1, 50)", "0.284")]),
    S("T.DIST", "Student's t distribution (left tail; FALSE = density).", None,
      [("=T.DIST(1.5, 10, TRUE)", "0.918"), ("=T.DIST(0, 10, FALSE)", "the density at 0")]),
    S("T.DIST.2T", "The two-tailed probability of the t distribution.", None,
      [("=T.DIST.2T(2.228, 10)", "about 0.05")]),
    S("T.DIST.RT", "The right-tailed probability of the t distribution.", None,
      [("=T.DIST.RT(1.812, 10)", "about 0.05")]),
    S("TDIST", "The older t distribution function: x >= 0 with 1 or 2 tails.", None,
      [("=TDIST(2.228, 10, 2)", "like T.DIST.2T"), ("=TDIST(1.812, 10, 1)", "like T.DIST.RT")]),
    S("T.INV", "The t of a left-tailed probability.", None,
      [("=T.INV(0.975, 10)", "2.228")]),
    S(["T.INV.2T", "TINV"], "The t of a two-tailed probability.", None,
      [("=T.INV.2T(0.05, 10)", "2.228"), ("=TINV(0.05, 10)", "the older name")]),
    S(["T.TEST", "TTEST"], "The probability of Student's t-test: type 1 paired, 2 equal, 3 unequal variances.",
      groups, [("=T.TEST(H6:H14, I6:I14, 2, 1)", "paired, two-tailed: 0.196"),
               ("=T.TEST(H6:H14, I6:I14, 2, 3)", "independent groups, unequal variances"),
               ("=TTEST(H6:H14, I6:I14, 1, 2)", "one-tailed, equal variances")]),
    S("CHISQ.DIST", "The chi-squared distribution (left tail; FALSE = density).", None,
      [("=CHISQ.DIST(0.5, 1, TRUE)", "0.520"), ("=CHISQ.DIST(2, 3, FALSE)", "0.208")]),
    S(["CHISQ.DIST.RT", "CHIDIST"], "The right tail of the chi-squared distribution.", None,
      [("=CHISQ.DIST.RT(18.307, 10)", "0.05"), ("=CHIDIST(18.307, 10)", "the older name")]),
    S("CHISQ.INV", "The x of a left-tailed probability of the chi-squared distribution.", None,
      [("=CHISQ.INV(0.93, 1)", "3.283")]),
    S(["CHISQ.INV.RT", "CHIINV"], "The x of a right-tailed probability of the chi-squared distribution.",
      None, [("=CHISQ.INV.RT(0.05, 10)", "18.307"), ("=CHIINV(0.05, 10)", "the older name")]),
    S(["BINOM.DIST", "BINOMDIST"], "The binomial distribution: k successes in n trials.", None,
      [("=BINOM.DIST(6, 10, 0.5, FALSE)", "exactly 6 heads in 10 tosses: 0.205"),
       ("=BINOM.DIST(6, 10, 0.5, TRUE)", "at most 6 heads: 0.828"),
       ("=BINOMDIST(11, 10, 0.5, FALSE)", "more successes than trials: #NUM!")]),
    S(["BINOM.INV", "CRITBINOM"], "The smallest k whose cumulative binomial probability reaches alpha.",
      None, [("=BINOM.INV(6, 0.5, 0.75)", "4"), ("=CRITBINOM(100, 0.02, 0.95)", "5")]),
    S(["POISSON.DIST", "POISSON"], "The Poisson distribution: x events when mean events are expected.",
      None, [("=POISSON.DIST(2, 5, FALSE)", "exactly 2: 0.084"), ("=POISSON(2, 5, TRUE)", "at most 2: 0.125")]),
    S(["EXPON.DIST", "EXPONDIST"], "The exponential distribution (waiting times) with rate lambda.", None,
      [("=EXPON.DIST(0.2, 10, TRUE)", "0.865"), ("=EXPONDIST(0.2, 10, FALSE)", "the density: 1.353")]),
])

# ---------------------------------------------------------------- logic
logic = [["Score", "Day"], [72, 2], [45, 9], [90, 1]]
file("logic", "Logical functions", "Conditions and choices.", [
    S("IF", "One of two values, depending on a condition; only the chosen one is calculated.", logic,
      [("=IF(H6>=50, \"pass\", \"fail\")", "72: pass"), ("=IF(H7>=50, \"pass\", \"fail\")", "45: fail"),
       ("=IF(H8>=90, \"A\", IF(H8>=70, \"B\", \"C\"))", "nested: A")]),
    S("AND", "TRUE when all conditions hold.", logic,
      [("=AND(H6>50, H6<100)", "TRUE"), ("=AND(H6>50, H7>50)", "FALSE")]),
    S("OR", "TRUE when at least one condition holds.", logic,
      [("=OR(H6<50, H7<50)", "TRUE"), ("=OR(H6<50, H8<50)", "FALSE")]),
    S("NOT", "The opposite truth value.", logic, [("=NOT(H6>50)", "FALSE")]),
    S("IFS", "The value of the first condition that holds.", logic,
      [("=IFS(H6>=90, \"A\", H6>=70, \"B\", TRUE, \"C\")", "72: B"),
       ("=IFS(H7>100, \"x\")", "no condition holds: #N/A")]),
    S("SWITCH", "Compares a value with a list of cases; the last argument is the default.", logic,
      [("=SWITCH(I6, 1, \"Mon\", 2, \"Tue\", \"other\")", "Tue"),
       ("=SWITCH(I7, 1, \"Mon\", 2, \"Tue\", \"other\")", "9: the default, other")]),
    S("IFERROR", "A replacement for an error; the replacement is only calculated for an error.", logic,
      [("=IFERROR(H6/0, \"no result\")", "no result"), ("=IFERROR(H6/2, \"no result\")", "36")]),
    S("IFNA", "A replacement for #N/A only.", logic,
      [("=IFNA(MATCH(99, H6:H8, 0), \"not found\")", "not found"),
       ("=IFNA(1/0, \"x\")", "other errors stay: #DIV/0!")]),
])

# ---------------------------------------------------------------- text
file("text", "Text functions", "Joining, cutting, searching, formatting and regular expressions.", [
    S("CONCAT", "Joins texts and ranges (also the & operator).", [["First", "Last"], ["Anna", "Berg"]],
      [("=CONCAT(H6, \" \", I6)", "Anna Berg"), ("=CONCAT(H6:I6)", "a range: AnnaBerg"),
       ("=H6 & \"@example.org\"", "with &")]),
    S("LEN", "The number of characters.", None,
      [("=LEN(\"calcrs\")", "6"), ("=LEN(\" a \")", "spaces count: 3")]),
    S("UPPER", "In upper case.", None, [("=UPPER(\"total sum\")", "TOTAL SUM")]),
    S("LOWER", "In lower case.", None, [("=LOWER(\"E-Mail\")", "e-mail")]),
    S("PROPER", "First letter of each word upper case, the rest lower.", None,
      [("=PROPER(\"anna-lena MÜLLER\")", "Anna-Lena Müller")]),
    S("TRIM", "Without leading, trailing and double spaces.", None,
      [("=TRIM(\"  too   many  spaces \")", "too many spaces")]),
    S("LEFT", "The first characters (default 1).", None,
      [("=LEFT(\"2026-12-24\", 4)", "2026"), ("=LEFT(\"abc\")", "a")]),
    S("RIGHT", "The last characters (default 1).", None, [("=RIGHT(\"invoice.pdf\", 3)", "pdf")]),
    S("MID", "Characters from a position (1 = first).", None, [("=MID(\"2026-12-24\", 6, 2)", "12")]),
    S("TEXT", "A number as text in a format code (like a cell's number format).", None,
      [("=TEXT(1234.5, \"#,##0.00\")", "1,234.50"), ("=TEXT(0.256, \"0.0%\")", "25.6%"),
       ("=TEXT(DATE(2026, 12, 24), \"dddd, d mmmm yyyy\")", "Thursday, 24 December 2026"),
       ("=\"Total: \" & TEXT(42, \"0 \"\"pcs\"\"\")", "quoted text in the code (quotes doubled): Total: 42 pcs")]),
    S("SUBSTITUTE", "Replaces a text by another (all, or only the n-th occurrence).", None,
      [("=SUBSTITUTE(\"a-b-c\", \"-\", \"/\")", "a/b/c"), ("=SUBSTITUTE(\"a-b-c\", \"-\", \"/\", 2)", "a-b/c")]),
    S("REPLACE", "Replaces characters at a position.", None,
      [("=REPLACE(\"2026-12-24\", 1, 4, \"2027\")", "2027-12-24")]),
    S("FIND", "The position of a text, case-sensitive.", None,
      [("=FIND(\"o\", \"Hello World\")", "5"), ("=FIND(\"o\", \"Hello World\", 6)", "from position 6: 8"),
       ("=FIND(\"O\", \"Hello World\")", "case matters: #VALUE!")]),
    S("SEARCH", "The position of a text, without case, with wildcards * and ?.", None,
      [("=SEARCH(\"WORLD\", \"Hello World\")", "7"), ("=SEARCH(\"w?rld\", \"Hello World\")", "7")]),
    S("REPT", "A text repeated.", None, [("=REPT(\"*\", 5)", "*****"), ("=REPT(\"ab\", 3)", "ababab")]),
    S("VALUE", "A text read as a number (also dates, times, percentages).", None,
      [("=VALUE(\"12.5\") + 1", "13.5"), ("=VALUE(\"12%\")", "0.12"),
       ("=VALUE(\"2026-12-24\")", "the date's serial number")]),
    S("TEXTJOIN", "Joins texts with a delimiter; empty cells can be left out.",
      [["Name"], ["Anna"], [None], ["Ben"], ["Cleo"]],
      [("=TEXTJOIN(\", \", TRUE, H6:H9)", "Anna, Ben, Cleo"),
       ("=TEXTJOIN(\", \", FALSE, H6:H9)", "empty ones kept: Anna, , Ben, Cleo")]),
    S("EXACT", "TRUE when two texts are equal, case-sensitive.", None,
      [("=EXACT(\"abc\", \"ABC\")", "FALSE"), ("=\"abc\" = \"ABC\"", "= ignores case: TRUE")]),
    S("CHAR", "The character of a code 1..255 (Windows-1252).", None,
      [("=CHAR(65)", "A"), ("=CHAR(128)", "€")]),
    S("CODE", "The code of the first character (Windows-1252).", None,
      [("=CODE(\"A\")", "65"), ("=CODE(\"€\")", "128")]),
    S("UNICHAR", "The character of a Unicode code point.", None,
      [("=UNICHAR(9731)", "☃"), ("=UNICHAR(8364)", "€")]),
    S("UNICODE", "The Unicode code point of the first character.", None, [("=UNICODE(\"ä\")", "228")]),
    S("CLEAN", "Removes control characters (line breaks, tabs).", None,
      [("=LEN(CLEAN(\"a\" & CHAR(10) & \"b\"))", "the line break is removed: 2")]),
    S("TEXTSPLIT", "Splits a text into columns (and rows); the result spills.", None,
      [("=TEXTSPLIT(\"red,green,blue\", \",\")", "three columns"),
       ("=TEXTSPLIT(\"1,2;3,4\", \",\", \";\")", "two rows, two columns", 2),
       ("=TEXTSPLIT(\"a,,b\", \",\", , TRUE)", "empty pieces left out")]),
    S("TEXTBEFORE", "The text before a delimiter (the n-th; negative counts from the end).", None,
      [("=TEXTBEFORE(\"name@host.org\", \"@\")", "name"),
       ("=TEXTBEFORE(\"a.b.c\", \".\", -1)", "before the last dot: a.b"),
       ("=TEXTBEFORE(\"abc\", \"-\")", "not found: #N/A"),
       ("=TEXTBEFORE(\"abc\", \"-\", 1, 0, 0, \"none\")", "with a fallback")]),
    S("TEXTAFTER", "The text after a delimiter.", None,
      [("=TEXTAFTER(\"name@host.org\", \"@\")", "host.org"),
       ("=TEXTAFTER(\"a.b.c\", \".\", 2)", "after the second dot: c")]),
    S("REGEXTEST", "TRUE when a regular expression matches.", None,
      [("=REGEXTEST(\"order-1234\", \"\\d{4}\")", "four digits: TRUE"),
       ("=REGEXTEST(\"Alpha\", \"^a\")", "case-sensitive: FALSE"),
       ("=REGEXTEST(\"Alpha\", \"^a\", 1)", "ignoring case: TRUE")]),
    S("REGEXEXTRACT", "The first match, all matches (mode 1, spills down) or the groups (mode 2, spills right).",
      None, [("=REGEXEXTRACT(\"DylanWilliams\", \"[A-Z][a-z]+\")", "Dylan"),
             ("=REGEXEXTRACT(\"DylanWilliams\", \"[A-Z][a-z]+\", 1)", "all matches", 2),
             ("=REGEXEXTRACT(\"2026-12-24\", \"(\\d+)-(\\d+)-(\\d+)\", 2)", "the groups")]),
    S("REGEXREPLACE", "Replaces matches of a regular expression; $1 inserts a group.", None,
      [("=REGEXREPLACE(\"Sonia Brown\", \"(\\w+) (\\w+)\", \"$2, $1\")", "Brown, Sonia"),
       ("=REGEXREPLACE(\"a1b2c3\", \"\\d\", \"#\")", "all: a#b#c#"),
       ("=REGEXREPLACE(\"a1b2c3\", \"\\d\", \"#\", 2)", "only the 2nd: a1b#c3")]),
])

# ---------------------------------------------------------------- conditional
sales = [["Region", "Product", "Amount", "Note"], ["East", "Pen", 120, "x"], ["West", "Pen", 80, None],
         ["East", "Ink", 45, "y"], ["North", "Pen", 200, None], ["West", "Ink", 60, None],
         ["East", "Pad", 30, "z"]]
file("conditional", "Conditional counting and sums",
     "Counting and summing with criteria, subtotals. Data: sales per region and product.", [
    S("SUMIF", "Sums the values where a criterion holds.", sales,
      [("=SUMIF(H6:H11, \"East\", J6:J11)", "East: 120 + 45 + 30 = 195"),
       ("=SUMIF(J6:J11, \">100\")", "amounts above 100: 320")]),
    S("COUNTIF", "Counts the cells where a criterion holds (wildcards * and ? in text).", sales,
      [("=COUNTIF(H6:H11, \"East\")", "3"), ("=COUNTIF(I6:I11, \"P*\")", "Pen, Pen, Pen, Pad: 4"),
       ("=COUNTIF(J6:J11, \"<>80\")", "not 80: 5")]),
    S("AVERAGEIF", "The average of the values where a criterion holds.", sales,
      [("=AVERAGEIF(H6:H11, \"West\", J6:J11)", "(80 + 60) / 2 = 70")]),
    S("COUNTA", "Counts the cells that are not empty.", sales,
      [("=COUNTA(K6:K11)", "3 notes"), ("=COUNTA(H6:K11)", "all filled cells: 21")]),
    S("COUNTBLANK", "Counts the empty cells (and empty texts).", sales,
      [("=COUNTBLANK(K6:K11)", "3")]),
    S("SUMIFS", "Sums the values where all criteria hold.", sales,
      [("=SUMIFS(J6:J11, H6:H11, \"East\", I6:I11, \"Pen\")", "120")]),
    S("COUNTIFS", "Counts the rows where all criteria hold.", sales,
      [("=COUNTIFS(H6:H11, \"East\", J6:J11, \">40\")", "2")]),
    S("AVERAGEIFS", "The average where all criteria hold.", sales,
      [("=AVERAGEIFS(J6:J11, I6:I11, \"Pen\", J6:J11, \"<150\")", "(120 + 80) / 2 = 100")]),
    S("MAXIFS", "The largest value where all criteria hold.", sales,
      [("=MAXIFS(J6:J11, I6:I11, \"Ink\")", "60")]),
    S("MINIFS", "The smallest value where all criteria hold.", sales,
      [("=MINIFS(J6:J11, H6:H11, \"East\")", "30")]),
    S("SUBTOTAL", "An aggregate that leaves out filtered rows (101..111: also hidden ones) and other subtotals.",
      sales, [("=SUBTOTAL(9, J6:J11)", "the sum: 535"), ("=SUBTOTAL(1, J6:J11)", "the average"),
              ("=SUBTOTAL(9, J6:J11, C6)", "the subtotal above is not counted twice: 535")]),
    S("AGGREGATE", "Like SUBTOTAL with more functions; can skip errors (option 6) and hidden rows.",
      [["Values"], [10], ["=1/0"], [30], [25]],
      [("=AGGREGATE(9, 6, H6:H9)", "the sum past the error: 65"),
       ("=SUM(H6:H9)", "a plain SUM stops at the error: #DIV/0!"),
       ("=AGGREGATE(14, 6, H6:H9, 2)", "the 2nd largest: 25")]),
])

# ---------------------------------------------------------------- lookup
items = [["Code", "Item", "Price", None, "Score", "Grade"], ["A1", "Pen", 1.5, None, 0, "F"],
         ["B2", "Ink", 4.2, None, 50, "D"], ["C3", "Pad", 2.8, None, 65, "C"],
         ["D4", "Clip", 0.5, None, 80, "B"], [None, None, None, None, 90, "A"], [],
         ["Q1", "Q2", "Q3"], [100, 120, 90]]
file("lookup", "Lookup and reference functions",
     "Finding values in tables and building references. Data: an item list, a grade table and a quarter row.", [
    S("VLOOKUP", "Searches the first column of a table and returns a cell of the found row.", items,
      [("=VLOOKUP(\"C3\", H6:J9, 3, FALSE)", "exact: the price of C3, 2.8"),
       ("=VLOOKUP(72, L6:M10, 2)", "approximate (sorted list): the grade for 72, C"),
       ("=VLOOKUP(\"Z9\", H6:J9, 2, FALSE)", "not found: #N/A")]),
    S("HLOOKUP", "Searches the first row of a table and returns a cell of the found column.", items,
      [("=HLOOKUP(\"Q2\", H12:J13, 2, FALSE)", "120")]),
    S("XLOOKUP", "Finds a value and returns the matching cell, or a whole row (spills).", items,
      [("=XLOOKUP(\"B2\", H6:H9, J6:J9)", "4.2"),
       ("=XLOOKUP(\"Z9\", H6:H9, J6:J9, \"none\")", "with a value for not found"),
       ("=XLOOKUP(\"B2\", H6:H9, I6:J9)", "the row's item and price"),
       ("=XLOOKUP(72, L6:L10, M6:M10, , -1)", "exact or next smaller: C")]),
    S("XMATCH", "The position of a value, with match and search modes.", items,
      [("=XMATCH(\"Pad\", I6:I9)", "3"), ("=XMATCH(3, J6:J9, 1)", "exact or next larger: 4.2 is 2nd"),
       ("=XMATCH(\"C*\", I6:I9, 2)", "wildcards: Clip is 4th")]),
    S("LOOKUP", "Approximate lookup in a sorted list.", items,
      [("=LOOKUP(72, L6:L10, M6:M10)", "C")]),
    S("MATCH", "The position of a value (type 0 exact, 1 sorted ascending, -1 descending).", items,
      [("=MATCH(\"Ink\", I6:I9, 0)", "2"), ("=MATCH(85, L6:L10)", "the last score <= 85: 4")]),
    S("INDEX", "The cell at a row and column of a range.", items,
      [("=INDEX(H6:J9, 2, 3)", "4.2"), ("=INDEX(I6:I9, 4)", "Clip"),
       ("=INDEX(J6:J9, MATCH(\"Pad\", I6:I9, 0))", "with MATCH: 2.8")]),
    S("OFFSET", "A reference moved by rows and columns, optionally resized.", items,
      [("=OFFSET(H6, 2, 1)", "Pad"), ("=SUM(OFFSET(J6, 0, 0, 2, 1))", "J6:J7: 5.7")]),
    S("INDIRECT", "The reference written in a text.", items,
      [("=INDIRECT(\"I\" & 7)", "Ink"), ("=SUM(INDIRECT(\"J6:J9\"))", "9")]),
    S("CHOOSE", "The n-th of a list of values.", None,
      [("=CHOOSE(2, \"red\", \"green\", \"blue\")", "green")]),
    S("ROWS", "The number of rows of a range.", items, [("=ROWS(H6:J9)", "4")]),
    S("COLUMNS", "The number of columns of a range.", items, [("=COLUMNS(H6:J9)", "3")]),
])

# ---------------------------------------------------------------- information
file("information", "Information functions", "Types, positions and errors.", [
    S("ROW", "The row number of a reference (of the formula's own cell without one).", None,
      [("=ROW()", "the row of this cell: 6"), ("=ROW(H10)", "10")]),
    S("COLUMN", "The column number of a reference (of the formula's own cell without one).", None,
      [("=COLUMN()", "the column of this cell, C: 3"), ("=COLUMN(H1)", "8")]),
    S("ISEVEN", "TRUE for even numbers.", None, [("=ISEVEN(4)", "TRUE"), ("=ISEVEN(7)", "FALSE")]),
    S("ISODD", "TRUE for odd numbers.", None, [("=ISODD(7)", "TRUE")]),
    S("ISBLANK", "TRUE for an empty cell.", [["Value"], ["x"], [None]],
      [("=ISBLANK(H7)", "TRUE"), ("=ISBLANK(H6)", "FALSE")]),
    S("ISERROR", "TRUE for any error.", None, [("=ISERROR(1/0)", "TRUE"), ("=ISERROR(1)", "FALSE")]),
    S("ISNUMBER", "TRUE for a number.", None,
      [("=ISNUMBER(42)", "TRUE"), ("=ISNUMBER(\"42\")", "a text: FALSE")]),
    S("ISTEXT", "TRUE for a text.", None, [("=ISTEXT(\"abc\")", "TRUE")]),
    S("NA", "The error #N/A, e.g. to mark missing values.", None,
      [("=NA()", "#N/A on purpose"), ("=ISERROR(NA())", "TRUE")]),
])

# ---------------------------------------------------------------- dates
dates = [["Date", "Time", "Holidays"], ["2026-12-24", "14:30:15", "2026-12-24"],
         [None, None, "2026-12-25"]]
dstyles = {"H6": "date", "I6": "time", "J6": "date", "J7": "date"}
file("dates", "Date and time functions",
     "Dates are day numbers, the time is the fraction of a day.", [
    S("DATE", "A date from year, month and day; months and days roll over.", None,
      [("=DATE(2026, 12, 24)", "2026-12-24"), ("=DATE(2026, 13, 1)", "month 13: 2027-01-01"),
       ("=DATE(2026, 3, 0)", "day 0: the last day of February")]),
    S("TODAY", "Today's date (recalculated with every change).", None,
      [("=TODAY()", "today"), ("=TODAY() - DATE(2026, 1, 1)", "days since 2026-01-01")]),
    S("NOW", "The current date and time.", None,
      [("=NOW()", "now"), ("=NOW() - TODAY()", "the time of day as a fraction")]),
    S("YEAR", "The year of a date.", dates, [("=YEAR(H6)", "2026")], dstyles),
    S("MONTH", "The month of a date.", dates, [("=MONTH(H6)", "12")], dstyles),
    S("DAY", "The day of a date.", dates, [("=DAY(H6)", "24")], dstyles),
    S("WEEKDAY", "The day of the week: type 1 Sunday = 1, type 2 Monday = 1, type 3 Monday = 0.", dates,
      [("=WEEKDAY(H6)", "a Thursday: 5"), ("=WEEKDAY(H6, 2)", "4")], dstyles),
    S("HOUR", "The hour of a time.", dates, [("=HOUR(I6)", "14")], dstyles),
    S("MINUTE", "The minute of a time.", dates, [("=MINUTE(I6)", "30")], dstyles),
    S("SECOND", "The second of a time.", dates, [("=SECOND(I6)", "15")], dstyles),
    S("EDATE", "The date some months later (day clamped to the month's end).", dates,
      [("=EDATE(DATE(2026, 1, 31), 1)", "2026-02-28"), ("=EDATE(H6, -12)", "a year earlier")], dstyles),
    S("EOMONTH", "The last day of the month some months later.", dates,
      [("=EOMONTH(H6, 0)", "2026-12-31"), ("=EOMONTH(H6, 2)", "2027-02-28")], dstyles),
    S("DAYS", "The days between two dates.", dates,
      [("=DAYS(DATE(2027, 1, 1), H6)", "8"), ("=DATE(2027, 1, 1) - H6", "the same by subtraction")], dstyles),
    S("DATEDIF", "The difference in years, months or days (\"Y\" \"M\" \"D\" \"YM\" \"MD\" \"YD\").", dates,
      [("=DATEDIF(DATE(1990, 5, 17), H6, \"Y\")", "full years: 36"),
       ("=DATEDIF(DATE(1990, 5, 17), H6, \"YM\")", "months beyond the years: 7"),
       ("=DATEDIF(DATE(1990, 5, 17), H6, \"MD\")", "days beyond the months: 7")], dstyles),
    S("NETWORKDAYS", "Working days (Monday..Friday) between two dates, both included, without holidays.",
      dates, [("=NETWORKDAYS(DATE(2026, 12, 1), DATE(2026, 12, 31))", "23"),
              ("=NETWORKDAYS(DATE(2026, 12, 1), DATE(2026, 12, 31), J6:J7)", "without the holidays: 21")],
      dstyles),
    S("WORKDAY", "The date some working days later.", dates,
      [("=WORKDAY(H6, 5)", "five working days after Thursday 24th"),
       ("=WORKDAY(H6, 5, J6:J7)", "skipping the holidays")], dstyles),
    S("TIME", "A time from hours, minutes and seconds (wraps after 24 hours).", None,
      [("=TIME(14, 30, 0)", "14:30:00"), ("=TIME(25, 0, 0)", "01:00:00")]),
    S("DATEVALUE", "The date in a text.", None, [("=DATEVALUE(\"2026-12-24\")", "2026-12-24")]),
    S("TIMEVALUE", "The time in a text.", None, [("=TIMEVALUE(\"18:45\")", "18:45:00")]),
    S("WEEKNUM", "The week number (week 1 contains January 1; type 2: weeks start on Monday).", dates,
      [("=WEEKNUM(H6)", "52"), ("=WEEKNUM(DATE(2027, 1, 1))", "1")], dstyles),
    S("ISOWEEKNUM", "The ISO week number (weeks start on Monday, week 1 contains the first Thursday).",
      None, [("=ISOWEEKNUM(DATE(2027, 1, 1))", "a Friday in week 53 of 2026"),
             ("=ISOWEEKNUM(DATE(2027, 1, 4))", "1")]),
])

# ---------------------------------------------------------------- finance
flows = [["Cash flow", "Date"], [-10000, "2026-01-01"], [2750, "2026-03-01"],
         [4250, "2026-10-30"], [3250, "2027-02-15"], [2750, "2027-04-01"]]
fstyles = {f"I{r}": "date" for r in range(6, 11)}
fstyles.update({f"H{r}": "money" for r in range(6, 11)})
money6 = {f"H{r}": "money" for r in range(6, 12)}
file("finance", "Finance functions",
     "Loans, savings, investments and depreciation. Money paid out is negative.", [
    S("PMT", "The payment per period of a loan or savings plan.", None,
      [("=PMT(5%/12, 360, 200000)", "a 200,000 loan at 5 % for 30 years: -1073.64 a month"),
       ("=PMT(4%/12, 120, 0, 50000)", "saving 50,000 in 10 years: -339.56 a month")]),
    S("IPMT", "The interest part of one payment.", None,
      [("=IPMT(5%/12, 1, 360, 200000)", "the first month's interest: -833.33"),
       ("=IPMT(5%/12, 360, 360, 200000)", "the last month's: -4.45")]),
    S("PPMT", "The principal part of one payment (IPMT + PPMT = PMT).", None,
      [("=PPMT(5%/12, 1, 360, 200000)", "-240.31")]),
    S("CUMIPMT", "The interest paid between two periods.", None,
      [("=CUMIPMT(5%/12, 360, 200000, 1, 12, 0)", "interest in the first year")]),
    S("CUMPRINC", "The principal paid between two periods.", None,
      [("=CUMPRINC(5%/12, 360, 200000, 1, 12, 0)", "repaid in the first year")]),
    S("FV", "The future value of payments and a start amount.", None,
      [("=FV(6%/12, 120, -200)", "200 a month for 10 years at 6 %: 32,775")]),
    S("PV", "The present value of future payments.", None,
      [("=PV(8%/12, 240, 500)", "what 500 a month for 20 years is worth today: -59,777")]),
    S("NPV", "The net present value of payments at the end of each period.", flows,
      [("=NPV(10%, H7:H10) + H6", "the first payment is now, so it is added: positive = worth it")], fstyles),
    S("XNPV", "The net present value of payments on given dates.", flows,
      [("=XNPV(9%, H6:H10, I6:I10)", "")], fstyles),
    S("IRR", "The internal rate of return of payments in equal periods.",
      [["Cash flow"], [-70000], [12000], [15000], [18000], [21000], [26000]],
      [("=IRR(H6:H11)", "8.66 % a year")], money6),
    S("XIRR", "The internal rate of return of payments on given dates.", flows,
      [("=XIRR(H6:H10, I6:I10)", "37.5 % a year")], fstyles),
    S("MIRR", "The modified internal rate of return (finance and reinvestment rates).",
      [["Cash flow"], [-120000], [39000], [30000], [21000], [37000], [46000]],
      [("=MIRR(H6:H11, 10%, 12%)", "12.6 %")], money6),
    S("RATE", "The interest rate per period.", None,
      [("=RATE(48, -200, 8000)", "per month: 0.77 %"), ("=RATE(48, -200, 8000) * 12", "per year: 9.24 % (cell formatted as percent)", 1, "percent2")]),
    S("NPER", "The number of periods.", None,
      [("=NPER(1%, -100, -1000, 10000, 1)", "months to reach 10,000: 59.7")]),
    S("SLN", "Straight-line depreciation per period.", None,
      [("=SLN(30000, 7500, 10)", "2250 a year")]),
    S("SYD", "Sum-of-years' digits depreciation.", None,
      [("=SYD(30000, 7500, 10, 1)", "first year: 4090.91"), ("=SYD(30000, 7500, 10, 10)", "last year: 409.09")]),
    S("DB", "Fixed-declining balance depreciation (first year with the given months).", None,
      [("=DB(1000000, 100000, 6, 1, 7)", "first year, 7 months: 186,083.33"),
       ("=DB(1000000, 100000, 6, 2, 7)", "second year: 259,639.42")]),
    S("DDB", "Double-declining balance depreciation (or another factor).", None,
      [("=DDB(2400, 300, 10, 1)", "480"), ("=DDB(2400, 300, 10, 2, 1.5)", "306")]),
    S("EFFECT", "The effective annual rate of a nominal rate.", None,
      [("=EFFECT(5.25%, 4)", "quarterly interest: 5.35 %")]),
    S("NOMINAL", "The nominal annual rate of an effective rate.", None,
      [("=NOMINAL(5.3543%, 4)", "5.25 %")]),
    S("RRI", "The equivalent interest rate for a growth.", None,
      [("=RRI(10, 10000, 20000)", "doubling in 10 years: 7.18 % a year")]),
    S("PDURATION", "The periods needed for a growth.", None,
      [("=PDURATION(5%, 10000, 20000)", "doubling at 5 %: 14.2 years")]),
    S("FVSCHEDULE", "A principal grown by a series of rates.", None,
      [("=FVSCHEDULE(1000, {0.05, 0.03, -0.02})", "1059.87")]),
])

# ---------------------------------------------------------------- arrays
people = [["Name", "Score", "Bonus"], ["Anna", 82, 5], ["Ben", 91, 3], ["Cleo", 77, 8],
          ["Dan", 91, 2], ["Eve", 68, 6]]
dups = [["Name"], ["Anna"], ["Ben"], ["anna"], ["Cleo"], ["Ben"], ["Dan"]]
file("arrays", "Dynamic arrays, LET and LAMBDA",
     "Functions whose results spill into the cells right and below. Data: names, scores and bonuses.", [
    S("SEQUENCE", "A sequence of numbers.", None,
      [("=SEQUENCE(4)", "1 to 4 downwards", 4), ("=SEQUENCE(2, 3, 10, 10)", "2 x 3 from 10 in steps of 10", 2)]),
    S("TRANSPOSE", "Rows become columns.", people, [("=TRANSPOSE(H5:J6)", "3 rows, 2 columns", 3)]),
    S("UNIQUE", "The distinct values (text without case).", dups,
      [("=UNIQUE(H6:H11)", "Anna, Ben, Cleo, Dan", 4), ("=UNIQUE(H6:H11, , TRUE)", "only those that appear once", 2)]),
    S("SORT", "Sorted by a column (1 = ascending, -1 = descending).", people,
      [("=SORT(H6:I10, 2, -1)", "by score, best first", 5)]),
    S("SORTBY", "Sorted by other rows or columns, several keys.", people,
      [("=SORTBY(H6:H10, I6:I10, -1, J6:J10, 1)", "by score, ties by bonus", 5)]),
    S("FILTER", "The rows where a condition holds.", people,
      [("=FILTER(H6:I10, I6:I10>80)", "scores above 80", 3),
       ("=FILTER(H6:H10, I6:I10>100, \"nobody\")", "nothing matches: the fallback")]),
    S("VSTACK", "Arrays below each other.", None, [("=VSTACK({1, 2}, {3, 4})", "2 rows", 2)]),
    S("HSTACK", "Arrays side by side.", None, [("=HSTACK({1; 2}, {\"a\"; \"b\"})", "2 columns", 2)]),
    S("TAKE", "The first rows/columns (negative: the last).", people,
      [("=TAKE(H6:I10, 2)", "the first two rows", 2), ("=TAKE(H6:I10, -1)", "the last row")]),
    S("DROP", "All but the first rows/columns (negative: the last).", people,
      [("=DROP(H6:I10, 3)", "the last two rows", 2)]),
    S("CHOOSECOLS", "Some columns, in any order.", people, [("=CHOOSECOLS(H6:J7, 3, 1)", "bonus and name", 2)]),
    S("CHOOSEROWS", "Some rows (negative counts from the end).", people,
      [("=CHOOSEROWS(H6:J10, 1, -1)", "the first and the last row", 2)]),
    S("TOCOL", "All values in one column.", people, [("=TOCOL(H6:I7)", "4 values", 4)]),
    S("TOROW", "All values in one row.", people, [("=TOROW(H6:I7)", "4 values")]),
    S("LET", "Names values for a calculation, so they are written and calculated once.", people,
      [("=LET(x, 5, y, x * 2, x + y)", "15"),
       ("=LET(s, I6:I10, MAX(s) - MIN(s))", "the range of the scores: 23")]),
    S("LAMBDA", "Makes a function: call it directly, name it with LET, or give it to MAP and the others.",
      None, [("=LAMBDA(x, x * x)(7)", "49"), ("=LET(sq, LAMBDA(n, n * n), sq(3) + sq(4))", "25")]),
    S("MAP", "Applies a LAMBDA to each value.", people,
      [("=MAP(I6:I10, LAMBDA(v, IF(v > 80, \"high\", \"low\")))", "one result per score", 5)]),
    S("REDUCE", "Accumulates one value over an array.", people,
      [("=REDUCE(0, I6:I10, LAMBDA(acc, v, acc + v))", "the sum: 409")]),
    S("SCAN", "Every intermediate value of REDUCE.", people,
      [("=SCAN(0, I6:I10, LAMBDA(acc, v, acc + v))", "running total", 5)]),
    S("BYROW", "One value per row.", people,
      [("=BYROW(I6:J10, LAMBDA(r, SUM(r)))", "score plus bonus", 5)]),
    S("BYCOL", "One value per column.", people, [("=BYCOL(I6:J10, LAMBDA(c, MAX(c)))", "the best score and bonus")]),
    S("MAKEARRAY", "An array computed from row and column numbers.", None,
      [("=MAKEARRAY(3, 3, LAMBDA(r, c, r * c))", "a multiplication table", 3)]),
])


# ---------------------------------------------------------------- writing

def sheet_name(names):
    return names[0]


def write(key, title, intro, sheets):
    out = [f"# calcrs example: {title.lower()}, one sheet per function.",
           "# Generated by examples/generate/functions.py; edit that script, not this file.",
           "format_version: 1", "styles:",
           "  title: { bold: true, fg: blue }", "  code: { italic: true }",
           "  header: { bold: true, border: bottom }", "  date: { number: date }",
           "  time: { number: time }", "  percent2: { number: percent, decimals: 2 }",
           "  money: { number: currency }", "  note: { wrap: true }", "sheets:"]
    # Overview
    out += ["  - name: Overview", "    column_widths: { A: 18, B: 96 }", "    cells:",
            f"      A1: {{ value: {q(t(title))}, style: title }}",
            f"      A2: {{ value: {q(t(intro + ' One sheet per function (Ctrl+PageDown: next sheet).'))}, style: code }}",
            f"      A4: {{ value: 'Sheet', style: header }}", f"      B4: {{ value: 'Function', style: header }}"]
    for i, s in enumerate(sheets):
        r = 5 + i
        out.append(f"      A{r}: {{ value: {q(sheet_name(s.names))} }}")
        out.append(f"      B{r}: {{ value: {q(t(' / '.join(s.names) + ': ' + s.desc))} }}")
    for s in sheets:
        cells = {}
        styles = dict(s.styles)
        cells["A1"] = (t(" / ".join(s.names)), "title")
        sig = SIG.get(s.names[0])
        assert sig is not None, s.names[0]
        cells["A2"] = (t(f"{s.names[0]}({sig})"), "code")
        cells["A3"] = (t(s.desc), None)
        cells["A5"] = ("Formula", "header")
        cells["B5"] = ("What it does", "header")
        cells["C5"] = ("Result", "header")
        row = 6
        for e in s.ex:
            f, note = e[0], e[1]
            space = e[2] if len(e) > 2 else 1
            style = e[3] if len(e) > 3 else None
            cells[f"A{row}"] = ("'" + f, None)
            cells[f"B{row}"] = (t(note) if note else "", "note")
            cells[f"C{row}"] = (f, style)
            row += space
        for r, data_row in enumerate(s.data):
            for c, v in enumerate(data_row):
                if v is None:
                    continue
                a = f"{col(7 + c)}{5 + r}"
                cells[a] = (v, "header" if r == 0 else styles.get(a))
        # Data from column H: narrow gap columns so it is on screen (array results spill
        # into D..G, so there they keep a usable width).
        data = "H: 13, I: 13, J: 12, K: 12"
        widths = (f"{{ A: 38, B: 30, C: 9, D: 9, E: 9, F: 9, G: 3, {data} }}" if key == "arrays"
                  else f"{{ A: 38, B: 40, C: 18, D: 2, E: 2, F: 2, G: 2, {data} }}")
        out += [f"  - name: {q(sheet_name(s.names))}",
                f"    column_widths: {widths}", "    cells:"]

        def order(a):
            m = re.fullmatch(r"([A-Z]+)(\d+)", a)
            return (int(m.group(2)), len(m.group(1)), m.group(1))

        for a in sorted(cells, key=order):
            v, st = cells[a]
            extra = f", style: {st}" if st else ""
            out.append(f"      {a}: {{ value: {q(v)}{extra} }}")
    path = ROOT / "examples" / f"functions-{key}.sheet.yaml"
    path.write_text("\n".join(out) + "\n")
    return len(sheets)


total = 0
for key, (title, intro, sheets) in FILES.items():
    total += write(key, title, intro, sheets)
print(f"{len(FILES)} files, {total} function sheets")
