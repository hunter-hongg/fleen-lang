//! Expression parsing using recursive descent + precedence climbing.
//!
//! Grammar (from SPEC.md §14 and SYNTAX.ebnf v0.0.2, precedence low to high):
//! ```text
//! expr        = if_expr | while_expr | choose_expr | assign_expr
//! assign_expr   = logic_or [ "=" assign_expr ]     (right-assoc)
//! logic_or      = logic_and { "or"  logic_and }
//! logic_and     = equality  { "and" equality  }
//! equality      = comparison { ("==" | "!=") comparison }
//! comparison    = additive   { ("<" | ">" | "<=" | ">=") additive }
//! additive      = multiplicative { ("+" | "-") multiplicative }
//! multiplicative= cast       { ("*" | "/" | "%") cast }
//! cast          = unary    { "as" type }           (0.0.2 U13, F8)
//! unary         = unary_prefix unary | postfix     (prefixes right-assoc)
//! unary_prefix  = "-" | "!" | "box" | "deref" | "move" | "clone"
//! postfix       = primary { call | index | field | "?" }
//! primary       = literal | ident | "(" expr ")" | block | choose_result_expr
//! ```
//!
//! 0.0.2: `box` / `deref` / `move` / `clone` are prefix keyword expressions at
//! the unary level (right-associative, so `clone deref b` = `clone(deref(b))`
//! and `box box 1` = `box(box(1))`); `?` is a postfix suffix binding tighter
//! than any prefix (`deref b?` = `deref(b?)`). The parser only recognizes
//! forms — operand legality (e.g. `move`'s place) is checked by typeck.
//!
//! 0.0.2 U13 (F8): `as` is a cast layer between `unary` and binary operators.
//! `box` is special: its operand is parsed at the `cast` level (so
//! `box 1 as string` = `box (1 as string)`), while all other prefixes
//! (`deref`/`move`/`clone`/`-`/`!`) take a `unary` operand (so
//! `deref b as string` = `(deref b) as string`).

use crate::lexer::token::{StringPart, Token};
use crate::lexer::{Span, TokenKind};
use crate::parser::Parser;
use crate::parser::ast::{
    Expr, ExprChoose, ExprClosure, ExprFor, ExprGenericArgs, ExprIf, ExprInterp, ExprSelect,
    ExprTupleLit, ExprWhile, InterpPart, Pattern, SelectArm, Type,
};
use crate::parser::error::{ParseError, ParseErrorKind};

/// Parse an expression starting from the current position.
pub fn parse_expr(parser: &mut Parser) -> Result<Expr, ParseError> {
    parser.parse_expr_or()
}

/// Binary operator precedence levels, lowest first (SPEC.md §14,
/// SYNTAX.ebnf v0.0.2): 0 `or`, 1 `and`, 2 equality, 3 comparison,
/// 4 additive, 5 multiplicative. All levels are left-associative.
const LEVEL_OR: usize = 0;
const LEVEL_MUL: usize = 5;

/// Constructor for one binary operator node.
type BinCtor = fn(Box<Expr>, Box<Expr>) -> Expr;

/// Precedence level and AST constructor of a binary operator token,
/// or `None` if the token does not continue a binary expression.
fn binop_level(kind: &TokenKind) -> Option<(usize, BinCtor)> {
    let (level, ctor): (usize, BinCtor) = match kind {
        TokenKind::Or => (LEVEL_OR, |a, b| Expr::Or(a, b)),
        TokenKind::And => (1, |a, b| Expr::And(a, b)),
        TokenKind::Eq => (2, |a, b| Expr::Eq(a, b)),
        TokenKind::Ne => (2, |a, b| Expr::Ne(a, b)),
        TokenKind::Lt => (3, |a, b| Expr::Lt(a, b)),
        TokenKind::Gt => (3, |a, b| Expr::Gt(a, b)),
        TokenKind::Le => (3, |a, b| Expr::Le(a, b)),
        TokenKind::Ge => (3, |a, b| Expr::Ge(a, b)),
        TokenKind::Plus => (4, |a, b| Expr::Add(a, b)),
        TokenKind::Minus => (4, |a, b| Expr::Sub(a, b)),
        TokenKind::Star => (LEVEL_MUL, |a, b| Expr::Mul(a, b)),
        TokenKind::Slash => (LEVEL_MUL, |a, b| Expr::Div(a, b)),
        TokenKind::Percent => (LEVEL_MUL, |a, b| Expr::Mod(a, b)),
        _ => return None,
    };
    Some((level, ctor))
}

impl Parser {
    /// Parse a block-head expression (`if`/`while` condition, `choose`
    /// scrutinee, arm guard): struct literals are disabled here, so that
    /// `while running {` parses the `{` as the body block, never as a
    /// `running { ... }` literal (the ident-`{` ambiguity; V02).
    fn parse_cond(&mut self) -> Result<Expr, ParseError> {
        let saved = self.allow_struct_lit;
        self.allow_struct_lit = false;
        let expr = self.parse_expr();
        self.allow_struct_lit = saved;
        expr
    }

    // Main entry: handles if/while/for/choose/select or falls through to assign_expr
    fn parse_expr_or(&mut self) -> Result<Expr, ParseError> {
        let head = match self.current_kind() {
            TokenKind::If => self.parse_if()?,
            TokenKind::While => self.parse_while()?,
            TokenKind::For => self.parse_for()?,
            TokenKind::Choose => self.parse_choose()?,
            TokenKind::Select => self.parse_select()?,
            _ => return self.parse_assign(),
        };
        // Block-like heads return before operator climbing resumes, so a
        // following `(`/`[`/`?`/binary operator continues the expression
        // (ASI.md §4 #3: operator continuation wins, `if c { 1 }` ⏎ `- 2` ⇒ `(if) - 2`).
        if !crate::parser::asi::can_continue_expr(self.current_kind()) {
            return Ok(head);
        }
        let expr = self.parse_postfix_suffixes(head)?;
        self.fold_binary(expr, LEVEL_OR)
    }

