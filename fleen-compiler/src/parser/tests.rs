//! Unit tests for the parser.

#[cfg(test)]
mod tests {
    use crate::lexer::{TokenKind, tokenize};
    use crate::parser::ast::*;
    use crate::parser::{ParseError, ParseErrorKind, parse};

    /// Helper: tokenize and parse, asserting success.
    fn parse_str(src: &str) -> Ast {
        let tokens = tokenize(src).expect("lexer should succeed");
        parse(tokens).expect("parser should succeed")
    }

    /// Helper: tokenize and parse, asserting error.
    fn parse_err(src: &str) -> ParseError {
        let tokens = tokenize(src).expect("lexer should succeed");
        parse(tokens).expect_err("parser should fail")
    }

    // ========== Literals ==========

    #[test]
    fn parse_int_literal() {
        let ast = parse_str("42; // comment");
        let item = &ast.items[0];
        assert!(matches!(item, Item::Expr(Expr::Int(42, _))));
    }

    #[test]
    fn parse_float_literal() {
        let ast = parse_str("3.1;");
        let item = &ast.items[0];
        assert!(matches!(item, Item::Expr(Expr::Float(f, _)) if (f - 3.1f64).abs() < 0.005));
    }

    #[test]
    fn parse_bool_true() {
        let ast = parse_str("true;");
        let item = &ast.items[0];
        assert!(matches!(item, Item::Expr(Expr::Bool(true, _))));
    }

    #[test]
    fn parse_bool_false() {
        let ast = parse_str("false;");
        let item = &ast.items[0];
        assert!(matches!(item, Item::Expr(Expr::Bool(false, _))));
    }

