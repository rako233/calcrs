//! Pratt parser: tokens -> AST.

use super::lexer::{Token, tokenize};
use crate::address::CellAddr;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
  Add,
  Sub,
  Mul,
  Div,
  Pow,
  Concat,
  Eq,
  Ne,
  Lt,
  Le,
  Gt,
  Ge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnOp {
  Neg,
  Plus,
}

/// A cell reference with `$` markers (absolute column/row), needed when formulas are copied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellRef {
  pub addr: CellAddr,
  pub col_abs: bool,
  pub row_abs: bool,
}

impl CellRef {
  /// Parse `A1`, `$A1`, `A$1`, `$A$1`.
  pub fn parse(s: &str) -> Option<Self> {
    let (col_abs, s) = match s.strip_prefix('$') {
      Some(rest) => (true, rest),
      None => (false, s),
    };
    let split = s.find(|c: char| !c.is_ascii_alphabetic())?;
    let (letters, rest) = s.split_at(split);
    let (row_abs, digits) = match rest.strip_prefix('$') {
      Some(d) => (true, d),
      None => (false, rest),
    };
    if digits.starts_with('$') {
      return None;
    }
    let addr = CellAddr::parse(&format!("{letters}{digits}"))?;
    Some(Self {
      addr,
      col_abs,
      row_abs,
    })
  }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
  Number(f64),
  Text(String),
  Bool(bool),
  Ref {
    sheet: Option<String>,
    cell: CellRef,
  },
  Range {
    sheet: Option<String>,
    start: CellRef,
    end: CellRef,
  },
  Unary(UnOp, Box<Expr>),
  Binary(BinOp, Box<Expr>, Box<Expr>),
  Percent(Box<Expr>),
  /// Function name is stored upper case.
  Call(String, Vec<Expr>),
  /// An array constant `{1,2;3,4}` (rows of elements).
  Array(Vec<Vec<Expr>>),
  /// `A1#`: the spill area of the formula in a cell.
  SpillRef {
    sheet: Option<String>,
    cell: CellRef,
  },
  /// A table reference `Sales[Amount]` (`spec` is what is inside the brackets).
  Structured {
    table: String,
    spec: String,
  },
  /// Calling the result of an expression: `LAMBDA(x, x*2)(5)`.
  Invoke(Box<Expr>, Vec<Expr>),
  /// A value put in by the evaluator (array elements when a function is applied to each
  /// element); never parsed.
  Lit(crate::value::Value),
  /// Unknown identifier; evaluates to `#NAME?`.
  Name(String),
  /// `#REF!` in the source.
  RefError,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParseError(pub String);

pub fn parse(src: &str) -> Result<Expr, ParseError> {
  let toks = tokenize(src).map_err(ParseError)?;
  let mut p = Parser {
    toks,
    pos: 0,
    nodes: 0,
  };
  let e = p.expr(0)?;
  match p.peek() {
    None => Ok(e),
    Some(t) => Err(ParseError(format!("unexpected {t:?}"))),
  }
}

// Binding powers. Left-assoc ops use (2L, 2L+1), `^` is right-assoc (10, 10).
const PREFIX_BP: u8 = 12;
const POSTFIX_BP: u8 = 14;

fn infix(t: &Token) -> Option<(BinOp, u8, u8)> {
  use BinOp::*;
  Some(match t {
    Token::Eq => (Eq, 2, 3),
    Token::Ne => (Ne, 2, 3),
    Token::Lt => (Lt, 2, 3),
    Token::Le => (Le, 2, 3),
    Token::Gt => (Gt, 2, 3),
    Token::Ge => (Ge, 2, 3),
    Token::Amp => (Concat, 4, 5),
    Token::Plus => (Add, 6, 7),
    Token::Minus => (Sub, 6, 7),
    Token::Star => (Mul, 8, 9),
    Token::Slash => (Div, 8, 9),
    Token::Caret => (Pow, 10, 10),
    _ => return None,
  })
}

/// The most operators, parentheses and calls in one formula. It bounds the depth of the
/// expression tree, which is walked recursively.
pub const MAX_NODES: usize = 8192;

struct Parser {
  toks: Vec<Token>,
  pos: usize,
  /// Operators, parentheses and calls so far.
  nodes: usize,
}

impl Parser {
  fn peek(&self) -> Option<&Token> {
    self.toks.get(self.pos)
  }

  fn next(&mut self) -> Option<Token> {
    let t = self.toks.get(self.pos).cloned();
    self.pos += 1;
    t
  }

  fn expect(&mut self, t: Token) -> Result<(), ParseError> {
    match self.next() {
      Some(ref got) if *got == t => Ok(()),
      got => Err(ParseError(format!("expected {t:?}, got {got:?}"))),
    }
  }