    /// Parse a binary expression whose operators bind no looser than
    /// `min_level`: descend to the tightest level, then fold operators
    /// left-associatively. Shared by the main chain (`parse_assign`) and
    /// post-block-head continuation (`fold_binary`), so precedence lives
    /// in exactly one place (`binop_level`).
    fn parse_binary_from(&mut self, min_level: usize) -> Result<Expr, ParseError> {
        let left = if min_level > LEVEL_MUL {
            self.parse_cast()?
        } else {
            self.parse_binary_from(min_level + 1)?
        };
        self.fold_binary(left, min_level)
    }

    /// Fold binary operators of level >= `min_level` onto an
    /// already-parsed `left` operand.
    fn fold_binary(&mut self, mut left: Expr, min_level: usize) -> Result<Expr, ParseError> {
        loop {
            let Some((level, ctor)) = binop_level(self.current_kind()) else {
                return Ok(left);
            };
            if level < min_level {
                return Ok(left);
            }
            self.advance();
            let right = self.parse_binary_from(level + 1)?;
            left = ctor(Box::new(left), Box::new(right));
        }
    }

    /// Parse assignment expression (right-associative).
    fn parse_assign(&mut self) -> Result<Expr, ParseError> {
        let expr = self.parse_binary_from(LEVEL_OR)?;

        if self.matches(&TokenKind::Assign) {
            // Assignment is right-associative: `a = b = c` → `a = (b = c)`
            let rhs = self.parse_assign()?;
            Ok(Expr::Assign(Box::new(expr), Box::new(rhs)))
        } else {
            Ok(expr)
        }
    }

    /// Parse cast expressions: `unary { "as" type }` (0.0.2 U13, F8).
    ///
    /// Sits between the binary operators (`*`/`/`/`%`) and `unary` in the
    /// precedence chain: `as` is tighter than binary, looser than `unary`.
    /// `box` is special: its operand is parsed at the `cast` level (so
    /// `box 1 as string` = `box (1 as string)`).
    fn parse_cast(&mut self) -> Result<Expr, ParseError> {
        let mut expr = self.parse_unary()?;
        while self.matches(&TokenKind::As) {
            let ty = self.parse_type()?;
            let span = self.span(expr.span().start, self.prev_span_end());
            expr = Expr::Cast(Box::new(expr), ty, span);
        }
        Ok(expr)
    }

    /// Parse unary expressions.
    ///
    /// Prefixes are right-associative and recurse into `parse_unary`, so
    /// `clone deref b` = `clone(deref(b))` and `box box 1` = `box(box(1))`.
    /// The parser accepts any operand form here; typeck validates that
    /// `move`/`clone` operands are legal places (U05).
    ///
    /// 0.0.2 U13: `box` is special — its operand is parsed at the `cast`
    /// level (so `box 1 as string` = `box (1 as string)`). All other prefixes
    /// (`deref`/`move`/`clone`/`addr`/`deref_ptr`/`-`/`!`) take a `unary`
    /// operand, so `deref b as string` = `(deref b) as string`.
    fn parse_unary(&mut self) -> Result<Expr, ParseError> {
        let span = self.current().span;

        if self.matches(&TokenKind::Minus) {
            let operand = self.parse_unary()?;
            return Ok(Expr::Neg(Box::new(operand)));
        }

        // `!` (Bang) or `not` keyword both mean logical NOT
        if self.matches(&TokenKind::Not) || self.matches(&TokenKind::Bang) {
            let operand = self.parse_unary()?;
            return Ok(Expr::Not(Box::new(operand)));
        }

        // 0.0.2: `box` — operand is a full cast expression (tighter binding),
        // so `box 1 as string` = `box (1 as string)`.
        if matches!(self.current_kind(), TokenKind::BoxType) {
            self.advance();
            let operand = self.parse_cast()?;
            let span = self.span(span.start, self.prev_span_end());
            return Ok(Expr::Box(Box::new(operand), span));
        }

        // 0.0.2 prefix keyword expressions (non-box). `deref`/`move`/`clone`
        // take a `unary` operand, so `deref b as string` = `(deref b) as string`.
        // 0.0.5 T02: `addr` / `deref_ptr` join the same group (`addr p.f`,
        // `addr a[i]`, `addr deref b` chain naturally; operand legality is
        // the resolver's job, the types typeck's).
        if !matches!(
            self.current_kind(),
            TokenKind::Deref
                | TokenKind::Move
                | TokenKind::Clone
                | TokenKind::Addr
                | TokenKind::DerefPtr
        ) {
            return self.parse_postfix();
        }
        let kind = self.current_kind().clone();
        self.advance();
        let operand = self.parse_unary()?;
        let span = self.span(span.start, self.prev_span_end());
        let expr = match kind {
            TokenKind::Deref => Expr::Deref(Box::new(operand), span),
            TokenKind::Move => Expr::Move(Box::new(operand), span),
            TokenKind::Clone => Expr::Clone(Box::new(operand), span),
            TokenKind::Addr => Expr::Addr(Box::new(operand), span),
            TokenKind::DerefPtr => Expr::DerefPtr(Box::new(operand), span),
            // SAFETY: the kind was filtered by the `matches!` above, so no
            // other TokenKind variant can reach this arm.
            _ => unreachable!("prefix keyword was matched before advancing"),
        };
        Ok(expr)
    }

    /// Whether the token at `pos + offset` can start a type argument
    /// (0.1.1 G-T05, D2). Named types (`Ident`) are candidates too: the
    /// resolver decides between `GenericArgs` and `Index` by the base's
    /// generic-function identity, so `x[name]` stays an index expression.
    fn starts_type_arg_list(&self, offset: usize) -> bool {
        let Some(token) = self.tokens.get(self.pos + offset) else {
            return false;
        };
        match &token.kind {
            TokenKind::IntType
            | TokenKind::FloatType
            | TokenKind::BoolType
            | TokenKind::StringType
            | TokenKind::UnitType
            | TokenKind::ResultType
            | TokenKind::BoxType
            | TokenKind::RefType
            | TokenKind::Channel
            | TokenKind::LBracket
            | TokenKind::Ident(_) => true,
            // `(int, string)` / `() -> int` is a type, but `(a)` where `a` is
            // an identifier is a grouped expression (`x[(a)]` stays an `Index`).
            TokenKind::LParen => self
                .tokens
                .get(self.pos + offset + 1)
                .is_some_and(|t| t.kind.is_type_start() || t.kind == TokenKind::RParen),
            _ => false,
        }
    }

