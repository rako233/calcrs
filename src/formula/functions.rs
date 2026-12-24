//! Built-in functions. To add one: write `fn name(ctx, args) -> R` and add a row to `FUNCTIONS`.

use std::cmp::Ordering;

use super::eval::{Arg, Ctx, Grid};
use super::parser::Expr;
use super::{finance, mathfns, stats};
use crate::address::CellAddr;
use crate::date;
use crate::value::{ErrorKind, Value, compare};

type R = Result<Value, ErrorKind>;
type Func = fn(&Ctx, &[Expr]) -> R;

struct Def {
  name: &'static str,
  min_args: usize,
  /// `None` = unlimited.
  max_args: Option<usize>,
  f: Func,
}

const fn def(name: &'static str, min_args: usize, max_args: Option<usize>, f: Func) -> Def {
  Def {
    name,
    min_args,
    max_args,
    f,
  }
}

const N: Option<usize> = None;

#[rustfmt::skip]
static FUNCTIONS: &[Def] = &[
  // Math
  def("SUM",     1, N,       sum),
  def("AVERAGE", 1, N,       average),
  def("MIN",     1, N,       min),
  def("MAX",     1, N,       max),
  def("COUNT",   1, N,       count),
  def("ABS",     1, Some(1), abs),
  def("ROUND",   1, Some(2), round),
  def("INT",     1, Some(1), int),
  def("MOD",     2, Some(2), modulo),
  def("SQRT",    1, Some(1), sqrt),
  def("POWER",   2, Some(2), power),
  def("PRODUCT", 1, N,       product),
  def("SUMPRODUCT", 1, N,    sumproduct),
  def("ROUNDUP",   1, Some(2), roundup),
  def("ROUNDDOWN", 1, Some(2), rounddown),
  def("CEILING", 1, Some(2), ceiling),
  def("FLOOR",   1, Some(2), floor),
  def("SIGN",    1, Some(1), sign),
  def("PI",      0, Some(0), pi),
  def("EXP",     1, Some(1), exp),
  def("LN",      1, Some(1), ln),
  def("LOG",     1, Some(2), log),
  def("LOG10",   1, Some(1), log10),
  // Statistics
  def("MEDIAN",   1, N,       median),
  def("STDEV",    1, N,       stdev),
  def("STDEV.S",  1, N,       stdev),
  def("STDEVP",   1, N,       stdevp),
  def("STDEV.P",  1, N,       stdevp),
  def("VAR",      1, N,       var),
  def("VAR.S",    1, N,       var),
  def("VARP",     1, N,       varp),
  def("VAR.P",    1, N,       varp),
  def("LARGE",    2, Some(2), large),
  def("SMALL",    2, Some(2), small),
  def("RANK",     2, Some(3), rank),
  // Logic
  def("IF",      2, Some(3), if_),
  def("AND",     1, N,       and),
  def("OR",      1, N,       or),
  def("NOT",     1, Some(1), not),
  def("IFS",     2, N,       ifs),
  def("SWITCH",  3, N,       switch),
  def("IFNA",    2, Some(2), ifna),
  // Text
  def("CONCAT",  1, N,       concat),
  def("LEN",     1, Some(1), len),
  def("UPPER",   1, Some(1), upper),
  def("LOWER",   1, Some(1), lower),
  def("TRIM",    1, Some(1), trim),
  def("LEFT",    1, Some(2), left),
  def("RIGHT",   1, Some(2), right),
  def("MID",     3, Some(3), mid),
  def("TEXT",       2, Some(2), text_fn),
  def("SUBSTITUTE", 3, Some(4), substitute),
  def("REPLACE",    4, Some(4), replace),
  def("FIND",       2, Some(3), find_fn),
  def("SEARCH",     2, Some(3), search),
  def("REPT",       2, Some(2), rept),
  def("PROPER",     1, Some(1), proper),
  def("VALUE",      1, Some(1), value_fn),
  def("TEXTJOIN",   3, N,       textjoin),
  def("EXACT",      2, Some(2), exact),
  // Conditional aggregates
  def("SUMIF",     2, Some(3), sumif),
  def("COUNTIF",   2, Some(2), countif),
  def("AVERAGEIF", 2, Some(3), averageif),
  def("COUNTA",    1, N,       counta),
  def("SUMIFS",     3, N,       sumifs),
  def("COUNTIFS",   2, N,       countifs),
  def("AVERAGEIFS", 3, N,       averageifs),
  def("MAXIFS",     3, N,       maxifs),
  def("MINIFS",     3, N,       minifs),
  // Lookup
  def("VLOOKUP", 3, Some(4), vlookup),
  def("HLOOKUP", 3, Some(4), hlookup),
  def("XLOOKUP", 3, Some(6), in_eval),
  def("XMATCH",  2, Some(4), xmatch),
  def("LOOKUP",  2, Some(3), lookup),
  def("MATCH",   2, Some(3), match_),
  def("INDEX",   2, Some(3), index),
  def("IFERROR", 2, Some(2), iferror),
  def("NA",      0, Some(0), na),
  // Information
  def("ROW",      0, Some(1), row),
  def("COLUMN",   0, Some(1), column),
  def("ISEVEN",   1, Some(1), iseven),
  def("ISODD",    1, Some(1), isodd),
  def("ISBLANK",  1, Some(1), isblank),
  def("ISERROR",  1, Some(1), iserror),
  def("ISNUMBER", 1, Some(1), isnumber),
  def("ISTEXT",   1, Some(1), istext),
  // Date and time (serial numbers, see `date`)
  def("DATE",    3, Some(3), date_),
  def("TODAY",   0, Some(0), today),
  def("NOW",     0, Some(0), now),
  def("YEAR",    1, Some(1), year),
  def("MONTH",   1, Some(1), month),
  def("DAY",     1, Some(1), day),
  def("WEEKDAY", 1, Some(2), weekday),
  def("HOUR",    1, Some(1), hour),
  def("MINUTE",  1, Some(1), minute),
  def("SECOND",  1, Some(1), second),
  def("EDATE",   2, Some(2), edate),
  def("EOMONTH", 2, Some(2), eomonth),
  def("DAYS",    2, Some(2), days),
  def("DATEDIF", 3, Some(3), datedif),
  def("NETWORKDAYS", 2, Some(3), networkdays),
  def("WORKDAY", 2, Some(3), workday),
  // Finance (the usual sign convention: money paid out is negative)
  def("PMT",     3, Some(5), pmt),
  def("FV",      3, Some(5), fv),
  def("PV",      3, Some(5), pv),
  def("NPV",     2, N,       npv),
  def("RATE",    3, Some(6), rate),
  def("NPER",    3, Some(5), nper),
  def("IRR",     1, Some(2), irr),
  def("XNPV",    3, Some(3), xnpv),
  // Seventh set: trigonometry and the rest of Python's math (`mathfns.rs`)
  def("SIN", 1, Some(1), mathfns::sin),
  def("COS", 1, Some(1), mathfns::cos),
  def("TAN", 1, Some(1), mathfns::tan),
  def("ASIN", 1, Some(1), mathfns::asin),
  def("ACOS", 1, Some(1), mathfns::acos),
  def("ATAN", 1, Some(1), mathfns::atan),
  def("ATAN2", 2, Some(2), mathfns::atan2),
  def("SEC", 1, Some(1), mathfns::sec),
  def("CSC", 1, Some(1), mathfns::csc),
  def("COT", 1, Some(1), mathfns::cot),
  def("ACOT", 1, Some(1), mathfns::acot),
  def("DEGREES", 1, Some(1), mathfns::degrees),
  def("RADIANS", 1, Some(1), mathfns::radians),
  def("SINH", 1, Some(1), mathfns::sinh),
  def("COSH", 1, Some(1), mathfns::cosh),
  def("TANH", 1, Some(1), mathfns::tanh),
  def("ASINH", 1, Some(1), mathfns::asinh),
  def("ACOSH", 1, Some(1), mathfns::acosh),
  def("ATANH", 1, Some(1), mathfns::atanh),
  def("SECH", 1, Some(1), mathfns::sech),
  def("CSCH", 1, Some(1), mathfns::csch),
  def("COTH", 1, Some(1), mathfns::coth),
  def("ACOTH", 1, Some(1), mathfns::acoth),
  def("CBRT", 1, Some(1), mathfns::cbrt),
  def("EXP2", 1, Some(1), mathfns::exp2),
  def("EXPM1", 1, Some(1), mathfns::expm1),
  def("LOG1P", 1, Some(1), mathfns::log1p),
  def("LOG2", 1, Some(1), mathfns::log2),
  def("SQRTPI", 1, Some(1), mathfns::sqrtpi),
  def("ISQRT", 1, Some(1), mathfns::isqrt),
  def("FMA", 3, Some(3), mathfns::fma),
  def("LDEXP", 2, Some(2), mathfns::ldexp),
  def("HYPOT", 1, N, mathfns::hypot),
  def("FSUM", 1, N, mathfns::fsum),
  def("DIST", 2, Some(2), mathfns::dist),
  def("FACT", 1, Some(1), mathfns::fact),
  def("FACTORIAL", 1, Some(1), mathfns::fact),
  def("FACTDOUBLE", 1, Some(1), mathfns::factdouble),
  def("COMBIN", 2, Some(2), mathfns::combin),
  def("COMB", 2, Some(2), mathfns::combin),
  def("COMBINA", 2, Some(2), mathfns::combina),
  def("PERMUT", 2, Some(2), mathfns::permut),
  def("PERM", 1, Some(2), mathfns::permut),
  def("PERMUTATIONA", 2, Some(2), mathfns::permutationa),
  def("GCD", 1, N, mathfns::gcd),
  def("LCM", 1, N, mathfns::lcm),
  def("TRUNC", 1, Some(2), mathfns::trunc),
  def("QUOTIENT", 2, Some(2), mathfns::quotient),
  def("MROUND", 2, Some(2), mathfns::mround),
  def("EVEN", 1, Some(1), mathfns::even),
  def("ODD", 1, Some(1), mathfns::odd),
  def("FMOD", 2, Some(2), mathfns::fmod),
  def("REMAINDER", 2, Some(2), mathfns::remainder),
  def("COPYSIGN", 2, Some(2), mathfns::copysign),
  def("NEXTAFTER", 2, Some(3), mathfns::nextafter),
  def("ULP", 1, Some(1), mathfns::ulp),
  def("ISCLOSE", 2, Some(4), mathfns::isclose),
  def("MODF", 1, Some(1), in_eval),
  def("FREXP", 1, Some(1), in_eval),
  def("ERF", 1, Some(2), mathfns::erf),
  def("ERF.PRECISE", 1, Some(1), mathfns::erf),
  def("ERFC", 1, Some(1), mathfns::erfc),
  def("ERFC.PRECISE", 1, Some(1), mathfns::erfc),
  def("E", 0, Some(0), mathfns::e),
  def("TAU", 0, Some(0), mathfns::tau),
  def("CEIL", 1, Some(2), ceiling),
  def("FABS", 1, Some(1), abs),
  def("POW", 2, Some(2), power),
  def("PROD", 1, N, product),
  def("SUMPROD", 1, N, sumproduct),
  def("LGAMMA", 1, Some(1), stats::gammaln),
  // Fifth set: statistics and finance (`stats.rs`, `finance.rs`)
  def("PERCENTILE", 2, Some(2), stats::percentile),
  def("PERCENTILE.INC", 2, Some(2), stats::percentile),
  def("PERCENTILE.EXC", 2, Some(2), stats::percentile_x),
  def("QUARTILE", 2, Some(2), stats::quartile),
  def("QUARTILE.INC", 2, Some(2), stats::quartile),
  def("QUARTILE.EXC", 2, Some(2), stats::quartile_x),
  def("PERCENTRANK", 2, Some(3), stats::percentrank),
  def("PERCENTRANK.INC", 2, Some(3), stats::percentrank),
  def("PERCENTRANK.EXC", 2, Some(3), stats::percentrank_x),
  def("MODE", 1, N, stats::mode),
  def("MODE.SNGL", 1, N, stats::mode),
  def("GEOMEAN", 1, N, stats::geomean),
  def("HARMEAN", 1, N, stats::harmean),
  def("AVEDEV", 1, N, stats::avedev),
  def("DEVSQ", 1, N, stats::devsq),
  def("SKEW", 1, N, stats::skew),
  def("SKEW.P", 1, N, stats::skew_p),
  def("KURT", 1, N, stats::kurt),
  def("COVARIANCE.P", 2, Some(2), stats::covariance_p),
  def("COVAR", 2, Some(2), stats::covariance_p),
  def("COVARIANCE.S", 2, Some(2), stats::covariance_s),
  def("STANDARDIZE", 3, Some(3), stats::standardize),
  def("GAMMALN", 1, Some(1), stats::gammaln),
  def("GAMMALN.PRECISE", 1, Some(1), stats::gammaln),
  def("GAMMA", 1, Some(1), stats::gamma),
  def("NORM.DIST", 4, Some(4), stats::norm_dist),
  def("NORMDIST", 4, Some(4), stats::norm_dist),
  def("NORM.S.DIST", 2, Some(2), stats::norm_s_dist),
  def("NORMSDIST", 1, Some(1), stats::norm_s_dist),
  def("NORM.INV", 3, Some(3), stats::norm_inv_fn),
  def("NORMINV", 3, Some(3), stats::norm_inv_fn),
  def("NORM.S.INV", 1, Some(1), stats::norm_s_inv),
  def("NORMSINV", 1, Some(1), stats::norm_s_inv),
  def("CONFIDENCE.NORM", 3, Some(3), stats::confidence_norm),
  def("CONFIDENCE", 3, Some(3), stats::confidence_norm),
  def("CONFIDENCE.T", 3, Some(3), stats::confidence_t),
  def("T.DIST", 3, Some(3), stats::t_dist),
  def("T.DIST.2T", 2, Some(2), stats::t_dist_2t),
  def("T.DIST.RT", 2, Some(2), stats::t_dist_rt),
  def("TDIST", 3, Some(3), stats::tdist),
  def("T.INV", 2, Some(2), stats::t_inv),
  def("T.INV.2T", 2, Some(2), stats::t_inv_2t_fn),
  def("TINV", 2, Some(2), stats::t_inv_2t_fn),
  def("T.TEST", 4, Some(4), stats::t_test),
  def("TTEST", 4, Some(4), stats::t_test),
  def("CHISQ.DIST", 3, Some(3), stats::chisq_dist),
  def("CHISQ.DIST.RT", 2, Some(2), stats::chisq_dist_rt),
  def("CHIDIST", 2, Some(2), stats::chisq_dist_rt),
  def("CHISQ.INV", 2, Some(2), stats::chisq_inv),
  def("CHISQ.INV.RT", 2, Some(2), stats::chisq_inv_rt),
  def("CHIINV", 2, Some(2), stats::chisq_inv_rt),
  def("BINOM.DIST", 4, Some(4), stats::binom_dist),
  def("BINOMDIST", 4, Some(4), stats::binom_dist),
  def("BINOM.INV", 3, Some(3), stats::binom_inv),
  def("CRITBINOM", 3, Some(3), stats::binom_inv),
  def("POISSON.DIST", 3, Some(3), stats::poisson_dist),
  def("POISSON", 3, Some(3), stats::poisson_dist),
  def("EXPON.DIST", 3, Some(3), stats::expon_dist),
  def("EXPONDIST", 3, Some(3), stats::expon_dist),
  def("IPMT", 4, Some(6), finance::ipmt),
  def("PPMT", 4, Some(6), finance::ppmt),
  def("CUMIPMT", 6, Some(6), finance::cumipmt),
  def("CUMPRINC", 6, Some(6), finance::cumprinc),
  def("SLN", 3, Some(3), finance::sln),
  def("SYD", 4, Some(4), finance::syd),
  def("DB", 4, Some(5), finance::db),
  def("DDB", 4, Some(5), finance::ddb),
  def("XIRR", 2, Some(3), finance::xirr),
  def("MIRR", 3, Some(3), finance::mirr),
  def("EFFECT", 2, Some(2), finance::effect),
  def("NOMINAL", 2, Some(2), finance::nominal),
  def("RRI", 3, Some(3), finance::rri),
  def("PDURATION", 3, Some(3), finance::pduration),
  def("FVSCHEDULE", 2, Some(2), finance::fvschedule),
  // References
  def("OFFSET",   3, Some(5), offset),
  def("INDIRECT", 1, Some(2), indirect),
  def("CHOOSE",   2, N,       choose),
  def("ROWS",     1, Some(1), rows),
  def("COLUMNS",  1, Some(1), columns),
  // Statistics and math (fourth set)
  def("COUNTBLANK", 1, Some(1), countblank),
  def("SUMSQ",      1, N,       sumsq),
  def("CORREL",     2, Some(2), correl),
  def("SLOPE",      2, Some(2), slope),
  def("INTERCEPT",  2, Some(2), intercept),
  def("RSQ",        2, Some(2), rsq),
  def("FORECAST",   3, Some(3), forecast),
  def("FORECAST.LINEAR", 3, Some(3), forecast),
  // Dates and times (fourth set)
  def("TIME",       3, Some(3), time),
  def("DATEVALUE",  1, Some(1), datevalue),
  def("TIMEVALUE",  1, Some(1), timevalue),
  def("WEEKNUM",    1, Some(2), weeknum),
  def("ISOWEEKNUM", 1, Some(1), isoweeknum),
  // Text (fourth set)
  def("CHAR",     1, Some(1), char_fn),
  def("CODE",     1, Some(1), code),
  def("UNICHAR",  1, Some(1), unichar),
  def("UNICODE",  1, Some(1), unicode),
  def("CLEAN",    1, Some(1), clean),
  // Dynamic arrays, LET and LAMBDA: computed in `eval` (`Ctx::call_array`); the table
  // gives their argument counts and help.
  def("SUBTOTAL",   2, N,       subtotal),
  def("LET",        3, N,       in_eval),
  def("LAMBDA",     1, N,       in_eval),
  def("SEQUENCE",   1, Some(4), in_eval),
  def("TRANSPOSE",  1, Some(1), in_eval),
  def("UNIQUE",     1, Some(3), in_eval),
  def("SORT",       1, Some(4), in_eval),
  def("TREND",      1, Some(4), in_eval),
  def("GROWTH",     1, Some(4), in_eval),
  def("TEXTSPLIT",  2, Some(6), in_eval),
  def("TEXTBEFORE", 2, Some(6), in_eval),
  def("TEXTAFTER",  2, Some(6), in_eval),
  def("REGEXEXTRACT", 2, Some(4), in_eval),
  def("REGEXTEST",  2, Some(3), regextest),
  def("REGEXREPLACE", 3, Some(5), regexreplace),
  def("AGGREGATE",  3, N,       stats::aggregate),
  def("SORTBY",     2, N,       in_eval),
  def("FILTER",     2, Some(3), in_eval),
  def("VSTACK",     1, N,       in_eval),
  def("HSTACK",     1, N,       in_eval),
  def("TAKE",       2, Some(3), in_eval),
  def("DROP",       2, Some(3), in_eval),
  def("CHOOSECOLS", 2, N,       in_eval),
  def("CHOOSEROWS", 2, N,       in_eval),
  def("TOCOL",      1, Some(2), in_eval),
  def("TOROW",      1, Some(2), in_eval),
  def("MAP",        2, N,       in_eval),
  def("REDUCE",     2, Some(3), in_eval),
  def("SCAN",       2, Some(3), in_eval),
  def("BYROW",      2, Some(2), in_eval),
  def("BYCOL",      2, Some(2), in_eval),
  def("MAKEARRAY",  3, Some(3), in_eval),
];

