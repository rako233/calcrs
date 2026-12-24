//! Formula engine: tokenizer, Pratt parser, evaluator and built-in functions.
//! Dependency tracking and recalculation live in `workbook`.

mod arrays;
mod eval;
mod finance;
mod functions;
pub mod help;
mod lexer;
mod mathfns;
mod parser;
mod refs;
mod stats;

pub use eval::{Ctx, Grid, Lookup};
#[cfg(test)]
pub use functions::names as function_names;
#[cfg(test)]
pub use functions::signature;
pub use functions::{VOLATILE, criterion_matches};

/// Finance functions whose result is an amount of money (shown as currency, like common spreadsheets).
pub const MONEY_FUNCTIONS: &[&str] = &[
  "PMT",
  "IPMT",
  "PPMT",
  "PV",
  "FV",
  "NPV",
  "XNPV",
  "CUMIPMT",
  "CUMPRINC",
  "SLN",
  "SYD",
  "DB",
  "DDB",
  "FVSCHEDULE",
];

/// Finance functions whose result is an interest rate (shown as a percentage, 2 decimals).
pub const RATE_FUNCTIONS: &[&str] = &["RATE", "IRR", "XIRR", "MIRR", "EFFECT", "NOMINAL", "RRI"];
pub use parser::{BinOp, Expr, ParseError, parse};
pub use refs::{
  Axis, BlockMove, Shift, adjust_references, move_references, quote_sheet_name,
  remove_sheet_references, rename_sheet_references, rename_table_references, shift_references,
};