    /// Backtracking parse of `[type, ...]` after `[` was consumed. Restores
    /// `self.pos` when the bracket content is an expression (`x[i + 1]`)
    /// rather than a type list, so the caller can fall back to `Index`.
    fn try_parse_generic_type_args(&mut self) -> Option<Vec<Type>> {
        let save = self.pos;
        let mut args = Vec::new();
        loop {
            match self.parse_type() {
                Ok(ty) => args.push(ty),
                Err(_) => {
                    self.pos = save;
                    return None;
                }
            }
            if self.matches(&TokenKind::Comma) && !self.check(&TokenKind::RBracket) {
                continue;
            }
            break;
        }
        if !self.matches(&TokenKind::RBracket) {
            self.pos = save;
            return None;
        }
        Some(args)
    }

    /// Parse postfix expressions: function calls, indexing, field access, `?`.
    fn parse_postfix(&mut self) -> Result<Expr, ParseError> {
        let expr = self.parse_primary()?;
        self.parse_postfix_suffixes(expr)
    }

    /// Attach postfix suffixes (`(`/`[`/`.`/`?`) to an already-parsed
    /// primary or block-like head.
    fn parse_postfix_suffixes(&mut self, mut expr: Expr) -> Result<Expr, ParseError> {
        loop {
            if self.matches(&TokenKind::LParen) {
                // Function call
                expr = self.parse_call_args(expr)?;
            } else if self.matches(&TokenKind::LBracket) {
                // 0.1.1 G-T05 (D2/D7): a type-list bracket after an identifier
                // is `generic_args`, not `Index`. Only unambiguous type-start
                // tokens trigger this reading so `x[name]` stays an `Index`;
                // named-type arguments (`f[Point]`) are disambiguated by the
                // resolver in G-T06. A `Call` base (`arr()[0]`) never takes
                // this branch, preserving D12 pin 4.
                if matches!(expr, Expr::Ident(..))
                    && self.check(&TokenKind::RBracket)
                    && matches!(self.peek_kind(1), Some(TokenKind::LParen))
                {
                    return Err(ParseError {
                        kind: ParseErrorKind::GenericCallArgsEmpty,
                        span: self.current().span,
                    });
                }
                // 0.1.1 G-T09 (D4): `Pair[int, string] { … }` is a
                // parameterized struct literal, not `GenericArgs` followed by
                // a stray `{`. Try this shape first (it also accepts named
                // type arguments like `Pair[Point] { … }` that
                // `starts_type_arg_list` leaves as `Index`), then fall back.
                if matches!(expr, Expr::Ident(..))
                    && self.allow_struct_lit
                    && let Some(type_args) = self.try_parse_struct_lit_type_args()
                {
                    // The `if` guard above already matched `Expr::Ident`, so
                    // no other expression shape can reach this branch.
                    let Expr::Ident(name, name_span) = expr else {
                        unreachable!("matched an Ident base above")
                    };
                    expr = self.parse_struct_literal(name, type_args, name_span)?;
                } else if matches!(expr, Expr::Ident(..) | Expr::Field(..))
                    && self.starts_type_arg_list(0)
                    && let Some(type_args) = self.try_parse_generic_type_args()
                {
                    let span = self.span(expr.span().start, self.prev_span_end());
                    expr = Expr::GenericArgs(ExprGenericArgs {
                        base: Box::new(expr),
                        type_args,
                        span,
                    });
                } else {
                    // Index access
                    let index = self.parse_expr()?;
                    self.expect(&TokenKind::RBracket, "`]` after index")?;
                    let span = self.span(expr.span().start, self.prev_span_end());
                    expr = Expr::Index(Box::new(expr), Box::new(index), span);
                }
            } else if self.check(&TokenKind::Lt) && matches!(expr, Expr::Ident(..)) {
                // `id<int>(42)` (D2): angle brackets are never accepted for
                // expression-position type arguments. Detect the shape only
                // when `<` is followed by an unambiguous type and a `>` plus
                // `(`, leaving ordinary comparison chains (`a < b > c`) alone.
                if self.starts_type_arg_list(1) {
                    let save = self.pos;
                    self.advance(); // `<`
                    let mut ok = true;
                    loop {
                        if self.parse_type().is_err() {
                            ok = false;
                            break;
                        }
                        if !self.matches(&TokenKind::Comma) {
                            break;
                        }
                        if self.check(&TokenKind::Gt) {
                            break;
                        }
                    }
                    ok &= self.matches(&TokenKind::Gt);
                    ok &= self.check(&TokenKind::LParen);
                    if ok {
                        return Err(ParseError {
                            kind: ParseErrorKind::GenericCallAngleRejected,
                            span: self.span(expr.span().start, self.prev_span_end()),
                        });
                    }
                    self.pos = save;
                }
                break;
            } else if self.matches(&TokenKind::Dot) {
                // Field access is *positional* for a tuple (0.1.0 board A,
                // A-T07): `t.0`, `t.1`, … index the tuple's elements (D4).
                // A `.` followed immediately by an integer literal is the
                // tuple positional form — the field string is the index's
                // decimal spelling, which the resolver routes to module-path
                // handling only when the head is a bare identifier (a tuple
                // head never is), and which typeck interprets positionally.
                // Otherwise the segment is an ordinary field / module member.
                if let TokenKind::IntLit(idx) = self.current_kind() {
                    let idx = *idx;
                    self.advance();
                    expr = Expr::Field(Box::new(expr), idx.to_string());
                } else {
                    let field = self.parse_namespace_segment()?;
                    expr = Expr::Field(Box::new(expr), field);
                }
            } else if self.matches(&TokenKind::Question) {
                // 0.0.2: Result propagation suffix; binds tighter than any
                // prefix (`deref b?` = `deref(b?)`), chains left-to-right
                // (`f(x)??` = `(f(x)?)?`)
                let end = self.prev_span_end();
                let start = expr.span().start;
                expr = Expr::Question(Box::new(expr), self.span(start, end));
            } else if self.matches(&TokenKind::Await) {
                // 0.0.4 F2: postfix `await` — drives a `Future<T>` to
                // completion, yielding `T`. Member of the tightest suffix
                // group (`() [i] .f await ?`), so it chains and composes
                // left-to-right with `?` (`e await?` = `(e await)?`).
                let end = self.prev_span_end();
                let start = expr.span().start;
                expr = Expr::Await(Box::new(expr), self.span(start, end));
            } else {
                break;
            }
        }

        Ok(expr)
    }