/// Argument lists shown while typing a formula (`[x]` optional, `...` repeats).
#[rustfmt::skip]
static SIGNATURES: &[(&str, &str)] = &[
  ("SUM", "number1, [number2], ..."),
  ("AVERAGE", "number1, [number2], ..."),
  ("MIN", "number1, [number2], ..."),
  ("MAX", "number1, [number2], ..."),
  ("COUNT", "value1, [value2], ..."),
  ("ABS", "number"),
  ("ROUND", "number, [digits]"),
  ("INT", "number"),
  ("MOD", "number, divisor"),
  ("SQRT", "number"),
  ("POWER", "number, power"),
  ("PRODUCT", "number1, [number2], ..."),
  ("SUMPRODUCT", "array1, [array2], ..."),
  ("ROUNDUP", "number, [digits]"),
  ("ROUNDDOWN", "number, [digits]"),
  ("CEILING", "number, [significance]"),
  ("FLOOR", "number, [significance]"),
  ("SIGN", "number"),
  ("PI", ""),
  ("EXP", "number"),
  ("LN", "number"),
  ("LOG", "number, [base]"),
  ("LOG10", "number"),
  ("MEDIAN", "number1, [number2], ..."),
  ("STDEV", "number1, [number2], ..."),
  ("STDEV.S", "number1, [number2], ..."),
  ("STDEVP", "number1, [number2], ..."),
  ("STDEV.P", "number1, [number2], ..."),
  ("VAR", "number1, [number2], ..."),
  ("VAR.S", "number1, [number2], ..."),
  ("VARP", "number1, [number2], ..."),
  ("VAR.P", "number1, [number2], ..."),
  ("LARGE", "range, k"),
  ("SMALL", "range, k"),
  ("RANK", "number, range, [ascending]"),
  ("IF", "condition, if_true, [if_false]"),
  ("AND", "logical1, [logical2], ..."),
  ("OR", "logical1, [logical2], ..."),
  ("NOT", "logical"),
  ("IFS", "condition1, value1, [condition2, value2], ..."),
  ("SWITCH", "expression, value1, result1, ..., [default]"),
  ("IFNA", "value, value_if_na"),
  ("CONCAT", "text1, [text2], ..."),
  ("LEN", "text"),
  ("UPPER", "text"),
  ("LOWER", "text"),
  ("TRIM", "text"),
  ("LEFT", "text, [count]"),
  ("RIGHT", "text, [count]"),
  ("MID", "text, start, count"),
  ("TEXT", "value, format"),
  ("SUBSTITUTE", "text, old, new, [instance]"),
  ("REPLACE", "text, start, count, new"),
  ("FIND", "find, within, [start]"),
  ("SEARCH", "find, within, [start]"),
  ("REPT", "text, times"),
  ("PROPER", "text"),
  ("VALUE", "text"),
  ("TEXTJOIN", "delimiter, ignore_empty, text1, ..."),
  ("EXACT", "text1, text2"),
  ("SUMIF", "range, criteria, [sum_range]"),
  ("COUNTIF", "range, criteria"),
  ("AVERAGEIF", "range, criteria, [average_range]"),
  ("COUNTA", "value1, [value2], ..."),
  ("SUMIFS", "sum_range, criteria_range1, criteria1, ..."),
  ("COUNTIFS", "criteria_range1, criteria1, ..."),
  ("AVERAGEIFS", "average_range, criteria_range1, criteria1, ..."),
  ("MAXIFS", "max_range, criteria_range1, criteria1, ..."),
  ("MINIFS", "min_range, criteria_range1, criteria1, ..."),
  ("VLOOKUP", "value, table, column, [approximate]"),
  ("HLOOKUP", "value, table, row, [approximate]"),
  ("XLOOKUP", "lookup_value, lookup_array, return_array, [if_not_found], [match_mode], [search_mode]"),
  ("XMATCH", "lookup_value, lookup_array, [match_mode], [search_mode]"),
  ("LOOKUP", "lookup_value, lookup_vector, [result_vector]"),
  ("TEXTSPLIT", "text, col_delimiter, [row_delimiter], [ignore_empty], [match_mode], [pad_with]"),
  ("TEXTBEFORE", "text, delimiter, [instance_num], [match_mode], [match_end], [if_not_found]"),
  ("TEXTAFTER", "text, delimiter, [instance_num], [match_mode], [match_end], [if_not_found]"),
  ("REGEXEXTRACT", "text, pattern, [return_mode], [case_sensitivity]"),
  ("REGEXTEST", "text, pattern, [case_sensitivity]"),
  ("REGEXREPLACE", "text, pattern, replacement, [occurrence], [case_sensitivity]"),
  ("AGGREGATE", "function_num, options, ref1, [ref2], ..."),
  ("MATCH", "value, range, [match_type]"),
  ("INDEX", "range, row, [column]"),
  ("IFERROR", "value, value_if_error"),
  ("NA", ""),
  ("ROW", "[reference]"),
  ("COLUMN", "[reference]"),
  ("ISEVEN", "number"),
  ("ISODD", "number"),
  ("ISBLANK", "value"),
  ("ISERROR", "value"),
  ("ISNUMBER", "value"),
  ("ISTEXT", "value"),
  ("DATE", "year, month, day"),
  ("TODAY", ""),
  ("NOW", ""),
  ("YEAR", "date"),
  ("MONTH", "date"),
  ("DAY", "date"),
  ("WEEKDAY", "date, [type]"),
  ("HOUR", "time"),
  ("MINUTE", "time"),
  ("SECOND", "time"),
  ("EDATE", "start, months"),
  ("EOMONTH", "start, months"),
  ("DAYS", "end, start"),
  ("DATEDIF", "start, end, unit"),
  ("NETWORKDAYS", "start, end, [holidays]"),
  ("WORKDAY", "start, days, [holidays]"),
  ("PMT", "rate, periods, present_value, [future_value], [type]"),
  ("FV", "rate, periods, payment, [present_value], [type]"),
  ("PV", "rate, periods, payment, [future_value], [type]"),
  ("NPV", "rate, value1, [value2], ..."),
  ("RATE", "periods, payment, present_value, [future_value], [type], [guess]"),
  ("NPER", "rate, payment, present_value, [future_value], [type]"),
  ("IRR", "values, [guess]"),
  ("XNPV", "rate, values, dates"),
  ("TREND", "known_ys, [known_xs], [new_xs], [const]"),
  ("GROWTH", "known_ys, [known_xs], [new_xs], [const]"),
  ("SIN", "number"),
  ("COS", "number"),
  ("TAN", "number"),
  ("ASIN", "number"),
  ("ACOS", "number"),
  ("ATAN", "number"),
  ("ATAN2", "x_num, y_num"),
  ("SEC", "number"),
  ("CSC", "number"),
  ("COT", "number"),
  ("ACOT", "number"),
  ("DEGREES", "angle"),
  ("RADIANS", "angle"),
  ("SINH", "number"),
  ("COSH", "number"),
  ("TANH", "number"),
  ("ASINH", "number"),
  ("ACOSH", "number"),
  ("ATANH", "number"),
  ("SECH", "number"),
  ("CSCH", "number"),
  ("COTH", "number"),
  ("ACOTH", "number"),
  ("CBRT", "number"),
  ("EXP2", "number"),
  ("EXPM1", "number"),
  ("LOG1P", "number"),
  ("LOG2", "number"),
  ("SQRTPI", "number"),
  ("ISQRT", "number"),
  ("FMA", "x, y, z"),
  ("LDEXP", "x, i"),
  ("HYPOT", "number1, [number2], ..."),
  ("FSUM", "number1, [number2], ..."),
  ("DIST", "p, q"),
  ("FACT", "number"),
  ("FACTORIAL", "number"),
  ("FACTDOUBLE", "number"),
  ("COMBIN", "number, number_chosen"),
  ("COMB", "n, k"),
  ("COMBINA", "number, number_chosen"),
  ("PERMUT", "number, number_chosen"),
  ("PERM", "n, [k]"),
  ("PERMUTATIONA", "number, number_chosen"),
  ("GCD", "number1, [number2], ..."),
  ("LCM", "number1, [number2], ..."),
  ("TRUNC", "number, [digits]"),
  ("QUOTIENT", "numerator, denominator"),
  ("MROUND", "number, multiple"),
  ("EVEN", "number"),
  ("ODD", "number"),
  ("FMOD", "x, y"),
  ("REMAINDER", "x, y"),
  ("COPYSIGN", "x, y"),
  ("NEXTAFTER", "x, y, [steps]"),
  ("ULP", "x"),
  ("ISCLOSE", "a, b, [rel_tol], [abs_tol]"),
  ("MODF", "x"),
  ("FREXP", "x"),
  ("ERF", "lower_limit, [upper_limit]"),
  ("ERF.PRECISE", "x"),
  ("ERFC", "x"),
  ("ERFC.PRECISE", "x"),
  ("E", ""),
  ("TAU", ""),
  ("CEIL", "number, [significance]"),
  ("FABS", "number"),
  ("POW", "number, power"),
  ("PROD", "number1, [number2], ..."),
  ("SUMPROD", "array1, [array2], ..."),
  ("LGAMMA", "x"),
  ("PERCENTILE", "array, k"),
  ("PERCENTILE.INC", "array, k"),
  ("PERCENTILE.EXC", "array, k"),
  ("QUARTILE", "array, quart"),
  ("QUARTILE.INC", "array, quart"),
  ("QUARTILE.EXC", "array, quart"),
  ("PERCENTRANK", "array, x, [significance]"),
  ("PERCENTRANK.INC", "array, x, [significance]"),
  ("PERCENTRANK.EXC", "array, x, [significance]"),
  ("MODE", "number1, [number2], ..."),
  ("MODE.SNGL", "number1, [number2], ..."),
  ("GEOMEAN", "number1, [number2], ..."),
  ("HARMEAN", "number1, [number2], ..."),
  ("AVEDEV", "number1, [number2], ..."),
  ("DEVSQ", "number1, [number2], ..."),
  ("SKEW", "number1, [number2], ..."),
  ("SKEW.P", "number1, [number2], ..."),
  ("KURT", "number1, [number2], ..."),
  ("COVARIANCE.P", "array1, array2"),
  ("COVAR", "array1, array2"),
  ("COVARIANCE.S", "array1, array2"),
  ("STANDARDIZE", "x, mean, standard_dev"),
  ("GAMMALN", "x"),
  ("GAMMALN.PRECISE", "x"),
  ("GAMMA", "x"),
  ("NORM.DIST", "x, mean, standard_dev, cumulative"),
  ("NORMDIST", "x, mean, standard_dev, cumulative"),
  ("NORM.S.DIST", "z, cumulative"),
  ("NORMSDIST", "z"),
  ("NORM.INV", "probability, mean, standard_dev"),
  ("NORMINV", "probability, mean, standard_dev"),
  ("NORM.S.INV", "probability"),
  ("NORMSINV", "probability"),
  ("CONFIDENCE.NORM", "alpha, standard_dev, size"),
  ("CONFIDENCE", "alpha, standard_dev, size"),
  ("CONFIDENCE.T", "alpha, standard_dev, size"),
  ("T.DIST", "x, deg_freedom, cumulative"),
  ("T.DIST.2T", "x, deg_freedom"),
  ("T.DIST.RT", "x, deg_freedom"),
  ("TDIST", "x, deg_freedom, tails"),
  ("T.INV", "probability, deg_freedom"),
  ("T.INV.2T", "probability, deg_freedom"),
  ("TINV", "probability, deg_freedom"),
  ("T.TEST", "array1, array2, tails, type"),
  ("TTEST", "array1, array2, tails, type"),
  ("CHISQ.DIST", "x, deg_freedom, cumulative"),
  ("CHISQ.DIST.RT", "x, deg_freedom"),
  ("CHIDIST", "x, deg_freedom"),
  ("CHISQ.INV", "probability, deg_freedom"),
  ("CHISQ.INV.RT", "probability, deg_freedom"),
  ("CHIINV", "probability, deg_freedom"),
  ("BINOM.DIST", "number_s, trials, probability_s, cumulative"),
  ("BINOMDIST", "number_s, trials, probability_s, cumulative"),
  ("BINOM.INV", "trials, probability_s, alpha"),
  ("CRITBINOM", "trials, probability_s, alpha"),
  ("POISSON.DIST", "x, mean, cumulative"),
  ("POISSON", "x, mean, cumulative"),
  ("EXPON.DIST", "x, lambda, cumulative"),
  ("EXPONDIST", "x, lambda, cumulative"),
  ("IPMT", "rate, per, nper, pv, [fv], [type]"),
  ("PPMT", "rate, per, nper, pv, [fv], [type]"),
  ("CUMIPMT", "rate, nper, pv, start_period, end_period, type"),
  ("CUMPRINC", "rate, nper, pv, start_period, end_period, type"),
  ("SLN", "cost, salvage, life"),
  ("SYD", "cost, salvage, life, per"),
  ("DB", "cost, salvage, life, period, [month]"),
  ("DDB", "cost, salvage, life, period, [factor]"),
  ("XIRR", "values, dates, [guess]"),
  ("MIRR", "values, finance_rate, reinvest_rate"),
  ("EFFECT", "nominal_rate, npery"),
  ("NOMINAL", "effect_rate, npery"),
  ("RRI", "nper, pv, fv"),
  ("PDURATION", "rate, pv, fv"),
  ("FVSCHEDULE", "principal, schedule"),
  ("OFFSET", "reference, rows, columns, [height], [width]"),
  ("INDIRECT", "reference_text, [a1]"),
  ("CHOOSE", "index, value1, [value2], ..."),
  ("ROWS", "range"),
  ("COLUMNS", "range"),
  ("COUNTBLANK", "range"),
  ("SUMSQ", "number1, [number2], ..."),
  ("CORREL", "array1, array2"),
  ("SLOPE", "known_ys, known_xs"),
  ("INTERCEPT", "known_ys, known_xs"),
  ("RSQ", "known_ys, known_xs"),
  ("FORECAST", "x, known_ys, known_xs"),
  ("FORECAST.LINEAR", "x, known_ys, known_xs"),
  ("TIME", "hour, minute, second"),
  ("DATEVALUE", "date_text"),
  ("TIMEVALUE", "time_text"),
  ("WEEKNUM", "date, [type]"),
  ("ISOWEEKNUM", "date"),
  ("CHAR", "number"),
  ("CODE", "text"),
  ("UNICHAR", "number"),
  ("UNICODE", "text"),
  ("CLEAN", "text"),
  ("SUBTOTAL", "function_num, ref1, [ref2], ..."),
  ("LET", "name1, value1, [name2, value2], ..., calculation"),
  ("LAMBDA", "[parameter1], ..., calculation"),
  ("SEQUENCE", "rows, [columns], [start], [step]"),
  ("TRANSPOSE", "array"),
  ("UNIQUE", "array, [by_col], [exactly_once]"),
  ("SORT", "array, [sort_index], [sort_order], [by_col]"),
  ("SORTBY", "array, by_array1, [order1], ..."),
  ("FILTER", "array, include, [if_empty]"),
  ("VSTACK", "array1, [array2], ..."),
  ("HSTACK", "array1, [array2], ..."),
  ("TAKE", "array, rows, [columns]"),
  ("DROP", "array, rows, [columns]"),
  ("CHOOSECOLS", "array, column1, [column2], ..."),
  ("CHOOSEROWS", "array, row1, [row2], ..."),
  ("TOCOL", "array, [ignore]"),
  ("TOROW", "array, [ignore]"),
  ("MAP", "array1, [array2], ..., lambda"),
  ("REDUCE", "[initial], array, lambda"),
  ("SCAN", "[initial], array, lambda"),
  ("BYROW", "array, lambda"),
  ("BYCOL", "array, lambda"),
  ("MAKEARRAY", "rows, columns, lambda"),
];