  fn node(&mut self) -> Result<(), ParseError> {
    self.nodes += 1;
    if self.nodes > MAX_NODES {
      return Err(ParseError("formula too long".into()));
    }
    Ok(())
  }

  fn expr(&mut self, min_bp: u8) -> Result<Expr, ParseError> {
    let mut lhs = self.prefix()?;
    while let Some(t) = self.peek() {
      if *t == Token::Percent {
        if POSTFIX_BP < min_bp {
          break;
        }
        self.next();
        self.node()?;
        lhs = Expr::Percent(Box::new(lhs));
        continue;
      }
      let Some((op, lbp, rbp)) = infix(t) else {
        break;
      };
      if lbp < min_bp {
        break;
      }
      self.next();
      self.node()?;
      let rhs = self.expr(rbp)?;
      lhs = Expr::Binary(op, Box::new(lhs), Box::new(rhs));
    }
    Ok(lhs)
  }

  fn prefix(&mut self) -> Result<Expr, ParseError> {
    if matches!(
      self.peek(),
      Some(Token::Minus | Token::Plus | Token::LParen | Token::LBrace)
    ) {
      self.node()?;
    }
    match self.next() {
      Some(Token::Number(n)) => Ok(Expr::Number(n)),
      Some(Token::Text(s)) => Ok(Expr::Text(s)),
      Some(Token::RefError) => Ok(Expr::RefError),
      Some(Token::Minus) => Ok(Expr::Unary(UnOp::Neg, Box::new(self.expr(PREFIX_BP)?))),
      Some(Token::Plus) => Ok(Expr::Unary(UnOp::Plus, Box::new(self.expr(PREFIX_BP)?))),
      Some(Token::LParen) => {
        let e = self.expr(0)?;
        self.expect(Token::RParen)?;
        self.invocations(e)
      }
      Some(Token::LBrace) => {
        let mut rows = vec![Vec::new()];
        loop {
          rows.last_mut().expect("a row").push(self.expr(0)?);
          match self.next() {
            Some(Token::Comma) => {}
            Some(Token::Semicolon) => rows.push(Vec::new()),
            Some(Token::RBrace) => break,
            t => return Err(ParseError(format!("expected ',', ';' or '}}', got {t:?}"))),
          }
        }
        if rows.iter().any(|r| r.len() != rows[0].len()) {
          return Err(ParseError("array rows of different length".into()));
        }
        Ok(Expr::Array(rows))
      }
      Some(Token::QuotedName(sheet)) => {
        self.expect(Token::Bang)?;
        self.reference(Some(sheet))
      }
      // A linked workbook: `[book.sheet.yaml]Sheet1!A1`.
      Some(Token::Bracket(book)) => match self.next() {
        Some(Token::Ident(sheet)) => {
          self.expect(Token::Bang)?;
          self.reference(Some(format!("[{book}]{sheet}")))
        }
        t => Err(ParseError(format!(
          "expected a sheet name after [{book}], got {t:?}"
        ))),
      },
      Some(Token::Ident(name)) => match self.peek() {
        Some(Token::LParen) => {
          self.next();
          let call = self.call(name.to_uppercase())?;
          self.invocations(call)
        }
        Some(Token::Bang) => {
          self.next();
          self.reference(Some(name))
        }
        // `Table1[Column]`.
        Some(Token::Bracket(_)) => {
          let Some(Token::Bracket(spec)) = self.next() else {
            unreachable!("peeked")
          };
          Ok(Expr::Structured { table: name, spec })
        }
        _ => {
          if let Some(cell) = CellRef::parse(&name) {
            self.maybe_range(None, cell)
          } else if name.eq_ignore_ascii_case("TRUE") {
            Ok(Expr::Bool(true))
          } else if name.eq_ignore_ascii_case("FALSE") {
            Ok(Expr::Bool(false))
          } else {
            Ok(Expr::Name(name))
          }
        }
      },
      t => Err(ParseError(format!("unexpected {t:?}"))),
    }
  }

  fn cell_ref(&mut self) -> Result<CellRef, ParseError> {
    match self.next() {
      Some(Token::Ident(s)) => {
        CellRef::parse(&s).ok_or_else(|| ParseError(format!("invalid reference '{s}'")))
      }
      t => Err(ParseError(format!("expected cell reference, got {t:?}"))),
    }
  }

  fn reference(&mut self, sheet: Option<String>) -> Result<Expr, ParseError> {
    let cell = self.cell_ref()?;
    self.maybe_range(sheet, cell)
  }