    /// Parse the argument list of a function call.
    /// Caller must have consumed the opening `(`.
    fn parse_call_args(&mut self, func: Expr) -> Result<Expr, ParseError> {
        let mut args = Vec::new();

        if !self.check(&TokenKind::RParen) {
            loop {
                let arg = self.parse_expr()?;
                args.push(arg);
                if !self.matches(&TokenKind::Comma) {
                    break;
                }
            }
        }

        self.expect(&TokenKind::RParen, "`)` after arguments")?;

        Ok(Expr::Call(Box::new(func), args))
    }

    /// Parse a tuple literal's element tail (0.1.0 board A, A-T04). The
    /// opening `(` and the first element `first` are already consumed; a `.`
    /// is current. Consumes elements up to and including the closing `)` and
    /// returns the `ExprTupleLit`. A trailing comma is allowed (`(1, 2,)`) but
    /// a tuple needs **at least two** elements (D1: `(e,)` is an error, not a
    /// one-tuple — only an unparenthesized `(e)` is grouping); empty parens
    /// are unit, handled at the caller. Enforced here so `n ≥ 2` holds for
    /// every `ExprTupleLit` the parser ever builds.
    fn parse_tuple_suffix(&mut self, first: Expr, start: Span) -> Result<ExprTupleLit, ParseError> {
        let mut elems = vec![first];
        // At least one comma is current (the caller checked it).
        while self.matches(&TokenKind::Comma) {
            if self.check(&TokenKind::RParen) {
                // Trailing comma after the last element — legal. Break so
                // `expect(RParen)` consumes the `)`.
                break;
            }
            elems.push(self.parse_expr()?);
        }
        self.expect(&TokenKind::RParen, "`)` in tuple literal")?;
        // D1: a tuple has at least two elements. `(e,)` (a single element
        // plus a trailing comma) reaches here as a one-element literal —
        // reject it at the `)` rather than building a one-tuple the
        // resolver would have to police.
        if elems.len() < 2 {
            let found = TokenKind::RParen;
            return Err(ParseError {
                kind: ParseErrorKind::TupleNeedsAtLeastTwoElements { found },
                span: self.span(start.start, self.prev_span_end()),
            });
        }
        let end = self.prev_span_end();
        Ok(ExprTupleLit {
            elems,
            span: self.span(start.start, end),
        })
    }

    /// Parse a primary expression.
    fn parse_primary(&mut self) -> Result<Expr, ParseError> {
        let span = self.current().span;
        let kind = self.current_kind().clone();

        match &kind {
            TokenKind::IntLit(n) => {
                self.advance();
                Ok(Expr::Int(*n, span))
            }
            TokenKind::FloatLit(n) => {
                self.advance();
                Ok(Expr::Float(*n, span))
            }
            TokenKind::True => {
                self.advance();
                Ok(Expr::Bool(true, span))
            }
            TokenKind::False => {
                self.advance();
                Ok(Expr::Bool(false, span))
            }
            TokenKind::StringLit(s) => {
                let val = s.clone();
                self.advance();
                Ok(Expr::Str(val, span))
            }
            TokenKind::StringInterp(parts) => {
                let parts = parts.clone();
                self.advance();
                self.parse_interp(parts, span)
            }
            TokenKind::Ident(name) => {
                let name = name.clone();
                let name_span = span;
                self.advance();
                // Struct literal: `Name { field: expr, ... }` (0.0.3 V02).
                // Only where the grammar allows it — block heads disable the
                // form via `allow_struct_lit` (see `parse_cond`).
                if self.allow_struct_lit && self.check(&TokenKind::LBrace) {
                    return self.parse_struct_literal(name, Vec::new(), name_span);
                }
                Ok(Expr::Ident(name, span))
            }
            TokenKind::Map => {
                // `map { k -> v, ... }` literal (0.0.11 T02, D1). `map` is a
                // reserved keyword, so `map {` at expression position is
                // always a map literal — never a block expression (D1).
                self.advance();
                let lit = self.parse_map_literal(span)?;
                Ok(Expr::MapLit(lit))
            }
            TokenKind::Channel => {
                // channel<T>(capacity) constructor (0.0.4 T07).
                // `channel` is a reserved keyword, so this is unambiguous at
                // expression position. We parse the type argument and then the
                // capacity expression.
                self.advance();
                self.expect(&TokenKind::Lt, "`<` in channel constructor")?;
                let ty = self.parse_type()?;
                self.expect(&TokenKind::Gt, "`>` in channel constructor")?;
                self.expect(&TokenKind::LParen, "`(` after channel type")?;
                let capacity = self.parse_expr()?;
                self.expect(&TokenKind::RParen, "`)` after channel capacity")?;
                let end = self.prev_span_end();
                Ok(Expr::ChannelNew {
                    ty,
                    capacity: Box::new(capacity),
                    span: self.span(span.start, end),
                })
            }
            TokenKind::LParen => {
                // Parenthesized expression, or a tuple literal `(e1, e2, ...)`
                // (0.1.0 board A, A-T04). Disambiguation is positional and
                // unambiguous (D4): a `,` before the closing `)` (or a
                // trailing comma) makes it a tuple — grouping never contains
                // a comma. The element grammar is `[expr, "," , expr , {"," ,
                // expr} , [", "]]` — at least TWO elements (D1), with a
                // trailing comma allowed (`(1, 2,)`). A one-element `(e,)` is
                // rejected by `parse_tuple_suffix` (there is no one-tuple);
                // a bare `(e)` returns `e` (grouping). Empty `()` is not a
                // tuple and there is no `Expr::Unit` — it is rejected with
                // `TupleNeedsAtLeastTwoElements` (the `()` = `unit` alias is
                // a *type*-position spelling only, D3).
                self.advance();
                if self.check(&TokenKind::RParen) {
                    // `()`: no element at all — not a tuple (and not unit).
                    self.advance();
                    return Err(ParseError {
                        kind: ParseErrorKind::TupleNeedsAtLeastTwoElements {
                            found: TokenKind::RParen,
                        },
                        span: self.span(span.start, self.prev_span_end()),
                    });
                }
                let first = self.parse_expr()?;
                if self.check(&TokenKind::Comma) {
                    let elems = self.parse_tuple_suffix(first, span)?;
                    return Ok(Expr::TupleLit(elems));
                }
                self.expect(&TokenKind::RParen, "`)`")?;
                Ok(first)
            }
            TokenKind::LBracket => {
                // Array literal (0.0.3 V03): `[e1, e2, ...]` at the primary
                // position. The postfix-position `[` after a complete
                // expression is an index — the distinction is parse position
                // alone (PLAN §3.2.2). Trailing comma allowed.
                self.advance();
                let mut elems = Vec::new();
                if !self.check(&TokenKind::RBracket) {
                    loop {
                        elems.push(self.parse_expr()?);
                        if !self.matches(&TokenKind::Comma) {
                            break;
                        }
                        if self.check(&TokenKind::RBracket) {
                            break;
                        }
                    }
                }
                self.expect(&TokenKind::RBracket, "`]` after array elements")?;
                let end = self.prev_span_end();
                Ok(Expr::ArrayLit(crate::parser::ast::ExprArrayLit {
                    elems,
                    span: self.span(span.start, end),
                }))
            }
            TokenKind::LBrace => {
                // Block expression
                let block = self.parse_block()?;
                Ok(Expr::Block(block))
            }
            TokenKind::Pipe => self.parse_closure(span),
            _ => Err(ParseError {
                kind: ParseErrorKind::Expected {
                    expected: "expression".to_string(),
                    found: kind,
                },
                span,
            }),
        }
    }