/// Names of all functions, in table order.
pub fn names() -> impl Iterator<Item = &'static str> {
  FUNCTIONS.iter().map(|d| d.name)
}

/// The argument list of a function (`number, [digits]`), by its upper case name.
pub fn signature(name: &str) -> Option<&'static str> {
  SIGNATURES.iter().find(|(n, _)| *n == name).map(|(_, s)| *s)
}

/// Functions whose result changes without any input changing; their cells are recalculated
/// on every change.
pub const VOLATILE: &[&str] = &["TODAY", "NOW", "OFFSET", "INDIRECT"];

/// Functions taking single values that are applied to each element of array arguments
/// (dynamic arrays): `=ROUND(A1:A9, 1)`, `=IF(A1:A9>0, "+", "-")` spill.
const LIFT: &[&str] = &[
  "SIN",
  "COS",
  "TAN",
  "ASIN",
  "ACOS",
  "ATAN",
  "ATAN2",
  "SEC",
  "CSC",
  "COT",
  "ACOT",
  "DEGREES",
  "RADIANS",
  "SINH",
  "COSH",
  "TANH",
  "ASINH",
  "ACOSH",
  "ATANH",
  "SECH",
  "CSCH",
  "COTH",
  "ACOTH",
  "CBRT",
  "EXP2",
  "EXPM1",
  "LOG1P",
  "LOG2",
  "SQRTPI",
  "ISQRT",
  "FMA",
  "LDEXP",
  "FACT",
  "FACTORIAL",
  "FACTDOUBLE",
  "COMBIN",
  "COMB",
  "COMBINA",
  "PERMUT",
  "PERM",
  "PERMUTATIONA",
  "TRUNC",
  "QUOTIENT",
  "MROUND",
  "EVEN",
  "ODD",
  "FMOD",
  "REMAINDER",
  "COPYSIGN",
  "NEXTAFTER",
  "ULP",
  "ISCLOSE",
  "ERF",
  "ERF.PRECISE",
  "ERFC",
  "ERFC.PRECISE",
  "CEIL",
  "FABS",
  "POW",
  "LGAMMA",
  "REGEXTEST",
  "REGEXREPLACE",
  "ABS",
  "ROUND",
  "ROUNDUP",
  "ROUNDDOWN",
  "INT",
  "MOD",
  "SQRT",
  "POWER",
  "SIGN",
  "EXP",
  "LN",
  "LOG",
  "LOG10",
  "CEILING",
  "FLOOR",
  "IF",
  "IFERROR",
  "IFNA",
  "NOT",
  "ISBLANK",
  "ISERROR",
  "ISNUMBER",
  "ISTEXT",
  "ISEVEN",
  "ISODD",
  "LEN",
  "UPPER",
  "LOWER",
  "TRIM",
  "PROPER",
  "LEFT",
  "RIGHT",
  "MID",
  "SUBSTITUTE",
  "REPLACE",
  "FIND",
  "SEARCH",
  "REPT",
  "TEXT",
  "VALUE",
  "EXACT",
  "CHAR",
  "CODE",
  "UNICHAR",
  "UNICODE",
  "CLEAN",
  "DATE",
  "TIME",
  "YEAR",
  "MONTH",
  "DAY",
  "WEEKDAY",
  "HOUR",
  "MINUTE",
  "SECOND",
  "EDATE",
  "EOMONTH",
  "DATEVALUE",
  "TIMEVALUE",
  "WEEKNUM",
  "ISOWEEKNUM",
  "DAYS",
];

pub fn liftable(name: &str) -> bool {
  LIFT.contains(&name)
}

/// Whether a function takes this many arguments (unknown functions: no).
pub fn arity_ok(name: &str, n: usize) -> bool {
  FUNCTIONS
    .iter()
    .find(|d| d.name == name)
    .is_some_and(|d| n >= d.min_args && d.max_args.is_none_or(|m| n <= m))
}

/// `SUBTOTAL(function_num, ref1, ...)`: 1 AVERAGE, 2 COUNT, 3 COUNTA, 4 MAX, 5 MIN,
/// 6 PRODUCT, 7 STDEV, 8 STDEVP, 9 SUM, 10 VAR, 11 VARP over the references, leaving out
/// rows the AutoFilter hides; 101..111 also rows hidden by hand or by grouping. Cells
/// that are themselves `SUBTOTAL`s are skipped (no double counting).
fn subtotal(ctx: &Ctx, args: &[Expr]) -> R {
  let n = num(ctx, &args[0])?.trunc() as i64;
  let (kind, skip_hidden) = match n {
    1..=11 => (n, false),
    101..=111 => (n - 100, true),
    _ => return Err(ErrorKind::Value),
  };
  let mut nums = Vec::new();
  let mut filled = 0usize;
  for a in &args[1..] {
    let (id, lo, hi) = ctx.reference(a).ok_or(ErrorKind::Value)??;
    let Some((lo, hi)) = ctx.used_part(id, lo, hi)? else {
      continue;
    };
    for row in lo.row..=hi.row {
      let hidden = if skip_hidden {
        ctx.book.row_hidden(id, row)
      } else {
        ctx.book.row_filtered(id, row)
      };
      if hidden {
        continue;
      }
      for col in lo.col..=hi.col {
        let at = CellAddr::new(col, row);
        if ctx.book.is_subtotal(id, at) {
          continue;
        }
        match ctx.book.value(id, at) {
          Value::Number(x) => {
            nums.push(x);
            filled += 1;
          }
          Value::Error(e) if kind != 2 && kind != 3 => return Err(e),
          Value::Empty => {}
          _ => filled += 1,
        }
      }
    }
  }
  let count = nums.len() as f64;
  let sum: f64 = nums.iter().sum();
  let var = |sample: bool| -> Result<f64, ErrorKind> {
    let d = if sample { count - 1.0 } else { count };
    if d <= 0.0 {
      return Err(ErrorKind::Div0);
    }
    let mean = sum / count;
    Ok(nums.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / d)
  };
  Ok(Value::number(match kind {
    1 if nums.is_empty() => return Err(ErrorKind::Div0),
    1 => sum / count,
    2 => count,
    3 => filled as f64,
    4 => nums.iter().copied().reduce(f64::max).unwrap_or(0.0),
    5 => nums.iter().copied().reduce(f64::min).unwrap_or(0.0),
    6 => nums.iter().product(),
    7 => var(true)?.sqrt(),
    8 => var(false)?.sqrt(),
    9 => sum,
    10 => var(true)?,
    _ => var(false)?,
  }))
}

/// The functions `eval` computes itself (never reached through `call`).
fn in_eval(_: &Ctx, _: &[Expr]) -> R {
  Err(ErrorKind::Value)
}

pub fn call(ctx: &Ctx, name: &str, args: &[Expr]) -> Value {
  let Some(d) = FUNCTIONS.iter().find(|d| d.name == name) else {
    return Value::Error(ErrorKind::Name);
  };
  if args.len() < d.min_args || d.max_args.is_some_and(|m| args.len() > m) {
    return Value::Error(ErrorKind::Value);
  }
  (d.f)(ctx, args).unwrap_or_else(Value::Error)
}

// ---- helpers

pub(super) fn num(ctx: &Ctx, e: &Expr) -> Result<f64, ErrorKind> {
  ctx.eval(e).as_number()
}

