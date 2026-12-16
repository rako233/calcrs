//! Formula engine: tokenizer, Pratt parser, evaluator and built-in functions.
//! Dependency tracking and recalculation live in `workbook`.

mod arrays;
mod eval;
mod finance;
mod functions;
pub mod help;
mod lexer;
mod parser;
mod refs;
mod stats;

pub use eval::{Ctx, Grid, Lookup};
pub use functions::{VOLATILE, criterion_matches};
pub use parser::{BinOp, Expr, ParseError, parse};
pub use refs::{
  Axis, BlockMove, Shift, adjust_references, move_references, quote_sheet_name,
  remove_sheet_references, rename_sheet_references, rename_table_references, shift_references,
};