    /// Parse a `StringInterp` parts run into an [`Expr::Interp`] (0.0.10 T05,
    /// D4). The lexer hands over the literal's parts — literal chunks and
    /// embedded `${...}` token runs with absolute spans; this reconstructs a
    /// sub-`Parser` over each run and parses a full expression per D4. The
    /// trailing `Eof` (from `tokenize`) ends the sub-stream, so trailing
    /// garbage rejects with an "expected end of `${...}`" (covering a format
    /// specifier: a stray `:` after a complete expression). A run producing
    /// no expression (`${}`) is an empty embedded expression.
    fn parse_interp(&mut self, parts: Vec<StringPart>, span: Span) -> Result<Expr, ParseError> {
        let mut out: Vec<InterpPart> = Vec::with_capacity(parts.len());
        for part in parts {
            match part {
                StringPart::Lit(s) => out.push(InterpPart::Lit(s)),
                StringPart::Expr { tokens, span } => {
                    // Append the terminating `Eof` `tokenize` guarantees: the
                    // sub-parser's `is_at_end` relies on it, and it is what
                    // makes trailing garbage (a format specifier) reject.
                    let mut stream = tokens;
                    stream.push(Token {
                        kind: TokenKind::Eof,
                        span,
                        inserted_by_asi: false,
                    });
                    let mut sub = Parser::new(stream);
                    let expr = sub.parse_expr()?;
                    if !sub.is_at_end() {
                        return Err(ParseError {
                            kind: ParseErrorKind::Expected {
                                expected: "end of `${...}` (embedded expressions take no \
                                           format specifier)"
                                    .to_string(),
                                found: sub.current().kind.clone(),
                            },
                            span,
                        });
                    }
                    out.push(InterpPart::Expr(expr, span));
                }
            }
        }
        Ok(Expr::Interp(ExprInterp { parts: out, span }))
    }

    /// Speculatively parse `[` type, { `,` type } `]` immediately followed by
    /// `{` (called after `[` was consumed): the type arguments of a
    /// parameterized struct literal `Pair[int, string] { … }`. Restores the
    /// cursor on a mismatch so `x[0]` and `f[int](…)` keep their readings.
    fn try_parse_struct_lit_type_args(&mut self) -> Option<Vec<Type>> {
        let save = self.pos;
        let mut args = Vec::new();
        loop {
            match self.parse_type() {
                Ok(ty) => args.push(ty),
                Err(_) => {
                    self.pos = save;
                    return None;
                }
            }
            if self.matches(&TokenKind::Comma) && !self.check(&TokenKind::RBracket) {
                continue;
            }
            break;
        }
        if !self.matches(&TokenKind::RBracket) || !self.check(&TokenKind::LBrace) {
            self.pos = save;
            return None;
        }
        Some(args)
    }