fn text(ctx: &Ctx, e: &Expr) -> Result<String, ErrorKind> {
  ctx.eval(e).as_text()
}

/// Optional non-negative integer argument (character counts).
fn count_arg(ctx: &Ctx, args: &[Expr], i: usize, default: usize) -> Result<usize, ErrorKind> {
  match args.get(i) {
    None => Ok(default),
    Some(e) => {
      let n = num(ctx, e)?.trunc();
      if n < 0.0 {
        Err(ErrorKind::Value)
      } else {
        Ok(n as usize)
      }
    }
  }
}

/// Numbers for aggregate functions: values from references count only if they are numbers
/// (text, booleans, empty are skipped); direct values are converted. Errors propagate.
pub(super) fn numbers(ctx: &Ctx, args: &[Expr]) -> Result<Vec<f64>, ErrorKind> {
  let mut out = Vec::new();
  for a in args {
    match ctx.eval_arg(a) {
      Arg::Scalar(v) => out.push(v.as_number()?),
      Arg::Refs(vals) => {
        for v in vals {
          match v {
            Value::Number(n) => out.push(n),
            Value::Error(e) => return Err(e),
            _ => {}
          }
        }
      }
    }
  }
  Ok(out)
}

/// Booleans for AND/OR: from references only booleans and numbers count.
fn bools(ctx: &Ctx, args: &[Expr]) -> Result<Vec<bool>, ErrorKind> {
  let mut out = Vec::new();
  for a in args {
    match ctx.eval_arg(a) {
      Arg::Scalar(v) => out.push(v.as_bool()?),
      Arg::Refs(vals) => {
        for v in vals {
          match v {
            Value::Bool(b) => out.push(b),
            Value::Number(n) => out.push(n != 0.0),
            Value::Error(e) => return Err(e),
            _ => {}
          }
        }
      }
    }
  }
  if out.is_empty() {
    Err(ErrorKind::Value)
  } else {
    Ok(out)
  }
}

fn map_text(ctx: &Ctx, args: &[Expr], f: impl Fn(&str) -> String) -> R {
  Ok(Value::Text(f(&text(ctx, &args[0])?)))
}

// ---- math

fn sum(ctx: &Ctx, args: &[Expr]) -> R {
  Ok(Value::number(numbers(ctx, args)?.iter().sum()))
}

fn average(ctx: &Ctx, args: &[Expr]) -> R {
  let n = numbers(ctx, args)?;
  if n.is_empty() {
    return Err(ErrorKind::Div0);
  }
  Ok(Value::number(n.iter().sum::<f64>() / n.len() as f64))
}

fn min(ctx: &Ctx, args: &[Expr]) -> R {
  let n = numbers(ctx, args)?;
  Ok(Value::number(n.into_iter().reduce(f64::min).unwrap_or(0.0)))
}

fn max(ctx: &Ctx, args: &[Expr]) -> R {
  let n = numbers(ctx, args)?;
  Ok(Value::number(n.into_iter().reduce(f64::max).unwrap_or(0.0)))
}

/// Counts numbers; never fails (errors and text are just not counted).
fn count(ctx: &Ctx, args: &[Expr]) -> R {
  let mut n = 0;
  for a in args {
    match ctx.eval_arg(a) {
      Arg::Scalar(v) => n += v.as_number().is_ok() as usize,
      Arg::Refs(vals) => {
        n += vals
          .iter()
          .filter(|v| matches!(v, Value::Number(_)))
          .count()
      }
    }
  }
  Ok(Value::Number(n as f64))
}

fn abs(ctx: &Ctx, args: &[Expr]) -> R {
  Ok(Value::number(num(ctx, &args[0])?.abs()))
}

/// ROUND(x, [digits]): half away from zero; negative digits round left of the point.
fn round(ctx: &Ctx, args: &[Expr]) -> R {
  let x = num(ctx, &args[0])?;
  let d = match args.get(1) {
    Some(e) => num(ctx, e)?.trunc() as i32,
    None => 0,
  };
  if d >= 0 {
    // Decimal rounding on 15 significant digits, so ROUND(2.675, 2) = 2.68 like common spreadsheets.
    let s = crate::format::fixed(x, d.min(15) as usize);
    return Ok(Value::number(s.parse().map_err(|_| ErrorKind::Num)?));
  }
  let f = 10f64.powi(d);
  Ok(Value::number((x * f).round() / f))
}

fn int(ctx: &Ctx, args: &[Expr]) -> R {
  Ok(Value::number(num(ctx, &args[0])?.floor()))
}

/// Result has the sign of the divisor, like common spreadsheets.
fn modulo(ctx: &Ctx, args: &[Expr]) -> R {
  let (a, b) = (num(ctx, &args[0])?, num(ctx, &args[1])?);
  if b == 0.0 {
    return Err(ErrorKind::Div0);
  }
  Ok(Value::number(a - b * (a / b).floor()))
}

fn sqrt(ctx: &Ctx, args: &[Expr]) -> R {
  let x = num(ctx, &args[0])?;
  if x < 0.0 {
    return Err(ErrorKind::Num);
  }
  Ok(Value::number(x.sqrt()))
}

fn power(ctx: &Ctx, args: &[Expr]) -> R {
  Ok(Value::number(num(ctx, &args[0])?.powf(num(ctx, &args[1])?)))
}

// ---- logic

/// Only the chosen branch is evaluated.
fn if_(ctx: &Ctx, args: &[Expr]) -> R {
  if ctx.eval(&args[0]).as_bool()? {
    Ok(ctx.eval(&args[1]))
  } else {
    Ok(args.get(2).map_or(Value::Bool(false), |e| ctx.eval(e)))
  }
}

fn and(ctx: &Ctx, args: &[Expr]) -> R {
  Ok(Value::Bool(bools(ctx, args)?.iter().all(|b| *b)))
}

fn or(ctx: &Ctx, args: &[Expr]) -> R {
  Ok(Value::Bool(bools(ctx, args)?.iter().any(|b| *b)))
}

fn not(ctx: &Ctx, args: &[Expr]) -> R {
  Ok(Value::Bool(!ctx.eval(&args[0]).as_bool()?))
}

// ---- text

fn concat(ctx: &Ctx, args: &[Expr]) -> R {
  let mut s = String::new();
  for a in args {
    match ctx.eval_arg(a) {
      Arg::Scalar(v) => s += &v.as_text()?,
      Arg::Refs(vals) => {
        for v in vals {
          s += &v.as_text()?;
        }
      }
    }
  }
  Ok(Value::Text(s))
}

fn len(ctx: &Ctx, args: &[Expr]) -> R {
  Ok(Value::Number(text(ctx, &args[0])?.chars().count() as f64))
}

fn upper(ctx: &Ctx, args: &[Expr]) -> R {
  map_text(ctx, args, str::to_uppercase)
}

fn lower(ctx: &Ctx, args: &[Expr]) -> R {
  map_text(ctx, args, str::to_lowercase)
}

/// Removes leading/trailing spaces and collapses inner runs to one space.
fn trim(ctx: &Ctx, args: &[Expr]) -> R {
  map_text(ctx, args, |s| {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
  })
}

fn left(ctx: &Ctx, args: &[Expr]) -> R {
  let n = count_arg(ctx, args, 1, 1)?;
  Ok(Value::Text(text(ctx, &args[0])?.chars().take(n).collect()))
}

fn right(ctx: &Ctx, args: &[Expr]) -> R {
  let n = count_arg(ctx, args, 1, 1)?;
  let s = text(ctx, &args[0])?;
  let skip = s.chars().count().saturating_sub(n);
  Ok(Value::Text(s.chars().skip(skip).collect()))
}

/// MID(text, start, count), start is 1-based.
fn mid(ctx: &Ctx, args: &[Expr]) -> R {
  let start = num(ctx, &args[1])?.trunc();
  if start < 1.0 {
    return Err(ErrorKind::Value);
  }
  let n = count_arg(ctx, args, 2, 0)?;
  let s = text(ctx, &args[0])?;
  Ok(Value::Text(
    s.chars().skip(start as usize - 1).take(n).collect(),
  ))
}

// ---- conditional aggregates

/// A spreadsheet criterion: `5`, `"apple"`, `">=10"`, `"<>x"`, `"a*"` (wildcards `*`, `?`, `~`
/// escapes), `"="` (empty cells).
struct Criterion {
  op: Ordering2,
  target: Value,
}

#[derive(Clone, Copy, PartialEq)]
enum Ordering2 {
  Eq,
  Ne,
  Lt,
  Le,
  Gt,
  Ge,
}

impl Criterion {
  fn new(v: Value) -> Self {
    let Value::Text(s) = &v else {
      return Self {
        op: Ordering2::Eq,
        target: v,
      };
    };
    let ops = [
      (">=", Ordering2::Ge),
      ("<=", Ordering2::Le),
      ("<>", Ordering2::Ne),
      (">", Ordering2::Gt),
      ("<", Ordering2::Lt),
      ("=", Ordering2::Eq),
    ];
    let (op, rest) = ops
      .iter()
      .find_map(|(p, op)| s.strip_prefix(p).map(|r| (*op, r)))
      .unwrap_or((Ordering2::Eq, s.as_str()));
    let target = match Value::from_literal(rest) {
      Value::Empty => Value::Empty,
      Value::Text(_) => Value::Text(rest.to_string()),
      other => other,
    };
    Self { op, target }
  }

  fn matches(&self, v: &Value) -> bool {
    let eq = || match (&self.target, v) {
      (Value::Empty, v) => matches!(v, Value::Empty) || *v == Value::Text(String::new()),
      (Value::Text(p), Value::Text(t)) => wildcard(p, t),
      (Value::Number(a), Value::Number(b)) => a == b,
      (Value::Bool(a), Value::Bool(b)) => a == b,
      _ => false,
    };
    let ord = || match (&self.target, v) {
      (Value::Number(_), Value::Number(_)) | (Value::Text(_), Value::Text(_)) => {
        compare(v, &self.target).ok()
      }
      _ => None,
    };
    match self.op {
      Ordering2::Eq => eq(),
      Ordering2::Ne => !eq(),
      Ordering2::Lt => ord().is_some_and(|o| o.is_lt()),
      Ordering2::Le => ord().is_some_and(|o| o.is_le()),
      Ordering2::Gt => ord().is_some_and(|o| o.is_gt()),
      Ordering2::Ge => ord().is_some_and(|o| o.is_ge()),
    }
  }
}

/// Whether a value meets a criterion written like the `*IF` functions' (`>10`, `<>x`,
/// `a*`, `5`); used by the AutoFilter.
pub fn criterion_matches(criterion: &str, v: &Value) -> bool {
  Criterion::new(Value::Text(criterion.to_string())).matches(v)
}

/// Case-insensitive match with `*` (any text), `?` (one character), `~` (escape).
fn wildcard(pattern: &str, text: &str) -> bool {
  #[derive(Clone, Copy, PartialEq)]
  enum P {
    Any,
    One,
    Ch(char),
  }
  let mut pat = Vec::new();
  let mut it = pattern.chars().flat_map(char::to_lowercase);
  while let Some(c) = it.next() {
    pat.push(match c {
      '*' => P::Any,
      '?' => P::One,
      '~' => P::Ch(it.next().unwrap_or('~')),
      c => P::Ch(c),
    });
  }
  let text: Vec<char> = text.chars().flat_map(char::to_lowercase).collect();
  // Classic backtracking over the last `*`.
  let (mut p, mut t) = (0, 0);
  let mut star: Option<(usize, usize)> = None;
  while t < text.len() {
    match pat.get(p) {
      Some(P::Any) => {
        star = Some((p, t));
        p += 1;
      }
      Some(P::One) => {
        p += 1;
        t += 1;
      }
      Some(P::Ch(c)) if *c == text[t] => {
        p += 1;
        t += 1;
      }
      _ => match star {
        Some((sp, st)) => {
          p = sp + 1;
          t = st + 1;
          star = Some((sp, st + 1));
        }
        None => return false,
      },
    }
  }
  pat[p..].iter().all(|x| *x == P::Any)
}

/// Values of `range` matching the criterion, paired with the value at the same position in
/// `values` (same shape, from its top-left; missing cells count as empty).
fn matching(ctx: &Ctx, args: &[Expr]) -> Result<Vec<Value>, ErrorKind> {
  let range = ctx.grid(&args[0])?;
  let crit = Criterion::new(ctx.eval(&args[1]));
  if let Value::Error(e) = crit.target {
    return Err(e);
  }
  let values = match args.get(2) {
    Some(e) => ctx.grid(e)?,
    None => Grid {
      rows: range.rows,
      cols: range.cols,
      values: range.values.clone(),
    },
  };
  let mut out = Vec::new();
  for r in 0..range.rows {
    for c in 0..range.cols {
      if crit.matches(range.get(r, c)) {
        let v = if r < values.rows && c < values.cols {
          values.get(r, c).clone()
        } else {
          Value::Empty
        };
        out.push(v);
      }
    }
  }
  Ok(out)
}

/// Numbers among matched values; errors propagate.
fn matched_numbers(vals: Vec<Value>) -> Result<Vec<f64>, ErrorKind> {
  let mut out = Vec::new();
  for v in vals {
    match v {
      Value::Number(n) => out.push(n),
      Value::Error(e) => return Err(e),
      _ => {}
    }
  }
  Ok(out)
}

fn sumif(ctx: &Ctx, args: &[Expr]) -> R {
  let ns = matched_numbers(matching(ctx, args)?)?;
  Ok(Value::number(ns.iter().sum()))
}

fn countif(ctx: &Ctx, args: &[Expr]) -> R {
  Ok(Value::Number(matching(ctx, args)?.len() as f64))
}

fn averageif(ctx: &Ctx, args: &[Expr]) -> R {
  let ns = matched_numbers(matching(ctx, args)?)?;
  if ns.is_empty() {
    return Err(ErrorKind::Div0);
  }
  Ok(Value::number(ns.iter().sum::<f64>() / ns.len() as f64))
}

fn counta(ctx: &Ctx, args: &[Expr]) -> R {
  let mut n = 0;
  for a in args {
    match ctx.eval_arg(a) {
      Arg::Scalar(_) => n += 1,
      Arg::Refs(vs) => n += vs.iter().filter(|v| !matches!(v, Value::Empty)).count(),
    }
  }
  Ok(Value::Number(n as f64))
}