  fn maybe_range(&mut self, sheet: Option<String>, start: CellRef) -> Result<Expr, ParseError> {
    if self.peek() == Some(&Token::Colon) {
      self.next();
      let end = self.cell_ref()?;
      Ok(Expr::Range { sheet, start, end })
    } else if self.peek() == Some(&Token::Hash) {
      self.next();
      Ok(Expr::SpillRef { sheet, cell: start })
    } else {
      Ok(Expr::Ref { sheet, cell: start })
    }
  }

  /// `expr(args)(args)...`: calls of what an expression gives (a LAMBDA).
  fn invocations(&mut self, mut e: Expr) -> Result<Expr, ParseError> {
    while self.peek() == Some(&Token::LParen) {
      self.next();
      let Expr::Call(_, args) = self.call(String::new())? else {
        unreachable!("call gives a call")
      };
      e = Expr::Invoke(Box::new(e), args);
    }
    Ok(e)
  }

  fn call(&mut self, name: String) -> Result<Expr, ParseError> {
    self.node()?;
    let mut args = Vec::new();
    if self.peek() == Some(&Token::RParen) {
      self.next();
      return Ok(Expr::Call(name, args));
    }
    loop {
      // An omitted argument (`F(a,,c)`) is an empty value.
      if matches!(self.peek(), Some(Token::Comma | Token::RParen)) {
        args.push(Expr::Lit(crate::value::Value::Empty));
      } else {
        args.push(self.expr(0)?);
      }
      match self.next() {
        Some(Token::Comma) => continue,
        Some(Token::RParen) => return Ok(Expr::Call(name, args)),
        t => return Err(ParseError(format!("expected ',' or ')', got {t:?}"))),
      }
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn num(n: f64) -> Box<Expr> {
    Box::new(Expr::Number(n))
  }

  #[test]
  fn precedence() {
    // 1+2*3 -> 1+(2*3)
    assert_eq!(
      parse("1+2*3").unwrap(),
      Expr::Binary(
        BinOp::Add,
        num(1.0),
        Box::new(Expr::Binary(BinOp::Mul, num(2.0), num(3.0)))
      )
    );
    // 2^3^2 -> 2^(3^2)
    assert_eq!(
      parse("2^3^2").unwrap(),
      Expr::Binary(
        BinOp::Pow,
        num(2.0),
        Box::new(Expr::Binary(BinOp::Pow, num(3.0), num(2.0)))
      )
    );
    // -2^2 -> (-2)^2 like common spreadsheets
    assert_eq!(
      parse("-2^2").unwrap(),
      Expr::Binary(
        BinOp::Pow,
        Box::new(Expr::Unary(UnOp::Neg, num(2.0))),
        num(2.0)
      )
    );
  }

  #[test]
  fn references() {
    assert_eq!(
      parse("$B$2").unwrap(),
      Expr::Ref {
        sheet: None,
        cell: CellRef {
          addr: CellAddr::new(1, 1),
          col_abs: true,
          row_abs: true
        }
      }
    );
    let Expr::Range { sheet, start, end } = parse("'My Sheet'!A1:c3").unwrap() else {
      panic!()
    };
    assert_eq!(sheet.as_deref(), Some("My Sheet"));
    assert_eq!(
      (start.addr, end.addr),
      (CellAddr::new(0, 0), CellAddr::new(2, 2))
    );
    assert!(matches!(
      parse("Sheet2!A1").unwrap(),
      Expr::Ref { sheet: Some(_), .. }
    ));
  }

  #[test]
  fn calls() {
    assert_eq!(parse("sum()").unwrap(), Expr::Call("SUM".into(), vec![]));
    let Expr::Call(_, args) = parse("IF(A1>0, \"pos\", -1)").unwrap() else {
      panic!()
    };
    assert_eq!(args.len(), 3);
  }

  #[test]
  fn arrays_spills_and_invocations() {
    assert_eq!(
      parse("{1,2;3,-4}").unwrap(),
      Expr::Array(vec![
        vec![Expr::Number(1.0), Expr::Number(2.0)],
        vec![
          Expr::Number(3.0),
          Expr::Unary(UnOp::Neg, Box::new(Expr::Number(4.0)))
        ],
      ])
    );
    assert!(parse("{1,2;3}").is_err());
    assert!(matches!(
      parse("Data!B2#").unwrap(),
      Expr::SpillRef { sheet: Some(_), .. }
    ));
    let Expr::Invoke(f, args) = parse("LAMBDA(x, x*2)(5)").unwrap() else {
      panic!()
    };
    assert!(matches!(*f, Expr::Call(ref n, _) if n == "LAMBDA"));
    assert_eq!(args, [Expr::Number(5.0)]);
  }

  #[test]
  fn syntax_errors() {
    for s in ["", "1+", "(1", "SUM(1,", "1 2", "A1:", "Sheet!x"] {
      assert!(parse(s).is_err(), "{s}");
    }
  }
}