    /// Parse a struct literal after the name was consumed:
    /// `Name { field: expr, ... }` or `Name[Type, ...] { field: expr, ... }`
    /// — free field order, trailing comma allowed, no field-init shorthand
    /// (`ExpectedFieldColon`), duplicate fields rejected here (typeck checks
    /// the set against the declaration).
    fn parse_struct_literal(
        &mut self,
        name: String,
        type_args: Vec<Type>,
        name_span: Span,
    ) -> Result<Expr, ParseError> {
        self.expect(&TokenKind::LBrace, "`{` after struct name")?;

        let mut inits: Vec<(String, Expr)> = Vec::new();
        if !self.check(&TokenKind::RBrace) {
            loop {
                let field = self.parse_ident()?;
                if !self.matches(&TokenKind::Colon) {
                    return Err(ParseError {
                        kind: ParseErrorKind::ExpectedFieldColon { field },
                        span: self.current().span,
                    });
                }
                let value = self.parse_expr()?;
                if inits.iter().any(|(n, _)| *n == field) {
                    return Err(ParseError {
                        kind: ParseErrorKind::Expected {
                            expected: format!("a different field (duplicate field `{field}`)"),
                            found: self.current().kind.clone(),
                        },
                        span: self.current().span,
                    });
                }
                inits.push((field, value));
                if !self.matches(&TokenKind::Comma) {
                    break;
                }
                // Trailing comma allowed (`p = Point { x: 1, }`).
                if self.check(&TokenKind::RBrace) {
                    break;
                }
            }
        }

        self.expect(&TokenKind::RBrace, "`}` after struct literal fields")?;
        let end = self.prev_span_end();
        Ok(Expr::StructLit(crate::parser::ast::ExprStructLit {
            name,
            type_args,
            inits,
            span: self.span(name_span.start, end),
        }))
    }

    /// Parse the body of a map literal: `{` is already consumed by the
    /// `TokenKind::Map` arm. Grammar (0.0.11 T02, D1):
    /// `{` [ expr `->` expr (`,` expr `->` expr)* [`,`] ] `}`.
    ///
    /// Mirrors the array-literal list shape — trailing comma allowed, at
    /// least one pair for a non-empty literal. Empty braces stay legal here
    /// (`map { }`); the resulting empty map needs a type annotation, which
    /// is typeck's `CannotInferMapType` (T03).
    ///
    /// `->` is required between every key and its value: `map { k }` (no
    /// arrow) is a parse error, not an implicit key. No duplicate-key check
    /// here (a map key is an arbitrary expression; equality is typeck's).
    fn parse_map_literal(
        &mut self,
        map_span: Span,
    ) -> Result<crate::parser::ast::ExprMapLit, ParseError> {
        self.expect(&TokenKind::LBrace, "`{` after `map`")?;

        let mut pairs: Vec<(Expr, Expr)> = Vec::new();
        if !self.check(&TokenKind::RBrace) {
            loop {
                let key = self.parse_expr()?;
                if !self.matches(&TokenKind::Arrow) {
                    return Err(ParseError {
                        kind: ParseErrorKind::Expected {
                            expected: "`->` after map key".to_string(),
                            found: self.current().kind.clone(),
                        },
                        span: self.current().span,
                    });
                }
                let value = self.parse_expr()?;
                pairs.push((key, value));
                if !self.matches(&TokenKind::Comma) {
                    break;
                }
                // Trailing comma allowed (`map { 1 -> 2, }`).
                if self.check(&TokenKind::RBrace) {
                    break;
                }
            }
        }

        self.expect(&TokenKind::RBrace, "`}` or `,` after map pair")?;
        let end = self.prev_span_end();
        Ok(crate::parser::ast::ExprMapLit {
            pairs,
            span: self.span(map_span.start, end),
        })
    }

    /// Parse an if expression.
    fn parse_if(&mut self) -> Result<Expr, ParseError> {
        let start = self.current().span.start;

        self.expect(&TokenKind::If, "`if`")?;
        let condition = Box::new(self.parse_cond()?);
        let then_branch = self.parse_block()?;

        let mut elif_branches = Vec::new();
        let mut else_branch = None;

        loop {
            if self.matches(&TokenKind::Elif) {
                let elif_cond = Box::new(self.parse_cond()?);
                let elif_block = self.parse_block()?;
                elif_branches.push((elif_cond, elif_block));
            } else if self.matches(&TokenKind::Else) {
                let else_block = self.parse_block()?;
                else_branch = Some(else_block);
                break;
            } else {
                break;
            }
        }

        let end = self.prev_span_end();
        Ok(Expr::If(ExprIf {
            condition,
            then_branch,
            elif_branches,
            else_branch,
            span: self.span(start, end),
        }))
    }

    /// Parse a while expression.
    fn parse_while(&mut self) -> Result<Expr, ParseError> {
        let start = self.current().span.start;

        self.expect(&TokenKind::While, "`while`")?;
        let condition = Box::new(self.parse_cond()?);
        let body = self.parse_block()?;

        let end = self.prev_span_end();
        Ok(Expr::While(ExprWhile {
            condition,
            body,
            span: self.span(start, end),
        }))
    }

    /// Parse a `for` expression (0.0.3 V04): `for var in iterable { body }`.
    ///
    /// The body is a block; the loop variable is bound per iteration and
    /// scoped to the body. The iterable is parsed with struct literals
    /// disabled (like a `while` condition) so that `for x in names {` reads
    /// `{` as the body, never as a `names { … }` struct literal.
    fn parse_for(&mut self) -> Result<Expr, ParseError> {
        let start = self.current().span.start;

        self.expect(&TokenKind::For, "`for`")?;

        // 0.1.0 board A (A-T16, D17): the loop-variable slot is an
        // IRREFUTABLE PATTERN (`for (k, v) in entries { … }`), the same
        // `irrefutable_pattern` production the destructuring statement
        // accepts (SYNTAX.ebnf). The parser deliberately does not decide
        // which shapes are irrefutable (a payload-bearing enum pattern, a
        // literal, an or-pattern, a type guard are all refutable): that is a
        // type-level rule, so the full `parse_pattern` shape is parsed here
        // and typeck reports `NonExhaustiveDestructure` (SPEC §6).
        let binding = Box::new(self.parse_pattern()?);

        self.expect(&TokenKind::In, "`in` after the loop pattern")?;

        // Struct literals disabled here (see above) — parse_cond does exactly
        // that.
        let iterable = Box::new(self.parse_cond()?);
        let body = self.parse_block()?;

        let end = self.prev_span_end();
        Ok(Expr::For(ExprFor {
            binding,
            iterable,
            body,
            span: self.span(start, end),
        }))
    }