// ---- lookup

/// Equality for exact lookups: numbers, booleans, text case-insensitively with wildcards.
fn lookup_eq(needle: &Value, v: &Value) -> bool {
  match (needle, v) {
    (Value::Text(p), Value::Text(t)) => wildcard(p, t),
    (Value::Number(a), Value::Number(b)) => a == b,
    (Value::Bool(a), Value::Bool(b)) => a == b,
    _ => false,
  }
}

/// Same type and ordering for approximate lookups.
fn lookup_cmp(needle: &Value, v: &Value) -> Option<Ordering> {
  match (needle, v) {
    (Value::Number(_), Value::Number(_))
    | (Value::Text(_), Value::Text(_))
    | (Value::Bool(_), Value::Bool(_)) => compare(v, needle).ok(),
    _ => None,
  }
}

/// Position of `needle` in `list`: exact (`0`), largest value <= needle in an ascending list
/// (`1`), or smallest value >= needle in a descending list (`-1`).
fn find(needle: &Value, list: &[Value], mode: i64) -> Option<usize> {
  match mode {
    0 => list.iter().position(|v| lookup_eq(needle, v)),
    1 => {
      let mut found = None;
      for (i, v) in list.iter().enumerate() {
        match lookup_cmp(needle, v) {
          Some(Ordering::Greater) => break,
          Some(_) => found = Some(i),
          None => {}
        }
      }
      found
    }
    _ => {
      let mut found = None;
      for (i, v) in list.iter().enumerate() {
        match lookup_cmp(needle, v) {
          Some(Ordering::Less) => break,
          Some(_) => found = Some(i),
          None => {}
        }
      }
      found
    }
  }
}

/// The lookup value; an error in it propagates.
fn needle(ctx: &Ctx, e: &Expr) -> Result<Value, ErrorKind> {
  match ctx.eval(e) {
    Value::Error(err) => Err(err),
    v => Ok(v),
  }
}

pub(super) fn bool_arg(
  ctx: &Ctx,
  args: &[Expr],
  i: usize,
  default: bool,
) -> Result<bool, ErrorKind> {
  match args.get(i) {
    Some(e) => ctx.eval(e).as_bool(),
    None => Ok(default),
  }
}

/// VLOOKUP/HLOOKUP: search the first column (row) of the table, return from column (row)
/// `index`. Approximate (default) expects the first column sorted ascending.
fn table_lookup(ctx: &Ctx, args: &[Expr], vertical: bool) -> R {
  let v = needle(ctx, &args[0])?;
  let table = ctx.grid(&args[1])?;
  let idx = num(ctx, &args[2])?.trunc();
  let approx = bool_arg(ctx, args, 3, true)?;
  let (len, width) = if vertical {
    (table.rows, table.cols)
  } else {
    (table.cols, table.rows)
  };
  if idx < 1.0 {
    return Err(ErrorKind::Value);
  }
  let idx = idx as usize - 1;
  if idx >= width {
    return Err(ErrorKind::Ref);
  }
  let at = |i: usize, j: usize| {
    if vertical {
      table.get(i, j)
    } else {
      table.get(j, i)
    }
  };
  let keys: Vec<Value> = (0..len).map(|i| at(i, 0).clone()).collect();
  let i = find(&v, &keys, if approx { 1 } else { 0 }).ok_or(ErrorKind::NA)?;
  Ok(at(i, idx).clone())
}

fn vlookup(ctx: &Ctx, args: &[Expr]) -> R {
  table_lookup(ctx, args, true)
}

fn hlookup(ctx: &Ctx, args: &[Expr]) -> R {
  table_lookup(ctx, args, false)
}

/// XLOOKUP(value, lookup_range, return_range, [if_not_found]): exact match in a row or
/// column, the value at the same position of the return range.
/// Equality without wildcards (XLOOKUP/XMATCH exact): numbers, booleans, text without case.
fn plain_eq(needle: &Value, v: &Value) -> bool {
  match (needle, v) {
    (Value::Text(a), Value::Text(b)) => a.to_lowercase() == b.to_lowercase(),
    (Value::Number(a), Value::Number(b)) => a == b,
    (Value::Bool(a), Value::Bool(b)) => a == b,
    _ => false,
  }
}

/// The match and search modes of XLOOKUP/XMATCH, checked (`#VALUE!` otherwise).
pub(super) fn x_modes(match_mode: f64, search_mode: f64) -> Result<(i64, i64), ErrorKind> {
  let (m, s) = (match_mode.trunc() as i64, search_mode.trunc() as i64);
  if !(-1..=2).contains(&m) || ![1, -1, 2, -2].contains(&s) {
    return Err(ErrorKind::Value);
  }
  Ok((m, s))
}

/// XLOOKUP/XMATCH search: match mode 0 exact, -1 exact or the next smaller value, 1 exact
/// or the next larger, 2 wildcards (`*`, `?`, `~`); search mode 1 first to last, -1 last
/// to first, 2 / -2 binary search in ascending / descending data (searched like 1 / -1,
/// which gives the same result on sorted data). Values of another type never match.
pub(super) fn xfind(needle: &Value, list: &[Value], mode: i64, search: i64) -> Option<usize> {
  let order: Vec<usize> = if search < 0 {
    (0..list.len()).rev().collect()
  } else {
    (0..list.len()).collect()
  };
  match mode {
    0 => order.into_iter().find(|&i| plain_eq(needle, &list[i])),
    2 => order.into_iter().find(|&i| lookup_eq(needle, &list[i])),
    m => {
      if let Some(i) = order.iter().copied().find(|&i| plain_eq(needle, &list[i])) {
        return Some(i);
      }
      // `lookup_cmp` compares the list value with the needle.
      let want = if m < 0 {
        Ordering::Less
      } else {
        Ordering::Greater
      };
      let mut best: Option<usize> = None;
      for i in order {
        if lookup_cmp(needle, &list[i]) != Some(want) {
          continue;
        }
        let closer = best.is_none_or(|b| compare(&list[i], &list[b]).ok() == Some(want.reverse()));
        if closer {
          best = Some(i);
        }
      }
      best
    }
  }
}

/// XMATCH(lookup_value, lookup_array, [match_mode], [search_mode]): the 1-based position.
fn xmatch(ctx: &Ctx, args: &[Expr]) -> R {
  let v = needle(ctx, &args[0])?;
  let g = ctx.grid(&args[1])?;
  let list = g.vector().ok_or(ErrorKind::Value)?;
  let opt = |i: usize, d: f64| match args.get(i).map(|e| ctx.eval(e)) {
    None | Some(Value::Empty) => Ok(d),
    Some(v) => v.as_number(),
  };
  let (m, s) = x_modes(opt(2, 0.0)?, opt(3, 1.0)?)?;
  let i = xfind(&v, list, m, s).ok_or(ErrorKind::NA)?;
  Ok(Value::Number(i as f64 + 1.0))
}

/// LOOKUP(value, lookup_vector, [result_vector]): approximate match (largest value <= the
/// value in an ascending list) like `MATCH` type 1; without a result vector the array form:
/// search the first row of a wider than tall array (else the first column), return from
/// the last row (column).
fn lookup(ctx: &Ctx, args: &[Expr]) -> R {
  let v = needle(ctx, &args[0])?;
  let g = ctx.grid(&args[1])?;
  let (keys, results): (Vec<Value>, Vec<Value>) = match args.get(2) {
    Some(e) => {
      let keys = g.vector().ok_or(ErrorKind::NA)?.to_vec();
      (keys, ctx.grid(e)?.values)
    }
    None if g.cols > g.rows => (
      (0..g.cols).map(|c| g.get(0, c).clone()).collect(),
      (0..g.cols).map(|c| g.get(g.rows - 1, c).clone()).collect(),
    ),
    None => (
      (0..g.rows).map(|r| g.get(r, 0).clone()).collect(),
      (0..g.rows).map(|r| g.get(r, g.cols - 1).clone()).collect(),
    ),
  };
  let i = find(&v, &keys, 1).ok_or(ErrorKind::NA)?;
  results.get(i).cloned().ok_or(ErrorKind::NA)
}

/// A regular expression argument with the optional case sensitivity (0 = sensitive,
/// default; 1 = not); an invalid pattern is `#VALUE!`.
pub(super) fn regex_arg(
  ctx: &Ctx,
  pattern: &Expr,
  case: Option<&Expr>,
) -> Result<regex::Regex, ErrorKind> {
  let p = text(ctx, pattern)?;
  let insensitive = match case.map(|e| ctx.eval(e)) {
    None | Some(Value::Empty) => false,
    Some(v) => match v.as_number()?.trunc() {
      0.0 => false,
      1.0 => true,
      _ => return Err(ErrorKind::Value),
    },
  };
  regex::RegexBuilder::new(&p)
    .case_insensitive(insensitive)
    .size_limit(1 << 22)
    .build()
    .map_err(|_| ErrorKind::Value)
}

/// REGEXTEST(text, pattern, [case_sensitivity]): whether the pattern matches somewhere.
fn regextest(ctx: &Ctx, args: &[Expr]) -> R {
  let t = text(ctx, &args[0])?;
  let re = regex_arg(ctx, &args[1], args.get(2))?;
  Ok(Value::Bool(re.is_match(&t)))
}

/// REGEXREPLACE(text, pattern, replacement, [occurrence], [case_sensitivity]): replace all
/// matches (occurrence 0), the n-th, or the n-th from the end (negative); `$1` / `${name}`
/// insert groups.
fn regexreplace(ctx: &Ctx, args: &[Expr]) -> R {
  let t = text(ctx, &args[0])?;
  let re = regex_arg(ctx, &args[1], args.get(4))?;
  let with = text(ctx, &args[2])?;
  let n = match args.get(3).map(|e| ctx.eval(e)) {
    None | Some(Value::Empty) => 0,
    Some(v) => v.as_number()?.trunc() as i64,
  };
  if n == 0 {
    return Ok(Value::Text(re.replace_all(&t, with.as_str()).into_owned()));
  }
  let caps: Vec<regex::Captures> = re.captures_iter(&t).collect();
  let k = if n > 0 { n - 1 } else { caps.len() as i64 + n };
  let Some(c) = usize::try_from(k).ok().and_then(|k| caps.get(k)) else {
    return Ok(Value::Text(t));
  };
  let m = c.get(0).expect("whole match");
  let mut out = t[..m.start()].to_string();
  c.expand(&with, &mut out);
  out.push_str(&t[m.end()..]);
  Ok(Value::Text(out))
}

/// MATCH(value, range, [type]): 1-based position (type 1 default, 0 exact, -1 descending).
fn match_(ctx: &Ctx, args: &[Expr]) -> R {
  let v = needle(ctx, &args[0])?;
  let range = ctx.grid(&args[1])?;
  let list = range.vector().ok_or(ErrorKind::NA)?;
  let mode = match args.get(2) {
    // Not `signum`: that is 1 for 0.
    Some(e) => num(ctx, e)?.partial_cmp(&0.0).ok_or(ErrorKind::Value)? as i64,
    None => 1,
  };
  let i = find(&v, list, mode).ok_or(ErrorKind::NA)?;
  Ok(Value::Number(i as f64 + 1.0))
}

/// INDEX(range, row, [col]): the value at a 1-based position; for a single row or column one
/// index is enough.
fn index(ctx: &Ctx, args: &[Expr]) -> R {
  let g = ctx.grid(&args[0])?;
  let pos = |e: &Expr| -> Result<usize, ErrorKind> {
    let n = num(ctx, e)?.trunc();
    if n < 1.0 {
      Err(ErrorKind::Value)
    } else {
      Ok(n as usize - 1)
    }
  };
  let (r, c) = match args.get(2) {
    Some(col) => (pos(&args[1])?, pos(col)?),
    None if g.rows == 1 => (0, pos(&args[1])?),
    None if g.cols == 1 => (pos(&args[1])?, 0),
    None => return Err(ErrorKind::Value),
  };
  if r >= g.rows || c >= g.cols {
    return Err(ErrorKind::Ref);
  }
  Ok(g.get(r, c).clone())
}

/// IFERROR(value, fallback): the fallback is evaluated only for an error.
fn iferror(ctx: &Ctx, args: &[Expr]) -> R {
  match ctx.eval(&args[0]) {
    Value::Error(_) => Ok(ctx.eval(&args[1])),
    v => Ok(v),
  }
}

fn na(_: &Ctx, _: &[Expr]) -> R {
  Err(ErrorKind::NA)
}

// ---- date and time

fn date_(ctx: &Ctx, args: &[Expr]) -> R {
  let part = |i: usize| num(ctx, &args[i]).map(|n| n.trunc() as i64);
  let (y, m, d) = (part(0)?, part(1)?, part(2)?);
  // Like common spreadsheets, years 0..1899 mean 1900..3799.
  let y = if (0..1900).contains(&y) { y + 1900 } else { y };
  date::from_ymd(y, m, d)
    .filter(|n| *n >= 1.0)
    .map(Value::Number)
    .ok_or(ErrorKind::Num)
}

fn today(_: &Ctx, _: &[Expr]) -> R {
  Ok(Value::Number(date::today()))
}

fn now(_: &Ctx, _: &[Expr]) -> R {
  Ok(Value::Number(date::now()))
}

fn date_part(ctx: &Ctx, args: &[Expr], f: impl Fn(f64) -> Option<u32>) -> R {
  let n = num(ctx, &args[0])?;
  f(n).map(|v| Value::Number(v as f64)).ok_or(ErrorKind::Num)
}

fn year(ctx: &Ctx, args: &[Expr]) -> R {
  date_part(ctx, args, |n| date::ymd(n).map(|(y, _, _)| y as u32))
}

fn month(ctx: &Ctx, args: &[Expr]) -> R {
  date_part(ctx, args, |n| date::ymd(n).map(|(_, m, _)| m))
}

fn day(ctx: &Ctx, args: &[Expr]) -> R {
  date_part(ctx, args, |n| date::ymd(n).map(|(_, _, d)| d))
}

fn hour(ctx: &Ctx, args: &[Expr]) -> R {
  date_part(ctx, args, |n| date::hms(n).map(|(h, _, _)| h))
}

fn minute(ctx: &Ctx, args: &[Expr]) -> R {
  date_part(ctx, args, |n| date::hms(n).map(|(_, m, _)| m))
}