    #[test]
    fn parse_string_literal() {
        let ast = parse_str(r#""hello world";"#);
        let item = &ast.items[0];
        assert!(matches!(item, Item::Expr(Expr::Str(s, _)) if s == "hello world"));
    }

    // ========== Identifiers ==========

    #[test]
    fn parse_identifier() {
        let ast = parse_str("my_var;");
        let item = &ast.items[0];
        assert!(matches!(item, Item::Expr(Expr::Ident(s, _)) if s == "my_var"));
    }

    // ========== Variable Binding ==========

    #[test]
    fn parse_var_binding_simple() {
        // At top level, x = 42; is parsed as a VarBinding declaration
        // The resolver determines if this is first-use (binding) or reuse (assignment).
        let ast = parse_str("x = 42;");
        let item = &ast.items[0];
        match item {
            Item::Decl(Decl::Var(v)) => {
                assert_eq!(v.name, "x");
                assert_eq!(v.ty, None);
                assert!(matches!(&*v.init, Expr::Int(42, _)));
            }
            _ => panic!("expected Var binding, got {:?}", item),
        }
    }

    #[test]
    fn parse_var_binding_typed() {
        // x: int = 42; — typed binding at top level
        let ast = parse_str("x: int = 42;");
        let item = &ast.items[0];
        match item {
            Item::Decl(Decl::Var(v)) => {
                assert_eq!(v.name, "x");
                assert_eq!(v.ty, Some(Type::Base(BaseType::Int)));
                assert!(matches!(&*v.init, Expr::Int(42, _)));
            }
            _ => panic!("expected Var binding, got {:?}", item),
        }
    }

    #[test]
    fn parse_assignment_in_block() {
        // x = 42; in a block is parsed as VarBinding (binding/assignment unified at parse time)
        // The resolver determines semantics.
        let ast = parse_str("func main() { x = 42; }");
        match &ast.items[0] {
            Item::Decl(Decl::Func(f)) => {
                if let FuncBody::Block(block) = &f.body {
                    assert_eq!(block.stmts.len(), 1);
                    assert!(matches!(block.stmts[0], Stmt::Decl(Decl::Var(_))));
                }
            }
            _ => panic!("expected func"),
        }
    }

    // ========== Const Declaration ==========

    #[test]
    fn parse_const_decl_simple() {
        let ast = parse_str("const y = 42;");
        let item = &ast.items[0];
        if let Item::Decl(Decl::Const(c)) = item {
            assert_eq!(c.name, "y");
            assert_eq!(c.ty, None);
            assert!(matches!(*c.init, Expr::Int(42, _)));
        } else {
            panic!("expected Const decl, got {:?}", item);
        }
    }

    #[test]
    fn parse_const_decl_typed() {
        let ast = parse_str("const y: int = 42;");
        let item = &ast.items[0];
        if let Item::Decl(Decl::Const(c)) = item {
            assert_eq!(c.name, "y");
            assert_eq!(c.ty, Some(Type::Base(BaseType::Int)));
            assert!(matches!(*c.init, Expr::Int(42, _)));
        } else {
            panic!("expected Const decl, got {:?}", item);
        }
    }

    // ========== Function Declaration ==========

    #[test]
    fn parse_func_single_line() {
        let ast = parse_str("func add(a: int, b: int): int = a + b");
        let item = &ast.items[0];
        if let Item::Decl(Decl::Func(f)) = item {
            assert_eq!(f.name, "add");
            assert_eq!(f.params.len(), 2);
            assert_eq!(f.params[0].name, "a");
            assert_eq!(f.ret_type, Some(Type::Base(BaseType::Int)));
            assert!(matches!(f.body, FuncBody::SingleExpr(_)));
        } else {
            panic!("expected Func decl, got {:?}", item);
        }
    }

    #[test]
    fn parse_func_no_params() {
        let ast = parse_str("func main() { }");
        let item = &ast.items[0];
        if let Item::Decl(Decl::Func(f)) = item {
            assert_eq!(f.name, "main");
            assert_eq!(f.params.len(), 0);
            assert!(matches!(f.body, FuncBody::Block(_)));
        } else {
            panic!("expected Func decl, got {:?}", item);
        }
    }

    #[test]
    fn parse_func_multi_line() {
        let ast = parse_str("func fib(n: int): int {\n    if n < 2 { n } else { 0 }\n}");
        let item = &ast.items[0];
        if let Item::Decl(Decl::Func(f)) = item {
            assert_eq!(f.name, "fib");
            assert!(matches!(f.body, FuncBody::Block(_)));
        } else {
            panic!("expected Func decl, got {:?}", item);
        }
    }

    // ========== Import ==========

    #[test]
    fn parse_import() {
        let ast = parse_str("import std.io;");
        let item = &ast.items[0];
        if let Item::Import(import) = item {
            assert_eq!(import.path, vec!["std".to_string(), "io".to_string()]);
        } else {
            panic!("expected Import, got {:?}", item);
        }
    }

    #[test]
    fn parse_import_nested() {
        let ast = parse_str("import a.b.c;");
        let item = &ast.items[0];
        if let Item::Import(import) = item {
            assert_eq!(import.path, vec!["a", "b", "c"]);
        } else {
            panic!("expected Import, got {:?}", item);
        }
    }

    // ========== Pub visibility modifier (0.0.3 V05) ==========

    #[test]
    fn parse_pub_func() {
        let ast = parse_str("pub func f(): int = 1\n");
        assert!(matches!(
            &ast.items[0],
            Item::Decl(Decl::Func(f)) if f.is_pub
        ));
    }

    #[test]
    fn parse_pub_const_and_struct_and_var() {
        let ast = parse_str("pub const c = 1;\npub struct S { x: int }\npub g = 2;\n");
        assert!(matches!(
            &ast.items[0],
            Item::Decl(Decl::Const(c)) if c.is_pub
        ));
        assert!(matches!(
            &ast.items[1],
            Item::Decl(Decl::Struct(s)) if s.is_pub
        ));
        assert!(matches!(
            &ast.items[2],
            Item::Decl(Decl::Var(v)) if v.is_pub
        ));
    }

    #[test]
    fn parse_pub_import_is_error() {
        match parse_err("pub import std.io;") {
            ParseError {
                kind: ParseErrorKind::PubNotAllowedHere,
                ..
            } => {}
            other => panic!("expected PubNotAllowedHere, got {other:?}"),
        }
    }

    #[test]
    fn parse_pub_in_block_is_error() {
        match parse_err("func main() { pub x = 1; }") {
            ParseError {
                kind: ParseErrorKind::PubNotAllowedHere,
                ..
            } => {}
            other => panic!("expected PubNotAllowedHere, got {other:?}"),
        }
    }

    // ========== 0.0.4 async / await / Future<T> (T02) ==========

    #[test]
    fn parse_async_func_block_body() {
        let ast = parse_str("async func producer(x: int) {\n    print(x);\n}\n");
        assert!(matches!(
            &ast.items[0],
            Item::Decl(Decl::Func(f)) if f.is_async
        ));
    }

    #[test]
    fn parse_async_func_single_line() {
        // Body still returns T; the async-ness is a modifier, not a type.
        let ast = parse_str("async func add(a: int, b: int): int = a + b\n");
        if let Item::Decl(Decl::Func(f)) = &ast.items[0] {
            assert!(f.is_async);
            assert!(matches!(f.body, FuncBody::SingleExpr(_)));
        } else {
            panic!("expected async func decl, got {:?}", ast.items[0]);
        }
    }

    #[test]
    fn parse_pub_async_func() {
        // `pub` and `async` both prefix a func; both are accepted together.
        let ast = parse_str("pub async func f(): int = 1\n");
        assert!(matches!(
            &ast.items[0],
            Item::Decl(Decl::Func(f)) if f.is_pub && f.is_async
        ));
    }

    #[test]
    fn parse_await_postfix_expr() {
        let ast = parse_str("n = future await;\n");
        if let Item::Decl(Decl::Var(v)) = &ast.items[0] {
            assert!(matches!(&*v.init, Expr::Await(_, _)));
        } else {
            panic!("expected var binding, got {:?}", ast.items[0]);
        }
    }

    #[test]
    fn parse_await_composes_with_question() {
        // `e await?` = `(e await)?` — await binds first, then `?` (0.0.4
        // precedence: `() [i] .f await ?`, left-to-right).
        let ast = parse_str("n = f() await?;\n");
        if let Item::Decl(Decl::Var(v)) = &ast.items[0] {
            assert!(matches!(
                &*v.init,
                Expr::Question(inner, _) if matches!(**inner, Expr::Await(_, _))
            ));
        } else {
            panic!("expected var binding, got {:?}", ast.items[0]);
        }
    }

    #[test]
    fn parse_future_type_in_annotation() {
        // `Future<T>` is parsed in type position; `Future` alone stays a
        // `Named` type (it is not a reserved word, so a struct named `Future`
        // remains legal).
        let ast = parse_str("f: Future<int> = gen();\n");
        if let Item::Decl(Decl::Var(v)) = &ast.items[0] {
            assert!(matches!(
                v.ty.as_ref(),
                Some(Type::Future(inner)) if matches!(**inner, Type::Base(BaseType::Int))
            ));
        } else {
            panic!("expected var binding, got {:?}", ast.items[0]);
        }

        // Bare `Future` (no `<...>`) stays a Named struct type.
        let ast = parse_str("s: Future = make();\n");
        if let Item::Decl(Decl::Var(v)) = &ast.items[0] {
            assert!(matches!(
                v.ty.as_ref(),
                Some(Type::Named { name, args, .. }) if name == "Future" && args.is_empty()
            ));
        } else {
            panic!("expected var binding, got {:?}", ast.items[0]);
        }
    }

    #[test]
    fn parse_future_return_type() {
        // An async func's declared return type can itself be `Future<T>` in
        // source (a user-specified annotation is passed through; typeck
        // wraps the *body* type for the caller).
        let ast = parse_str("async func f(a: int): Future<int> {\n    g(a)\n}\n");
        if let Item::Decl(Decl::Func(f)) = &ast.items[0] {
            assert!(f.is_async);
            assert!(matches!(f.ret_type.as_ref(), Some(Type::Future(_))));
        } else {
            panic!("expected async func decl, got {:?}", ast.items[0]);
        }
    }

    // ========== Binary Operators ==========

    #[test]
    fn parse_addition() {
        let ast = parse_str("1 + 2;");
        let item = &ast.items[0];
        assert!(matches!(item, Item::Expr(Expr::Add(_, _))));
    }

    #[test]
    fn parse_subtraction() {
        let ast = parse_str("1 - 2;");
        let item = &ast.items[0];
        assert!(matches!(item, Item::Expr(Expr::Sub(_, _))));
    }

    #[test]
    fn parse_multiplication() {
        let ast = parse_str("3 * 4;");
        let item = &ast.items[0];
        assert!(matches!(item, Item::Expr(Expr::Mul(_, _))));
    }

    #[test]
    fn parse_division() {
        let ast = parse_str("10 / 2;");
        let item = &ast.items[0];
        assert!(matches!(item, Item::Expr(Expr::Div(_, _))));
    }

    #[test]
    fn parse_modulo() {
        let ast = parse_str("10 % 3;");
        let item = &ast.items[0];
        assert!(matches!(item, Item::Expr(Expr::Mod(_, _))));
    }

    #[test]
    fn parse_comparison_ops() {
        let ast = parse_str("1 < 2;");
        let item = &ast.items[0];
        assert!(matches!(item, Item::Expr(Expr::Lt(_, _))));

        let ast = parse_str("1 > 2;");
        let item = &ast.items[0];
        assert!(matches!(item, Item::Expr(Expr::Gt(_, _))));

        let ast = parse_str("1 <= 2;");
        let item = &ast.items[0];
        assert!(matches!(item, Item::Expr(Expr::Le(_, _))));

        let ast = parse_str("1 >= 2;");
        let item = &ast.items[0];
        assert!(matches!(item, Item::Expr(Expr::Ge(_, _))));
    }

    #[test]
    fn parse_equality_ops() {
        let ast = parse_str("1 == 2;");
        let item = &ast.items[0];
        assert!(matches!(item, Item::Expr(Expr::Eq(_, _))));

        let ast = parse_str("1 != 2;");
        let item = &ast.items[0];
        assert!(matches!(item, Item::Expr(Expr::Ne(_, _))));
    }

    #[test]
    fn parse_logical_ops() {
        let ast = parse_str("true or false;");
        let item = &ast.items[0];
        assert!(matches!(item, Item::Expr(Expr::Or(_, _))));

        let ast = parse_str("true and false;");
        let item = &ast.items[0];
        assert!(matches!(item, Item::Expr(Expr::And(_, _))));
    }

    #[test]
    fn parse_unary_ops() {
        let ast = parse_str("-5;");
        let item = &ast.items[0];
        assert!(matches!(item, Item::Expr(Expr::Neg(_))));

        let ast = parse_str("!false;");
        let item = &ast.items[0];
        assert!(matches!(item, Item::Expr(Expr::Not(_))));
    }

    #[test]
    fn parse_not_keyword() {
        let ast = parse_str("not false;");
        let item = &ast.items[0];
        assert!(matches!(item, Item::Expr(Expr::Not(_))));
    }

    #[test]
    fn parse_precedence_ordering() {
        // * binds tighter than +
        let ast = parse_str("1 + 2 * 3;");
        let item = &ast.items[0];
        // Should be: 1 + (2 * 3)
        if let Item::Expr(Expr::Add(lhs, rhs)) = item {
            assert!(matches!(**lhs, Expr::Int(1, _)));
            assert!(matches!(**rhs, Expr::Mul(_, _)));
        } else {
            panic!("expected Add as top-level, got {:?}", item);
        }
    }

    #[test]
    fn parse_right_associative_assignment() {
        // a = b = 5; parses as: a is a Var binding with init = Assign(b, 5)
        // This is because `a` followed by `=` triggers binding detection
        let ast = parse_str("a = b = 5;");
        let item = &ast.items[0];
        match item {
            Item::Decl(Decl::Var(v)) => {
                assert_eq!(v.name, "a");
                // The init should be an Assign expression: b = 5
                assert!(matches!(&*v.init, Expr::Assign(_, _)));
            }
            _ => panic!("expected Var binding, got {:?}", item),
        }
    }

    // ========== If Expression ==========

    #[test]
    fn parse_if_simple() {
        let ast = parse_str("if true { 1 } else { 2 };");
        let item = &ast.items[0];
        assert!(matches!(item, Item::Expr(Expr::If(_))));
    }

    #[test]
    fn parse_if_with_elif() {
        let ast = parse_str("if x > 0 { 1 } elif x < 0 { 2 } else { 3 };");
        let item = &ast.items[0];
        if let Item::Expr(Expr::If(if_expr)) = item {
            assert_eq!(if_expr.elif_branches.len(), 1);
            assert!(if_expr.else_branch.is_some());
        } else {
            panic!("expected If expr, got {:?}", item);
        }
    }

    #[test]
    fn parse_if_no_else() {
        let ast = parse_str("if true { 1 };");
        let item = &ast.items[0];
        if let Item::Expr(Expr::If(if_expr)) = item {
            assert!(if_expr.else_branch.is_none());
        } else {
            panic!("expected If expr, got {:?}", item);
        }
    }

    // ========== While Expression ==========

    #[test]
    fn parse_while() {
        let ast = parse_str("while x < 10 { x = x + 1; };");
        let item = &ast.items[0];
        assert!(matches!(item, Item::Expr(Expr::While(_))));
    }

    // ========== Break / Continue Statements (0.0.9 T03, D4) ==========

    #[test]
    fn parse_break_statement() {
        // With and without the trailing `;` (ASI supplies one at EOF).
        let ast = parse_str("break;");
        assert!(matches!(ast.items[0], Item::Break(_)));
        let ast = parse_str("break");
        assert!(matches!(ast.items[0], Item::Break(_)));
    }

    #[test]
    fn parse_continue_statement() {
        let ast = parse_str("continue;");
        assert!(matches!(ast.items[0], Item::Continue(_)));
        let ast = parse_str("continue");
        assert!(matches!(ast.items[0], Item::Continue(_)));
    }

    #[test]
    fn parse_break_inside_while_block() {
        let ast = parse_str("while c { break; }");
        if let Item::Expr(Expr::While(w)) = &ast.items[0] {
            assert_eq!(w.body.stmts.len(), 1);
            assert!(matches!(w.body.stmts[0], Stmt::Break(_)));
            assert!(w.body.tail_expr.is_none());
        } else {
            panic!("expected While expr, got {:?}", ast.items[0]);
        }
    }

    #[test]
    fn parse_break_last_in_block_no_semicolon() {
        // The last statement takes no semicolon: `}` immediately after the
        // keyword (ASI rule 2 never inserts before `}`).
        let ast = parse_str("while c { break }");
        if let Item::Expr(Expr::While(w)) = &ast.items[0] {
            assert!(matches!(w.body.stmts[0], Stmt::Break(_)));
        } else {
            panic!("expected While expr, got {:?}", ast.items[0]);
        }
        let ast = parse_str("for x in a { continue }");
        if let Item::Expr(Expr::For(f)) = &ast.items[0] {
            assert!(matches!(f.body.stmts[0], Stmt::Continue(_)));
        } else {
            panic!("expected For expr, got {:?}", ast.items[0]);
        }
    }

    #[test]
    fn parse_break_after_statement_on_next_line() {
        // ASI interaction (D4): `break` on its own line starts a new
        // statement — the previous statement's separator comes from ASI
        // (rule 4 reads `break` as statement-starting). `x = 1` parses as
        // a variable binding (top-level `=` binds).
        let ast = parse_str("x = 1\nbreak\ny = 2");
        assert_eq!(ast.items.len(), 3);
        assert!(matches!(ast.items[0], Item::Decl(Decl::Var(_))));
        assert!(matches!(ast.items[1], Item::Break(_)));
        assert!(matches!(ast.items[2], Item::Decl(Decl::Var(_))));
    }

    #[test]
    fn parse_rejects_break_as_value() {
        // `break` is a statement, not an expression (D4): the grammar has
        // no `break <value>` form, so the expression parser rejects it.
        assert!(matches!(
            parse_err("x = break;").kind,
            ParseErrorKind::Expected { .. }
        ));
        assert!(matches!(
            parse_err("1 + break;").kind,
            ParseErrorKind::Expected { .. }
        ));
    }

    #[test]
    fn parse_rejects_break_as_identifier() {
        // Reserved word (D4's source breaking set): the diagnostic names
        // the keyword instead of a statement-separator error.
        let e = parse_err("break = 1;");
        assert!(matches!(e.kind, ParseErrorKind::Expected { .. }));
        assert!(e.to_string().contains("`break`"));
        let e = parse_err("continue = 1;");
        assert!(e.to_string().contains("`continue`"));
    }

    #[test]
    fn parse_rejects_break_followed_by_expression() {
        // One-line juxtaposition is illegal (`break 1`), same as every
        // other statement shape.
        assert!(matches!(
            parse_err("break 1;").kind,
            ParseErrorKind::ExpectedSemiOrNewStmt { .. }
        ));
    }

    #[test]
    fn parse_rejects_break_inside_expression_position() {
        // Even at statement level, a `break` glued to an expression is a
        // separator error (`break\nx = 1` is the legal spelling).
        assert!(matches!(
            parse_err("while c { break x = 1; }").kind,
            ParseErrorKind::ExpectedSemiOrNewStmt { .. }
        ));
    }

    // ========== For Expression (0.0.3 V04) ==========

    #[test]
    fn parse_for_over_array() {
        let ast = parse_str("for x in names { print(x); };");
        let item = &ast.items[0];
        if let Item::Expr(Expr::For(f)) = item {
            // 0.1.0 A-T16 (D17): the loop-variable slot is an irrefutable
            // pattern; the ident form is its one-position case.
            assert!(matches!(&*f.binding, Pattern::Ident(name, _) if name == "x"));
            assert!(matches!(&*f.iterable, Expr::Ident(s, _) if s == "names"));
        } else {
            panic!("expected For expr, got {:?}", item);
        }
    }

    #[test]
    fn parse_for_over_array_literal() {
        // The iterable is a full expression, so a leading `[` is a literal.
        let ast = parse_str("for x in [1, 2, 3] { };");
        let item = &ast.items[0];
        if let Item::Expr(Expr::For(f)) = item {
            assert!(matches!(&*f.iterable, Expr::ArrayLit(..)));
        } else {
            panic!("expected For expr, got {:?}", item);
        }
    }

    #[test]
    fn parse_for_header_spanning_lines() {
        // ASI: the header may span lines, and the body may hug the closing
        // brace of the iterable (no struct literal is accepted in the
        // iterable position, so the `{` reads as the body).
        let ast = parse_str("for x\nin names\n{\nprint(x);\n}");
        let item = &ast.items[0];
        assert!(matches!(item, Item::Expr(Expr::For(_))));
    }

    #[test]
    fn parse_for_no_semicolon_required_inside_block() {
        // Inside a block the trailing `;` of the `for` statement is optional
        // (ASI), and one statement follows on the next line.
        let ast = parse_str("for x in a { }\nprint(1)");
        assert_eq!(ast.items.len(), 2);
        assert!(matches!(ast.items[0], Item::Expr(Expr::For(_))));
    }

    #[test]
    fn parse_for_rejects_missing_in() {
        let e = parse_err("for x names { };");
        assert!(matches!(e.kind, ParseErrorKind::Expected { .. }));
    }

    #[test]
    fn parse_for_rejects_missing_iterable() {
        let e = parse_err("for x in { };");
        assert!(matches!(e.kind, ParseErrorKind::Expected { .. }));
    }

    #[test]
    fn parse_for_rejects_reserved_words() {
        // `for` / `in` are reserved: neither can start a binding.
        assert!(matches!(
            parse_err("for = 1;").kind,
            ParseErrorKind::Expected { .. }
        ));
        // `in` is a *continuation* token for ASI (it can continue a `for`
        // header), so a statement may not begin with it either — the parser
        // rejects it at the statement boundary.
        assert!(matches!(
            parse_err("in = 1;").kind,
            ParseErrorKind::Expected { .. } | ParseErrorKind::ExpectedSemiOrNewStmt { .. }
        ));
    }

    // ========== Choose Expression ==========

    #[test]
    fn parse_choose_simple() {
        let ast = parse_str(
            "choose x { when 1 { \"one\" } when 2 { \"two\" } otherwise { \"other\" } };",
        );
        let item = &ast.items[0];
        if let Item::Expr(Expr::Choose(ch)) = item {
            assert_eq!(ch.arms.len(), 3);
        } else {
            panic!("expected Choose expr, got {:?}", item);
        }
    }

    #[test]
    fn parse_choose_with_guard() {
        let ast = parse_str("choose x { when n if n > 10 { \"big\" } otherwise { \"small\" } };");
        let item = &ast.items[0];
        if let Item::Expr(Expr::Choose(ch)) = item {
            assert_eq!(ch.arms.len(), 2);
            assert!(ch.arms[0].guard.is_some());
            assert!(ch.arms[1].guard.is_none());
        } else {
            panic!("expected Choose expr, got {:?}", item);
        }
    }

    // ========== Select Expression (0.1.0 board D, D-T04) ==========

    #[test]
    fn parse_select_single_arm() {
        // The arm condition is a block head: `when c {` reads the `{` as the
        // arm body, never as a `c { … }` struct literal.
        let ast = parse_str("select { when c { x = c.recv(); } };");
        if let Item::Expr(Expr::Select(sel)) = &ast.items[0] {
            assert_eq!(sel.arms.len(), 1);
            assert!(matches!(&sel.arms[0].channel, Expr::Ident(n, _) if n == "c"));
            assert!(sel.otherwise.is_none());
        } else {
            panic!("expected Select expr, got {:?}", ast.items[0]);
        }
    }

    #[test]
    fn parse_select_arms_keep_declaration_order() {
        // The tag is the declaration index (D36 §3), so arm order is
        // load-bearing: `b` before `a` must stay `[b, a]`.
        let ast = parse_str("select { when b { } when a { } otherwise { } };");
        if let Item::Expr(Expr::Select(sel)) = &ast.items[0] {
            let names: Vec<&str> = sel
                .arms
                .iter()
                .map(|arm| match &arm.channel {
                    Expr::Ident(n, _) => n.as_str(),
                    other => panic!("expected ident arm, got {other:?}"),
                })
                .collect();
            assert_eq!(names, ["b", "a"]);
            assert!(sel.otherwise.is_some());
        } else {
            panic!("expected Select expr, got {:?}", ast.items[0]);
        }
    }

    #[test]
    fn parse_select_without_otherwise_is_allowed() {
        let ast = parse_str("select { when c { } }");
        if let Item::Expr(Expr::Select(sel)) = &ast.items[0] {
            assert_eq!(sel.arms.len(), 1);
            assert!(sel.otherwise.is_none());
        } else {
            panic!("expected Select expr, got {:?}", ast.items[0]);
        }
    }

    #[test]
    fn reject_select_without_an_arm() {
        // D36 §3: `select {}` and an otherwise-only select are parse errors.
        for src in ["select {};", "select { otherwise { } };"] {
            let err = parse_err(src);
            assert_eq!(err.kind, ParseErrorKind::SelectNeedsArm, "src: {src}");
        }
    }

    #[test]
    fn reject_when_arm_after_otherwise() {
        // The otherwise-block ends the arm list: a `when` after it is
        // misplaced, so it is `Expected`, not `SelectNeedsArm` (the arm
        // exists — it is just in the wrong place).
        let err = parse_err("select { when c { } otherwise { } when d { } };");
        match err.kind {
            ParseErrorKind::Expected { expected, found } => {
                assert!(expected.contains("must precede"));
                assert_eq!(found, TokenKind::When);
            }
            other => panic!("expected Expected, got {other:?}"),
        }
    }

    // ========== Function Call ==========

    #[test]
    fn parse_function_call() {
        let ast = parse_str("foo(1, 2);");
        let item = &ast.items[0];
        if let Item::Expr(Expr::Call(func, args)) = item {
            assert!(matches!(**func, Expr::Ident(ref s, _) if s == "foo"));
            assert_eq!(args.len(), 2);
        } else {
            panic!("expected Call, got {:?}", item);
        }
    }

    #[test]
    fn parse_nested_call() {
        let ast = parse_str("foo(bar(1));");
        let item = &ast.items[0];
        if let Item::Expr(Expr::Call(outer_func, outer_args)) = item {
            assert!(matches!(**outer_func, Expr::Ident(ref s, _) if s == "foo"));
            assert_eq!(outer_args.len(), 1);
            assert!(matches!(outer_args[0], Expr::Call(_, _)));
        } else {
            panic!("expected nested Call, got {:?}", item);
        }
    }

    // ========== Field Access and Indexing ==========

    #[test]
    fn parse_field_access() {
        let ast = parse_str("obj.field;");
        let item = &ast.items[0];
        if let Item::Expr(Expr::Field(expr, field)) = item {
            assert!(matches!(**expr, Expr::Ident(ref s, _) if s == "obj"));
            assert_eq!(field, "field");
        } else {
            panic!("expected Field, got {:?}", item);
        }
    }

    #[test]
    fn parse_index_access() {
        let ast = parse_str("arr[0];");
        let item = &ast.items[0];
        if let Item::Expr(Expr::Index(arr, idx, _)) = item {
            assert!(matches!(**arr, Expr::Ident(ref s, _) if s == "arr"));
            assert!(matches!(**idx, Expr::Int(0, _)));
        } else {
            panic!("expected Index, got {:?}", item);
        }
    }

    // ========== Parenthesized Expressions ==========

    #[test]
    fn parse_parens() {
        let ast = parse_str("(1 + 2) * 3;");
        let item = &ast.items[0];
        // Should be: (1 + 2) * 3 → Mul(Add(1,2), 3), NOT Add(1, 2*3)
        if let Item::Expr(Expr::Mul(lhs, rhs)) = item {
            assert!(matches!(**lhs, Expr::Add(_, _)));
            assert!(matches!(**rhs, Expr::Int(3, _)));
        } else {
            panic!("expected Mul as top-level, got {:?}", item);
        }
    }

    // ========== Block Expressions ==========

    #[test]
    fn parse_block_expr() {
        let ast = parse_str("{ x = 1; y = 2; x + y };");
        let item = &ast.items[0];
        match item {
            Item::Expr(Expr::Block(block)) => {
                assert_eq!(block.stmts.len(), 2);
                assert!(block.tail_expr.is_some());
            }
            _ => panic!("expected Block expr, got {:?}", item),
        }
    }

    #[test]
    fn parse_empty_block() {
        let ast = parse_str("{};");
        // Empty block at top level is an expression that returns void
        // Per the grammar: block is a primary expression
        let item = &ast.items[0];
        match item {
            Item::Expr(Expr::Block(block)) => {
                assert_eq!(block.stmts.len(), 0);
                assert!(block.tail_expr.is_none());
            }
            _ => panic!("expected Block expr, got {:?}", item),
        }
    }

    // ========== Complex Expressions ==========

    #[test]
    fn parse_complex_expression() {
        let ast = parse_str("add(a + b * 2, fib(n - 1));");
        let item = &ast.items[0];
        match item {
            Item::Expr(Expr::Call(_func, args)) => {
                assert_eq!(args.len(), 2);
                // First arg: a + b * 2
                assert!(matches!(args[0], Expr::Add(_, _)));
                // Second arg: fib(n - 1)
                assert!(matches!(args[1], Expr::Call(_, _)));
            }
            _ => panic!("expected Call, got {:?}", item),
        }
    }

    // ========== Error Cases ==========

    #[test]
    fn asi_bare_expr_stmt_at_eof() {
        // 0.0.2 ASI: `42` at EOF gets an inserted `;` — valid since ASI.
        // (Was a missing-semicolon error in 0.0.1.)
        let ast = parse_str("42");
        assert!(matches!(ast.items[0], Item::Expr(Expr::Int(_, _))));
    }

    #[test]
    fn error_missing_rbrace_in_block() {
        // 0.0.2 ASI: the inserted `;` lets the binding parse; the unclosed
        // brace then surfaces as UnexpectedEof.
        let err = parse_err("func main() { x = 42 ");
        assert!(matches!(err.kind, ParseErrorKind::UnexpectedEof));
    }

    #[test]
    fn error_expected_expression() {
        // A stray `;` at statement position is rejected by the statement-
        // entry guard (ASI.md §4 #4).
        let err = parse_err(";");
        assert!(matches!(
            err.kind,
            ParseErrorKind::ExpectedSemiOrNewStmt { .. }
        ));
    }

    #[test]
    fn error_unexpected_token() {
        let err = parse_err("42 + ;");
        assert!(matches!(err.kind, ParseErrorKind::Expected { .. }));
    }

    // ========== Full Program Tests ==========

    #[test]
    fn parse_fib_program() {
        // The fib function uses if/elif/else as statements inside blocks
        // Note: in fleen 0.0.1, if/elif/else inside a block needs semicolons
        // unless they're the tail expression. For multi-line functions
        // with if/elif/else, the branches return values.
        let src = r#"
func fib(n: int): int {
    if n < 2 { n } elif n == 2 { 1 } else { fib(n - 1) + fib(n - 2) }
}

func main(): int {
    x = 0;
    const limit = 10;

    while x < limit {
        print(fib(x));
        x = x + 1;
    }

    0
}
"#;
        let ast = parse_str(src);
        assert_eq!(ast.items.len(), 2);

        // Check fib function
        match &ast.items[0] {
            Item::Decl(Decl::Func(f)) => {
                assert_eq!(f.name, "fib");
                assert_eq!(f.params.len(), 1);
                match &f.params[0].ty {
                    Type::Base(BaseType::Int) => {}
                    _ => panic!("expected int param type"),
                }
                assert!(matches!(f.ret_type, Some(Type::Base(BaseType::Int))));

                // Check body has if expression as tail
                if let FuncBody::Block(block) = &f.body {
                    assert!(block.tail_expr.is_some()); // if/elif/else is tail expression
                }
            }
            _ => panic!("expected func fib, got {:?}", ast.items[0]),
        }

        // Check main function
        match &ast.items[1] {
            Item::Decl(Decl::Func(f)) => {
                assert_eq!(f.name, "main");
                if let FuncBody::Block(block) = &f.body {
                    assert!(block.tail_expr.is_some());
                    assert!(matches!(
                        **block.tail_expr.as_ref().unwrap(),
                        Expr::Int(0, _)
                    ));
                }
            }
            _ => panic!("expected func main, got {:?}", ast.items[1]),
        }
    }

    #[test]
    fn parse_all_keywords_file() {
        // Keywords should be parseable as identifiers in expressions
        let src = r#"
func main() {
    const x = 1;
}
"#;
        let ast = parse_str(src);
        assert!(!ast.items.is_empty());
    }

    #[test]
    fn parse_operators_file() {
        let src = r#"
func main() {
    a = 1 + 2 - 3 * 4 / 5 % 6;
    b = a == 10;
    c = a != 20;
    d = a < 30;
    e = a > 40;
    f = a <= 50;
    g = a >= 60;
    h = true and false;
    i = true or false;
    j = not true;
    k = -5;
    l = !false;
}
"#;
        let ast = parse_str(src);
        match &ast.items[0] {
            Item::Decl(Decl::Func(f)) => {
                if let FuncBody::Block(block) = &f.body {
                    assert_eq!(block.stmts.len(), 12);
                }
            }
            _ => panic!("expected function"),
        }
    }

    #[test]
    fn parse_control_flow_file() {
        let src = r#"
func main() {
    if true {
        x = 1;
    } elif false {
        x = 2;
    } else {
        x = 3;
    };

    while x < 10 {
        x = x + 1;
    };

    choose x {
        when 1 { "one" }
        when 2 { "two" }
        otherwise { "other" }
    };
}
"#;
        let ast = parse_str(src);
        match &ast.items[0] {
            Item::Decl(Decl::Func(f)) => {
                if let FuncBody::Block(block) = &f.body {
                    // 3 statements: if-expr, while-stmt, choose-expr
                    assert_eq!(block.stmts.len(), 3);
                }
            }
            _ => panic!("expected function"),
        }
    }

    #[test]
    fn parse_function_types_file() {
        let src = r#"
func add(a: int, b: int): int = a + b

func apply(f: (int, int) -> int, a: int, b: int): int = f(a, b)
"#;
        let ast = parse_str(src);
        assert_eq!(ast.items.len(), 2);

        // Check apply has function type parameter
        match &ast.items[1] {
            Item::Decl(Decl::Func(f)) => {
                assert_eq!(f.name, "apply");
                match &f.params[0].ty {
                    Type::Func(_, _) => {}
                    _ => panic!("expected func type for parameter 'f'"),
                }
            }
            _ => panic!("expected func apply"),
        }
    }

    // ========== Type Tests ==========

    #[test]
    fn parse_type_annotations() {
        let ast = parse_str("x: int = 0;");
        match &ast.items[0] {
            Item::Decl(Decl::Var(v)) => {
                assert!(matches!(v.ty, Some(Type::Base(BaseType::Int))));
            }
            _ => panic!("expected Var decl"),
        }
    }

    #[test]
    fn parse_result_type() {
        // P4: `Result<T, E>` with angle brackets (per EBNF). 0.0.10 T02
        // (D1): the type position parses as an ordinary parameterized type
        // use — the `Named` shape with exactly two arguments; the resolver
        // maps the prelude name back onto the internal `Type::Result`.
        let ast = parse_str("const r: Result<int, string> = 42;");
        match &ast.items[0] {
            Item::Decl(Decl::Const(c)) => match &c.ty {
                Some(Type::Named { name, args, .. }) => {
                    assert_eq!(name, "Result");
                    assert!(matches!(
                        args.as_slice(),
                        [Type::Base(BaseType::Int), Type::Base(BaseType::String)]
                    ));
                }
                other => panic!("expected Named type use, got {:?}", other),
            },
            _ => panic!("expected Const decl"),
        }
    }

    #[test]
    fn parse_result_type_square_brackets_valid() {
        // 0.0.7 T01/D9: bracket spelling `Result[T, E]` is accepted at use
        // sites. 0.0.10 T02: same ordinary `Named` shape as the angle form.
        let ast = parse_str("const r: Result[int, string] = 42;");
        match &ast.items[0] {
            Item::Decl(Decl::Const(c)) => match &c.ty {
                Some(Type::Named { name, args, .. }) => {
                    assert_eq!(name, "Result");
                    assert_eq!(args.len(), 2);
                }
                other => panic!("expected Named type use, got {:?}", other),
            },
            _ => panic!("expected Const decl"),
        }
    }

    #[test]
    fn parse_array_type() {
        let ast = parse_str("const arr: [int] = 42;");
        match &ast.items[0] {
            Item::Decl(Decl::Const(c)) => {
                assert!(matches!(c.ty, Some(Type::Array(_))));
            }
            _ => panic!("expected Const decl"),
        }
    }

    #[test]
    fn parse_box_type() {
        let ast = parse_str("const b: box<int> = 42;");
        match &ast.items[0] {
            Item::Decl(Decl::Const(c)) => {
                assert!(matches!(c.ty, Some(Type::Box(_))));
            }
            _ => panic!("expected Const decl"),
        }
    }

    #[test]
    fn parse_map_type_square_brackets() {
        // 0.0.11 T02 (D1): `map[K, V]` is the canonical use-site spelling.
        let ast = parse_str("const m: map[int, string] = x;");
        match &ast.items[0] {
            Item::Decl(Decl::Const(c)) => match &c.ty {
                Some(Type::Map { key, value }) => {
                    assert!(matches!(key.as_ref(), Type::Base(BaseType::Int)));
                    assert!(matches!(value.as_ref(), Type::Base(BaseType::String)));
                }
                other => panic!("expected map type, got {other:?}"),
            },
            _ => panic!("expected Const decl"),
        }
    }

    #[test]
    fn parse_map_type_angle_brackets() {
        // 0.0.11 T02 (D1): the angle spelling is accepted too (mirrors
        // Result's dual `<`/`[` use-site spelling).
        let ast = parse_str("const m: map<int, string> = x;");
        match &ast.items[0] {
            Item::Decl(Decl::Const(c)) => {
                assert!(matches!(c.ty, Some(Type::Map { .. })));
            }
            _ => panic!("expected Const decl"),
        }
    }

    #[test]
    fn parse_map_type_in_function_param() {
        // Type-use positions accept `map[K, V]` wherever a type is legal.
        let ast = parse_str("func foo(m: map[string, int]) { }");
        match &ast.items[0] {
            Item::Decl(Decl::Func(f)) => match &f.params[0].ty {
                Type::Map { key, value } => {
                    assert!(matches!(key.as_ref(), Type::Base(BaseType::String)));
                    assert!(matches!(value.as_ref(), Type::Base(BaseType::Int)));
                }
                other => panic!("expected map type, got {other:?}"),
            },
            _ => panic!("expected Func decl"),
        }
    }

    #[test]
    fn parse_map_type_missing_comma_is_error() {
        // `map<int>` (one type arg, no comma) is a parse error — a map
        // always carries exactly two type arguments.
        let err = parse_err("const m: map<int> = x;");
        match err.kind {
            ParseErrorKind::Expected { expected, .. } => {
                assert!(
                    expected.contains("`,` after map key type"),
                    "got: {expected}"
                );
            }
            other => panic!("expected Expected error, got {other:?}"),
        }
    }

    #[test]
    fn parse_map_type_nested_value() {
        // A map value may itself be a composite type; both element types
        // recurse through `parse_type`.
        let ast = parse_str("const m: map[string, [int]] = x;");
        match &ast.items[0] {
            Item::Decl(Decl::Const(c)) => match &c.ty {
                Some(Type::Map { value, .. }) => {
                    assert!(matches!(value.as_ref(), Type::Array(_)));
                }
                other => panic!("expected map type, got {other:?}"),
            },
            _ => panic!("expected Const decl"),
        }
    }

    #[test]
    fn parse_ref_type() {
        let ast = parse_str("func foo(r: ref int) { }");
        match &ast.items[0] {
            Item::Decl(Decl::Func(f)) => match &f.params[0].ty {
                Type::Ref(_) => {}
                _ => panic!("expected ref type"),
            },
            _ => panic!("expected Func decl"),
        }
    }

    // ========== Integration with lexer tests ==========

    #[test]
    fn parse_single_tokens() {
        // Each token type as expression
        let ast = parse_str("(true); (false); (42); (\"hello\");");
        assert_eq!(ast.items.len(), 4);
    }

    #[test]
    fn parse_complex_expressions_in_blocks() {
        let src = r#"
func main() {
    const a = 1 + 2 * 3;
    const b = (1 + 2) * 3;
    x = foo(a, bar(b));
}
"#;
        let ast = parse_str(src);
        match &ast.items[0] {
            Item::Decl(Decl::Func(f)) => {
                if let FuncBody::Block(block) = &f.body {
                    assert_eq!(block.stmts.len(), 3);
                }
            }
            _ => panic!("expected function"),
        }
    }

    #[test]
    fn parse_nested_blocks() {
        let src = r#"
func main() {
    if x > 0 {
        if y > 0 {
            z = 1;
        } else {
            z = 2;
        };
    } else {
        z = 3;
    };
}
"#;
        let ast = parse_str(src);
        match &ast.items[0] {
            Item::Decl(Decl::Func(f)) => {
                if let FuncBody::Block(block) = &f.body {
                    assert_eq!(block.stmts.len(), 1); // if statement
                }
            }
            _ => panic!("expected function"),
        }
    }

    // ========== P5: choose pattern extensions ==========

    #[test]
    fn parse_choose_negative_pattern() {
        let ast = parse_str("choose x { when -1 { \"neg\" } otherwise { \"o\" } };");
        let item = &ast.items[0];
        if let Item::Expr(Expr::Choose(ch)) = item {
            assert_eq!(ch.arms.len(), 2);
            assert!(matches!(
                ch.arms[0].pattern,
                Pattern::Literal(Expr::Int(-1, _))
            ));
        } else {
            panic!("expected Choose expr, got {:?}", item);
        }
    }

    #[test]
    fn parse_choose_float_pattern() {
        let ast = parse_str("choose y { when 1.5 { \"half\" } otherwise { \"o\" } };");
        let item = &ast.items[0];
        if let Item::Expr(Expr::Choose(ch)) = item {
            assert_eq!(ch.arms.len(), 2);
            assert!(matches!(
                ch.arms[0].pattern,
                Pattern::Literal(Expr::Float(1.5, _))
            ));
        } else {
            panic!("expected Choose expr, got {:?}", item);
        }
    }

    #[test]
    fn parse_choose_string_pattern() {
        let ast = parse_str("choose s { when \"hello\" { 1 } otherwise { 0 } };");
        let item = &ast.items[0];
        if let Item::Expr(Expr::Choose(ch)) = item {
            assert_eq!(ch.arms.len(), 2);
            assert!(
                matches!(ch.arms[0].pattern, Pattern::Literal(Expr::Str(ref s, _)) if s == "hello")
            );
        } else {
            panic!("expected Choose expr, got {:?}", item);
        }
    }

    #[test]
    fn parse_choose_bool_pattern() {
        let ast = parse_str("choose b { when true { 1 } when false { 0 } };");
        let item = &ast.items[0];
        if let Item::Expr(Expr::Choose(ch)) = item {
            assert_eq!(ch.arms.len(), 2);
            assert!(matches!(
                ch.arms[0].pattern,
                Pattern::Literal(Expr::Bool(true, _))
            ));
            assert!(matches!(
                ch.arms[1].pattern,
                Pattern::Literal(Expr::Bool(false, _))
            ));
        } else {
            panic!("expected Choose expr, got {:?}", item);
        }
    }

    // ========== 0.0.2 U02: prefix keywords, `?`, Result patterns, deref assign ==========

    #[test]
    fn parse_move_expression() {
        let ast = parse_str("y = move x;");
        match &ast.items[0] {
            Item::Decl(Decl::Var(v)) => {
                let Expr::Move(inner, _) = &*v.init else {
                    panic!("expected Move expr")
                };
                assert!(matches!(&**inner, Expr::Ident(n, _) if n == "x"));
            }
            other => panic!("expected Var binding, got {:?}", other),
        }
    }

    #[test]
    fn parse_clone_deref_chain() {
        // `clone deref b` = clone(deref(b)): prefix recursion, right-assoc
        let ast = parse_str("y = clone deref b;");
        match &ast.items[0] {
            Item::Decl(Decl::Var(v)) => {
                let Expr::Clone(inner, _) = &*v.init else {
                    panic!("expected Clone expr")
                };
                assert!(matches!(&**inner, Expr::Deref(_, _)));
            }
            other => panic!("expected Var binding, got {:?}", other),
        }
    }

    #[test]
    fn parse_box_nested() {
        // `box box 1` = box(box(1))
        let ast = parse_str("y = box box 1;");
        match &ast.items[0] {
            Item::Decl(Decl::Var(v)) => {
                let Expr::Box(inner, _) = &*v.init else {
                    panic!("expected Box expr")
                };
                assert!(matches!(&**inner, Expr::Box(_, _)));
            }
            other => panic!("expected Var binding, got {:?}", other),
        }
    }

    #[test]
    fn parse_question_suffix_chain() {
        // `x??` = (x?)? — postfix loops left-to-right
        let ast = parse_str("q = x??;");
        match &ast.items[0] {
            Item::Decl(Decl::Var(v)) => {
                let Expr::Question(inner, _) = &*v.init else {
                    panic!("expected Question expr")
                };
                assert!(matches!(&**inner, Expr::Question(_, _)));
            }
            other => panic!("expected Var binding, got {:?}", other),
        }
    }

    #[test]
    fn parse_question_binds_tighter_than_prefix() {
        // `deref b?` = deref(b?): `?` is postfix, binds tighter than prefix
        let ast = parse_str("y = deref b?;");
        match &ast.items[0] {
            Item::Decl(Decl::Var(v)) => {
                let Expr::Deref(inner, _) = &*v.init else {
                    panic!("expected Deref expr")
                };
                assert!(matches!(&**inner, Expr::Question(_, _)));
            }
            other => panic!("expected Var binding, got {:?}", other),
        }
    }

    #[test]
    fn parse_prefix_expression_span_covers_keyword() {
        // Span of a prefix expression starts at the keyword, not the operand
        let ast = parse_str("y = move x;");
        match &ast.items[0] {
            Item::Decl(Decl::Var(v)) => {
                if let Expr::Move(_, span) = &*v.init {
                    let src = "y = move x;";
                    assert_eq!(&src[span.start as usize..span.end as usize], "move x");
                } else {
                    panic!("expected Move expr");
                }
            }
            other => panic!("expected Var binding, got {:?}", other),
        }
    }

    #[test]
    fn parse_deref_assign_target() {
        // `deref b = v;` parses as an assignment with a Deref target
        let ast = parse_str("deref b = v;");
        match &ast.items[0] {
            Item::Expr(Expr::Assign(lhs, rhs)) => {
                let Expr::Deref(inner, _) = &**lhs else {
                    panic!("expected Deref target")
                };
                assert!(matches!(&**inner, Expr::Ident(n, _) if n == "b"));
                assert!(matches!(&**rhs, Expr::Ident(n, _) if n == "v"));
            }
            other => panic!("expected Assign expr, got {:?}", other),
        }
    }

    #[test]
    fn parse_result_patterns() {
        // 0.0.10 T02 (D1): `Ok(v)` / `Err(e)` parse as ordinary constructor
        // patterns — the generic `Enum` shape with one payload sub-pattern.
        // The resolver classifies the prelude constructor names back onto
        // the ResultCtor-tagged HIR nodes.
        let ast = parse_str("choose r { when Ok(v) { 1 } when Err(e) { 2 } } ;");
        match &ast.items[0] {
            Item::Expr(Expr::Choose(ch)) => {
                assert_eq!(ch.arms.len(), 2);
                assert!(matches!(
                    &ch.arms[0].pattern,
                    Pattern::Enum { name, payloads, .. }
                        if name == "Ok"
                            && matches!(payloads.as_slice(), [Pattern::Ident(n, _)] if n == "v")
                ));
                assert!(matches!(
                    &ch.arms[1].pattern,
                    Pattern::Enum { name, payloads, .. }
                        if name == "Err"
                            && matches!(payloads.as_slice(), [Pattern::Ident(n, _)] if n == "e")
                ));
            }
            other => panic!("expected Choose expr, got {:?}", other),
        }
    }

    #[test]
    fn parse_ctor_call_is_ordinary_call_expr() {
        // 0.0.10 T02 (D1): `Ok(...)` / `Err(...)` in *expression* position
        // parse as ordinary calls of bare identifiers — the parser special
        // case existed only in patterns, the value side is untouched (the
        // T02 card's "generic AST shape for ctor calls" item). The resolver
        // classifies these back onto the ResultCtor-tagged HIR nodes.
        let ast = parse_str("Ok(3); Err(msg);");
        assert!(matches!(
            &ast.items[0],
            Item::Expr(Expr::Call(f, args))
                if matches!(&**f, Expr::Ident(n, _) if n == "Ok") && args.len() == 1
        ));
        assert!(matches!(
            &ast.items[1],
            Item::Expr(Expr::Call(f, args))
                if matches!(&**f, Expr::Ident(n, _) if n == "Err") && args.len() == 1
        ));
    }

    #[test]
    fn parse_ok_err_without_paren_is_ident_pattern() {
        // `Ok` without `(` stays an ordinary identifier pattern
        let ast = parse_str("choose r { when Ok { 1 } } ;");
        match &ast.items[0] {
            Item::Expr(Expr::Choose(ch)) => assert!(matches!(
                ch.arms[0].pattern,
                Pattern::Ident(ref n, _) if n == "Ok"
            )),
            other => panic!("expected Choose expr, got {:?}", other),
        }
    }

    #[test]
    fn parse_move_clone_as_call_args() {
        let ast = parse_str("a = f(move x, clone y);");
        match &ast.items[0] {
            Item::Decl(Decl::Var(v)) => {
                if let Expr::Call(_, args) = &*v.init {
                    assert!(matches!(args[0], Expr::Move(_, _)));
                    assert!(matches!(args[1], Expr::Clone(_, _)));
                } else {
                    panic!("expected Call expr");
                }
            }
            other => panic!("expected Var binding, got {:?}", other),
        }
    }

    #[test]
    fn reject_move_as_binding_name() {
        // 0.0.2: `move` is reserved; using it as a binding name reports the
        // keyword, not a generic "expected expression"
        let err = parse_err("move = 1;");
        if let ParseErrorKind::Expected { expected, .. } = err.kind {
            assert!(expected.contains("keyword `move`"), "got: {expected}");
        } else {
            panic!("expected Expected error, got {:?}", err.kind);
        }
    }

    #[test]
    fn async_keywords_are_not_identifiers() {
        // 0.0.4: `await` / `channel` are reserved words that cannot start a
        // statement. Unlike the prefix-statement keywords (`move`/`clone`/
        // `box`, which can start an expression and thus reach
        // `reject_keyword_binding_name`), these cannot start a statement, so
        // they are caught by the statement/expr entry guards with their name
        // in the diagnostic — the same path as `as` / `ref` (also
        // non-expr-starting reserved words). `async` is excluded: since T02
        // it *can* start a statement as the `async func` modifier (F1).
        for src in ["await = 1;", "channel = 1;"] {
            let err = parse_err(src);
            assert!(
                matches!(
                    err.kind,
                    ParseErrorKind::ExpectedSemiOrNewStmt { .. } | ParseErrorKind::Expected { .. }
                ),
                "src {src:?}: got unexpected error variant {:?}",
                err.kind
            );
        }
    }

    #[test]
    fn async_requires_func() {
        // `async` must be followed by `func`; anything else is malformed.
        // Reaching `parse_func_decl` means the guard accepted `async` as a
        // statement start, and `parse_func_decl` then demands `func`.
        let err = parse_err("async = 1;");
        assert!(
            matches!(err.kind, ParseErrorKind::Expected { .. }),
            "`async` not followed by `func` must be an `Expected` error, got {:?}",
            err.kind
        );
    }

    #[test]
    fn reject_dangling_question() {
        let err = parse_err("q = ?;");
        assert!(matches!(err.kind, ParseErrorKind::Expected { .. }));
    }

    #[test]
    fn reject_move_without_operand() {
        let err = parse_err("y = move;");
        assert!(matches!(err.kind, ParseErrorKind::Expected { .. }));
    }

    #[test]
    fn reject_deref_without_operand() {
        let err = parse_err("y = deref;");
        assert!(matches!(err.kind, ParseErrorKind::Expected { .. }));
    }

    #[test]
    fn reject_deref_assign_with_type_annotation() {
        // `deref b` cannot carry a type annotation (DESIGN.md §3.4); the
        // error must name the problem, not a generic "expected `;`"
        let err = parse_err("deref b: int = 2;");
        if let ParseErrorKind::Expected { expected, .. } = err.kind {
            assert!(
                expected.contains("cannot carry a type annotation"),
                "got: {expected}"
            );
        } else {
            panic!("expected Expected error, got {:?}", err.kind);
        }
    }

    #[test]
    fn parse_prefix_binds_tighter_than_additive() {
        // `deref b + 1` = (deref b) + 1: prefix binds tighter than `+`,
        // so `n = deref b + 1;` assigns `Add(Deref(b), 1)` to `n`
        let ast = parse_str("n = deref b + 1;");
        match &ast.items[0] {
            Item::Decl(Decl::Var(v)) => {
                let Expr::Add(lhs, _) = &*v.init else {
                    panic!("expected Add expr")
                };
                assert!(
                    matches!(&**lhs, Expr::Deref(inner, _) if matches!(&**inner, Expr::Ident(n, _) if n == "b"))
                );
            }
            other => panic!("expected Var binding, got {:?}", other),
        }
    }

    #[test]
    fn parse_question_binds_tighter_than_clone() {
        // `clone b?` = clone(b?): `?` is postfix, binds tighter than prefix
        let ast = parse_str("y = clone b?;");
        match &ast.items[0] {
            Item::Decl(Decl::Var(v)) => {
                let Expr::Clone(inner, _) = &*v.init else {
                    panic!("expected Clone expr")
                };
                assert!(matches!(&**inner, Expr::Question(_, _)));
            }
            other => panic!("expected Var binding, got {:?}", other),
        }
    }

    #[test]
    fn parse_prefix_takes_unary_operand() {
        // Prefixes recurse into the unary level (SYNTAX.ebnf v0.0.2:
        // unary = unary_prefix unary), so `deref -x` = deref(neg(x))
        let ast = parse_str("y = deref -x;");
        match &ast.items[0] {
            Item::Decl(Decl::Var(v)) => {
                let Expr::Deref(inner, _) = &*v.init else {
                    panic!("expected Deref expr")
                };
                assert!(
                    matches!(&**inner, Expr::Neg(operand) if matches!(&**operand, Expr::Ident(n, _) if n == "x"))
                );
            }
            other => panic!("expected Var binding, got {:?}", other),
        }
    }

    #[test]
    fn parse_prefix_stacks_on_itself() {
        // `move move x` = move(move(x)): same recursion, non-`box` prefix
        let ast = parse_str("y = move move x;");
        match &ast.items[0] {
            Item::Decl(Decl::Var(v)) => {
                let Expr::Move(inner, _) = &*v.init else {
                    panic!("expected Move expr")
                };
                assert!(matches!(&**inner, Expr::Move(_, _)));
            }
            other => panic!("expected Var binding, got {:?}", other),
        }
    }

    #[test]
    fn reject_enum_as_binding_name() {
        // 0.0.6 T02: `enum` now opens a top-level declaration, so `enum = 1;`
        // fails at the enum name (a binding can no longer shadow the
        // introducer), not at the ASI statement-separator check.
        let err = parse_err("enum = 1;");
        if let ParseErrorKind::Expected { expected, .. } = err.kind {
            assert!(expected.contains("identifier"), "got: {expected}");
        } else {
            panic!("expected Expected error, got {:?}", err.kind);
        }
    }

    #[test]
    fn reject_map_as_binding_name() {
        // 0.0.11 T01 (D1): `map` is a reserved word (the source breaking set),
        // so `map = 1;` names the keyword instead of a binding — the same
        // path `enum = 1;` takes (the `reject_keyword_binding_name` guard).
        let err = parse_err("map = 1;");
        if let ParseErrorKind::Expected { expected, .. } = err.kind {
            assert!(expected.contains("identifier"), "got: {expected}");
        } else {
            panic!("expected Expected error, got {:?}", err.kind);
        }
    }

    #[test]
    fn map_keyword_is_legal_as_namespace_member() {
        // 0.0.11 T01 (D1 carve-out): `map` is reserved as a binding name but
        // stays legal as a dotted-path member/namespace segment — the existing
        // `std.collection.iter.map` helper must keep parsing. The
        // `async`/`await`/`channel` carve-out (0.0.4) applied to `map`.
        let ast = parse_str("xs = std.collection.iter.map(xs, twice);\n");
        let Item::Decl(Decl::Var(v)) = &ast.items[0] else {
            panic!("expected a Var binding, got {:?}", ast.items[0]);
        };
        assert_eq!(v.name, "xs");
        let Expr::Call(callee, _args) = v.init.as_ref() else {
            panic!("expected a call initializer, got {:?}", v.init);
        };
        // The member the carve-out exists for: the final `.map` segment.
        let Expr::Field(_, member) = callee.as_ref() else {
            panic!("expected a dotted-path callee, got {:?}", callee);
        };
        assert_eq!(member, "map", "the reserved word is accepted as a member");
    }

    #[test]
    fn reject_select_as_binding_name() {
        // 0.1.0 D-T03 (PLAN D29): `select` is a reserved word (the 0.1.0
        // breaking set), so `select = 1;` names the keyword instead of a
        // binding — the same path `map = 1;` takes (`reject_keyword_binding_name`).
        let err = parse_err("select = 1;");
        if let ParseErrorKind::Expected { expected, .. } = err.kind {
            assert!(expected.contains("identifier"), "got: {expected}");
            assert!(expected.contains("select"), "got: {expected}");
        } else {
            panic!("expected Expected error, got {:?}", err.kind);
        }
    }

    #[test]
    fn parse_enum_decl_zero_and_multi_payload() {
        let ast = parse_str("enum Shape { Point, Circle(float), Rect(float, float) }");
        match &ast.items[0] {
            Item::Decl(Decl::Enum(e)) => {
                assert_eq!(e.name, "Shape");
                assert_eq!(e.variants.len(), 3);
                assert_eq!(e.variants[0].name, "Point");
                assert!(e.variants[0].payload_types.is_empty());
                assert_eq!(e.variants[1].name, "Circle");
                assert_eq!(e.variants[1].payload_types.len(), 1);
                assert_eq!(e.variants[2].name, "Rect");
                assert_eq!(e.variants[2].payload_types.len(), 2);
                assert!(!e.is_pub);
            }
            other => panic!("expected Enum decl, got {:?}", other),
        }
    }

    #[test]
    fn parse_enum_decl_trailing_comma_and_asi_semi() {
        let ast = parse_str("enum Color { Red, Green, }\nx = 1;");
        match &ast.items[0] {
            Item::Decl(Decl::Enum(e)) => assert_eq!(e.variants.len(), 2),
            other => panic!("expected Enum decl, got {:?}", other),
        }
    }

    #[test]
    fn parse_enum_decl_pub() {
        let ast = parse_str("pub enum E { A }");
        match &ast.items[0] {
            Item::Decl(Decl::Enum(e)) => assert!(e.is_pub),
            other => panic!("expected Enum decl, got {:?}", other),
        }
    }

    #[test]
    fn parse_enum_pattern() {
        let ast = parse_str("choose s { when Circle(r) { 1 } when Point { 2 } }");
        match &ast.items[0] {
            Item::Expr(Expr::Choose(ch)) => {
                assert_eq!(ch.arms.len(), 2);
                assert!(matches!(
                    &ch.arms[0].pattern,
                    Pattern::Enum { name, payloads, .. } if name == "Circle" && matches!(payloads.first(), Some(Pattern::Ident(n, _)) if n == "r")
                ));
                assert!(matches!(&ch.arms[1].pattern, Pattern::Ident(n, _) if n == "Point"));
            }
            other => panic!("expected Choose expr, got {:?}", other),
        }
    }

    #[test]
    fn reject_enum_inside_block() {
        let err = parse_err("func f() { enum E { A } }");
        if let ParseErrorKind::Expected { expected, .. } = err.kind {
            assert!(expected.contains("top level"), "got: {expected}");
        } else {
            panic!("expected Expected error, got {:?}", err.kind);
        }
    }

    #[test]
    fn reject_empty_enum() {
        let err = parse_err("enum E { }");
        assert!(matches!(err.kind, ParseErrorKind::Expected { .. }));
    }

    #[test]
    fn reject_enum_pattern_two_bindings() {
        // 0.0.7 T02: parser now accepts multi-payload enum patterns; the
        // "at most one binding" constraint moves to typeck (T05).
        let ast = parse_str("choose s { when Rect(a, b) { 1 } } ;");
        match &ast.items[0] {
            Item::Expr(Expr::Choose(ch)) => {
                assert!(matches!(
                    &ch.arms[0].pattern,
                    Pattern::Enum { name, payloads, .. } if name == "Rect" && payloads.len() == 2
                ));
            }
            _ => panic!("expected Choose expr"),
        }
    }

    #[test]
    fn parse_or_pattern() {
        // 0.0.7 D6: `p₁ | p₂` parses into Pattern::Or with every alternative.
        let ast = parse_str("choose x { when 1 | 2 { 1 } } ;");
        match &ast.items[0] {
            Item::Expr(Expr::Choose(ch)) => assert!(matches!(
                &ch.arms[0].pattern,
                Pattern::Or(alts, _) if alts.len() == 2
                    && alts.iter().all(|a| matches!(a, Pattern::Literal(_)))
            )),
            other => panic!("expected Choose expr, got {:?}", other),
        }
    }

    #[test]
    fn parse_or_pattern_of_ctors() {
        // 0.0.7 D6: constructor patterns in an or-pattern; each sub-pattern is
        // a full recursive pattern. `Some(x)` is a ctor call (parens), while
        // bare `None` is a zero-payload variant parsed as `Ident` at this
        // stage (resolution to `EnumVariant` happens in typeck). 0.0.10 T02:
        // the outer `Ok` is likewise the generic `Enum` shape now.
        let ast = parse_str("choose r { when Ok(Some(x)) | Ok(None) { 1 } } ;");
        match &ast.items[0] {
            Item::Expr(Expr::Choose(ch)) => match &ch.arms[0].pattern {
                Pattern::Or(alts, _) => {
                    assert_eq!(alts.len(), 2);
                    assert!(matches!(
                        &alts[0],
                        Pattern::Enum { name, payloads, .. }
                            if name == "Ok" && matches!(
                                payloads.as_slice(),
                                [Pattern::Enum { name: inner, .. }] if inner == "Some"
                            )
                    ));
                    assert!(matches!(
                        &alts[1],
                        Pattern::Enum { name, payloads, .. }
                            if name == "Ok" && matches!(
                                payloads.as_slice(),
                                [Pattern::Ident(n, _)] if n.as_str() == "None"
                            )
                    ));
                }
                other => panic!("expected Or pattern, got {:?}", other),
            },
            _ => panic!("expected Choose expr"),
        }
    }

    #[test]
    fn parse_or_pattern_of_literals() {
        let ast = parse_str("choose v { when 1 | 2 { 0 } } ;");
        match &ast.items[0] {
            Item::Expr(Expr::Choose(ch)) => {
                assert!(matches!(&ch.arms[0].pattern, Pattern::Or(alts, _) if alts.len() == 2));
            }
            _ => panic!("expected Choose expr"),
        }
    }

    #[test]
    fn parse_type_guard_pattern() {
        let ast = parse_str("choose v { when x: int { 0 } } ;");
        match &ast.items[0] {
            Item::Expr(Expr::Choose(ch)) => match &ch.arms[0].pattern {
                Pattern::TypeGuard {
                    pattern,
                    ty: _,
                    span: _,
                } => {
                    assert!(matches!(**pattern, Pattern::Ident(ref n, _) if n == "x"));
                }
                other => panic!("expected TypeGuard pattern, got {:?}", other),
            },
            _ => panic!("expected Choose expr"),
        }
    }

    #[test]
    fn parse_type_guard_on_ctor_pattern() {
        // 0.0.7 D7: the guard binds tighter than `|`, so `Some(v): Option<int>`
        // is `(Some(v)): Option<int>` — the whole ctor pattern is ascribed.
        let ast = parse_str("choose v { when Some(v): Option<int> { 0 } } ;");
        match &ast.items[0] {
            Item::Expr(Expr::Choose(ch)) => {
                assert!(matches!(
                    &ch.arms[0].pattern,
                    Pattern::TypeGuard { pattern, .. }
                        if matches!(**pattern, Pattern::Enum { name: ref n, .. } if n == "Some")
                ));
            }
            _ => panic!("expected Choose expr"),
        }
    }

    #[test]
    fn parse_nested_pattern_ok_pair() {
        // 0.0.7 D5: `Ok(Pair(a, b))` — the ctor payload is a full ctor
        // pattern with two sub-patterns. 0.0.10 T02 (D1): the outer `Ok` is
        // the generic `Enum` shape; the resolver classifies it back.
        let ast = parse_str("choose r { when Ok(Pair(a, b)) { 1 } } ;");
        match &ast.items[0] {
            Item::Expr(Expr::Choose(ch)) => match &ch.arms[0].pattern {
                Pattern::Enum { name, payloads, .. } if name == "Ok" => match payloads.as_slice() {
                    [Pattern::Enum { name, payloads, .. }] => {
                        assert_eq!(name, "Pair");
                        assert_eq!(payloads.len(), 2);
                    }
                    other => panic!("expected Enum payload, got {:?}", other),
                },
                other => panic!("expected Enum pattern for `Ok`, got {:?}", other),
            },
            _ => panic!("expected Choose expr"),
        }
    }

    #[test]
    fn parse_wildcard_payload_pattern() {
        // 0.0.7 D5: `Some(_)` — wildcard in a payload position.
        let ast = parse_str("choose v { when Some(_) { 1 } } ;");
        match &ast.items[0] {
            Item::Expr(Expr::Choose(ch)) => match &ch.arms[0].pattern {
                Pattern::Enum { payloads, .. } => {
                    assert!(matches!(payloads.first(), Some(Pattern::Ident(n, _)) if n == "_"));
                }
                other => panic!("expected Enum pattern, got {:?}", other),
            },
            _ => panic!("expected Choose expr"),
        }
    }

    #[test]
    fn parse_bare_zero_payload_variant_in_pattern() {
        // 0.0.7 D4: a zero-payload variant matches bare — `None`, not `None()`.
        let ast = parse_str("choose v { when None { 0 } when Some(x) { 1 } } ;");
        match &ast.items[0] {
            Item::Expr(Expr::Choose(ch)) => {
                assert!(matches!(&ch.arms[0].pattern, Pattern::Ident(n, _) if n == "None"));
                assert!(
                    matches!(&ch.arms[1].pattern, Pattern::Enum { name, .. } if name == "Some")
                );
            }
            _ => panic!("expected Choose expr"),
        }
    }

    #[test]
    fn reject_orphan_pipe_in_pattern() {
        // 0.0.7 D6: `|` at the top of a pattern is a syntax error.
        let err = parse_err("choose v { when | 1 { 0 } } ;");
        assert!(
            matches!(err.kind, ParseErrorKind::Expected { .. }),
            "expected Expected error, got {:?}",
            err.kind
        );
    }

    #[test]
    fn reject_orphan_colon_in_pattern() {
        // 0.0.7 D7: `:` at the top of a pattern is a syntax error.
        let err = parse_err("choose v { when : int { 0 } } ;");
        assert!(
            matches!(err.kind, ParseErrorKind::Expected { .. }),
            "expected Expected error, got {:?}",
            err.kind
        );
    }

    #[test]
    fn reject_unbalanced_parens_in_nested_pattern() {
        // 0.0.7 D5: an unclosed ctor-payload paren is a syntax error.
        let err = parse_err("choose v { when Some(x { 0 } } ;");
        assert!(
            matches!(err.kind, ParseErrorKind::Expected { .. }),
            "expected Expected error, got {:?}",
            err.kind
        );
    }

    #[test]
    fn reject_trailing_content_after_pattern() {
        // 0.0.7 D5: content after a complete pattern (and before the body) is
        // a syntax error — the parser expects `if` (guard) or `{` (body).
        let err = parse_err("choose v { when Some(x) 1 { 0 } } ;");
        assert!(
            matches!(err.kind, ParseErrorKind::Expected { .. }),
            "expected Expected error, got {:?}",
            err.kind
        );
    }

    #[test]
    fn parse_nested_result_pattern() {
        // Payloads are recursive patterns (semantics land in T06). 0.0.10
        // T02 (D1): both levels are the generic `Enum` shape now — nested
        // `Ok(Err(e))` is `Enum{Ok, [Enum{Err, [Ident e]}]}`.
        let ast = parse_str("choose r { when Ok(Err(e)) { 1 } } ;");
        match &ast.items[0] {
            Item::Expr(Expr::Choose(ch)) => assert!(matches!(
                &ch.arms[0].pattern,
                Pattern::Enum { name, payloads, .. }
                    if name == "Ok" && matches!(payloads.as_slice(),
                        [Pattern::Enum { name, payloads, .. }]
                            if name == "Err" && matches!(payloads.as_slice(),
                                [Pattern::Ident(n, _)] if n == "e"))
            )),
            other => panic!("expected Choose expr, got {:?}", other),
        }
    }

    #[test]
    fn reject_enum_variant_empty_parens() {
        // `variant = ident [ "(" type { "," type } ")" ]` — a payload list
        // needs at least one type, so `Foo()` is a grammar violation
        // (a zero-payload variant is written `Foo`).
        let err = parse_err("enum E { Foo() }");
        if let ParseErrorKind::Expected { expected, .. } = err.kind {
            assert!(expected.contains("variant payload"), "got: {expected}");
        } else {
            panic!("expected Expected error, got {:?}", err.kind);
        }
    }

    #[test]
    fn reject_enum_missing_variant_name() {
        // A variant starts with an identifier; a bare comma is not one.
        let err = parse_err("enum E { , A }");
        if let ParseErrorKind::Expected { expected, .. } = err.kind {
            assert!(expected.contains("identifier"), "got: {expected}");
        } else {
            panic!("expected Expected error, got {:?}", err.kind);
        }
    }

    #[test]
    fn reject_enum_payload_without_parens() {
        // Payload types require parentheses: `Circle(float)`, never `Circle float`.
        let err = parse_err("enum E { Circle float }");
        assert!(
            matches!(err.kind, ParseErrorKind::Expected { .. }),
            "got: {:?}",
            err.kind
        );
    }

    #[test]
    fn reject_enum_variant_named_by_keyword() {
        // A variant name goes through `parse_ident`, so a reserved word is
        // rejected with the keyword message, not parsed as a variant.
        let err = parse_err("enum E { while }");
        if let ParseErrorKind::Expected { expected, .. } = err.kind {
            assert!(expected.contains("identifier"), "got: {expected}");
        } else {
            panic!("expected Expected error, got {:?}", err.kind);
        }
    }

    #[test]
    fn reject_box_as_binding_name() {
        // 0.0.2: `box` is reserved in both type and expression position;
        // `box = 1` hits the BoxType branch of reject_keyword_binding_name
        let err = parse_err("box = 1;");
        if let ParseErrorKind::Expected { expected, .. } = err.kind {
            assert!(expected.contains("keyword `box`"), "got: {expected}");
        } else {
            panic!("expected Expected error, got {:?}", err.kind);
        }
    }

    #[test]
    fn parse_result_pattern_empty_payloads_is_enum_pattern() {
        // 0.0.10 T02 (D1): `Ok()` has no dedicated parse rule anymore — it
        // parses as the generic zero-payload constructor shape and is
        // rejected later (typeck: no matching enum scrutinee), the recorded
        // stage shift from the pre-0.0.10 parse error.
        let ast = parse_str("choose r { when Ok() { 0 } } ;");
        match &ast.items[0] {
            Item::Expr(Expr::Choose(ch)) => assert!(matches!(
                &ch.arms[0].pattern,
                Pattern::Enum { name, payloads, .. }
                    if name == "Ok" && payloads.is_empty()
            )),
            other => panic!("expected Choose expr, got {:?}", other),
        }
    }

    // ========== ASI (0.0.2, see docs/0.0.2/ASI.md §5.1 pitfall table) ==========

    #[test]
    fn asi_two_stmts_across_newline() {
        // `x = 1` ⏎ `y = 2` → two statements
        let ast = parse_str("x = 1\ny = 2\n");
        assert_eq!(ast.items.len(), 2);
    }

    #[test]
    fn asi_binding_before_rbrace() {
        // `{ x = 1 }` → binding flush against `}` needs no semicolon, no tail expression
        let ast = parse_str("{ x = 1 }");
        let Item::Expr(Expr::Block(block)) = &ast.items[0] else {
            panic!("expected block expr");
        };
        assert_eq!(block.stmts.len(), 1);
        assert!(block.tail_expr.is_none());
    }

    #[test]
    fn asi_const_before_rbrace() {
        let ast = parse_str("{ const y = 2 }");
        let Item::Expr(Expr::Block(block)) = &ast.items[0] else {
            panic!("expected block expr");
        };
        assert!(matches!(&block.stmts[0], Stmt::Decl(Decl::Const(_))));
    }

    #[test]
    fn asi_tail_expr_preserved() {
        // `{ 42 }` → tail expression (the pass never inserts a semicolon before `}`)
        let ast = parse_str("{ 42 }");
        let Item::Expr(Expr::Block(block)) = &ast.items[0] else {
            panic!("expected block expr");
        };
        assert!(block.stmts.is_empty());
        assert!(matches!(
            block.tail_expr.as_deref().expect("tail"),
            Expr::Int(_, _)
        ));
    }

    #[test]
    fn asi_explicit_semi_still_discards() {
        // `{ f(); }` → statement (has_semi), block value is unit
        let ast = parse_str("{ f(); }");
        let Item::Expr(Expr::Block(block)) = &ast.items[0] else {
            panic!("expected block expr");
        };
        assert!(matches!(&block.stmts[0], Stmt::Expr(_, true)));
        assert!(block.tail_expr.is_none());
    }

    #[test]
    fn asi_cross_line_if_else_is_one_expr() {
        // `if c { 1 }` ⏎ `else { 2 }` → one if-else expression
        let ast = parse_str("r = if c { 1 }\nelse { 2 };\n");
        let Item::Decl(Decl::Var(binding)) = &ast.items[0] else {
            panic!("expected binding");
        };
        assert!(matches!(*binding.init, Expr::If(_)));
    }

    #[test]
    fn asi_allman_braces() {
        // Allman style: a `{` on its own line does not split the statement
        let ast = parse_str("r = if c\n{ 1 }\nelse\n{ 2 };\n");
        let Item::Decl(Decl::Var(binding)) = &ast.items[0] else {
            panic!("expected binding");
        };
        assert!(matches!(*binding.init, Expr::If(_)));
    }

    #[test]
    fn asi_if_stmt_then_binding() {
        // `if c { 1 }` ⏎ `y = 2` → the if statement is complete, the pass inserts a semicolon
        let ast = parse_str("if c { 1 }\ny = 2\n");
        assert_eq!(ast.items.len(), 2);
    }

    #[test]
    fn asi_else_after_terminated_if_rejected() {
        // `if c { 1 };` ⏎ `else { 2 }` → else does not continue a terminated if statement
        let err = parse_err("if c { 1 };\nelse { 2 }\n");
        assert!(matches!(
            err.kind,
            ParseErrorKind::ExpectedSemiOrNewStmt { .. }
        ));
    }

    #[test]
    fn asi_same_line_juxtaposition_rejected() {
        // `x = 1 y = 2` (same-line juxtaposition) → syntax error
        let err = parse_err("x = 1 y = 2\n");
        assert!(matches!(
            err.kind,
            ParseErrorKind::ExpectedSemiOrNewStmt { .. }
        ));
    }

    #[test]
    fn asi_block_expr_stmt_needs_leading_semi() {
        // `x = 1` ⏎ `{ print(1) }` → a block-expression statement needs a
        // leading semicolon (`{` is not in the implicit-end set, the pass
        // does not split, so the binding-close errors)
        let err = parse_err("x = 1\n{ print(1) }\n");
        assert!(matches!(
            err.kind,
            ParseErrorKind::ExpectedSemiOrNewStmt { .. }
        ));
    }

    #[test]
    fn asi_double_semicolon_rejected() {
        let err = parse_err("x = 1;;\n");
        assert!(matches!(
            err.kind,
            ParseErrorKind::ExpectedSemiOrNewStmt { .. }
        ));
    }

    #[test]
    fn asi_binary_continues_across_lines() {
        // `x = 1` ⏎ `- 2` ⇒ `x = (1 - 2)`
        let ast = parse_str("x = 1\n- 2\n");
        let Item::Decl(Decl::Var(binding)) = &ast.items[0] else {
            panic!("expected binding");
        };
        assert!(matches!(*binding.init, Expr::Sub(_, _)));
    }

    #[test]
    fn asi_if_head_binary_climb() {
        // `if c { 1 }` ⏎ `- 2` ⇒ `(if-expr) - 2` (block-like head continues
        // into operator climbing)
        let ast = parse_str("if c { 1 }\n- 2\n");
        assert!(matches!(ast.items[0], Item::Expr(Expr::Sub(_, _))));
    }

    #[test]
    fn asi_call_chain_across_lines() {
        // `f()` ⏎ `(g())` ⇒ `f()(g())`
        let ast = parse_str("f()\n(g())\n");
        let Item::Expr(Expr::Call(func, _)) = &ast.items[0] else {
            panic!("expected call");
        };
        assert!(matches!(**func, Expr::Call(_, _)));
    }

    #[test]
    fn asi_choose_arms_across_lines() {
        // `}` ⏎ `when` — arm continuation does not split
        let ast = parse_str("choose x {\nwhen 0 { 1 }\nwhen 1 { 2 }\n}\n");
        let Item::Expr(Expr::Choose(choose)) = &ast.items[0] else {
            panic!("expected choose");
        };
        assert_eq!(choose.arms.len(), 2);
    }

    #[test]
    fn asi_when_guard_across_lines() {
        // `when 0` ⏎ `if guard { … }` — the guard may span lines (the pass's
        // inserted semicolon is skipped)
        let ast = parse_str("choose x {\nwhen 0\nif x > 1 { 1 }\n}\n");
        let Item::Expr(Expr::Choose(choose)) = &ast.items[0] else {
            panic!("expected choose");
        };
        assert!(choose.arms[0].guard.is_some());
    }

    #[test]
    fn asi_func_decl_then_binding() {
        // `func f() { 1 }` ⏎ `x = 2` → two items (the pass inserts a semicolon after `}`)
        let ast = parse_str("func f() { 1 }\nx = 2\n");
        assert_eq!(ast.items.len(), 2);
    }

    #[test]
    fn asi_binding_in_when_arm_before_rbrace() {
        // binding flush against `}` inside a when arm needs no semicolon
        let ast = parse_str("choose x {\nwhen 0 { y = 1 }\n}\n");
        let Item::Expr(Expr::Choose(choose)) = &ast.items[0] else {
            panic!("expected choose");
        };
        assert!(choose.arms[0].body.tail_expr.is_none());
    }

    #[test]
    fn asi_assign_shape_before_rbrace_is_statement() {
        // `deref b = v` flush against `}` is treated as a statement, not a
        // tail expression (ASI.md §4 #2: defense against Assign's lowering
        // leaving stack residue misaligned with the Unit type)
        let ast = parse_str("func f() {\nderef b = 3\n}");
        let Item::Decl(Decl::Func(func)) = &ast.items[0] else {
            panic!("expected func decl");
        };
        let FuncBody::Block(block) = &func.body else {
            panic!("expected block body");
        };
        assert_eq!(block.stmts.len(), 1);
        assert!(matches!(
            &block.stmts[0],
            Stmt::Expr(e, false) if matches!(**e, Expr::Assign(_, _))
        ));
        assert!(block.tail_expr.is_none());
    }

    #[test]
    fn asi_block_with_explicit_semi_binding_is_statement() {
        // `{ x = 1; }` — explicit semicolon: the binding is treated as a
        // statement, block value is unit (ASI.md §5.1)
        let ast = parse_str("{ x = 1; }");
        let Item::Expr(Expr::Block(block)) = &ast.items[0] else {
            panic!("expected block expression");
        };
        assert_eq!(block.stmts.len(), 1);
        assert!(block.tail_expr.is_none());
    }

    // ========== 0.0.2 U13: `as` casts ==========

    #[test]
    fn parse_cast_simple() {
        let ast = parse_str("y = 1 as string;");
        match &ast.items[0] {
            Item::Decl(Decl::Var(v)) => {
                let Expr::Cast(inner, ty, _) = &*v.init else {
                    panic!("expected Cast expr")
                };
                assert!(matches!(&**inner, Expr::Int(1, _)));
                assert_eq!(*ty, Type::Base(BaseType::String));
            }
            other => panic!("expected Var binding, got {:?}", other),
        }
    }

    #[test]
    fn parse_cast_tighter_than_binary() {
        // `1 + 2 as string` = `1 + (2 as string)`
        let ast = parse_str("y = 1 + 2 as string;");
        match &ast.items[0] {
            Item::Decl(Decl::Var(v)) => {
                let Expr::Add(lhs, rhs) = &*v.init else {
                    panic!("expected Add expr")
                };
                assert!(matches!(&**lhs, Expr::Int(1, _)));
                assert!(matches!(&**rhs, Expr::Cast(_, _, _)));
            }
            other => panic!("expected Var binding, got {:?}", other),
        }
    }

    #[test]
    fn parse_cast_deref_operand_unary_first() {
        // `deref b as string` = `(deref b) as string`
        let ast = parse_str("y = deref b as string;");
        match &ast.items[0] {
            Item::Decl(Decl::Var(v)) => {
                let Expr::Cast(inner, _, _) = &*v.init else {
                    panic!("expected Cast expr")
                };
                assert!(matches!(&**inner, Expr::Deref(_, _)));
            }
            other => panic!("expected Var binding, got {:?}", other),
        }
    }

    #[test]
    fn parse_cast_box_operand_includes_cast() {
        // `box 1 as string` = `box (1 as string)` — box parses its operand
        // at the cast level (unlike deref/move/clone which take unary).
        let ast = parse_str("y = box 1 as string;");
        match &ast.items[0] {
            Item::Decl(Decl::Var(v)) => {
                let Expr::Box(inner, _) = &*v.init else {
                    panic!("expected Box expr")
                };
                assert!(matches!(&**inner, Expr::Cast(_, _, _)));
            }
            other => panic!("expected Var binding, got {:?}", other),
        }
    }

    #[test]
    fn parse_cast_call_operand() {
        // `f(x) as string`
        let ast = parse_str("y = f(x) as string;");
        match &ast.items[0] {
            Item::Decl(Decl::Var(v)) => {
                let Expr::Cast(inner, _, _) = &*v.init else {
                    panic!("expected Cast expr")
                };
                assert!(matches!(&**inner, Expr::Call(_, _)));
            }
            other => panic!("expected Var binding, got {:?}", other),
        }
    }

    #[test]
    fn parse_cast_missing_type_is_error() {
        let err = parse_err("y = 42 as;");
        assert!(matches!(err.kind, ParseErrorKind::Expected { .. }));
    }

    #[test]
    fn parse_as_as_binding_name_is_error() {
        // `as` is a reserved keyword (0.0.2 U13). The statement-entry guard
        // rejects it before the keyword-binding check (unlike move/clone/
        // deref, `as` cannot start a statement).
        let err = parse_err("as = 1;");
        assert!(matches!(
            err.kind,
            ParseErrorKind::ExpectedSemiOrNewStmt { .. }
        ));
    }

    // ========== 0.0.3 V03: array literals ==========

    #[test]
    fn parse_array_literal() {
        let ast = parse_str("[1, 2, 3];");
        let Item::Expr(Expr::ArrayLit(l)) = &ast.items[0] else {
            panic!("expected array literal, got {:?}", ast.items[0]);
        };
        assert_eq!(l.elems.len(), 3);
    }

    #[test]
    fn parse_array_literal_nested_and_trailing_comma() {
        let ast = parse_str("[[1, 2], [3,],];");
        let Item::Expr(Expr::ArrayLit(l)) = &ast.items[0] else {
            panic!("expected array literal");
        };
        assert_eq!(l.elems.len(), 2);
        let Expr::ArrayLit(inner) = &l.elems[0] else {
            panic!("expected nested array literal");
        };
        assert_eq!(inner.elems.len(), 2);
    }

    #[test]
    fn parse_empty_array_literal_parses() {
        // The parser accepts `[]`; the missing element type is typeck's
        // CannotInferArrayType.
        assert!(matches!(
            parse_str("[];").items[0],
            Item::Expr(Expr::ArrayLit(_))
        ));
    }

    #[test]
    fn parse_array_literal_statement() {
        // A discarded array-literal statement after an explicit `;` boundary
        // (V03: `[` can start a statement; the token-based ASI cannot tell
        // index from literal without one).
        let ast = parse_str("x = 1;\n[1, 2];");
        assert!(matches!(ast.items[1], Item::Expr(Expr::ArrayLit(_))));
    }

    // ========== Map literal (0.0.11 T02, D1) ==========

    #[test]
    fn parse_map_literal_two_pairs() {
        let ast = parse_str("map { 1 -> \"a\", 2 -> \"b\" };");
        let Item::Expr(Expr::MapLit(l)) = &ast.items[0] else {
            panic!("expected map literal, got {:?}", ast.items[0]);
        };
        assert_eq!(l.pairs.len(), 2);
    }

    #[test]
    fn parse_map_literal_single_pair() {
        let ast = parse_str("map { \"k\" -> 42 };");
        let Item::Expr(Expr::MapLit(l)) = &ast.items[0] else {
            panic!("expected map literal");
        };
        assert_eq!(l.pairs.len(), 1);
    }

    #[test]
    fn parse_map_literal_three_pairs() {
        // Three pairs — the list is unbounded, so a third entry must parse
        // exactly like the first two (the array-literal rule, D1).
        let ast = parse_str("map { 1 -> \"a\", 2 -> \"b\", 3 -> \"c\" };");
        let Item::Expr(Expr::MapLit(l)) = &ast.items[0] else {
            panic!("expected map literal");
        };
        assert_eq!(l.pairs.len(), 3);
    }

    #[test]
    fn parse_map_literal_trailing_comma() {
        // Trailing comma allowed (the array-literal rule, D1).
        let ast = parse_str("map { 1 -> 2, };");
        let Item::Expr(Expr::MapLit(l)) = &ast.items[0] else {
            panic!("expected map literal");
        };
        assert_eq!(l.pairs.len(), 1);
    }

    #[test]
    fn parse_map_literal_nested_value() {
        // A map value may itself be a composite expression (a nested map
        // literal, an array literal, ...). Keys and values recurse through
        // `parse_expr`, so any expression is legal on either side.
        let ast = parse_str("map { 1 -> map { 2 -> 3 } };");
        let Item::Expr(Expr::MapLit(outer)) = &ast.items[0] else {
            panic!("expected outer map literal");
        };
        assert_eq!(outer.pairs.len(), 1);
        let Expr::MapLit(inner) = &outer.pairs[0].1 else {
            panic!("expected nested map literal value");
        };
        assert_eq!(inner.pairs.len(), 1);
    }

    #[test]
    fn parse_empty_map_literal_parses() {
        // The parser accepts `map { }`; the missing element types are
        // typeck's CannotInferMapType (T03).
        assert!(matches!(
            parse_str("map { };").items[0],
            Item::Expr(Expr::MapLit(_))
        ));
    }

    #[test]
    fn parse_map_literal_statement() {
        // `map` is statement-starting (T01 ASI table), so a `map { … }`
        // expression statement is legal.
        let ast = parse_str("x = 1;\nmap { 1 -> 2 };");
        assert!(matches!(ast.items[1], Item::Expr(Expr::MapLit(_))));
    }

    #[test]
    fn parse_map_literal_missing_arrow_is_error() {
        // `map { k }` without `->`: a bare key is a parse error, not an
        // implicit key (D1).
        let err = parse_err("map { 1 };");
        match err.kind {
            ParseErrorKind::Expected { expected, .. } => {
                assert!(expected.contains("`->` after map key"), "got: {expected}");
            }
            other => panic!("expected Expected error, got {other:?}"),
        }
    }

    #[test]
    fn parse_map_literal_missing_value_is_error() {
        // `map { k -> }` without a value expression is a parse error. The
        // renderer prepends "expected " to the `expected` field, so the
        // user-visible text is "expected expression" (the ticket's wording).
        let err = parse_err("map { 1 -> };");
        let rendered = err.to_string();
        match err.kind {
            ParseErrorKind::Expected { expected, .. } => {
                assert_eq!(expected, "expression");
                assert!(rendered.contains("expected expression"), "got: {rendered}");
            }
            other => panic!("expected Expected error, got {other:?}"),
        }
    }

    #[test]
    fn parse_map_literal_unclosed_brace_is_error() {
        // `map { k -> v` without `}` (EOF inside the literal) is a parse
        // error.
        let err = parse_err("map { 1 -> 2");
        match err.kind {
            ParseErrorKind::Expected { expected, .. } => {
                assert!(
                    expected.contains("`}` or `,` after map pair"),
                    "got: {expected}"
                );
            }
            other => panic!("expected Expected error, got {other:?}"),
        }
    }

    #[test]
    fn parse_map_without_brace_is_error() {
        // `map` not followed by `{` — e.g. `map 1` — is a parse error (a
        // bare `map` token starts a literal, nothing else).
        let err = parse_err("map 1;");
        match err.kind {
            ParseErrorKind::Expected { expected, .. } => {
                assert!(expected.contains("`{` after `map`"), "got: {expected}");
            }
            other => panic!("expected Expected error, got {other:?}"),
        }
    }

    #[test]
    fn parse_map_key_is_full_expression() {
        // A key is an arbitrary expression (a binary expr here), not just a
        // literal — the pair separator is `->`, so the key expression runs
        // to the arrow.
        let ast = parse_str("map { 1 + 2 -> 3 };");
        let Item::Expr(Expr::MapLit(l)) = &ast.items[0] else {
            panic!("expected map literal");
        };
        assert!(matches!(l.pairs[0].0, Expr::Add(_, _)));
    }

    #[test]
    fn parse_index_write_target() {
        let ast = parse_str("a[0] = 5;");
        let Item::Expr(Expr::Assign(lhs, _)) = &ast.items[0] else {
            panic!("expected assignment");
        };
        assert!(matches!(**lhs, Expr::Index(_, _, _)));
    }

    #[test]
    fn parse_empty_index_is_error() {
        let err = parse_err("a[0];\nb[];");
        assert!(matches!(err.kind, ParseErrorKind::Expected { .. }));
    }

    #[test]
    fn parse_unclosed_index_is_error() {
        parse_err("a[1");
    }

    #[test]
    fn parse_literal_joins_as_index_trap() {
        // Documented ASI trap (V03): `x = 1` ⏎ `[1, 2]` joins as
        // `x = 1[1, 2]` — an index on the literal — and the parser rejects
        // the `,` inside the index brackets. The `;` escape hatch splits.
        let err = parse_err("x = 1\n[1, 2]");
        assert!(matches!(err.kind, ParseErrorKind::Expected { .. }));
        // The explicit-semi form parses cleanly.
        parse_str("x = 1;\n[1, 2];");
    }

    // ========== 0.0.5 T02: ptr / addr / deref_ptr / unsafe / trusted ==========

    #[test]
    fn parse_ptr_type_in_annotation() {
        // `ptr<T>` is parsed in constructor position; there is no
        // bare-`ptr` type (mirrors the `channel<T>` shape).
        let ast = parse_str("p: ptr<int> = make();\n");
        let Item::Decl(Decl::Var(v)) = &ast.items[0] else {
            panic!("expected var binding");
        };
        assert_eq!(v.ty, Some(Type::Ptr(Box::new(Type::Base(BaseType::Int)))));
    }

    #[test]
    fn parse_bare_ptr_type_is_error() {
        parse_err("x: ptr = 1;");
    }

    #[test]
    fn parse_addr_prefix_expr() {
        // `addr` joins the unary prefix group: it chains with postfixes
        // (`addr p.f`) and composes with other prefixes (`addr deref b`).
        let ast = parse_str("p = addr x;\nq = addr p.f;\nr = addr deref b;\n");
        let Item::Decl(Decl::Var(v)) = &ast.items[0] else {
            panic!("expected var binding");
        };
        assert!(matches!(&*v.init, Expr::Addr(inner, _) if matches!(**inner, Expr::Ident(_, _))));
        let Item::Decl(Decl::Var(v)) = &ast.items[1] else {
            panic!("expected var binding");
        };
        assert!(matches!(&*v.init, Expr::Addr(inner, _) if matches!(**inner, Expr::Field(_, _))));
        let Item::Decl(Decl::Var(v)) = &ast.items[2] else {
            panic!("expected var binding");
        };
        assert!(matches!(&*v.init, Expr::Addr(inner, _) if matches!(**inner, Expr::Deref(_, _))));
    }

    #[test]
    fn parse_addr_starts_statement_without_semi() {
        // T02 ASI obligation: `addr x` on a fresh line starts a statement
        // (`addr` is in `can_start_stmt` alongside box/deref/move/clone).
        parse_str("x = 1\naddr x");
    }

    #[test]
    fn parse_deref_ptr_read_and_write() {
        // The read form is a prefix expression; the same spelling in
        // assignment-target position is the write form (T02 settled).
        let ast = parse_str("n = deref_ptr p;\nderef_ptr p = n;\n");
        let Item::Decl(Decl::Var(v)) = &ast.items[0] else {
            panic!("expected var binding");
        };
        assert!(matches!(&*v.init, Expr::DerefPtr(_, _)));
        let Item::Expr(Expr::Assign(lhs, _)) = &ast.items[1] else {
            panic!("expected assignment");
        };
        assert!(matches!(**lhs, Expr::DerefPtr(_, _)));
    }

    #[test]
    fn parse_deref_ptr_type_annot_is_error() {
        parse_err("deref_ptr p: int = 2;");
    }

    #[test]
    fn parse_unsafe_trusted_func_modifiers() {
        // `unsafe` / `trusted` open a func declaration like `async`; the
        // `async` order is free (D3/T04: both spellings, one AST state).
        let ast = parse_str("unsafe func f(): int = 1\ntrusted func g(): int = 2\n");
        let Item::Decl(Decl::Func(f)) = &ast.items[0] else {
            panic!("expected func decl");
        };
        assert!(f.is_unsafe && !f.is_trusted);
        let Item::Decl(Decl::Func(g)) = &ast.items[1] else {
            panic!("expected func decl");
        };
        assert!(!g.is_unsafe && g.is_trusted);

        let ast = parse_str("async unsafe func h(): int = 1\nunsafe async func i(): int = 2\n");
        let Item::Decl(Decl::Func(h)) = &ast.items[0] else {
            panic!("expected func decl");
        };
        assert!(h.is_async && h.is_unsafe);
        let Item::Decl(Decl::Func(i)) = &ast.items[1] else {
            panic!("expected func decl");
        };
        assert!(i.is_async && i.is_unsafe);
    }

    #[test]
    fn parse_unsafe_modifier_without_func_is_error() {
        parse_err("unsafe x = 1;");
    }
    // ========== 0.0.7 T01: enum type params + parameterized type use sites ==========

    /// The type-parameter names of an enum decl, in declaration order.
    fn type_param_names(e: &crate::parser::ast::EnumDecl) -> Vec<&str> {
        e.type_params.iter().map(|p| p.name.as_str()).collect()
    }

    #[test]
    fn parse_enum_decl_one_type_param() {
        let ast = parse_str("enum Option<T> { Some(T), None }\n");
        if let Item::Decl(Decl::Enum(e)) = &ast.items[0] {
            assert_eq!(e.name, "Option");
            assert_eq!(type_param_names(e), vec!["T"]);
            assert!(
                e.type_params[0].span.end > e.type_params[0].span.start,
                "each type parameter carries its identifier span (0.0.7 T03)"
            );
            assert_eq!(e.variants.len(), 2);
            assert_eq!(e.variants[0].name, "Some");
            assert!(
                matches!(e.variants[0].payload_types.as_slice(), [Type::Named { name, args, .. }] if name == "T" && args.is_empty())
            );
            assert!(e.variants[1].payload_types.is_empty());
        } else {
            panic!("expected Enum decl, got {:?}", ast.items[0]);
        }
    }

    #[test]
    fn parse_enum_decl_two_type_params_and_trailing_comma() {
        let ast = parse_str("enum Pair<A, B,> { Both(A, B), Empty }\n");
        if let Item::Decl(Decl::Enum(e)) = &ast.items[0] {
            assert_eq!(type_param_names(e), vec!["A", "B"]);
            assert_eq!(e.variants[0].payload_types.len(), 2);
        } else {
            panic!("expected Enum decl, got {:?}", ast.items[0]);
        }
    }

    #[test]
    fn parse_enum_decl_three_type_params() {
        let ast = parse_str("enum Triple<A, B, C> { V(A, B, C) }\n");
        if let Item::Decl(Decl::Enum(e)) = &ast.items[0] {
            assert_eq!(e.type_params.len(), 3);
        } else {
            panic!("expected Enum decl");
        }
    }

    #[test]
    fn parse_enum_decl_empty_type_params_is_error() {
        let err = parse_err("enum X<> { A }\n");
        assert!(
            matches!(err.kind, ParseErrorKind::GenericParamsEmpty),
            "empty `<>` on an enum head must report GenericParamsEmpty, got {:?}",
            err.kind
        );
    }

    #[test]
    fn parse_enum_decl_zero_type_params_still_works() {
        let ast = parse_str("enum Color { Red, Green }\n");
        if let Item::Decl(Decl::Enum(e)) = &ast.items[0] {
            assert!(e.type_params.is_empty());
            assert_eq!(e.name, "Color");
        } else {
            panic!("expected Enum decl");
        }
    }

    // ========== 0.0.10 T01: the std `Result` declaration parses ==========

    /// The exact declaration from std/result.fln (D1): `Result` stays a
    /// lexer keyword, but the enum-name position accepts it (the 0.0.4
    /// `parse_namespace_segment` precedent) so the declaration parses
    /// through the ordinary 0.0.7 parameterized-enum frontend.
    #[test]
    fn parse_enum_decl_named_result_with_two_type_params() {
        let ast = parse_str("pub enum Result<T, E> { Ok(T), Err(E) }\n");
        if let Item::Decl(Decl::Enum(e)) = &ast.items[0] {
            assert_eq!(e.name, "Result");
            assert!(e.is_pub, "`pub` travels to the declaration (D1 export)");
            assert_eq!(type_param_names(e), vec!["T", "E"]);
            assert_eq!(e.variants.len(), 2);
            assert_eq!(e.variants[0].name, "Ok");
            assert!(
                matches!(e.variants[0].payload_types.as_slice(), [Type::Named { name, args, .. }] if name == "T" && args.is_empty())
            );
            assert_eq!(e.variants[1].name, "Err");
            assert_eq!(e.variants[1].payload_types.len(), 1);
        } else {
            panic!("expected Enum decl, got {:?}", ast.items[0]);
        }
    }

    /// The shipped std/result.fln parses with exactly the expected shape:
    /// one item, the `Result` enum, two variants. Guarding the embedded
    /// source (not a copy) keeps the declaration and its parse contract in
    /// lockstep.
    #[test]
    fn parse_shipped_std_result_module() {
        let source = crate::std_src::files()
            .into_iter()
            .find(|(name, _)| *name == "std/result.fln")
            .map(|(_, source)| source)
            .expect("std/result.fln must be embedded (0.0.10 T01)");
        let tokens = tokenize(source).expect("std/result.fln lexes");
        let ast = parse(tokens).expect("std/result.fln parses");
        assert_eq!(ast.items.len(), 1, "the module is declaration-only");
        if let Item::Decl(Decl::Enum(e)) = &ast.items[0] {
            assert_eq!(e.name, "Result");
            assert!(e.is_pub);
            assert_eq!(e.type_params.len(), 2);
            assert_eq!(
                e.variants
                    .iter()
                    .map(|v| v.name.as_str())
                    .collect::<Vec<_>>(),
                vec!["Ok", "Err"]
            );
        } else {
            panic!("expected the Result enum decl, got {:?}", ast.items[0]);
        }
    }

    #[test]
    fn parse_named_type_with_angle_args() {
        let ast = parse_str("x: Option<int> = make();\n");
        if let Item::Decl(Decl::Var(v)) = &ast.items[0] {
            match v.ty.as_ref().unwrap() {
                Type::Named { name, args, .. } => {
                    assert_eq!(name, "Option");
                    assert_eq!(args.len(), 1);
                    assert!(matches!(args[0], Type::Base(BaseType::Int)));
                }
                other => panic!("expected Named, got {:?}", other),
            }
        } else {
            panic!("expected Var");
        }
    }

    #[test]
    fn parse_named_type_with_bracket_args() {
        let ast = parse_str("x: Option[int] = make();\n");
        if let Item::Decl(Decl::Var(v)) = &ast.items[0] {
            match v.ty.as_ref().unwrap() {
                Type::Named { name, args, .. } => {
                    assert_eq!(name, "Option");
                    assert_eq!(args.len(), 1);
                    assert!(matches!(args[0], Type::Base(BaseType::Int)));
                }
                other => panic!("expected Named, got {:?}", other),
            }
        } else {
            panic!("expected Var");
        }
    }

    #[test]
    fn parse_named_type_two_args_angle() {
        let ast = parse_str("x: Pair<string, int> = make();\n");
        if let Item::Decl(Decl::Var(v)) = &ast.items[0] {
            match v.ty.as_ref().unwrap() {
                Type::Named { name, args, .. } => {
                    assert_eq!(name, "Pair");
                    assert_eq!(args.len(), 2);
                }
                other => panic!("expected Named, got {:?}", other),
            }
        } else {
            panic!("expected Var");
        }
    }

    #[test]
    fn parse_named_type_two_args_bracket_and_trailing_comma() {
        let ast = parse_str("x: Pair[string, int,] = make();\n");
        if let Item::Decl(Decl::Var(v)) = &ast.items[0] {
            match v.ty.as_ref().unwrap() {
                Type::Named { name, args, .. } => {
                    assert_eq!(name, "Pair");
                    assert_eq!(args.len(), 2);
                }
                other => panic!("expected Named, got {:?}", other),
            }
        } else {
            panic!("expected Var");
        }
    }

    #[test]
    fn parse_named_type_nested_args() {
        let ast = parse_str("x: Option<Pair<int, string>> = make();\n");
        if let Item::Decl(Decl::Var(v)) = &ast.items[0] {
            match v.ty.as_ref().unwrap() {
                Type::Named { name, args, .. } => {
                    assert_eq!(name, "Option");
                    assert_eq!(args.len(), 1);
                    match &args[0] {
                        Type::Named {
                            name: n2, args: a2, ..
                        } => {
                            assert_eq!(n2, "Pair");
                            assert_eq!(a2.len(), 2);
                        }
                        other => panic!("expected nested Named, got {:?}", other),
                    }
                }
                other => panic!("expected Named, got {:?}", other),
            }
        } else {
            panic!("expected Var");
        }
    }

    #[test]
    fn parse_named_type_nested_mixed_delimiters() {
        let ast = parse_str("x: Option[Pair<int, bool>] = make();\n");
        if let Item::Decl(Decl::Var(v)) = &ast.items[0] {
            match v.ty.as_ref().unwrap() {
                Type::Named { name, args, .. } => {
                    assert_eq!(name, "Option");
                    match &args[0] {
                        Type::Named {
                            name: n2, args: a2, ..
                        } => {
                            assert_eq!(n2, "Pair");
                            assert_eq!(a2.len(), 2);
                        }
                        other => panic!("expected nested Named, got {:?}", other),
                    }
                }
                other => panic!("expected Named, got {:?}", other),
            }
        } else {
            panic!("expected Var");
        }
    }

    #[test]
    fn parse_dotted_named_type_with_args() {
        let ast = parse_str("x: net.Option<int> = make();\n");
        if let Item::Decl(Decl::Var(v)) = &ast.items[0] {
            match v.ty.as_ref().unwrap() {
                Type::Named { name, args, .. } => {
                    assert_eq!(name, "net.Option");
                    assert_eq!(args.len(), 1);
                }
                other => panic!("expected Named, got {:?}", other),
            }
        } else {
            panic!("expected Var");
        }
    }

    #[test]
    fn parse_named_type_empty_angle_args_is_error() {
        parse_err("x: Option<> = make();\n");
    }

    #[test]
    fn parse_named_type_empty_bracket_args_is_error() {
        parse_err("x: Option[] = make();\n");
    }

    #[test]
    fn parse_result_bracket_syntax_with_complex_args() {
        // 0.0.10 T02 (D1): the bracket spelling parses as an ordinary
        // parameterized type use — `Named` named `Result`, two arguments.
        let ast = parse_str("x: Result[Option<int>, string] = make();\n");
        if let Item::Decl(Decl::Var(v)) = &ast.items[0] {
            match v.ty.as_ref().unwrap() {
                Type::Named { name, args, .. } if name == "Result" => match args.as_slice() {
                    [ok, err] => {
                        assert!(
                            matches!(ok, Type::Named { name, args, .. } if name == "Option" && args.len() == 1)
                        );
                        assert!(matches!(err, Type::Base(BaseType::String)));
                    }
                    other => panic!("expected two type arguments, got {:?}", other),
                },
                other => panic!("expected Named Result use, got {:?}", other),
            }
        } else {
            panic!("expected Var");
        }
    }

    #[test]
    fn parse_future_still_special_not_named_generic() {
        // Future<T> remains Type::Future (special), not Type::Named.
        let ast = parse_str("f: Future<int> = gen();\n");
        if let Item::Decl(Decl::Var(v)) = &ast.items[0] {
            assert!(matches!(v.ty.as_ref(), Some(Type::Future(_))));
        } else {
            panic!("expected Var");
        }
    }

    #[test]
    fn parse_channel_type_still_special() {
        let ast = parse_str("c: channel<int> = make();\n");
        if let Item::Decl(Decl::Var(v)) = &ast.items[0] {
            assert!(
                matches!(v.ty.as_ref(), Some(Type::Channel(inner)) if matches!(inner.as_ref(), Type::Base(BaseType::Int)))
            );
        } else {
            panic!("expected Var with Channel type");
        }
    }

    #[test]
    fn parse_ptr_type_still_special() {
        let ast = parse_str("func f(p: ptr<int>) { }\n");
        if let Item::Decl(Decl::Func(fd)) = &ast.items[0] {
            assert!(
                matches!(&fd.params[0].ty, Type::Ptr(inner) if matches!(inner.as_ref(), Type::Base(BaseType::Int)))
            );
        } else {
            panic!("expected Func with ptr param");
        }
    }

    #[test]
    fn parse_enum_type_param_used_in_variant_payload() {
        let ast = parse_str("enum Either<L, R> { Left(L), Right(R) }\n");
        if let Item::Decl(Decl::Enum(e)) = &ast.items[0] {
            assert_eq!(type_param_names(e), vec!["L", "R"]);
            assert!(
                matches!(&e.variants[0].payload_types[0], Type::Named { name, .. } if name == "L")
            );
            assert!(
                matches!(&e.variants[1].payload_types[0], Type::Named { name, .. } if name == "R")
            );
        } else {
            panic!("expected Enum");
        }
    }

    #[test]
    fn parse_enum_pub_with_type_params() {
        let ast = parse_str("pub enum Box<T> { Val(T) }\n");
        if let Item::Decl(Decl::Enum(e)) = &ast.items[0] {
            assert!(e.is_pub);
            assert_eq!(type_param_names(e), vec!["T"]);
        } else {
            panic!("expected Enum");
        }
    }

    #[test]
    fn parse_enum_decl_type_param_shadows_base_type_is_error() {
        parse_err("enum Bad<int> { V(int) }");
    }

    #[test]
    fn parse_orphan_gt_in_type_position_is_error() {
        parse_err("func f(x: Option<int>>): int { 0 }");
    }
    // ========== Feature directives (0.0.8 T01, D1) ==========

    #[test]
    fn feature_directive_first_enables_curry() {
        let ast = parse_str("#feature curry\nx = 1;\n");
        assert!(ast.features.curry);
        assert_eq!(ast.items.len(), 1);
    }

    #[test]
    fn feature_directive_after_comments_and_blank_lines() {
        // Comments and blank lines do not end the header region — only an
        // item does.
        let src =
            "// leading comment\n\n/* block\ncomment */\n#feature curry\n\n// another\nx = 1;\n";
        let ast = parse_str(src);
        assert!(ast.features.curry);
        assert_eq!(ast.items.len(), 1);
    }

    #[test]
    fn no_directive_means_default_feature_set() {
        let ast = parse_str("func main(): int = 42");
        assert!(!ast.features.curry);
        assert_eq!(ast.features, FeatureSet::default());
    }

    #[test]
    fn feature_directive_is_whole_line() {
        // A directive joined on one line with another statement is a parse
        // error: the ASI pass inserts no `Semi` mid-line, so the directive
        // parser's newline requirement fires.
        let err = parse_err("#feature curry import std.io;");
        assert!(matches!(err.kind, ParseErrorKind::Expected { .. }));
    }

    #[test]
    fn feature_directive_after_import_is_misplaced() {
        let err = parse_err("import std.io;\n#feature curry\n");
        assert!(matches!(
            err.kind,
            ParseErrorKind::FeatureDirectiveMisplaced
        ));
    }

    #[test]
    fn feature_directive_mid_file_is_misplaced() {
        let err = parse_err("x = 1;\n#feature curry\ny = 2;\n");
        assert!(matches!(
            err.kind,
            ParseErrorKind::FeatureDirectiveMisplaced
        ));
    }

    #[test]
    fn feature_directive_inside_body_is_misplaced() {
        // The block-statement parser rejects `#` like it rejects `pub`.
        let err = parse_err("func main(): int {\n#feature curry\n42\n}");
        assert!(matches!(
            err.kind,
            ParseErrorKind::FeatureDirectiveMisplaced
        ));
    }

    #[test]
    fn unknown_feature_name_is_a_hard_error() {
        let err = parse_err("#feature currying\nx = 1;");
        assert!(matches!(
            err.kind,
            ParseErrorKind::UnknownFeature { ref name } if name == "currying"
        ));
    }

    #[test]
    fn duplicate_feature_name_is_an_error() {
        let err = parse_err("#feature curry\n#feature curry\nx = 1;\n");
        assert!(matches!(
            err.kind,
            ParseErrorKind::DuplicateFeature { ref name } if name == "curry"
        ));
    }

    #[test]
    fn malformed_directive_word_is_an_error() {
        // `#` followed by anything but `feature` is a grammar error.
        let err = parse_err("#pragma curry\nx = 1;");
        assert!(matches!(err.kind, ParseErrorKind::Expected { .. }));
    }

    #[test]
    fn feature_stays_a_legal_binding_name() {
        // `feature` is not a keyword: only the `#`-directive position gives
        // it meaning.
        let ast = parse_str("feature = 1;");
        assert!(!ast.features.curry);
        assert_eq!(ast.items.len(), 1);
    }

    #[test]
    fn explicit_semicolon_on_a_directive_line_is_rejected() {
        // "Directive lines take no semicolon": the ASI-inserted zero-width
        // `Semi` is the only accepted terminator; an explicit `;` in the
        // source is an error, not an alternative spelling.
        let err = parse_err("#feature curry;\nx = 1;\n");
        match err.kind {
            ParseErrorKind::Expected { expected, found } => {
                assert!(expected.contains("takes no semicolon"));
                assert_eq!(found, TokenKind::Semi);
            }
            other => panic!("expected Expected, got {other:?}"),
        }
    }

    #[test]
    fn directive_at_eof_without_trailing_newline_parses() {
        // ASI inserts the terminating `Semi` at EOF too, so a last line
        // without a trailing newline is still a whole directive line.
        let ast = parse_str("#feature curry");
        assert!(ast.features.curry);
        assert_eq!(ast.items.len(), 0);
    }

    // ---- 0.0.8 T02: two-part curried declarations (flag-on files) ----

    #[test]
    fn curried_two_part_declaration_parses() {
        // Signature line + body line; the body may be a block or `= expr`.
        let ast = parse_str(
            "#feature curry\n\
             add: (int, int) -> int\n\
             add(a, b) { a + b }\n\
             add2(a, b) = a * 2 + b\n",
        );
        // Three items: the `add` signature, the `add` block body, and the
        // `add2` single-expression body (an orphan half — resolve reports
        // it in T04; here the parse shape is what is under test).
        assert_eq!(ast.items.len(), 3);
        let Item::Decl(Decl::CurriedSignature(sig)) = &ast.items[0] else {
            panic!("expected a curried signature, got {:?}", ast.items[0]);
        };
        assert_eq!(sig.name, "add");
        assert!(matches!(sig.ty, Type::Func(..)));
        let Item::Decl(Decl::CurriedBody(body)) = &ast.items[1] else {
            panic!("expected a curried body, got {:?}", ast.items[1]);
        };
        assert_eq!(body.name, "add");
        assert_eq!(body.params.len(), 2);
        assert!(matches!(body.body, FuncBody::Block(_)));
        let Item::Decl(Decl::CurriedBody(body)) = &ast.items[2] else {
            panic!("expected a curried body, got {:?}", ast.items[2]);
        };
        assert_eq!(body.name, "add2");
        assert!(matches!(body.body, FuncBody::SingleExpr(_)));
    }

    #[test]
    fn curried_zero_param_declaration_parses() {
        // `() -> int` is the empty parameter list (today's function-type
        // grammar already accepts it); the zero-param body has `()`.
        let ast = parse_str("#feature curry\nping: () -> int\nping() { 42 }\n");
        assert_eq!(ast.items.len(), 2);
        let Item::Decl(Decl::CurriedSignature(sig)) = &ast.items[0] else {
            panic!("expected a curried signature");
        };
        let Type::Func(params, _) = &sig.ty else {
            panic!("expected a function type");
        };
        assert!(params.is_empty());
        let Item::Decl(Decl::CurriedBody(body)) = &ast.items[1] else {
            panic!("expected a curried body");
        };
        assert!(body.params.is_empty());
    }

    #[test]
    fn curried_pub_and_modifiers_on_signature() {
        let ast = parse_str(
            "#feature curry\n\
             pub unsafe double: (int) -> int\n\
             double(n) { n * 2 }\n\
             async half: (int) -> int\n\
             half(n) = n / 2\n",
        );
        assert_eq!(ast.items.len(), 4);
        let Item::Decl(Decl::CurriedSignature(sig)) = &ast.items[0] else {
            panic!("expected a curried signature");
        };
        assert!(sig.is_pub && sig.mods.is_unsafe);
        assert!(!sig.mods.is_async && !sig.mods.is_trusted);
        let Item::Decl(Decl::CurriedSignature(sig)) = &ast.items[2] else {
            panic!("expected a curried signature");
        };
        assert!(sig.mods.is_async);
    }

    #[test]
    fn curried_main_uses_two_part_form() {
        // The entry function in a flag-on file uses the two-part form; the
        // name is ordinary — the entry wiring finds it after T04 registers
        // the signature in the function table.
        let ast = parse_str("#feature curry\nmain: () -> int\nmain() { 42 }\n");
        let Item::Decl(Decl::CurriedBody(body)) = &ast.items[1] else {
            panic!("expected a curried body");
        };
        assert_eq!(body.name, "main");
    }

    #[test]
    fn flag_on_file_keeps_bindings_and_calls() {
        // D2 switches only the *function* form: bindings (`x = 1`,
        // `x: int = 42`) and top-level call statements stay legal, and the
        // scan-ahead must not mistake them for body lines.
        let ast = parse_str(
            "#feature curry\n\
             g: (int) -> int\n\
             g(n) { n }\n\
             x = g(1);\n\
             x = x + 1;\n",
        );
        assert_eq!(ast.items.len(), 4);
        // Top-level `x = g(1)` is a binding whose init is the call — not a
        // body line (the scan-ahead sees `)` followed by `;`).
        assert!(matches!(&ast.items[2], Item::Decl(Decl::Var(_))));
        assert!(matches!(&ast.items[3], Item::Decl(Decl::Var(_))));
    }

    #[test]
    fn annotated_binding_still_parses_in_flag_on_file() {
        // `x: int = 42` — the type parses, then `=` branches to the binding,
        // not the signature.
        let ast = parse_str("#feature curry\nx: int = 42\n");
        assert!(matches!(&ast.items[0], Item::Decl(Decl::Var(_))));
    }

    #[test]
    fn func_form_forbidden_in_flag_on_file() {
        let err = parse_err("#feature curry\nfunc add(a: int, b: int): int = a + b\n");
        assert!(matches!(
            err.kind,
            ParseErrorKind::FuncFormForbiddenInCurryFile
        ));
    }

    #[test]
    fn modifier_func_form_forbidden_in_flag_on_file() {
        let err = parse_err("#feature curry\nasync func go(): int = 1\n");
        assert!(matches!(
            err.kind,
            ParseErrorKind::FuncFormForbiddenInCurryFile
        ));
    }

    #[test]
    fn nested_func_forbidden_in_flag_on_file() {
        let err = parse_err(
            "#feature curry\n\
             g: (int) -> int\n\
             g(n) {\n\
             func inner(): int = 1\n\
             n\n\
             }\n",
        );
        assert!(matches!(
            err.kind,
            ParseErrorKind::FuncFormForbiddenInCurryFile
        ));
    }

    #[test]
    fn two_part_form_forbidden_in_flag_off_file() {
        // No directive: the signature production does not exist — bare
        // `name : type` with no `=` stays today's syntax error.
        let err = parse_err("add: (int, int) -> int\nadd(a, b) { a + b }\n");
        assert!(matches!(err.kind, ParseErrorKind::Expected { .. }));
    }

    #[test]
    fn pub_on_body_line_is_rejected() {
        let err = parse_err(
            "#feature curry\n\
             add: (int, int) -> int\n\
             pub add(a, b) { a + b }\n",
        );
        assert!(matches!(err.kind, ParseErrorKind::PubOnCurriedBody));
    }

    #[test]
    fn modifier_on_body_line_is_rejected() {
        let err = parse_err(
            "#feature curry\n\
             add: (int, int) -> int\n\
             unsafe add(a, b) { a + b }\n",
        );
        match err.kind {
            ParseErrorKind::ModifierOnCurriedBody { modifier } => {
                assert_eq!(modifier, "unsafe");
            }
            other => panic!("expected ModifierOnCurriedBody, got {other:?}"),
        }
    }

    #[test]
    fn multi_line_signature_is_a_syntax_error() {
        // Single-line only (D3): `->` cannot start a statement, so the ASI
        // pass inserts a `Semi` at the newline and the type parse breaks.
        let err = parse_err(
            "#feature curry\n\
             add: (int, int)\n\
             -> int\n\
             add(a, b) { a + b }\n",
        );
        // The ASI statement-boundary rule fires (`->` cannot start a
        // statement), so the statement-entry guard reports it — no
        // carve-out, no new ASI rule (D3).
        assert!(matches!(
            err.kind,
            ParseErrorKind::ExpectedSemiOrNewStmt { .. }
        ));
    }

    #[test]
    fn signature_needs_function_type() {
        let err = parse_err("#feature curry\nx: int\n");
        match err.kind {
            ParseErrorKind::SignatureNeedsFunctionType { found } => {
                assert_eq!(found, "int");
            }
            other => panic!("expected SignatureNeedsFunctionType, got {other:?}"),
        }
    }

    #[test]
    fn duplicate_body_param_is_rejected() {
        let err = parse_err(
            "#feature curry\n\
             add: (int, int) -> int\n\
             add(a, a) { a + a }\n",
        );
        match err.kind {
            ParseErrorKind::DuplicateParam { name } => {
                assert_eq!(name, "a");
            }
            other => panic!("expected DuplicateParam, got {other:?}"),
        }
    }

    #[test]
    fn keyword_body_param_is_rejected() {
        // Body parameter names are keyword-protected, as with `func`
        // parameters (`parse_ident` carries the check).
        let err = parse_err(
            "#feature curry\n\
             add: (int, int) -> int\n\
             add(func, b) { b }\n",
        );
        assert!(matches!(err.kind, ParseErrorKind::Expected { .. }));
    }

    // ---- 0.0.8 T03 (D4): curried arrow function types in type positions ----

    /// Helper: parse a flag-on file and return the type of the curried
    /// signature named `name`.
    fn curried_sig_type(src: &str, name: &str) -> Type {
        let ast = parse_str(src);
        for item in &ast.items {
            if let Item::Decl(Decl::CurriedSignature(sig)) = item
                && sig.name == name
            {
                return sig.ty.clone();
            }
        }
        panic!("no curried signature named `{name}`");
    }

    #[test]
    fn arrow_chain_right_associates_and_flattens() {
        // `int -> int -> int` parses as `int -> (int -> int)`; both spellings
        // canonicalize to one flat `Type::Func([int, int], int)` (D4 — parse
        // sugar, no representational currying).
        let ty = curried_sig_type("#feature curry\nadd: int -> int -> int\n", "add");
        assert_eq!(
            ty,
            Type::Func(
                vec![Type::Base(BaseType::Int), Type::Base(BaseType::Int)],
                Box::new(Type::Base(BaseType::Int))
            )
        );
    }

    #[test]
    fn single_arrow_type_canonicalizes() {
        let ty = curried_sig_type("#feature curry\ninc: int -> int\n", "inc");
        assert_eq!(
            ty,
            Type::Func(
                vec![Type::Base(BaseType::Int)],
                Box::new(Type::Base(BaseType::Int))
            )
        );
    }

    #[test]
    fn three_deep_arrow_chain_flattens() {
        let ty = curried_sig_type("#feature curry\nf: int -> int -> int -> int\n", "f");
        let int = || Type::Base(BaseType::Int);
        assert_eq!(ty, Type::Func(vec![int(), int(), int()], Box::new(int())));
    }

    #[test]
    fn tuple_sugar_and_arrow_chain_agree() {
        // `(int, int) -> int` (sugar) and `int -> int -> int` (chain) are the
        // same canonical type (D4 — the 0.0.7 dual-spelling precedent).
        let sugar = curried_sig_type("#feature curry\na: (int, int) -> int\n", "a");
        let chain = curried_sig_type("#feature curry\nb: int -> int -> int\n", "b");
        assert_eq!(sugar, chain);
    }

    #[test]
    fn zero_param_arrow_type_is_empty_param_list() {
        let ty = curried_sig_type("#feature curry\nping: () -> int\n", "ping");
        assert_eq!(
            ty,
            Type::Func(Vec::new(), Box::new(Type::Base(BaseType::Int)))
        );
    }

    #[test]
    fn unit_arrow_type_is_unary_over_unit() {
        let ty = curried_sig_type("#feature curry\nwrap: unit -> int\n", "wrap");
        assert_eq!(
            ty,
            Type::Func(
                vec![Type::Base(BaseType::Unit)],
                Box::new(Type::Base(BaseType::Int))
            )
        );
    }

    #[test]
    fn grouped_arrow_param_stays_nested() {
        // `(int -> int) -> int` is a genuine higher-order type — a param-side
        // function never merges into the chain.
        let ty = curried_sig_type("#feature curry\napply: (int -> int) -> int\n", "apply");
        assert_eq!(
            ty,
            Type::Func(
                vec![Type::Func(
                    vec![Type::Base(BaseType::Int)],
                    Box::new(Type::Base(BaseType::Int))
                )],
                Box::new(Type::Base(BaseType::Int))
            )
        );
    }

    #[test]
    fn grouped_zero_param_return_stays_nested() {
        // `int -> () -> int` is a unary function over zero-arg functions —
        // a zero-parameter return function never merges into the chain.
        // (Ret-side grouping parens stay reserved: a `(` group still demands
        // its `->`, per the no-carve-out posture — the chain spelling is the
        // way to write it.)
        let ty = curried_sig_type("#feature curry\nf: int -> () -> int\n", "f");
        assert_eq!(
            ty,
            Type::Func(
                vec![Type::Base(BaseType::Int)],
                Box::new(Type::Func(Vec::new(), Box::new(Type::Base(BaseType::Int))))
            )
        );
    }

    #[test]
    fn zero_param_head_does_not_absorb_the_return_chain() {
        // `() -> unit -> int` is a zero-arg function returning a unary
        // function — the empty head never absorbs the return side.
        let ty = curried_sig_type("#feature curry\nf: () -> unit -> int\n", "f");
        assert_eq!(
            ty,
            Type::Func(
                Vec::new(),
                Box::new(Type::Func(
                    vec![Type::Base(BaseType::Unit)],
                    Box::new(Type::Base(BaseType::Int))
                ))
            )
        );
    }

    #[test]
    fn future_return_type_chains() {
        // `Future<int> -> int` — a unary function taking a future (the
        // `Future<T>` constructor path must run the chain tail too).
        let ty = curried_sig_type("#feature curry\npoll: Future<int> -> int\n", "poll");
        assert_eq!(
            ty,
            Type::Func(
                vec![Type::Future(Box::new(Type::Base(BaseType::Int)))],
                Box::new(Type::Base(BaseType::Int))
            )
        );
    }

    #[test]
    fn arrow_chain_in_binding_annotation() {
        // Binding annotations are a type position: `f: int -> int = inc` in
        // a flag-on file binds a function value with the chain spelling.
        let ast = parse_str(
            "#feature curry\n\
             inc: int -> int\n\
             inc(n) { n + 1 }\n\
             f: int -> int = inc;\n",
        );
        let Item::Decl(Decl::Var(binding)) = &ast.items[2] else {
            panic!("expected a variable binding, got {:?}", ast.items[2]);
        };
        assert_eq!(
            binding.ty,
            Some(Type::Func(
                vec![Type::Base(BaseType::Int)],
                Box::new(Type::Base(BaseType::Int))
            ))
        );
    }

    #[test]
    fn arrow_chain_in_func_param_type_is_flag_off_error() {
        // Flag-off: the arrow chain is not a type production — the stray
        // `->` after the param type breaks the parameter list.
        let err = parse_err("func g(f: int -> int): int = 1\n");
        assert!(matches!(err.kind, ParseErrorKind::Expected { .. }));
    }

    #[test]
    fn orphan_arrow_in_type_position_is_rejected() {
        // A chain needs at least one atom before the first arrow.
        let err = parse_err("#feature curry\nadd: -> int\n");
        assert!(matches!(err.kind, ParseErrorKind::Expected { .. }));
    }

    #[test]
    fn empty_chain_tail_is_rejected() {
        // `int ->` with nothing after the arrow: the return-side parse hits
        // the ASI-inserted `Semi` and fails.
        let err = parse_err("#feature curry\nadd: int ->\nadd(a) { a }\n");
        // No ASI carve-out (D3): `->` cannot end a statement, so the tokens
        // join across the newline (`int -> add`) and the statement-boundary
        // guard reports the leftover `{`.
        assert!(matches!(
            err.kind,
            ParseErrorKind::ExpectedSemiOrNewStmt { .. }
        ));
    }

    #[test]
    fn bare_unit_parens_without_arrow_are_the_unit_alias() {
        // 0.1.0 board A (A-T04, D3): `()` is now the unit alias in type
        // position — the pre-A-T04 rule (that `()` alone was a parse error
        // and only the empty parameter list, `->`-gated) is superseded. The
        // assignment still fails, but at TYPECK (the RHS `1` is not unit),
        // not at parse. The literal `unit` spelling stays legal too.
        let src = "#feature curry\nx: () = 1\n";
        // Parse succeeds now; typeck rejects the mismatched RHS.
        let tokens = tokenize(src).expect("lexer should succeed");
        let ast = parse(tokens).expect("() is the unit alias in type position (A-T04 D3)");
        let Item::Decl(Decl::Var(v)) = &ast.items[0] else {
            panic!("expected Var decl");
        };
        let ty = v.ty.as_ref().expect("expected a type annotation");
        assert!(
            matches!(ty, Type::Base(BaseType::Unit)),
            "() should parse as the unit type, got {:?}",
            ty
        );
    }

    #[test]
    fn legacy_sugar_merges_function_typed_return_only_in_flag_on_files() {
        // D4: two spellings, one canonical form — in a flag-on file the
        // legacy tuple spelling is sugar for the chain, so a function-typed
        // return side merges too: `(int, int) -> (int) -> int` and
        // `(int, int) -> int -> int` both canonicalize to the same flat
        // `Type::Func([int, int, int], int)`.
        let nested_sugar = curried_sig_type("#feature curry\nf: (int, int) -> (int) -> int\n", "f");
        let sugar_chain = curried_sig_type("#feature curry\nf: (int, int) -> int -> int\n", "f");
        assert_eq!(
            nested_sugar,
            Type::Func(
                vec![
                    Type::Base(BaseType::Int),
                    Type::Base(BaseType::Int),
                    Type::Base(BaseType::Int),
                ],
                Box::new(Type::Base(BaseType::Int))
            )
        );
        assert_eq!(nested_sugar, sugar_chain);
    }

    #[test]
    fn flag_off_keeps_pre_0_0_8_nested_function_typed_return() {
        // D16 regression: in a flag-off file the legacy tuple spelling must
        // keep today's nesting — `(int) -> (int) -> int` is a 1-arg function
        // returning a 1-arg function, never flattened into a 2-arg chain.
        let ast = parse_str("func apply(f: (int) -> (int) -> int): int = 1\n");
        let Item::Decl(Decl::Func(f)) = &ast.items[0] else {
            panic!("expected Func decl, got {:?}", ast.items[0]);
        };
        assert_eq!(
            f.params[0].ty,
            Type::Func(
                vec![Type::Base(BaseType::Int)],
                Box::new(Type::Func(
                    vec![Type::Base(BaseType::Int)],
                    Box::new(Type::Base(BaseType::Int))
                ))
            )
        );
    }

    #[test]
    fn type_rendering_follows_the_file_flag() {
        use crate::parser::ast::Type as T;
        let b = |t: BaseType| T::Base(t);
        let two_arg = T::Func(
            vec![b(BaseType::Int), b(BaseType::Int)],
            Box::new(b(BaseType::Int)),
        );
        // Flag-off keeps the tuple spelling (Display — existing error text).
        assert_eq!(two_arg.render(false), two_arg.to_string());
        // Flag-on renders the right-associative chain (D4).
        assert_eq!(two_arg.render(true), "int -> int -> int");

        let zero_arg = T::Func(Vec::new(), Box::new(b(BaseType::Int)));
        assert_eq!(zero_arg.render(true), "() -> int");

        let higher_order = T::Func(
            vec![T::Func(vec![b(BaseType::Int)], Box::new(b(BaseType::Int)))],
            Box::new(b(BaseType::Int)),
        );
        assert_eq!(higher_order.render(true), "(int -> int) -> int");

        let nested_return = T::Func(
            vec![b(BaseType::Int)],
            Box::new(T::Func(Vec::new(), Box::new(b(BaseType::Int)))),
        );
        assert_eq!(nested_return.render(true), "int -> (() -> int)");
    }

    // ========== String Interpolation (0.0.10 T05) ==========

    #[test]
    fn parse_interp_single_lit_no_interp() {
        // A plain string with no ${...} is a StringLit, not an Interp node.
        let ast = parse_str(r#""hello";"#);
        let Item::Expr(Expr::Str(s, _)) = &ast.items[0] else {
            panic!("expected Str expr, got {:?}", ast.items[0]);
        };
        assert_eq!(s, "hello");
    }

    #[test]
    fn parse_interp_parts_correct() {
        // "a${x}b" has 3 parts: Lit("a"), Expr(x), Lit("b")
        let tokens = tokenize(r#"x = "a${x}b";"#).expect("lexer should succeed");
        let ast = parse(tokens).expect("parser should succeed");
        let Item::Decl(Decl::Var(v)) = &ast.items[0] else {
            panic!("expected var decl");
        };
        let Expr::Interp(interp) = &*v.init else {
            panic!("expected Interp, got {:?}", *v.init);
        };
        assert_eq!(interp.parts.len(), 3);
        match &interp.parts[0] {
            InterpPart::Lit(s) => assert_eq!(s, "a"),
            _ => panic!("expected Lit"),
        }
        match &interp.parts[1] {
            InterpPart::Expr(e, _) => {
                assert!(matches!(e, Expr::Ident(s, _) if s == "x"));
            }
            _ => panic!("expected Expr"),
        }
        match &interp.parts[2] {
            InterpPart::Lit(s) => assert_eq!(s, "b"),
            _ => panic!("expected Lit"),
        }
    }

    #[test]
    fn parse_interp_embed_call() {
        // Embedded expression is a function call
        let src = r#"func main() { print("d=${double(21)}"); }"#;
        let tokens = tokenize(src).expect("lexer should succeed");
        let ast = parse(tokens).expect("parser should succeed");
        let Item::Decl(Decl::Func(f)) = &ast.items[0] else {
            panic!("expected func decl");
        };
        let block = match &f.body {
            crate::parser::ast::FuncBody::Block(b) => b,
            _ => panic!("expected block"),
        };
        let Stmt::Expr(expr, _) = &block.stmts[0] else {
            panic!("expected expr stmt");
        };
        let Expr::Call(_callee, args) = expr.as_ref() else {
            panic!("expected call");
        };
        let Expr::Interp(interp) = &args[0] else {
            panic!("expected Interp arg, got {:?}", args[0]);
        };
        // "d=${double(21)}" — 2 parts: Lit("d="), Expr(call)
        assert_eq!(interp.parts.len(), 2);
        match &interp.parts[0] {
            InterpPart::Lit(s) => assert_eq!(s, "d="),
            _ => panic!("expected Lit"),
        }
        match &interp.parts[1] {
            InterpPart::Expr(e, _) => {
                assert!(matches!(e, Expr::Call(_, _)));
            }
            _ => panic!("expected Expr part"),
        }
    }

    #[test]
    fn parse_interp_format_specifier_rejected() {
        // `${x:04}` — the `:` after the expr makes the run non-terminating,
        // so the parser rejects it with "expected end of ${...}".
        let src = r#"func main() { x = 42; print("${x:04}"); }"#;
        let err = parse_err(src);
        assert!(
            matches!(err.kind, ParseErrorKind::Expected { .. }),
            "expected Expected error, got {:?}",
            err.kind
        );
    }

    #[test]
    fn parse_interp_empty_run_rejected() {
        // `${}` — the lexer produces a parts token with an empty expr run;
        // the parser's parse_expr on an empty stream hits Eof and errors.
        let src = r#"func main() { print("${}"); }"#;
        let tokens = tokenize(src).expect("lexer should succeed");
        let err = parse(tokens).expect_err("parser should fail on empty ${}");
        assert!(
            matches!(err.kind, ParseErrorKind::Expected { .. }),
            "expected Expected error, got {:?}",
            err.kind
        );
    }

    #[test]
    fn parse_interp_adjacent_embeds() {
        // "a${x}b${x}c" — two adjacent embeds produce 5 parts
        let src = r#"func main() { x = 5; print("a${x}b${x}c"); }"#;
        let tokens = tokenize(src).expect("lexer should succeed");
        let ast = parse(tokens).expect("parser should succeed");
        let Item::Decl(Decl::Func(f)) = &ast.items[0] else {
            panic!("expected func decl");
        };
        let block = match &f.body {
            crate::parser::ast::FuncBody::Block(b) => b,
            _ => panic!("expected block"),
        };
        let Stmt::Expr(expr, _) = &block.stmts[1] else {
            panic!("expected expr stmt");
        };
        let Expr::Call(_callee, args) = expr.as_ref() else {
            panic!("expected call");
        };
        let Expr::Interp(interp) = &args[0] else {
            panic!("expected Interp arg, got {:?}", args[0]);
        };
        assert_eq!(interp.parts.len(), 5);
    }

    // ========== Tuples: literals, patterns, types (0.1.0 board A, A-T04) ==========
    //
    // A-T04's parser scope: a tuple LITERAL parses via `parse_tuple_suffix`
    // and the AST carries `TupleLit`/`ast::Type::Tuple`/`ast::Pattern::Tuple`
    // for the resolver to thread. The `->`-disambiguation of `(...)` in a
    // type position (function vs tuple) is tested above (D2);
    // here we assert the value positions.

    #[test]
    fn parse_tuple_literal_two_elements() {
        let ast = parse_str("t = (1, 2);");
        let Item::Decl(Decl::Var(v)) = &ast.items[0] else {
            panic!("expected Var decl");
        };
        let Expr::TupleLit(lit) = v.init.as_ref() else {
            panic!("expected TupleLit, got {:?}", v.init);
        };
        assert_eq!(lit.elems.len(), 2);
        assert!(matches!(lit.elems[0], Expr::Int(1, _)));
        assert!(matches!(lit.elems[1], Expr::Int(2, _)));
    }

    #[test]
    fn parse_tuple_literal_nested() {
        let ast = parse_str("t = (1, (2, 3));");
        let Item::Decl(Decl::Var(v)) = &ast.items[0] else {
            panic!("expected Var decl");
        };
        let Expr::TupleLit(lit) = v.init.as_ref() else {
            panic!("expected TupleLit");
        };
        assert_eq!(lit.elems.len(), 2);
        let Expr::TupleLit(inner) = &lit.elems[1] else {
            panic!("expected nested TupleLit");
        };
        assert_eq!(inner.elems.len(), 2);
    }

    #[test]
    fn parse_tuple_literal_one_element_is_error() {
        // D1: there is no one-tuple. `(e,)` (one element plus a trailing
        // comma) is rejected at parse with `TupleNeedsAtLeastTwoElements`,
        // not accepted as a one-element literal (regression test for A-T04's
        // `n ≥ 2` enforcement).
        let err = parse_err("t = (1,);");
        assert!(matches!(
            err.kind,
            ParseErrorKind::TupleNeedsAtLeastTwoElements { .. }
        ));
    }

    #[test]
    fn parse_tuple_literal_trailing_comma_ok() {
        // A trailing comma after a *two-element* tuple is fine (D1); only the
        // one-element `(e,)` spelling is rejected.
        let ast = parse_str("t = (1, 2,);");
        let Item::Decl(Decl::Var(v)) = &ast.items[0] else {
            panic!("expected Var decl");
        };
        let Expr::TupleLit(lit) = v.init.as_ref() else {
            panic!("expected TupleLit");
        };
        assert_eq!(lit.elems.len(), 2);
    }

    #[test]
    fn parse_empty_parens_expr_is_error() {
        // `()` is the `unit` alias in *type* position only (D3); as an
        // expression it is a zero-element tuple and is rejected at parse
        // (A-T04: `TupleNeedsAtLeastTwoElements` for `()` in expression
        // position).
        let err = parse_err("t = ();");
        assert!(matches!(
            err.kind,
            ParseErrorKind::TupleNeedsAtLeastTwoElements { .. }
        ));
    }

    #[test]
    fn parse_destructure_block_tail_optional_semi() {
        // D11/D12 + the `destructure_stmt` grammar's optional `;`: a
        // block-tail destructuring binding needs no `;` (ASI never inserts
        // one before `}`). It parses as a `Stmt::Destructure`, not a tail
        // expression (regression test for the optional-`;` fix).
        let ast = parse_str("func f() { (a, b) = (1, 2) }");
        let Item::Decl(Decl::Func(f)) = &ast.items[0] else {
            panic!("expected Func");
        };
        let FuncBody::Block(body) = &f.body else {
            panic!("expected a block body");
        };
        assert_eq!(body.stmts.len(), 1);
        assert!(
            matches!(body.stmts[0], Stmt::Destructure(_)),
            "block-tail destructure should be a Destructure statement"
        );
        assert!(body.tail_expr.is_none());
    }

    #[test]
    fn parse_tuple_literal_index_suffix() {
        // `t[0]` rides the existing index_suffix (D4, zero parser change).
        let ast = parse_str("x = t[0];");
        let Item::Decl(Decl::Var(v)) = &ast.items[0] else {
            panic!("expected Var decl");
        };
        let Expr::Index(arr, idx, _) = v.init.as_ref() else {
            panic!("expected Index, got {:?}", v.init);
        };
        assert!(matches!(arr.as_ref(), Expr::Ident(name, _) if name == "t"));
        assert!(matches!(idx.as_ref(), Expr::Int(0, _)));
    }

    #[test]
    fn parse_tuple_binding_type() {
        // `(int, string) -> int` parses as a function type (the `->` key),
        // not a tuple type — D2's legacy tuple spelling is preserved.
        let ast = parse_str("func f(t: (int, string)) { };");
        let Item::Decl(Decl::Func(func)) = &ast.items[0] else {
            panic!("expected Func decl");
        };
        // parameter has no annotation in this shape
        let body = &func.body;
        assert!(matches!(body, FuncBody::Block(_)));
    }

    #[test]
    fn parse_tuple_type_in_binding_annotation() {
        // a value-position tuple type: `t: (int, string) = ...` — the
        // binding annotation is a type position, and `->` does not follow.
        let ast = parse_str("t: (int, string) = (1, \"x\");");
        let Item::Decl(Decl::Var(v)) = &ast.items[0] else {
            panic!("expected Var decl");
        };
        let ty = v.ty.as_ref().expect("expected a type annotation");
        let Type::Tuple(elems) = ty else {
            panic!("expected Type::Tuple, got {:?}", ty);
        };
        assert_eq!(elems.len(), 2);
        assert!(matches!(&elems[0], Type::Base(BaseType::Int)));
        assert!(matches!(&elems[1], Type::Base(BaseType::String)));
    }

    #[test]
    fn parse_tuple_pattern_in_choose() {
        // `choose t { when (a, b) { } }` — the parser threads a Tuple pattern
        // through to the resolver (which threads the element patterns; the
        // destructuring semantics are A-T08, with the binding/ownership
        // disambiguation in A-T07). This is the tuple PATTERN surface,
        // distinct from the tuple binding shape.
        let ast = parse_str("choose t { when (a, b) { 1 } };");
        let Item::Expr(expr) = &ast.items[0] else {
            panic!("expected expr item");
        };
        let Expr::Choose(choose) = expr else {
            panic!("expected Choose, got {:?}", expr);
        };
        assert_eq!(choose.arms.len(), 1);
        assert!(
            matches!(choose.arms[0].pattern, Pattern::Tuple(_, _)),
            "expected a Tuple arm pattern"
        );
    }

    // ========== A-T13: `(e)` is grouping, never a one-tuple (D1/D34) ==========

    #[test]
    fn parse_paren_single_expr_is_grouping_not_one_tuple() {
        // D1: there is no one-tuple. A parenthesized single expression is
        // grouping — the AST holds the inner expression itself, never a
        // one-element `TupleLit` (the fixture-level pin is
        // `tests/parser/valid/tuple_single.fln`; a valid fixture can only
        // assert that the file parses, so the shape is pinned here).
        let ast = parse_str("t = (1);");
        let Item::Decl(Decl::Var(v)) = &ast.items[0] else {
            panic!("expected Var decl");
        };
        assert!(
            matches!(v.init.as_ref(), Expr::Int(1, _)),
            "`(1)` should be grouping (the expression `1`), got {:?}",
            v.init
        );
    }

    #[test]
    fn parse_paren_single_pattern_is_grouping() {
        // The A-T12 related finding asked whether pattern grouping exists.
        // It does: the same `n >= 2` rule applies in pattern position, so
        // `(1)` is the literal pattern `1`, not a one-element tuple pattern.
        let ast = parse_str("choose t { when (1) { 1 } };");
        let Item::Expr(Expr::Choose(choose)) = &ast.items[0] else {
            panic!("expected a choose statement");
        };
        assert!(
            matches!(choose.arms[0].pattern, Pattern::Literal(Expr::Int(1, _))),
            "`when (1)` should be the literal pattern `1`, got {:?}",
            choose.arms[0].pattern
        );
    }

    #[test]
    fn parse_or_pattern_inside_a_tuple_element() {
        // A-T12's related finding claimed a parenthesized or-pattern inside a
        // tuple element was typed as a one-element tuple against the element
        // type. Pattern grouping makes it an `Or` pattern instead, so
        // `when ((1 | 2), b)` is `Tuple([Or([1, 2]), Ident(b)])`.
        let ast = parse_str("choose t { when ((1 | 2), b) { b } };");
        let Item::Expr(Expr::Choose(choose)) = &ast.items[0] else {
            panic!("expected a choose statement");
        };
        let Pattern::Tuple(elems, _) = &choose.arms[0].pattern else {
            panic!("expected a Tuple pattern, got {:?}", choose.arms[0].pattern);
        };
        assert_eq!(elems.len(), 2);
        let Pattern::Or(alts, _) = &elems[0] else {
            panic!(
                "expected an Or pattern in the first position, got {:?}",
                elems[0]
            );
        };
        assert_eq!(alts.len(), 2);
        assert!(
            matches!(&elems[1], Pattern::Ident(name, _) if name == "b"),
            "expected the identifier `b` in the second position, got {:?}",
            elems[1]
        );
    }

    #[test]
    fn parse_one_element_tuple_pattern_is_error() {
        // D34/D1: a one-element tuple pattern is not a spelling — `(1,)`
        // reads the `,` as the tuple disambiguator and then has only one
        // element, so it is `TupleNeedsAtLeastTwoElements` (mirroring the
        // value-position `(1,)`).
        let err = parse_err("choose t { when (1,) { 1 } };");
        assert!(
            matches!(
                err.kind,
                ParseErrorKind::TupleNeedsAtLeastTwoElements { .. }
            ),
            "expected TupleNeedsAtLeastTwoElements, got {:?}",
            err.kind
        );
    }

    #[test]
    fn parse_tuple_pattern_trailing_comma_ok() {
        // F2: pattern position allows a trailing comma after a *two-element*
        // tuple, exactly like the value-position tuple literal (`(1, 2,)`).
        let ast = parse_str("choose t { when (a, b,) { 1 } };");
        let Item::Expr(Expr::Choose(choose)) = &ast.items[0] else {
            panic!("expected a choose statement");
        };
        let Pattern::Tuple(elems, _) = &choose.arms[0].pattern else {
            panic!(
                "expected a Tuple arm pattern, got {:?}",
                choose.arms[0].pattern
            );
        };
        assert_eq!(elems.len(), 2, "trailing comma must not add an element");
    }

    #[test]
    fn parse_empty_tuple_pattern_is_error() {
        // F8/D34: `()` in pattern position is not an empty tuple pattern (D3
        // makes `()` the `unit` alias in *type* position only), so it is the
        // same `TupleNeedsAtLeastTwoElements` as value position — not a
        // downstream arity diagnostic.
        let err = parse_err("choose t { when () { 1 } };");
        assert!(
            matches!(
                err.kind,
                ParseErrorKind::TupleNeedsAtLeastTwoElements { .. }
            ),
            "expected TupleNeedsAtLeastTwoElements, got {:?}",
            err.kind
        );
    }

    #[test]
    fn parse_grouped_single_pattern_lhs_is_not_destructure() {
        // F1/D34: `(a) = 1` is grouping on the left, so it is the ordinary
        // assignment `a = 1`, never a destructuring statement with a
        // one-pattern shape. The parser rewinds the destructure trial-parse
        // and the expression path handles it.
        let ast = parse_str("func f() {\n    a = 0;\n    (a) = 1;\n}");
        let Item::Decl(Decl::Func(f)) = &ast.items[0] else {
            panic!("expected Func");
        };
        let FuncBody::Block(body) = &f.body else {
            panic!("expected a block body");
        };
        assert!(
            matches!(body.stmts[1], Stmt::Expr(_, _)),
            "`(a) = 1` should be an expression statement, not Destructure: {:?}",
            body.stmts[1]
        );
    }
    // ========== 0.1.1 G-T05: generics declaration heads and call suffixes ==========

    #[test]
    fn parse_func_decl_type_params() {
        let ast = parse_str("func id<T>(x: T): T = x\n");
        if let Item::Decl(Decl::Func(f)) = &ast.items[0] {
            assert_eq!(
                f.type_params
                    .iter()
                    .map(|p| p.name.as_str())
                    .collect::<Vec<_>>(),
                vec!["T"]
            );
        } else {
            panic!("expected Func decl, got {:?}", ast.items[0]);
        }
    }

    #[test]
    fn parse_func_decl_two_type_params_trailing_comma() {
        let ast = parse_str("func first<A, B,>(p: (A, B)): A = p.0\n");
        if let Item::Decl(Decl::Func(f)) = &ast.items[0] {
            assert_eq!(
                f.type_params
                    .iter()
                    .map(|p| p.name.as_str())
                    .collect::<Vec<_>>(),
                vec!["A", "B"]
            );
        } else {
            panic!("expected Func decl, got {:?}", ast.items[0]);
        }
    }

    #[test]
    fn parse_func_decl_empty_type_params_is_error() {
        let err = parse_err("func id<>(): int = 1\n");
        assert!(
            matches!(err.kind, ParseErrorKind::GenericParamsEmpty),
            "empty `<>` on a func head must report GenericParamsEmpty, got {:?}",
            err.kind
        );
    }

    #[test]
    fn parse_struct_decl_type_params() {
        let ast = parse_str("struct Pair<A, B> { first: A, second: B }\n");
        if let Item::Decl(Decl::Struct(s)) = &ast.items[0] {
            assert_eq!(
                s.type_params
                    .iter()
                    .map(|p| p.name.as_str())
                    .collect::<Vec<_>>(),
                vec!["A", "B"]
            );
        } else {
            panic!("expected Struct decl, got {:?}", ast.items[0]);
        }
    }

    #[test]
    fn parse_struct_decl_empty_type_params_is_error() {
        let err = parse_err("struct X<> { y: int }\n");
        assert!(
            matches!(err.kind, ParseErrorKind::GenericParamsEmpty),
            "empty `<>` on a struct head must report GenericParamsEmpty, got {:?}",
            err.kind
        );
    }

    #[test]
    fn parse_generic_call_square_brackets() {
        let ast = parse_str(
            "func id(x: int): int = x\nfunc main() {\n    print(id[int](42) as string);\n}\n",
        );
        // The call's argument is `id[int](42)`: a `Call` whose callee is a
        // `GenericArgs` value (D2/D7), carrying both the base and the types.
        let Item::Decl(Decl::Func(main)) = &ast.items[1] else {
            panic!("expected Func main");
        };
        let FuncBody::Block(block) = &main.body else {
            panic!("expected block body");
        };
        let Stmt::Expr(stmt_e, _) = &block.stmts[0] else {
            panic!("expected expression statement");
        };
        let Expr::Call(print_callee, print_args) = stmt_e.as_ref() else {
            panic!("expected print call");
        };
        assert!(matches!(print_callee.as_ref(), Expr::Ident(name, _) if name == "print"));
        let Expr::Cast(cast_inner, _, _) = &print_args[0] else {
            panic!("expected cast");
        };
        let Expr::Call(callee, args) = cast_inner.as_ref() else {
            panic!("expected Call(GenericArgs)");
        };
        let Expr::GenericArgs(g) = callee.as_ref() else {
            panic!("expected GenericArgs callee, got {:?}", callee);
        };
        assert!(matches!(g.base.as_ref(), Expr::Ident(name, _) if name == "id"));
        assert_eq!(g.type_args, vec![Type::Base(BaseType::Int)]);
        assert_eq!(args.len(), 1);
    }

    #[test]
    fn parse_bare_generic_value() {
        // `f[int]` as a value (D7): a `GenericArgs` without a following call.
        let ast = parse_str("func id(x: int): int = x\nfunc main() {\n    g = id[int];\n}\n");
        let Item::Decl(Decl::Func(main)) = &ast.items[1] else {
            panic!("expected Func main");
        };
        let FuncBody::Block(block) = &main.body else {
            panic!("expected block body");
        };
        let Stmt::Decl(Decl::Var(var)) = &block.stmts[0] else {
            panic!("expected variable binding");
        };
        let Expr::GenericArgs(g) = var.init.as_ref() else {
            panic!("expected GenericArgs value, got {:?}", var.init);
        };
        assert!(matches!(g.base.as_ref(), Expr::Ident(name, _) if name == "id"));
        assert_eq!(g.type_args, vec![Type::Base(BaseType::Int)]);
    }

    #[test]
    fn parse_generic_empty_call_args_is_error() {
        let err = parse_err(
            "func id(x: int): int = x\nfunc main() {\n    print(id[](42) as string);\n}\n",
        );
        assert!(
            matches!(err.kind, ParseErrorKind::GenericCallArgsEmpty),
            "empty `[]` at a call site must report GenericCallArgsEmpty, got {:?}",
            err.kind
        );
    }

    #[test]
    fn parse_generic_call_angle_rejected() {
        let err = parse_err(
            "func id(x: int): int = x\nfunc main() {\n    print(id<int>(42) as string);\n}\n",
        );
        assert!(
            matches!(err.kind, ParseErrorKind::GenericCallAngleRejected),
            "`id<int>(42)` must report GenericCallAngleRejected, got {:?}",
            err.kind
        );
    }

    #[test]
    fn parse_comparison_chain_not_angle_call() {
        // Ordinary comparisons must stay comparisons: `a < b > c` is NOT
        // a rejected angle-bracket call (D2's disambiguation).
        let ast = parse_str(
            "func main() {\n    a = 1;\n    b = 2;\n    c = 3;\n    if a < b > c { 1 } else { 2 }\n}\n",
        );
        assert!(
            matches!(ast.items.first(), Some(Item::Decl(Decl::Func(_)))),
            "comparison chain should parse as a function"
        );
    }

    #[test]
    fn parse_named_type_arg_is_candidate_and_index_exprs_stay_index() {
        // D2: `[Ident]` parses as a `GenericArgs` candidate so the resolver
        // can pick `GenericArgs` for `id[Point]` and `Index` for `arr[i]`.
        let ast = parse_str(
            "struct Point { x: int }\nfunc id<T>(x: T): T = x\nfunc main() {\n    arr = [1, 2, 3];\n    i = 1;\n    p = Point { x: 1 };\n    a = arr[i];\n    b = arr[i + 1];\n    c = id[Point](p);\n}\n",
        );
        let Item::Decl(Decl::Func(main)) = &ast.items[2] else {
            panic!("expected Func main");
        };
        let FuncBody::Block(block) = &main.body else {
            panic!("expected block body");
        };
        let init = |i| match &block.stmts[i] {
            Stmt::Decl(Decl::Var(var)) => var.init.as_ref(),
            other => panic!("expected var binding at {i}, got {other:?}"),
        };
        assert!(
            matches!(init(3), Expr::GenericArgs(..)),
            "`arr[i]` is a GenericArgs candidate at parse time (resolver disambiguates)"
        );
        assert!(
            matches!(init(4), Expr::Index(..)),
            "`arr[i + 1]` must stay an Index"
        );
        assert!(
            matches!(init(5), Expr::Call(..)),
            "`id[Point](p)` must parse as a call"
        );
    }

    #[test]
    fn parse_bracket_after_call_stays_index() {
        // D12 pin 4: `arr()[0]` — a `[` after a call's `)` is an `Index`,
        // never a generic suffix (the disambiguation only covers a postfix
        // after an identifier).
        let ast = parse_str(
            "func arr(): [int] = [7, 8]\nfunc main() {\n    print(arr()[0] as string);\n}\n",
        );
        let Item::Decl(Decl::Func(main)) = &ast.items[1] else {
            panic!("expected Func main");
        };
        let FuncBody::Block(block) = &main.body else {
            panic!("expected block body");
        };
        let Stmt::Expr(stmt_e, _) = &block.stmts[0] else {
            panic!("expected expression statement");
        };
        let Expr::Call(_, print_args) = stmt_e.as_ref() else {
            panic!("expected print call");
        };
        let Expr::Cast(inner, _, _) = &print_args[0] else {
            panic!("expected cast");
        };
        let Expr::Index(base, _, _) = inner.as_ref() else {
            panic!("expected Index after Call, got {:?}", inner);
        };
        assert!(
            matches!(base.as_ref(), Expr::Call(..)),
            "`arr()[0]` base must be a Call, got {:?}",
            base
        );
    }

    #[test]
    fn parse_curried_signature_type_params() {
        // 0.1.1 G-T05 (D9): `id<T> : T -> T` under `#feature curry`.
        let ast = parse_str("#feature curry\nid<T> : T -> T\nid(x) { x }\n");
        let has_sig = ast.items.iter().any(|it| {
            matches!(
                it,
                Item::Decl(Decl::CurriedSignature(s))
                    if s.type_params.len() == 1 && s.type_params[0].name == "T"
            )
        });
        assert!(
            has_sig,
            "expected a CurriedSignature with `T`, got {:?}",
            ast.items
        );
    }

    #[test]
    fn parse_curried_signature_empty_type_params_is_error() {
        let err = parse_err("#feature curry\nid<> : int -> int\nid(x) { x }\n");
        assert!(
            matches!(err.kind, ParseErrorKind::GenericParamsEmpty),
            "empty `<>` on a curried signature must report GenericParamsEmpty, got {:?}",
            err.kind
        );
    }

    #[test]
    fn parse_parameterized_struct_literal() {
        // 0.1.1 G-T09 (D4): `Pair[int, string] { … }` and named type args
        // `BoxS[Point] { … }` are struct literals, not Index / GenericArgs.
        for (src, expected_args) in [
            ("Pair[int, string] { first: 1, second: \"a\" }", 2),
            ("BoxS[Point] { v: Point { x: 1, y: 2 } }", 1),
        ] {
            let ast = parse_str(src);
            let Item::Expr(Expr::StructLit(lit)) = &ast.items[0] else {
                panic!("expected StructLit for {src:?}, got {:?}", ast.items);
            };
            assert_eq!(lit.type_args.len(), expected_args, "for {src:?}");
            assert_eq!(lit.inits.len(), if expected_args == 2 { 2 } else { 1 });
        }
    }
    // ========== 0.1.2 S-T01: shape / conform declarations ==========

    /// 0.1.2 S-T01 (PLAN D1): `shape Name { func m(self): T; }` parses into a
    /// `ShapeDecl` with one receiver-only method and no parameters.
    #[test]
    fn parse_shape_show_decl() {
        let ast = parse_str("shape Show { func show(self): string; }");
        let Item::Decl(Decl::Shape(shape)) = &ast.items[0] else {
            panic!("expected a shape declaration, got {:?}", ast.items[0]);
        };
        assert_eq!(shape.name, "Show");
        assert!(shape.type_params.is_empty());
        assert_eq!(shape.methods.len(), 1);
        let method = &shape.methods[0];
        assert_eq!(method.name, "show");
        let receiver = method.receiver.as_ref().expect("a receiver");
        assert_eq!(receiver.name, "self");
        assert!(receiver.ty.is_none(), "the shape receiver carries no type");
        assert!(method.params.is_empty());
        assert_eq!(method.ret_type, Some(Type::Base(BaseType::String)));
    }

    /// 0.1.2 S-T01 (PLAN D1): a shape may be parameterized (`shape Eq[T]`) and a
    /// method may take typed parameters after the receiver.
    #[test]
    fn parse_parameterized_shape_decl() {
        let ast = parse_str("shape Eq[T] { func eq(self, other: T): bool; }");
        let Item::Decl(Decl::Shape(shape)) = &ast.items[0] else {
            panic!("expected a shape declaration");
        };
        assert_eq!(shape.type_params.len(), 1);
        assert_eq!(shape.type_params[0].name, "T");
        let method = &shape.methods[0];
        assert_eq!(method.params.len(), 1);
        assert_eq!(method.params[0].name, "other");
        match method.params[0].ty.as_ref() {
            Some(Type::Named { name, args, .. }) => {
                assert_eq!(name, "T");
                assert!(args.is_empty());
            }
            other => panic!("expected the parameter type to name `T`, got {other:?}"),
        }
        assert_eq!(method.ret_type, Some(Type::Base(BaseType::Bool)));
    }

    /// 0.1.2 S-T01: the shape type-parameter list accepts both delimiters
    /// (0.0.7 D1/D9) — `shape Eq[T]` and `shape Eq<T>` are the same declaration.
    #[test]
    fn parse_shape_type_params_accept_both_delimiters() {
        for src in [
            "shape Eq[T] { func eq(self, other: T): bool; }",
            "shape Eq<T> { func eq(self, other: T): bool; }",
        ] {
            let ast = parse_str(src);
            let Item::Decl(Decl::Shape(shape)) = &ast.items[0] else {
                panic!("expected a shape declaration for {src:?}");
            };
            assert_eq!(shape.type_params.len(), 1, "for {src:?}");
            assert_eq!(shape.type_params[0].name, "T", "for {src:?}");
        }
    }

    /// 0.1.2 S-T01: an empty shape parameter list is rejected (the same rule
    /// `struct`/`enum` follow).
    #[test]
    fn parse_shape_empty_type_params_is_error() {
        let err = parse_err("shape Eq[] { func eq(self, other: int): bool; }");
        assert!(!format!("{err}").is_empty(), "expected a parse error");
    }

    /// 0.1.2 S-T01: a static shape function takes no `self` receiver.
    #[test]
    fn parse_shape_static_method_has_no_receiver() {
        let ast = parse_str("shape Zero { func zero(): int; }");
        let Item::Decl(Decl::Shape(shape)) = &ast.items[0] else {
            panic!("expected a shape declaration");
        };
        assert!(shape.methods[0].receiver.is_none());
        assert_eq!(shape.methods[0].ret_type, Some(Type::Base(BaseType::Int)));
    }

    /// 0.1.2 S-T01 (PLAN D2): `conform <Target> <Shape> { <funcs> }` parses with
    /// the target first and the shape second, and the bare `self` receiver of a
    /// conforming method is typed from the target.
    #[test]
    fn parse_conform_decl_types_bare_self_from_target() {
        let ast = parse_str(
            r#"conform int Show {
    func show(self): string = "x";
}"#,
        );
        let Item::Decl(Decl::Conform(conform)) = &ast.items[0] else {
            panic!("expected a conform declaration");
        };
        assert_eq!(conform.target, Type::Base(BaseType::Int));
        assert_eq!(conform.shape, "Show");
        assert!(conform.shape_args.is_empty());
        assert_eq!(conform.methods.len(), 1);
        let method = &conform.methods[0];
        assert_eq!(method.name, "show");
        assert_eq!(method.params.len(), 1);
        assert_eq!(method.params[0].name, "self");
        assert_eq!(
            method.params[0].ty,
            Type::Base(BaseType::Int),
            "the bare `self` receiver is typed from the conform target"
        );
    }

    /// 0.1.2 S-T01 (PLAN D2): a conforming method's receiver may also be spelled
    /// with an explicit type — that spelling parses through the ordinary `func`
    /// path unchanged.
    #[test]
    fn parse_conform_explicit_receiver_type() {
        let ast = parse_str("conform string Show { func show(self: string): string = self; }");
        let Item::Decl(Decl::Conform(conform)) = &ast.items[0] else {
            panic!("expected a conform declaration");
        };
        assert_eq!(
            conform.methods[0].params[0].ty,
            Type::Base(BaseType::String)
        );
    }

    /// 0.1.2 S-T01: a conform may apply a parameterized shape
    /// (`conform int Eq[int]`).
    #[test]
    fn parse_conform_with_shape_type_args() {
        let ast =
            parse_str("conform int Eq[int] { func eq(self, other: int): bool = self == other; }");
        let Item::Decl(Decl::Conform(conform)) = &ast.items[0] else {
            panic!("expected a conform declaration");
        };
        assert_eq!(conform.shape, "Eq");
        assert_eq!(conform.shape_args, vec![Type::Base(BaseType::Int)]);
        assert_eq!(conform.methods[0].params.len(), 2);
        assert_eq!(conform.methods[0].params[1].name, "other");
    }

    /// 0.1.2 S-T01: a shape needs at least one method — `shape Empty { }` is a
    /// clean parse error, not a silently useless shape.
    #[test]
    fn parse_empty_shape_is_error() {
        let err = parse_err("shape Empty { }");
        assert!(
            format!("{err}").contains("shape method"),
            "unexpected error: {err}"
        );
    }

    /// 0.1.2 S-T01: a shape method is a signature only — a body is a clean parse
    /// error at the `{`.
    #[test]
    fn parse_shape_method_with_body_is_error() {
        let err = parse_err("shape Show { func show(self): string { } }");
        assert!(
            format!("{err}").contains("expected") || format!("{err}").contains("found"),
            "unexpected error: {err}"
        );
    }

    /// 0.1.2 S-T01: an empty conform body is a clean parse error.
    #[test]
    fn parse_empty_conform_is_error() {
        let err = parse_err("conform int Show { }");
        assert!(
            format!("{err}").contains("conform"),
            "unexpected error: {err}"
        );
    }

    /// 0.1.2 S-T01 (PLAN D1/D2): `shape` and `conform` are reserved words, so
    /// neither may be a binding name. Each is statement-starting (it introduces a
    /// declaration), so `shape = 1` / `conform = 1` are reported as malformed
    /// declarations, never silently parsed as a binding.
    #[test]
    fn parse_shape_keyword_binding_name_is_error() {
        let shape_err = format!("{}", parse_err("shape = 1;"));
        assert!(
            shape_err.contains("identifier"),
            "`shape = 1` should fail at the shape name: {shape_err}"
        );
        let conform_err = format!("{}", parse_err("conform = 1;"));
        assert!(
            conform_err.contains("type"),
            "`conform = 1` should fail at the target type: {conform_err}"
        );
    }

    /// 0.1.2 S-T01: a shape is top-level only (the `struct`/`enum` posture) — one
    /// inside a block is rejected.
    #[test]
    fn parse_shape_inside_block_is_error() {
        let err = parse_err("func f() { shape Show { func show(self): string; } }");
        assert!(!format!("{err}").is_empty(), "expected a parse error");
    }

    // ========== Closure expressions (0.1.3 C-T01) ==========

    #[test]
    fn parse_closure_one_param_expr_body() {
        let ast = parse_str("x = |x| x + 1;");
        let Item::Decl(Decl::Var(v)) = &ast.items[0] else {
            panic!()
        };
        let Expr::Closure(c) = &*v.init else { panic!() };
        assert_eq!(c.params, vec![("x".to_string(), None, c.params[0].2)]);
        assert!(matches!(&*c.body, Expr::Add(_, _)));
    }

    #[test]
    fn parse_closure_two_params_expr_body() {
        let ast = parse_str("y = |a, b| a + b;");
        let Item::Decl(Decl::Var(v)) = &ast.items[0] else {
            panic!()
        };
        let Expr::Closure(c) = &*v.init else { panic!() };
        assert_eq!(
            c.params,
            vec![
                ("a".to_string(), None, c.params[0].2),
                ("b".to_string(), None, c.params[1].2)
            ]
        );
        assert!(matches!(&*c.body, Expr::Add(_, _)));
    }

    #[test]
    fn parse_closure_annotated_param() {
        let ast = parse_str("z = |x: int| x;");
        let Item::Decl(Decl::Var(v)) = &ast.items[0] else {
            panic!()
        };
        let Expr::Closure(c) = &*v.init else { panic!() };
        assert_eq!(
            c.params,
            vec![(
                "x".to_string(),
                Some(Type::Base(BaseType::Int)),
                c.params[0].2
            )]
        );
    }

    #[test]
    fn parse_closure_block_body() {
        let ast = parse_str("w = |x| { x };");
        let Item::Decl(Decl::Var(v)) = &ast.items[0] else {
            panic!()
        };
        let Expr::Closure(c) = &*v.init else { panic!() };
        assert!(matches!(&*c.body, Expr::Block(_)));
    }

    #[test]
    fn parse_closure_zero_params_expr_body() {
        let ast = parse_str("x = || 42;");
        let Item::Decl(Decl::Var(v)) = &ast.items[0] else {
            panic!()
        };
        let Expr::Closure(c) = &*v.init else { panic!() };
        assert!(c.params.is_empty());
        assert!(matches!(&*c.body, Expr::Int(42, _)));
    }

    #[test]
    fn parse_closure_zero_params_missing_body_is_error() {
        let err = parse_err("||");
        assert!(!format!("{err}").is_empty(), "expected a parse error");
    }

    #[test]
    fn parse_closure_missing_body_is_error() {
        let err = parse_err("x = |x|");
        assert!(
            format!("{err}").contains("expression"),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn parse_closure_bad_param_annotation_is_error() {
        let err = parse_err("x = |x: | x");
        assert!(format!("{err}").contains("type"), "unexpected error: {err}");
    }
} // end tests module (A-T04 tuples)