    /// Parse a choose expression.
    fn parse_choose(&mut self) -> Result<Expr, ParseError> {
        let start = self.current().span.start;

        self.expect(&TokenKind::Choose, "`choose`")?;
        let scrutinee = Box::new(self.parse_cond()?);

        self.expect(&TokenKind::LBrace, "`{` after choose expression")?;

        let mut arms = Vec::new();

        // Parse when clauses
        while self.matches(&TokenKind::When) {
            let pattern = self.parse_pattern()?;
            // A `;` between pattern and guard/body is an ASI-pass insertion
            // (`when Ok(v)` ⏎ `if guard {`, `If` ∈ start set): no source form
            // puts one here, so it is always an artifact — skip it (ASI.md §4).
            let _ = self.matches(&TokenKind::Semi);
            let guard = if self.matches(&TokenKind::If) {
                // A guard is a block head too: `when x if x > 0 {` — the `{`
                // after the guard is the arm body, never a struct literal.
                Some(Box::new(self.parse_cond()?))
            } else {
                None
            };
            let body = self.parse_block()?;
            arms.push(crate::parser::ast::ChooseArm {
                pattern,
                guard,
                body,
            });
        }

        // Parse optional otherwise clause
        if self.matches(&TokenKind::Otherwise) {
            let body = self.parse_block()?;
            arms.push(crate::parser::ast::ChooseArm {
                pattern: Pattern::Ident("_".to_string(), self.prev_span()), // wildcard pattern
                guard: None,
                body,
            });
        }

        self.expect(&TokenKind::RBrace, "`}` after choose arms")?;

        let end = self.prev_span_end();
        Ok(Expr::Choose(ExprChoose {
            scrutinee,
            arms,
            span: self.span(start, end),
        }))
    }

    /// Parse a select expression (0.1.0 board D, D-T04):
    /// `select { when ch { body } ... [otherwise { body }] }`.
    ///
    /// The arm condition is parsed with struct literals disabled
    /// (`parse_cond`), so `when c {` reads the `{` as the arm body, never as
    /// a `c { … }` literal — the same ident-`{` rule the other block heads
    /// use. At least one `when` arm is required (D36 §3): `select {}` and an
    /// otherwise-only select are `SelectNeedsArm`; a `when` after `otherwise`
    /// is a plain `Expected "`}` after select arms"` — the arm is not missing,
    /// it is misplaced.
    fn parse_select(&mut self) -> Result<Expr, ParseError> {
        let start = self.current().span.start;

        self.expect(&TokenKind::Select, "`select`")?;

        self.expect(&TokenKind::LBrace, "`{` after select expression")?;

        let mut arms = Vec::new();
        while self.matches(&TokenKind::When) {
            let channel = self.parse_cond()?;
            let body = self.parse_block()?;
            arms.push(SelectArm { channel, body });
        }

        let otherwise = if self.matches(&TokenKind::Otherwise) {
            Some(self.parse_block()?)
        } else {
            None
        };

        if arms.is_empty() {
            return Err(ParseError {
                kind: ParseErrorKind::SelectNeedsArm,
                span: self.span(start, self.prev_span_end()),
            });
        }

        // Arms must precede `otherwise` (the otherwise-block ends the
        // select's arm list): a later `when` is misplaced, not missing.
        self.expect(
            &TokenKind::RBrace,
            "`}` after select arms (`when` arms must precede `otherwise`)",
        )?;

        let end = self.prev_span_end();
        Ok(Expr::Select(ExprSelect {
            arms,
            otherwise,
            span: self.span(start, end),
        }))
    }

    /// Parse a pattern in a choose arm (0.0.7 T02): `or_pattern`.
    /// `pattern = or_pattern ; or_pattern = typed_pattern { "|" typed_pattern }`
    pub(crate) fn parse_pattern(&mut self) -> Result<Pattern, ParseError> {
        let start = self.pattern_start_span();
        let first = self.parse_typed_pattern()?;
        if !matches!(self.current_kind(), TokenKind::Pipe) {
            return Ok(first);
        }
        let mut alts = vec![first];
        while self.matches(&TokenKind::Pipe) {
            alts.push(self.parse_typed_pattern()?);
        }
        let end = self.prev_span_end();
        Ok(Pattern::Or(alts, self.span(start, end)))
    }

    pub(crate) fn pattern_start_span(&self) -> u32 {
        self.current().span.start
    }

    /// `typed_pattern = constructor_pattern [ ":" type ]` (`:` tighter than `|`).
    fn parse_typed_pattern(&mut self) -> Result<Pattern, ParseError> {
        let start = self.pattern_start_span();
        let pat = self.parse_constructor_pattern()?;
        if self.matches(&TokenKind::Colon) {
            let ty = self.parse_type()?;
            let end = self.prev_span_end();
            return Ok(Pattern::TypeGuard {
                pattern: Box::new(pat),
                ty,
                span: self.span(start, end),
            });
        }
        Ok(pat)
    }