fn second(ctx: &Ctx, args: &[Expr]) -> R {
  date_part(ctx, args, |n| date::hms(n).map(|(_, _, s)| s))
}

/// WEEKDAY(date, [type]): type 1 (default) Sunday = 1 .. Saturday = 7; type 2 Monday = 1 ..
/// Sunday = 7; type 3 Monday = 0 .. Sunday = 6.
fn weekday(ctx: &Ctx, args: &[Expr]) -> R {
  let n = num(ctx, &args[0])?;
  let kind = match args.get(1) {
    Some(e) => num(ctx, e)? as i64,
    None => 1,
  };
  let mon0 = date::weekday_from_monday(n).ok_or(ErrorKind::Num)? as i64;
  let v = match kind {
    1 => (mon0 + 1) % 7 + 1,
    2 => mon0 + 1,
    3 => mon0,
    _ => return Err(ErrorKind::Num),
  };
  Ok(Value::Number(v as f64))
}

// ---- information

/// Row (column) number, 1-based, of the reference's top-left cell or of the current cell.
fn position(ctx: &Ctx, args: &[Expr], f: fn(CellAddr) -> u32) -> R {
  let addr = match args.first() {
    None => ctx.cell,
    Some(e) => ctx.reference(e).ok_or(ErrorKind::Value)??.1,
  };
  Ok(Value::Number(f(addr) as f64 + 1.0))
}

fn row(ctx: &Ctx, args: &[Expr]) -> R {
  position(ctx, args, |a| a.row)
}

fn column(ctx: &Ctx, args: &[Expr]) -> R {
  position(ctx, args, |a| a.col)
}

fn parity(ctx: &Ctx, args: &[Expr], even: bool) -> R {
  let n = num(ctx, &args[0])?.trunc();
  Ok(Value::Bool((n % 2.0 == 0.0) == even))
}

fn iseven(ctx: &Ctx, args: &[Expr]) -> R {
  parity(ctx, args, true)
}

fn isodd(ctx: &Ctx, args: &[Expr]) -> R {
  parity(ctx, args, false)
}

fn isblank(ctx: &Ctx, args: &[Expr]) -> R {
  Ok(Value::Bool(matches!(ctx.eval(&args[0]), Value::Empty)))
}

fn iserror(ctx: &Ctx, args: &[Expr]) -> R {
  Ok(Value::Bool(matches!(ctx.eval(&args[0]), Value::Error(_))))
}

fn isnumber(ctx: &Ctx, args: &[Expr]) -> R {
  Ok(Value::Bool(matches!(ctx.eval(&args[0]), Value::Number(_))))
}

fn istext(ctx: &Ctx, args: &[Expr]) -> R {
  Ok(Value::Bool(matches!(ctx.eval(&args[0]), Value::Text(_))))
}

// ---- added functions: math

fn product(ctx: &Ctx, args: &[Expr]) -> R {
  Ok(Value::number(numbers(ctx, args)?.iter().product()))
}

/// SUMPRODUCT(a, b, ...): ranges of the same shape multiplied element-wise and summed;
/// non-numbers count as 0.
fn sumproduct(ctx: &Ctx, args: &[Expr]) -> R {
  let grids = args
    .iter()
    .map(|a| ctx.grid(a))
    .collect::<Result<Vec<_>, _>>()?;
  let (rows, cols) = (grids[0].rows, grids[0].cols);
  if grids.iter().any(|g| g.rows != rows || g.cols != cols) {
    return Err(ErrorKind::Value);
  }
  let mut total = 0.0;
  for i in 0..rows * cols {
    let mut p = 1.0;
    for g in &grids {
      match &g.values[i] {
        Value::Number(n) => p *= n,
        Value::Error(e) => return Err(*e),
        _ => p = 0.0,
      }
    }
    total += p;
  }
  Ok(Value::number(total))
}

fn digits_arg(ctx: &Ctx, args: &[Expr]) -> Result<i32, ErrorKind> {
  Ok(match args.get(1) {
    Some(e) => num(ctx, e)?.trunc() as i32,
    None => 0,
  })
}

/// Round away from zero (`up`) or towards zero at `digits` decimals (negative: left of the
/// point), on 15 significant digits like ROUND.
fn round_dir(x: f64, digits: i32, up: bool) -> f64 {
  let f = 10f64.powi(digits);
  // Remove binary noise first (2.675 * 100 = 267.49999...).
  let scaled: f64 = format!("{:.9}", x * f).parse().unwrap_or(x * f);
  let r = if up {
    scaled.abs().ceil()
  } else {
    scaled.abs().floor()
  };
  r.copysign(x) / f
}

fn roundup(ctx: &Ctx, args: &[Expr]) -> R {
  Ok(Value::number(round_dir(
    num(ctx, &args[0])?,
    digits_arg(ctx, args)?,
    true,
  )))
}

fn rounddown(ctx: &Ctx, args: &[Expr]) -> R {
  Ok(Value::number(round_dir(
    num(ctx, &args[0])?,
    digits_arg(ctx, args)?,
    false,
  )))
}

/// CEILING / FLOOR to a multiple of `significance` (default 1); like common spreadsheets, a positive
/// number with a negative significance is `#NUM!`.
fn to_multiple(ctx: &Ctx, args: &[Expr], up: bool) -> R {
  let x = num(ctx, &args[0])?;
  let s = match args.get(1) {
    Some(e) => num(ctx, e)?,
    None => 1.0,
  };
  if s == 0.0 {
    return Ok(Value::Number(0.0));
  }
  if x > 0.0 && s < 0.0 {
    return Err(ErrorKind::Num);
  }
  let q = x / s;
  let q: f64 = format!("{q:.9}").parse().unwrap_or(q);
  Ok(Value::number(if up { q.ceil() } else { q.floor() } * s))
}

fn ceiling(ctx: &Ctx, args: &[Expr]) -> R {
  to_multiple(ctx, args, true)
}

fn floor(ctx: &Ctx, args: &[Expr]) -> R {
  to_multiple(ctx, args, false)
}

fn sign(ctx: &Ctx, args: &[Expr]) -> R {
  let x = num(ctx, &args[0])?;
  Ok(Value::Number(if x > 0.0 {
    1.0
  } else if x < 0.0 {
    -1.0
  } else {
    0.0
  }))
}

fn pi(_: &Ctx, _: &[Expr]) -> R {
  Ok(Value::Number(std::f64::consts::PI))
}

fn exp(ctx: &Ctx, args: &[Expr]) -> R {
  Ok(Value::number(num(ctx, &args[0])?.exp()))
}

fn positive(x: f64) -> Result<f64, ErrorKind> {
  if x > 0.0 { Ok(x) } else { Err(ErrorKind::Num) }
}

fn ln(ctx: &Ctx, args: &[Expr]) -> R {
  Ok(Value::number(positive(num(ctx, &args[0])?)?.ln()))
}

fn log(ctx: &Ctx, args: &[Expr]) -> R {
  let x = positive(num(ctx, &args[0])?)?;
  let base = match args.get(1) {
    Some(e) => positive(num(ctx, e)?)?,
    None => 10.0,
  };
  if base == 1.0 {
    return Err(ErrorKind::Div0);
  }
  Ok(Value::number(x.ln() / base.ln()))
}

fn log10(ctx: &Ctx, args: &[Expr]) -> R {
  Ok(Value::number(positive(num(ctx, &args[0])?)?.log10()))
}

// ---- added functions: statistics

pub(super) fn sorted_numbers(ctx: &Ctx, args: &[Expr]) -> Result<Vec<f64>, ErrorKind> {
  let mut v = numbers(ctx, args)?;
  v.sort_by(f64::total_cmp);
  Ok(v)
}

fn median(ctx: &Ctx, args: &[Expr]) -> R {
  let v = sorted_numbers(ctx, args)?;
  if v.is_empty() {
    return Err(ErrorKind::Num);
  }
  let m = v.len() / 2;
  Ok(Value::number(if v.len() % 2 == 1 {
    v[m]
  } else {
    (v[m - 1] + v[m]) / 2.0
  }))
}

/// Variance of the numbers: of a sample (n - 1) or of the population (n).
fn variance(ctx: &Ctx, args: &[Expr], sample: bool) -> Result<f64, ErrorKind> {
  let v = numbers(ctx, args)?;
  let n = v.len() as f64;
  let d = if sample { n - 1.0 } else { n };
  if d <= 0.0 {
    return Err(ErrorKind::Div0);
  }
  let mean = v.iter().sum::<f64>() / n;
  Ok(v.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / d)
}

fn stdev(ctx: &Ctx, args: &[Expr]) -> R {
  Ok(Value::number(variance(ctx, args, true)?.sqrt()))
}

fn stdevp(ctx: &Ctx, args: &[Expr]) -> R {
  Ok(Value::number(variance(ctx, args, false)?.sqrt()))
}

fn var(ctx: &Ctx, args: &[Expr]) -> R {
  Ok(Value::number(variance(ctx, args, true)?))
}

fn varp(ctx: &Ctx, args: &[Expr]) -> R {
  Ok(Value::number(variance(ctx, args, false)?))
}

/// The k-th largest (smallest) number, k from 1.
fn kth(ctx: &Ctx, args: &[Expr], largest: bool) -> R {
  let mut v = sorted_numbers(ctx, &args[..1])?;
  if largest {
    v.reverse();
  }
  let k = num(ctx, &args[1])?.ceil();
  if k < 1.0 || k as usize > v.len() {
    return Err(ErrorKind::Num);
  }
  Ok(Value::number(v[k as usize - 1]))
}

fn large(ctx: &Ctx, args: &[Expr]) -> R {
  kth(ctx, args, true)
}

fn small(ctx: &Ctx, args: &[Expr]) -> R {
  kth(ctx, args, false)
}

/// RANK(number, range, [ascending]): 1 for the largest (smallest when ascending), ties share
/// a rank; `#N/A` when the number is not in the range.
fn rank(ctx: &Ctx, args: &[Expr]) -> R {
  let x = num(ctx, &args[0])?;
  let v = numbers(ctx, &args[1..2])?;
  let asc = bool_arg(ctx, args, 2, false)?;
  if !v.contains(&x) {
    return Err(ErrorKind::NA);
  }
  let better = v
    .iter()
    .filter(|y| if asc { **y < x } else { **y > x })
    .count();
  Ok(Value::Number((better + 1) as f64))
}

// ---- added functions: conditional aggregates with several criteria

/// Pairs (range, criterion) from `args[from..]`; every range must have the shape of `shape`.
/// Returns, per position, whether all criteria hold.
fn all_criteria(
  ctx: &Ctx,
  args: &[Expr],
  from: usize,
  shape: (usize, usize),
) -> Result<Vec<bool>, ErrorKind> {
  let pairs = &args[from..];
  if pairs.is_empty() || !pairs.len().is_multiple_of(2) {
    return Err(ErrorKind::Value);
  }
  let mut ok = vec![true; shape.0 * shape.1];
  for pair in pairs.chunks(2) {
    let g = ctx.grid(&pair[0])?;
    if (g.rows, g.cols) != shape {
      return Err(ErrorKind::Value);
    }
    let crit = Criterion::new(ctx.eval(&pair[1]));
    if let Value::Error(e) = crit.target {
      return Err(e);
    }
    for (i, v) in g.values.iter().enumerate() {
      ok[i] &= crit.matches(v);
    }
  }
  Ok(ok)
}

/// Numbers of the first range at the positions where all criteria hold.
fn numbers_if(ctx: &Ctx, args: &[Expr]) -> Result<Vec<f64>, ErrorKind> {
  let target = ctx.grid(&args[0])?;
  let ok = all_criteria(ctx, args, 1, (target.rows, target.cols))?;
  let picked: Vec<Value> = target
    .values
    .into_iter()
    .zip(ok)
    .filter_map(|(v, ok)| ok.then_some(v))
    .collect();
  matched_numbers(picked)
}

fn sumifs(ctx: &Ctx, args: &[Expr]) -> R {
  Ok(Value::number(numbers_if(ctx, args)?.iter().sum()))
}

fn countifs(ctx: &Ctx, args: &[Expr]) -> R {
  let first = ctx.grid(&args[0])?;
  let ok = all_criteria(ctx, args, 0, (first.rows, first.cols))?;
  Ok(Value::Number(ok.iter().filter(|b| **b).count() as f64))
}

fn averageifs(ctx: &Ctx, args: &[Expr]) -> R {
  let v = numbers_if(ctx, args)?;
  if v.is_empty() {
    return Err(ErrorKind::Div0);
  }
  Ok(Value::number(v.iter().sum::<f64>() / v.len() as f64))
}

fn maxifs(ctx: &Ctx, args: &[Expr]) -> R {
  let v = numbers_if(ctx, args)?;
  Ok(Value::number(if v.is_empty() {
    0.0
  } else {
    v.into_iter().fold(f64::NEG_INFINITY, f64::max)
  }))
}

fn minifs(ctx: &Ctx, args: &[Expr]) -> R {
  let v = numbers_if(ctx, args)?;
  Ok(Value::number(if v.is_empty() {
    0.0
  } else {
    v.into_iter().fold(f64::INFINITY, f64::min)
  }))
}

// ---- added functions: logic

/// IFS(cond1, value1, ...): the value of the first true condition; `#N/A` if none is.
fn ifs(ctx: &Ctx, args: &[Expr]) -> R {
  if !args.len().is_multiple_of(2) {
    return Err(ErrorKind::Value);
  }
  for pair in args.chunks(2) {
    if ctx.eval(&pair[0]).as_bool()? {
      return Ok(ctx.eval(&pair[1]));
    }
  }
  Err(ErrorKind::NA)
}

/// SWITCH(expr, value1, result1, ..., [default]): the result of the first equal value.
fn switch(ctx: &Ctx, args: &[Expr]) -> R {
  let x = ctx.eval(&args[0]);
  if let Value::Error(e) = x {
    return Err(e);
  }
  let rest = &args[1..];
  for pair in rest.chunks(2) {
    match pair {
      [v, r] => {
        if compare(&x, &ctx.eval(v)).is_ok_and(|o| o.is_eq()) {
          return Ok(ctx.eval(r));
        }
      }
      [default] => return Ok(ctx.eval(default)),
      _ => {}
    }
  }
  Err(ErrorKind::NA)
}

fn ifna(ctx: &Ctx, args: &[Expr]) -> R {
  match ctx.eval(&args[0]) {
    Value::Error(ErrorKind::NA) => Ok(ctx.eval(&args[1])),
    v => Ok(v),
  }
}

// ---- added functions: text

/// TEXT(value, format) with format codes: numbers `0`, `#`, `,` (grouping), `.`,
/// `%`, literal text in quotes; dates and times `yyyy`, `yy`, `mmmm`, `mmm`, `mm`, `m`,
/// `dddd`, `ddd`, `dd`, `d`, `hh`, `h`, `mm` (minutes after h or before s), `ss`, `AM/PM`.
fn text_fn(ctx: &Ctx, args: &[Expr]) -> R {
  let v = ctx.eval(&args[0]);
  let fmt = text(ctx, &args[1])?;
  let Ok(n) = v.as_number() else {
    // Text stays text.
    return Ok(Value::Text(v.as_text()?));
  };
  crate::numfmt::text_function(n, &fmt)
    .map(Value::Text)
    .ok_or(ErrorKind::Value)
}

/// SUBSTITUTE(text, old, new, [instance]): every occurrence, or only the n-th.
fn substitute(ctx: &Ctx, args: &[Expr]) -> R {
  let (t, old, new) = (
    text(ctx, &args[0])?,
    text(ctx, &args[1])?,
    text(ctx, &args[2])?,
  );
  if old.is_empty() {
    return Ok(Value::Text(t));
  }
  let Some(e) = args.get(3) else {
    return Ok(Value::Text(t.replace(&old, &new)));
  };
  let n = num(ctx, e)?.trunc();
  if n < 1.0 {
    return Err(ErrorKind::Value);
  }
  match t.match_indices(&old).nth(n as usize - 1) {
    Some((i, _)) => Ok(Value::Text(format!(
      "{}{new}{}",
      &t[..i],
      &t[i + old.len()..]
    ))),
    None => Ok(Value::Text(t)),
  }
}

/// REPLACE(text, start, count, new): characters `start..start+count` (from 1) replaced.
fn replace(ctx: &Ctx, args: &[Expr]) -> R {
  let t: Vec<char> = text(ctx, &args[0])?.chars().collect();
  let start = num(ctx, &args[1])?.trunc();
  let count = num(ctx, &args[2])?.trunc();
  if start < 1.0 || count < 0.0 {
    return Err(ErrorKind::Value);
  }
  let a = (start as usize - 1).min(t.len());
  let b = a.saturating_add(count as usize).min(t.len());
  let mut out: String = t[..a].iter().collect();
  out.push_str(&text(ctx, &args[3])?);
  out.extend(&t[b..]);
  Ok(Value::Text(out))
}

/// Position (from 1) of `find` in `within` from character `start`; FIND is case-sensitive,
/// SEARCH not and allows wildcards. Not found: `#VALUE!`.
fn locate(ctx: &Ctx, args: &[Expr], search: bool) -> R {
  let needle = text(ctx, &args[0])?;
  let hay: Vec<char> = text(ctx, &args[1])?.chars().collect();
  let start = match args.get(2) {
    Some(e) => num(ctx, e)?.trunc(),
    None => 1.0,
  };
  if start < 1.0 || start as usize > hay.len() + 1 {
    return Err(ErrorKind::Value);
  }
  let n = needle.chars().count();
  for i in (start as usize - 1)..=hay.len() {
    let found = if search {
      // A wildcard pattern matched at position i (any length).
      (i..=hay.len()).any(|j| wildcard(&needle, &hay[i..j].iter().collect::<String>()))
    } else {
      i + n <= hay.len() && hay[i..i + n].iter().collect::<String>() == needle
    };
    if found {
      return Ok(Value::Number((i + 1) as f64));
    }
  }
  Err(ErrorKind::Value)
}

fn find_fn(ctx: &Ctx, args: &[Expr]) -> R {
  locate(ctx, args, false)
}

fn search(ctx: &Ctx, args: &[Expr]) -> R {
  locate(ctx, args, true)
}

fn rept(ctx: &Ctx, args: &[Expr]) -> R {
  let t = text(ctx, &args[0])?;
  let n = num(ctx, &args[1])?.trunc();
  if !(0.0..=32767.0).contains(&n) {
    return Err(ErrorKind::Value);
  }
  Ok(Value::Text(t.repeat(n as usize)))
}

/// PROPER: the first letter of each word upper case, the others lower case.
fn proper(ctx: &Ctx, args: &[Expr]) -> R {
  map_text(ctx, args, |t| {
    let mut out = String::new();
    let mut start = true;
    for c in t.chars() {
      if c.is_alphabetic() {
        if start {
          out.extend(c.to_uppercase());
        } else {
          out.extend(c.to_lowercase());
        }
        start = false;
      } else {
        out.push(c);
        start = true;
      }
    }
    out
  })
}

/// VALUE(text): a number from text (also dates, times, percentages like typed input).
fn value_fn(ctx: &Ctx, args: &[Expr]) -> R {
  match ctx.eval(&args[0]) {
    Value::Number(n) => Ok(Value::Number(n)),
    Value::Text(t) => match Value::from_literal(t.trim()) {
      Value::Number(n) => Ok(Value::Number(n)),
      _ => Err(ErrorKind::Value),
    },
    Value::Error(e) => Err(e),
    _ => Err(ErrorKind::Value),
  }
}

/// TEXTJOIN(delimiter, ignore_empty, text1, ...): ranges are joined cell by cell.
fn textjoin(ctx: &Ctx, args: &[Expr]) -> R {
  let delim = text(ctx, &args[0])?;
  let ignore = ctx.eval(&args[1]).as_bool()?;
  let mut parts = Vec::new();
  for a in &args[2..] {
    let vals = match ctx.eval_arg(a) {
      Arg::Scalar(v) => vec![v],
      Arg::Refs(vs) => vs,
    };
    for v in vals {
      if let Value::Error(e) = v {
        return Err(e);
      }
      let t = v.as_text()?;
      if !(ignore && t.is_empty()) {
        parts.push(t);
      }
    }
  }
  Ok(Value::Text(parts.join(&delim)))
}

fn exact(ctx: &Ctx, args: &[Expr]) -> R {
  Ok(Value::Bool(text(ctx, &args[0])? == text(ctx, &args[1])?))
}

// ---- added functions: dates

/// The date `months` months after `start`, the day clamped to the month's length.
fn add_months(start: f64, months: i64) -> Option<f64> {
  let (y, m, d) = date::ymd(start)?;
  let total = (y as i64 * 12 + (m as i64 - 1)).checked_add(months)?;
  let (ny, nm) = (total.div_euclid(12), total.rem_euclid(12) + 1);
  let last = date::ymd(date::from_ymd(ny, nm + 1, 0)?)?.2;
  date::from_ymd(ny, nm, (d.min(last)) as i64)
}

fn edate(ctx: &Ctx, args: &[Expr]) -> R {
  let start = num(ctx, &args[0])?.floor();
  let months = num(ctx, &args[1])?.trunc() as i64;
  add_months(start, months)
    .map(Value::Number)
    .ok_or(ErrorKind::Num)
}

fn eomonth(ctx: &Ctx, args: &[Expr]) -> R {
  let start = num(ctx, &args[0])?.floor();
  let months = num(ctx, &args[1])?.trunc() as i64;
  let (y, m, _) = date::ymd(start).ok_or(ErrorKind::Num)?;
  date::from_ymd(y as i64, (m as i64 + 1).saturating_add(months), 0)
    .map(Value::Number)
    .ok_or(ErrorKind::Num)
}

fn days(ctx: &Ctx, args: &[Expr]) -> R {
  Ok(Value::Number(
    num(ctx, &args[0])?.floor() - num(ctx, &args[1])?.floor(),
  ))
}

/// DATEDIF(start, end, unit): whole years "Y", months "M", days "D", months ignoring years
/// "YM", days ignoring years "YD", days ignoring months and years "MD".
fn datedif(ctx: &Ctx, args: &[Expr]) -> R {
  let (a, b) = (num(ctx, &args[0])?.floor(), num(ctx, &args[1])?.floor());
  if a > b {
    return Err(ErrorKind::Num);
  }
  let unit = text(ctx, &args[2])?.to_uppercase();
  let (ya, ma, da) = date::ymd(a).ok_or(ErrorKind::Num)?;
  let (yb, mb, db) = date::ymd(b).ok_or(ErrorKind::Num)?;
  let mut months = (yb as i64 - ya as i64) * 12 + (mb as i64 - ma as i64);
  if db < da {
    months -= 1;
  }
  let v = match unit.as_str() {
    "Y" => months / 12,
    "M" => months,
    "D" => (b - a) as i64,
    "YM" => months % 12,
    "MD" => {
      let anchor = add_months(a, months).ok_or(ErrorKind::Num)?;
      (b - anchor) as i64
    }
    "YD" => {
      let anchor = add_months(a, months / 12 * 12).ok_or(ErrorKind::Num)?;
      (b - anchor) as i64
    }
    _ => return Err(ErrorKind::Num),
  };
  Ok(Value::Number(v as f64))
}

fn holidays(ctx: &Ctx, args: &[Expr], i: usize) -> Result<Vec<f64>, ErrorKind> {
  match args.get(i) {
    Some(e) => Ok(
      numbers(ctx, std::slice::from_ref(e))?
        .into_iter()
        .map(f64::floor)
        .collect(),
    ),
    None => Ok(Vec::new()),
  }
}

fn is_workday(d: f64, hol: &[f64]) -> bool {
  date::weekday_from_monday(d).is_some_and(|w| w < 5) && !hol.contains(&d)
}

/// NETWORKDAYS(start, end, [holidays]): working days (Monday to Friday) from start to end,
/// both included; negative when end is before start.
fn networkdays(ctx: &Ctx, args: &[Expr]) -> R {
  let (a, b) = (num(ctx, &args[0])?.floor(), num(ctx, &args[1])?.floor());
  let hol = holidays(ctx, args, 2)?;
  let (lo, hi, sign) = if a <= b { (a, b, 1.0) } else { (b, a, -1.0) };
  // Also refuses serials that are no dates (adding 1 to a huge number changes nothing).
  if hi - lo > 1e6 || date::parts(lo).is_none() || date::parts(hi).is_none() {
    return Err(ErrorKind::Num);
  }
  let mut n = 0.0;
  let mut d = lo;
  while d <= hi {
    if is_workday(d, &hol) {
      n += 1.0;
    }
    d += 1.0;
  }
  Ok(Value::Number(n * sign))
}

/// WORKDAY(start, days, [holidays]): the date `days` working days after (before) start.
fn workday(ctx: &Ctx, args: &[Expr]) -> R {
  let mut d = num(ctx, &args[0])?.floor();
  let n = num(ctx, &args[1])?.trunc();
  let hol = holidays(ctx, args, 2)?;
  if n.abs() > 1e6 {
    return Err(ErrorKind::Num);
  }
  let step = if n >= 0.0 { 1.0 } else { -1.0 };
  let mut left = n.abs();
  while left > 0.0 {
    d += step;
    // Beyond the last (first) date there are no working days.
    if date::parts(d).is_none() {
      return Err(ErrorKind::Num);
    }
    if is_workday(d, &hol) {
      left -= 1.0;
    }
  }
  Ok(Value::Number(d))
}

// ---- added functions: finance

/// Rate, periods, payment/present value, optional future value and type (0 = end, 1 = start).
fn finance_args(ctx: &Ctx, args: &[Expr]) -> Result<(f64, f64, f64, f64, f64), ErrorKind> {
  let opt = |i: usize| -> Result<f64, ErrorKind> {
    match args.get(i) {
      Some(e) => num(ctx, e),
      None => Ok(0.0),
    }
  };
  Ok((
    num(ctx, &args[0])?,
    num(ctx, &args[1])?,
    num(ctx, &args[2])?,
    opt(3)?,
    if opt(4)? != 0.0 { 1.0 } else { 0.0 },
  ))
}

/// PMT(rate, nper, pv, [fv], [type]): the payment per period (negative: paid out).
fn pmt(ctx: &Ctx, args: &[Expr]) -> R {
  let (r, n, pv, fv, t) = finance_args(ctx, args)?;
  if n == 0.0 {
    return Err(ErrorKind::Num);
  }
  if r == 0.0 {
    return Ok(Value::number(-(pv + fv) / n));
  }
  let f = (1.0 + r).powf(n);
  Ok(Value::number(
    -(r * (pv * f + fv)) / ((1.0 + r * t) * (f - 1.0)),
  ))
}

/// FV(rate, nper, pmt, [pv], [type]): the value after `nper` periods.
fn fv(ctx: &Ctx, args: &[Expr]) -> R {
  let (r, n, p, pv, t) = finance_args(ctx, args)?;
  if r == 0.0 {
    return Ok(Value::number(-(pv + p * n)));
  }
  let f = (1.0 + r).powf(n);
  Ok(Value::number(-(pv * f + p * (1.0 + r * t) * (f - 1.0) / r)))
}

/// PV(rate, nper, pmt, [fv], [type]): the value now of the payments.
fn pv(ctx: &Ctx, args: &[Expr]) -> R {
  let (r, n, p, fv, t) = finance_args(ctx, args)?;
  if r == 0.0 {
    return Ok(Value::number(-(fv + p * n)));
  }
  let f = (1.0 + r).powf(n);
  Ok(Value::number(-(fv + p * (1.0 + r * t) * (f - 1.0) / r) / f))
}

/// NPV(rate, value1, ...): values at the end of periods 1, 2, ... discounted.
fn npv(ctx: &Ctx, args: &[Expr]) -> R {
  let r = num(ctx, &args[0])?;
  let v = numbers(ctx, &args[1..])?;
  Ok(Value::number(
    v.iter()
      .enumerate()
      .map(|(i, x)| x / (1.0 + r).powi(i as i32 + 1))
      .sum(),
  ))
}

// ---- fourth set: finance, references, statistics, dates, text