    /// `constructor_pattern = literal | ident | ident "(" [pattern {"," pattern}] ")"`.
    fn parse_constructor_pattern(&mut self) -> Result<Pattern, ParseError> {
        // P5: Support negated numeric patterns (e.g., `when -1 { ... }`)
        let is_neg = self.matches(&TokenKind::Minus);
        let kind = self.current_kind().clone();
        let span = self.current().span;

        macro_rules! reject_neg {
            () => {{
                if is_neg {
                    return Err(ParseError {
                        kind: ParseErrorKind::Expected {
                            expected: "numeric literal after `-`".to_string(),
                            found: kind.clone(),
                        },
                        span,
                    });
                }
            }};
        }

        let pat = match &kind {
            TokenKind::IntLit(n) => {
                let val = if is_neg { -*n } else { *n };
                self.advance();
                Pattern::Literal(Expr::Int(val, span))
            }
            TokenKind::FloatLit(n) => {
                let val = if is_neg { -*n } else { *n };
                self.advance();
                Pattern::Literal(Expr::Float(val, span))
            }
            TokenKind::True => {
                reject_neg!();
                self.advance();
                Pattern::Literal(Expr::Bool(true, span))
            }
            TokenKind::False => {
                reject_neg!();
                self.advance();
                Pattern::Literal(Expr::Bool(false, span))
            }
            TokenKind::StringLit(s) => {
                reject_neg!();
                let val = s.clone();
                self.advance();
                Pattern::Literal(Expr::Str(val, span))
            }
            TokenKind::LParen => {
                // 0.1.0 board A (A-T04, D10/D34): a tuple PATTERN
                // `(p₁, …, pₙ)` — at least two element patterns (each a full
                // recursive `parse_pattern`), comma-separated, with a trailing
                // comma allowed exactly like the value-position tuple literal
                // (`(p₁, p₂,)`). The comma after the first element is the sole
                // tuple disambiguator, mirroring value position:
                //   - `(p)`      — no comma → grouping, collapses to `p`;
                //   - `(p,)`     — a comma but one element → no one-tuple, so
                //                  `TupleNeedsAtLeastTwoElements` (D1/D34);
                //   - `()`       — zero elements → the same error (D3 makes
                //                  `()` the `unit` alias in *type* position
                //                  only; there is no empty tuple pattern).
                // The `->`-disambiguation does not apply: a pattern is never
                // followed by `->` (the D2 function/tuple key is a type
                // position concern, not a pattern-position one).
                reject_neg!();
                self.advance();
                let mut elems = Vec::new();
                let mut saw_comma = false;
                if !self.check(&TokenKind::RParen) {
                    loop {
                        elems.push(self.parse_pattern()?);
                        if self.matches(&TokenKind::Comma) {
                            saw_comma = true;
                            if self.check(&TokenKind::RParen) {
                                break; // trailing comma after the last element
                            }
                        } else {
                            break;
                        }
                    }
                }
                self.expect(&TokenKind::RParen, "`)` in tuple pattern")?;
                let end = self.prev_span_end();
                if elems.len() == 1 && !saw_comma {
                    // `(p)` is grouping — collapse to the single sub-pattern.
                    // The `let...else` makes the single-element invariant
                    // structural (SPEC §11: no `expect` / `unwrap` in
                    // non-test code; the length guard above makes the
                    // pattern total).
                    let [only] = elems.as_slice() else {
                        unreachable!("guarded by len == 1");
                    };
                    only.clone()
                } else if elems.len() < 2 {
                    // `()` and `(p,)` are not tuple spellings (D1/D34).
                    return Err(ParseError {
                        kind: ParseErrorKind::TupleNeedsAtLeastTwoElements {
                            found: TokenKind::RParen,
                        },
                        span: self.span(span.start, self.prev_span_end()),
                    });
                } else {
                    Pattern::Tuple(elems, self.span(span.start, end))
                }
            }
            TokenKind::Ident(name) => {
                reject_neg!();
                // 0.0.10 T02 (D1): `Ok(p)` / `Err(p)` no longer have a parser
                // special case — they parse as ordinary constructor patterns
                // (`Pattern::Enum`, bare identifier + payload sub-patterns)
                // exactly like every user variant; the resolver classifies
                // the prelude constructor names back onto the ResultCtor-
                // tagged HIR nodes. Zero-payload bare → Ident.
                if matches!(self.peek_kind(1), Some(TokenKind::LParen)) {
                    let vname = name.clone();
                    self.advance(); // consume variant name
                    self.expect(&TokenKind::LParen, "`(` after variant name")?;
                    let mut payloads = Vec::new();
                    if !self.matches(&TokenKind::RParen) {
                        payloads.push(self.parse_pattern()?);
                        while self.matches(&TokenKind::Comma) {
                            if matches!(self.current_kind(), TokenKind::RParen) {
                                break; // trailing comma
                            }
                            payloads.push(self.parse_pattern()?);
                        }
                        self.expect(&TokenKind::RParen, "`)` after enum pattern")?;
                    }
                    let end = self.prev_span_end();
                    return Ok(Pattern::Enum {
                        name: vname,
                        payloads,
                        span: self.span(span.start, end),
                    });
                }
                let name = name.clone();
                self.advance();
                Pattern::Ident(name, self.prev_span())
            }
            _ => {
                return Err(ParseError {
                    kind: ParseErrorKind::Expected {
                        expected: "pattern".to_string(),
                        found: kind,
                    },
                    span,
                });
            }
        };

        Ok(pat)
    }

    /// Parse a closure expression: `|param, ...| body`. Each param is
    /// `name` or `name: type`; body is an expression or block. The caller
    /// has already checked for the opening `|`.
    fn parse_closure(&mut self, start: Span) -> Result<Expr, ParseError> {
        self.advance(); // consume opening `|`
        let mut params: Vec<(String, Option<Type>, Span)> = Vec::new();
        if !matches!(self.current_kind(), TokenKind::Pipe) {
            loop {
                // Record the name token's span before parsing the optional
                // annotation so `ClosureParamTypeUnknown` can point at the
                // offending parameter, not the whole closure (0.1.3 C-T03).
                let name_span = self.current().span;
                let name = self.parse_ident()?;
                let ty = if self.matches(&TokenKind::Colon) {
                    Some(self.parse_type()?)
                } else {
                    None
                };
                params.push((name, ty, name_span));
                if self.matches(&TokenKind::Comma) {
                    if matches!(self.current_kind(), TokenKind::Pipe) {
                        break;
                    }
                    continue;
                }
                break;
            }
        }
        self.expect(&TokenKind::Pipe, "`|` after closure parameters")?;
        let body = if matches!(self.current_kind(), TokenKind::LBrace) {
            let block = self.parse_block()?;
            Box::new(Expr::Block(block))
        } else {
            Box::new(self.parse_expr()?)
        };
        let end = self.prev_span_end();
        Ok(Expr::Closure(ExprClosure {
            params,
            body,
            span: self.span(start.start, end),
        }))
    }
}