/// RATE: the interest rate per period, by Newton's method (like common spreadsheets, `#NUM!` when it does
/// not converge).
fn rate(ctx: &Ctx, args: &[Expr]) -> R {
  let (n, p, pv, fv, t) = finance_args(ctx, args)?;
  let mut r = match args.get(5) {
    Some(e) => num(ctx, e)?,
    None => 0.1,
  };
  let f = |r: f64| {
    if r.abs() < 1e-12 {
      pv + p * n + fv
    } else {
      let g = (1.0 + r).powf(n);
      pv * g + p * (1.0 + r * t) * (g - 1.0) / r + fv
    }
  };
  for _ in 0..200 {
    let y = f(r);
    let h = 1e-7 * r.abs().max(1e-4);
    let d = (f(r + h) - f(r - h)) / (2.0 * h);
    if d == 0.0 || !d.is_finite() {
      break;
    }
    let next = r - y / d;
    if !next.is_finite() || next <= -1.0 {
      break;
    }
    if (next - r).abs() < 1e-12 {
      return Ok(Value::number(next));
    }
    r = next;
  }
  if f(r).abs() < 1e-7 {
    Ok(Value::number(r))
  } else {
    Err(ErrorKind::Num)
  }
}

/// NPER: the number of periods.
fn nper(ctx: &Ctx, args: &[Expr]) -> R {
  let (r, p, pv, fv, t) = finance_args(ctx, args)?;
  if r == 0.0 {
    if p == 0.0 {
      return Err(ErrorKind::Num);
    }
    return Ok(Value::number(-(pv + fv) / p));
  }
  let a = p * (1.0 + r * t);
  let x = (a - fv * r) / (a + pv * r);
  if x <= 0.0 {
    return Err(ErrorKind::Num);
  }
  Ok(Value::number(x.ln() / (1.0 + r).ln()))
}

/// IRR: the rate at which the values (first at time 0) have a net present value of 0.
fn irr(ctx: &Ctx, args: &[Expr]) -> R {
  let v = numbers(ctx, &args[..1])?;
  if !v.iter().any(|x| *x > 0.0) || !v.iter().any(|x| *x < 0.0) {
    return Err(ErrorKind::Num);
  }
  let mut r = match args.get(1) {
    Some(e) => num(ctx, e)?,
    None => 0.1,
  };
  for _ in 0..200 {
    let (mut y, mut d) = (0.0, 0.0);
    for (i, x) in v.iter().enumerate() {
      let k = i as f64;
      y += x / (1.0 + r).powf(k);
      d -= k * x / (1.0 + r).powf(k + 1.0);
    }
    if d == 0.0 {
      break;
    }
    let next = r - y / d;
    if !next.is_finite() || next <= -1.0 {
      break;
    }
    if (next - r).abs() < 1e-12 {
      return Ok(Value::number(next));
    }
    r = next;
  }
  Err(ErrorKind::Num)
}

/// XNPV(rate, values, dates): values discounted by days / 365 from the first date.
fn xnpv(ctx: &Ctx, args: &[Expr]) -> R {
  let r = num(ctx, &args[0])?;
  let (v, d) = (ctx.grid(&args[1])?, ctx.grid(&args[2])?);
  if v.values.len() != d.values.len() || v.values.is_empty() {
    return Err(ErrorKind::Num);
  }
  let as_num = |x: &Value| x.as_number();
  let d0 = as_num(&d.values[0])?;
  let mut total = 0.0;
  for (x, day) in v.values.iter().zip(&d.values) {
    let (x, day) = (as_num(x)?, as_num(day)?);
    if day < d0 {
      return Err(ErrorKind::Num);
    }
    total += x / (1.0 + r).powf((day - d0) / 365.0);
  }
  Ok(Value::number(total))
}

/// The value of a reference function in a single-value place: one cell, else `#VALUE!`.
fn single_ref(ctx: &Ctx, name: &str, args: &[Expr]) -> R {
  match ctx.reference(&Expr::Call(name.into(), args.to_vec())) {
    Some(Ok((id, lo, hi))) if lo == hi => Ok(ctx.book.value(id, lo)),
    Some(Ok(_)) | None => Err(ErrorKind::Value),
    Some(Err(e)) => Err(e),
  }
}

fn offset(ctx: &Ctx, args: &[Expr]) -> R {
  single_ref(ctx, "OFFSET", args)
}

fn indirect(ctx: &Ctx, args: &[Expr]) -> R {
  single_ref(ctx, "INDIRECT", args)
}

/// CHOOSE(index, value1, ...): only the chosen value is calculated.
fn choose(ctx: &Ctx, args: &[Expr]) -> R {
  let i = num(ctx, &args[0])?.trunc();
  if i < 1.0 || i as usize >= args.len() {
    return Err(ErrorKind::Value);
  }
  match ctx.eval(&args[i as usize]) {
    Value::Error(e) => Err(e),
    v => Ok(v),
  }
}

fn dims(ctx: &Ctx, e: &Expr) -> Result<(usize, usize), ErrorKind> {
  let g = ctx.grid(e)?;
  Ok((g.rows, g.cols))
}

fn rows(ctx: &Ctx, args: &[Expr]) -> R {
  Ok(Value::Number(dims(ctx, &args[0])?.0 as f64))
}

fn columns(ctx: &Ctx, args: &[Expr]) -> R {
  Ok(Value::Number(dims(ctx, &args[0])?.1 as f64))
}

/// Empty cells and empty texts (`=""`) of a range.
fn countblank(ctx: &Ctx, args: &[Expr]) -> R {
  let g = ctx.grid(&args[0])?;
  let n = g
    .values
    .iter()
    .filter(|v| matches!(v, Value::Empty) || matches!(v, Value::Text(t) if t.is_empty()))
    .count();
  Ok(Value::Number(n as f64))
}

fn sumsq(ctx: &Ctx, args: &[Expr]) -> R {
  Ok(Value::number(
    numbers(ctx, args)?.iter().map(|x| x * x).sum(),
  ))
}

/// Pairs (y, x) of two equally long ranges where both are numbers.
pub(super) fn pairs(ctx: &Ctx, ys: &Expr, xs: &Expr) -> Result<Vec<(f64, f64)>, ErrorKind> {
  let (y, x) = (ctx.grid(ys)?, ctx.grid(xs)?);
  if y.values.len() != x.values.len() {
    return Err(ErrorKind::NA);
  }
  let mut out = Vec::new();
  for (a, b) in y.values.iter().zip(&x.values) {
    match (a, b) {
      (Value::Error(e), _) | (_, Value::Error(e)) => return Err(*e),
      (Value::Number(a), Value::Number(b)) => out.push((*a, *b)),
      _ => {}
    }
  }
  Ok(out)
}

/// Least squares sums: (mean y, mean x, sxy, sxx, syy).
fn regression(p: &[(f64, f64)]) -> Result<(f64, f64, f64, f64, f64), ErrorKind> {
  if p.len() < 2 {
    return Err(ErrorKind::Div0);
  }
  let n = p.len() as f64;
  let my = p.iter().map(|q| q.0).sum::<f64>() / n;
  let mx = p.iter().map(|q| q.1).sum::<f64>() / n;
  let (mut sxy, mut sxx, mut syy) = (0.0, 0.0, 0.0);
  for (y, x) in p {
    sxy += (x - mx) * (y - my);
    sxx += (x - mx) * (x - mx);
    syy += (y - my) * (y - my);
  }
  Ok((my, mx, sxy, sxx, syy))
}

fn correl(ctx: &Ctx, args: &[Expr]) -> R {
  let (_, _, sxy, sxx, syy) = regression(&pairs(ctx, &args[0], &args[1])?)?;
  if sxx == 0.0 || syy == 0.0 {
    return Err(ErrorKind::Div0);
  }
  Ok(Value::number(sxy / (sxx * syy).sqrt()))
}

fn slope_of(ctx: &Ctx, ys: &Expr, xs: &Expr) -> Result<(f64, f64), ErrorKind> {
  let (my, mx, sxy, sxx, _) = regression(&pairs(ctx, ys, xs)?)?;
  if sxx == 0.0 {
    return Err(ErrorKind::Div0);
  }
  let b = sxy / sxx;
  Ok((b, my - b * mx))
}

fn slope(ctx: &Ctx, args: &[Expr]) -> R {
  Ok(Value::number(slope_of(ctx, &args[0], &args[1])?.0))
}

fn intercept(ctx: &Ctx, args: &[Expr]) -> R {
  Ok(Value::number(slope_of(ctx, &args[0], &args[1])?.1))
}

fn rsq(ctx: &Ctx, args: &[Expr]) -> R {
  let r = correl(ctx, args)?.as_number()?;
  Ok(Value::number(r * r))
}

fn forecast(ctx: &Ctx, args: &[Expr]) -> R {
  let x = num(ctx, &args[0])?;
  let (b, a) = slope_of(ctx, &args[1], &args[2])?;
  Ok(Value::number(a + b * x))
}

/// TIME(hour, minute, second): a time of day (wraps after 24 hours).
fn time(ctx: &Ctx, args: &[Expr]) -> R {
  let secs = num(ctx, &args[0])?.trunc() * 3600.0
    + num(ctx, &args[1])?.trunc() * 60.0
    + num(ctx, &args[2])?.trunc();
  if secs < 0.0 {
    return Err(ErrorKind::Num);
  }
  Ok(Value::number(secs.rem_euclid(86400.0) / 86400.0))
}

fn literal_kind(ctx: &Ctx, e: &Expr) -> Result<(f64, date::LiteralKind), ErrorKind> {
  let t = text(ctx, e)?;
  date::parse_literal(t.trim()).ok_or(ErrorKind::Value)
}

fn datevalue(ctx: &Ctx, args: &[Expr]) -> R {
  match literal_kind(ctx, &args[0])? {
    (n, date::LiteralKind::Date | date::LiteralKind::DateTime) => Ok(Value::Number(n.floor())),
    _ => Err(ErrorKind::Value),
  }
}

fn timevalue(ctx: &Ctx, args: &[Expr]) -> R {
  match literal_kind(ctx, &args[0])? {
    (n, date::LiteralKind::Time | date::LiteralKind::DateTime) => Ok(Value::number(n.fract())),
    _ => Err(ErrorKind::Value),
  }
}

/// WEEKNUM(date, [type]): week 1 contains January 1; weeks start on Sunday (type 1), Monday
/// (2, 11), Tuesday (12) ... Sunday (17); type 21 is the ISO week.
fn weeknum(ctx: &Ctx, args: &[Expr]) -> R {
  let n = num(ctx, &args[0])?.floor();
  let kind = match args.get(1) {
    Some(e) => num(ctx, e)? as i64,
    None => 1,
  };
  let start = match kind {
    1 | 17 => 6,
    2 | 11 => 0,
    12..=16 => kind - 11,
    21 => return iso_week(n),
    _ => return Err(ErrorKind::Num),
  };
  let (y, _, _) = date::ymd(n).ok_or(ErrorKind::Num)?;
  let jan1 = date::from_ymd(i64::from(y), 1, 1).ok_or(ErrorKind::Num)?;
  let wd = date::weekday_from_monday(jan1).ok_or(ErrorKind::Num)? as i64;
  let shift = (wd - start).rem_euclid(7) as f64;
  Ok(Value::Number(((n - jan1 + shift) / 7.0).floor() + 1.0))
}

fn iso_week(n: f64) -> R {
  use chrono::Datelike;
  let (y, m, d) = date::ymd(n).ok_or(ErrorKind::Num)?;
  // Only the fictitious 1900-02-29 is no real date.
  let day = chrono::NaiveDate::from_ymd_opt(y, m, d)
    .or_else(|| chrono::NaiveDate::from_ymd_opt(y, m, 28))
    .ok_or(ErrorKind::Num)?;
  Ok(Value::Number(f64::from(day.iso_week().week())))
}

fn isoweeknum(ctx: &Ctx, args: &[Expr]) -> R {
  iso_week(num(ctx, &args[0])?.floor())
}

/// Windows-1252 characters of the bytes 0x80..=0x9F (`\0` = unused).
const CP1252: [char; 32] = [
  '€', '\0', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\0', 'Ž', '\0', '\0', '‘',
  '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\0', 'ž', 'Ÿ',
];

/// CHAR(number): the Windows-1252 character of a code 1..255, like common spreadsheets.
fn char_fn(ctx: &Ctx, args: &[Expr]) -> R {
  let n = num(ctx, &args[0])?.trunc();
  let c = match n as u32 {
    1..=127 | 160..=255 if (1.0..=255.0).contains(&n) => char::from_u32(n as u32),
    128..=159 => Some(CP1252[n as usize - 128]).filter(|c| *c != '\0'),
    _ => None,
  };
  c.map(|c| Value::Text(c.to_string()))
    .ok_or(ErrorKind::Value)
}

/// CODE(text): the Windows-1252 code of the first character (63 = `?` when it has none).
fn code(ctx: &Ctx, args: &[Expr]) -> R {
  let t = text(ctx, &args[0])?;
  let c = t.chars().next().ok_or(ErrorKind::Value)?;
  let n = match c as u32 {
    1..=127 | 160..=255 => c as u32,
    _ => CP1252
      .iter()
      .position(|x| *x == c)
      .map_or(63, |i| i as u32 + 128),
  };
  Ok(Value::Number(f64::from(n)))
}

fn unichar(ctx: &Ctx, args: &[Expr]) -> R {
  let n = num(ctx, &args[0])?.trunc();
  if n < 1.0 {
    return Err(ErrorKind::Value);
  }
  char::from_u32(n as u32)
    .map(|c| Value::Text(c.to_string()))
    .ok_or(ErrorKind::Value)
}

fn unicode(ctx: &Ctx, args: &[Expr]) -> R {
  let t = text(ctx, &args[0])?;
  let c = t.chars().next().ok_or(ErrorKind::Value)?;
  Ok(Value::Number(f64::from(c as u32)))
}

/// CLEAN(text): without control characters (codes 0..31).
fn clean(ctx: &Ctx, args: &[Expr]) -> R {
  let t = text(ctx, &args[0])?;
  Ok(Value::Text(
    t.chars().filter(|c| (*c as u32) >= 32).collect(),
  ))
}

#[cfg(test)]
mod tests {
  #[test]
  fn every_function_has_a_signature() {
    for n in super::names() {
      assert!(super::signature(n).is_some(), "{n}");
    }
    assert_eq!(super::SIGNATURES.len(), super::FUNCTIONS.len());
  }
}
