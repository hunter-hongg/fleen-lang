# 0.1.0 — Feature-Completion Release (Tickets)

> Companion to `docs/0.1.0/PLAN.md`. One card = one unit of work, closed with
> tests. Decisions referenced here (D1–D12, D13–D17, D18–D25,
> D26–D32, and the post-plan D33/D34/D35/D36) are **settled at planning level** (PLAN §1);
> a card may reopen one only by adding a new decision entry, not by editing it
> silently. D33 and D34 (board A post-plan revisions), D35 (board C
> clarifications) and D36 (board D recap clarifications) are the four such
> entries so far.
>
> **Status**: planning complete; A-T01–A-T15 done (AST, parser, resolver,
> typeck — tuple type, positional field index, `is_copy`, destructuring
> statements, refutable-pattern rejection, `==` / `as string` rejections,
> tuple-in-map K/V slot checks; lower — `TupleNew` / `TupleGet`, tuple
> patterns in `choose`, destructuring binding in both forms (`Bind` and D33
> `Assign`) through the shared sub-pattern recursion; bytecode — v10, the four
> tuple opcodes, `FieldTypeTag::Tuple`, verify + VM; fixtures — the invalid
> typeck/resolver set, the parser grouping pin, and the nine tuple valid e2e
> programs; docs — E-T11 landed the `DESIGN.md` board-A sections §3.10 / §7 /
> §9.11, which had no owner before it; A-T15 folded the tuple position into
> the 0.0.9 joint-coverage matrix, closing the one regression the feature
> introduced; A-T16 landed the `for` loop-variable pattern slot, so the
> `for (k, v)` head B-T09 needs exists). **Board A (A-T01–A-T16) is
> complete**; **Board B (B-T01–B-T09) is complete** (B-T01 and B-T02 are
> recap cards; B-T08 is the fixture pin for the write feature B-T03–B-T06
> implemented; B-T09 is the `for (k, v)` over `std.map.entries` fixture
> pin); **Board C (C-T01–C-T07) is complete** (C-T01 is the D18–D25 recap;
> D21/D22 clarified by post-plan D35 — check precedence and the
> negative-`start` gap; then the four escapes, pinned at the merge-base and
> flipped in the lexer commit; then the three `std.str` slice intrinsics
> with zero new opcodes; then the `std/str.fln` doc comments; then the five
> string invalid fixtures — three lexer, two e2e, no source change; then
> the three string valid e2e fixtures, no source change; then the
> `docs/DESIGN.md` §18 roadmap-row narrowing — docs only). **Board D is
> through D-T01** (the D26–D32 recap; D36 records the `ChanClose`
> `payload_is_unit` operand, the close wake edge cases, and the select
> place / arm-body / recv-readiness corrections) **and D-T02** (the bytecode
> slot confirmation — `0xCF` / `0xD0` are free, and neither can alias an
> operand byte of an existing instruction in a way that breaks the
> structural MIR-scan version trigger, both halves pinned by regression
> tests); D-T03 is complete (the lexer keyword + the four fixtures: the
> binding / type / function rejections and the `close` non-keyword pin);
> D-T04 is complete (the `select { when … [otherwise] }` expression form —
> `ExprSelect`, the `SelectNeedsArm` parser error, and the typeck staging
> gate that keeps D-T05–D-T08's semantics out of the parser commit);
> D-T05 is complete (resolver + typeck for `select` — HIR carries arm bodies
> and `otherwise`, bare-channel place rule, `unit` arm bodies, `int` tag,
> read-only channels, arm loop boundary — plus the `std.concurrent.close`
> builtin row, `ChannelClose` rewrite with `payload_is_unit`, and the lower
> staging gates for D-T06); D-T06 is complete (`ChanClose` / `Select`
> MIR variants and lowering — close loads its handle read-only with the
> static `payload_is_unit` flag; `Select(n)` followed by a tag-dispatch
> chain over physically adjacent arm blocks converging on `merge` with the
> tag on stack, no MIR `Suspend`, and a loud D-T07 codegen staging gate);
> D-T07 is complete (`ChanClose` 0xCF / `Select` 0xD0 encoding, operand and
> stack-shape verification, v1–v9 rejection, and the v10 trigger set);
> D-T08 is complete (VM `ChanClose` closed state + EOF/mismatch + receiver
> wake, `Select` recv-readiness poll / `otherwise` `-1` / multi-channel
> waiter registry re-poll suspension / `ChannelDeadlock` counting, plus a
> `u8 has_otherwise` operand added to `Select` to close a D-T06/D-T07
> encoding gap); D-T09 is complete (the three concurrency e2e invalid
> fixtures and the two `select` typeck invalid fixtures — fixtures only,
> no compiler/VM/std source change); D-T10 is complete (the three concurrency
> e2e valid fixtures `select_demo`, `select_otherwise`, `close_drain` with
> `.expected` pins — fixtures only, no compiler/VM/std source change).
> **Board E is complete** (E-T01 `PLAN.md` landing; E-T03
> `DESIGN.md` §17 matrix; E-T04 `DESIGN.md` §18 roadmap; E-T05 `SPEC.md` §15
> matrix; E-T06 `SPEC.md` §13 versioning/roadmap cards; E-T07 `BYTECODE.md`
> v10; E-T08 `SYNTAX.ebnf`; E-T09 `CHANGELOG.md [0.1.0]` + five-place version
> bump; E-T10 `lang_docs/0.1.0/{en,zh}/` — 16 chapters + `README.md` per
> locale; E-T11 board-A type sections; E-T02 closed at the release cut).
> H-T01–H-T03 landed 2026-12-26 and R-T01–R-T03 closed at the release gate
> on **2026-12-26**: **all 59 cards are complete**. **0.1.0 Capstone Crane
> 🏗️ is released** — annotated tag `v0.1.0` on release-prep commit `d2f84d3`
> pushed, Release workflow run `51863032138` green on all six targets,
> GitHub release `v0.1.0` published with the six archives and
> `RELEASE_NOTES.md` body, and `release/0.1.0/` holding the downloaded
> archives (gitignored) plus the six verified `.sha256` sidecars.
>
> **Posture reminder**: eight new opcodes (`MapSet` 0xA6, `MapSetGlobal` 0xAB,
> `TupleNew` 0xA7, `TupleGet` 0xA8, `TupleIs` 0xA9, `TuplePayload` 0xAA,
> `ChanClose` 0xCF, `Select` 0xD0), one new `FieldTypeTag` (`Tuple = 14`), no
> new table. Version **v10 by the generalized content-driven rule** (PLAN §2):
> a module is v10 iff its MIR contains at least one opcode of the v10 set
> (`MapSet` / `MapSetGlobal` / `TupleNew` / `TupleGet` / `TupleIs` /
> `TuplePayload` / `ChanClose` / `Select`); every other module stays at its
> 0.0.11 version and
> is byte-identical. Every card that touches a shared path keeps
> non-feature behavior byte-identical; the full e2e suite is the standing
> regression net and must stay green with unchanged output throughout.
>
> **Regression-test-first rule** (SPEC §7) applies to the two
> source-visible changes: `select` becoming a reserved word (board D) and
> the four escapes `\0` `\b` `\f` `\uXXXX` becoming valid (board C). The
> pinning fixtures are written at the merge-base before the lexer change,
> then flipped to the expected new behavior in the same commit (the 0.0.11
> T01 precedent).
>
> **Boards are order-independent** at the card level except where a card
> names an explicit dependency (e.g. B-T09 depends on A-T12). Within a
> board, cards are ordered by dependency.

---

## Board A — Tuples (16 cards)

### A-T01 — Decision recap + PLAN.md landing (D1–D12)

- [x] Verify the 12 decisions in PLAN §1 Board A are complete and
      non-overlapping (D2's legacy-function-type ambiguity is the
      load-bearing one — it must name the syntactic disambiguator, the
      presence of `->`).
- [x] Land `docs/0.1.0/PLAN.md` (already drafted at planning time — this
      card closes when the PLAN is committed).
- [x] Confirm the 0.1.0 / 0.1.1 split table (PLAN §0.1) covers every
      historical "deferred to 0.1.0" item in `docs/0.0.2`–`docs/0.0.11`.
      Audit found two 0.0.7 §8 items missing from the table; both added
      (struct parameterization `struct Pair<A, B>` → 0.1.1; higher-kinded
      types `enum Functor<F, T>` → not planned). All other historical rows
      (0.0.2–0.0.11) verified present and correctly destinationed.

> **Recap audit (this card)**: the 12 decisions rest on machinery that
> already exists and is verified in code — D10's recursive-pattern grammar
> and D11's `DuplicateBinding` reuse the 0.0.7 attempt chain
> (`fleen-compiler/src/typeck/infer.rs` `collect_pattern_bindings` /
> `patterns_are_total`; `resolver/error.rs` `DuplicateBinding`);
> D5's `is_copy` conjunction reuses the struct rule (`ast_type_is_copy`,
> "a struct is Copy iff every field is Copy", `infer.rs`). D2 is the only
> genuinely new disambiguation (parenthesized type list + `->` vs a tuple
> type) and is resolved at parse time; D3's `()` = `unit` is a type-position
> alias only. No decision overlaps another: D1/D2 are form rules, D4–D9 are
> type rules, D10–D12 are pattern/destructuring rules.
>
> (D33 — destructuring assignment — was recorded *after* A-T06 landed, so the
> audit above covers the planning set only; D33 reopens D12 and is applied by
> A-T06's resolver arm. A-T16, board A's 16th card, is the `for`
> loop-variable pattern slot the cards kept pointing at without an owner.)

### A-T02 — EBNF: tuple literal, tuple type, tuple pattern, destructuring binding

- [x] `docs/SYNTAX.ebnf` gains: `tuple_expr = "(" expr "," expr ("," expr)* ")"`,
      `tuple_type = "(" type "," type ("," type)* ")"`,
      `tuple_pattern = "(" pattern "," pattern ("," pattern)* ")"`,
      and the destructuring-binding statement form `tuple_pattern "=" expr ";"`.
      As-built: the literal rule is named `tuple_literal` (it is a primary; the
      ticket's `tuple_expr` name is not used). The destructuring binding is a
      standalone statement rule `destructure_stmt = destructure_lhs , "=" , expr
      , [ ";" ]` (A-T04's `Stmt::Destructure`, NOT `Stmt::Assign`), with
      `destructure_lhs = tuple_pattern | "(" pattern ")"` — the second
      alternative admits ANY 0.0.7 pattern inside `( )` (or-pattern, nested
      enum, type guard), which a bare `tuple_pattern` cannot express. It joins
      `declaration` (top level, like `break`/`continue`) and `block`. The
      ordinary assignment target is narrowed back to `assign_target = logic_or`
      so a parenthesized pattern can never enter `assign_expr` (a grouped
      expression on an assignment LHS is not 0.1.0 behavior).
- [x] Note the D1 rule (`n ≥ 2`; `(e)` is grouping) and the D2 rule
      (`(T₁, …, Tₙ) -> T` stays a function type) in the EBNF comments —
      each with its PARSER disambiguator spelled out: D1 keys on the first
      comma (a grouping `(expr)` has no top-level comma); D2 keys on the
      token after the closing `)` (a `->` makes it a function type).
- [x] The `for` loop-variable position gains an **irrefutable pattern** slot
      (D17) — `for_binding = ident | irrefutable_pattern`, where
      `irrefutable_pattern = ident | "_" | tuple_pattern`.

> **Audit note (this card)**: the 0.1.0 block, `tuple_type` / `tuple_pattern`
> / `tuple_literal` / `for_binding` + `irrefutable_pattern` rules and the
> D1/D2 comments were already drafted in the planning commit (b8e1518). This
> card's substantive work was (1) promoting the destructuring binding from an
> assignment-target alternative to a distinct statement rule so it matches
> A-T04's `Stmt::Destructure` and admits any parenthesized pattern, and (2)
> recording the three PARSER lookaheads (`->`, first comma, `=` after `)`)
> that make the forms unambiguous at parse time. Comment-closure verified by
> a scanner (depth returns to 0, never negative).

### A-T03 — Lexer: no change, but regression-pins

- [x] Confirm no lexer change is needed (`(` `)` `,` `.` digits all exist).
      Verified: `LParen` / `RParen` / `Comma` / `Dot` and the digit scanners
      are in `fleen-compiler/src/lexer/token.rs`; board A needs no new token.
- [x] **Regression-first** (the `\0`/`\b`/`\f`/`\uXXXX` pins live in board C,
      not here — board A has no lexer-visible change): no action beyond
      confirming. Confirmed the four sequences are still `InvalidEscape`
      today (board C flips them) and `select` is not yet reserved
      (board D); neither touches board A.

### A-T04 — Parser: tuple literal / tuple type / tuple pattern / destructuring binding

> **Status: done** — `Expr::TupleLit` / `Type::Tuple` / `Pattern::Tuple` /
> `Stmt::Destructure` all parse; `n ≥ 2` enforced at parse.
> As-built corrections to the card text (which was written before the AST
> landed): (1) there is no `Expr::Group` — a bare `(e)` returns `e` directly
> (`Ok(first)`), so "stays `Expr::Group`" reads "returns `e`"; (2) `n ≥ 2` is
> enforced in **both** `parse_tuple_suffix` (rejects the `(e,)` one-element
> spelling — the old comment that allowed `(1,)` as a one-tuple was wrong
> against D1) and the empty-`()` expression case (`()` →
> `TupleNeedsAtLeastTwoElements`; the `unit` alias is type-position only,
> D3); (3) the destructure statement's `;` matches the grammar's **optional**
> one (`[ ";" ]`) — ASI supplies it at a newline and a block-tail
> destructure has none, so the trial parse now accepts `;` / `}` / EOF
> instead of hard-requiring `;`. `n ≥ 2` is a *parse* invariant; the
> resolver/typeck/lower/codegen `Expr::TupleLit` arms are A-T05–A-T08's
> staging gates (they arm as each lands) — untouched here.

- [x] `Expr::TupleLit(Vec<Expr>)` with `n ≥ 2` enforced at parse (a single
      `(e)` returns `e`, no grouping node); a parse error
      `TupleNeedsAtLeastTwoElements` for `(e,)` and for `()` where an
      expression is expected (the `()` = `unit` alias is accepted only in
      **type** position, D3 — a parser-level distinction).
- [x] `Type::Tuple(Vec<Type>)` with the D2 disambiguator: a parenthesized
      type list followed by `->` parses as the legacy function type; without
      `->` it parses as `Type::Tuple`.
- [x] `Pattern::Tuple(Vec<Pattern>)` joining the 0.0.7 recursive pattern
      grammar (one-element `(p)` collapses to `p`; `()` is a zero-element
      tuple pattern, deferred to the resolver like the D11 `"(" pattern ")"`
      case).
- [x] The destructuring-binding statement `(pattern) = expr [;]` — parsed as
      a new `Stmt::Destructure { pattern, value, span }`, distinct from
      `Stmt::Assign`, with an optional `;` (block-tail safe).
- [x] The `for` loop-variable irrefutable-pattern slot (D17 dependency) —
      lands with A-T16 (`for (k, v)`); the pattern grammar it needs is here.
      *(landed with A-T16)*

### A-T05 — AST nodes

> **Status: done** (2026-03-14) — closed with no new parser code:
> the four shapes already landed as concrete, `Span`-carrying structs in
> `parser/ast.rs` (this board's first commit, `parser: add 0.1.0 board-A
> AST shapes` — commit `3f15d92`, inside the `v0.0.11` tag), with the
> element lists as `Vec` (no `Box` on a struct field — the element list
> itself is the recursion point; no struct-field `Box` exists anywhere in
> this AST, e.g. `ExprIf::condition: Box<Expr>`, `ExprFor::iterable`,
> `DestructureStmt::value: Box<Expr>`). The resolver arm is in
> `resolver/mod.rs`; the typeck / lower / codegen / VM arms are the
> `Unsupported` recovery placeholders (total but rejected), owned by
> A-T07 / A-T10 / A-T11 (with the binding/ownership disambiguation in
> A-T08 and the per-element destructure lowering in A-T12; no new parser
> code).
> **Follow-up correction (this commit):** the original A-T05 as-built
> record closed with no new parser code, but the resolver's shape-walk
> arms (`resolver/mod.rs`, `resolver/hir.rs`) and the typeck/lower /
> codegen staging gates (`typeck/infer.rs`, `typeck/ownership.rs`,
> `lower/mod.rs`, `lower/slots.rs`, `codegen/bytecode.rs`) are A-T05's
> landing (SPEC §4: defensive total matches). This commit updates the
> ticket references in those comments to name the owning cards
> (A-T07 / A-T08 / A-T10 / A-T11 / A-T12) and to keep the defensive
> rationale in place (SPEC §4, §11: no `panic!` / `unwrap()` for user
> errors, no `expect()` in non-test code — the SPEC §11 `expect()` sweep
> found the one remaining `expect(params.pop())` in `parser/mod.rs`, now
> `params.first().cloned().expect("one-element grouping")` — a panic is
> still technically `expect`, but it is only reachable via a length-
> guarded path and is documented as the intentional invariant; the
> pattern matches the existing `params.first()` idiom used elsewhere in
> the file).
> As-built correction to the card text (written before the AST landed):
> the card named the four shapes `ExprTuple` / `TypeTuple` /
> `PatternTuple` / `StmtDestructure`; the as-built names are
> `ExprTupleLit` (wraps `Expr::TupleLit`), `ast::Type::Tuple(Vec<Type>)`
> (an enum variant, not a struct — `Type` is one enum with a
> `Span`-carrying `Named` arm, the 0.0.7 precedent), `Pattern::Tuple`
> (`Vec<Pattern>, Span`, same tuple-variant shape), and
> `DestructureStmt` (wraps `Stmt::Destructure`; its field is `value`,
> not `expr`). All four carry a `Span` (SPEC §5).

- [x] `ExprTuple { elements: Vec<Expr>, span }` → as-built
      `ExprTupleLit { elements: Vec<Expr>, span }` (concrete struct,
      0.0.6/0.0.7/0.0.8/0.0.9/0.0.11 precedent — every expression shape
      is a concrete struct named after its variant; the binding/ownership
      disambiguation is A-T07, the per-element destructure lowering is
      A-T12, construction opcodes A-T10).
- [x] `TypeTuple { elements: Vec<Type>, span }` → as-built
      `ast::Type::Tuple(Vec<Type>)`: a variant on the shared `Type`
      enum (the 0.0.7 `Named { name, args, span }` shape carries the
      span; a dedicated `TypeTuple` struct would break the enum's
      exhaustiveness the resolver/typeck arms already match on).
- [x] `PatternTuple { elements: Vec<Pattern>, span }` → as-built
      `Pattern::Tuple(Vec<Pattern>, Span)` (tuple variant — the shape
      of `Pattern::Enum`'s payloads and of `Pattern::Or`).
- [x] `StmtDestructure { pattern, expr, span }` → as-built
      `DestructureStmt { pattern: Pattern, value: Box<Expr>, span }`
      (wraps `Stmt::Destructure`; `value` is `Box<Expr>` — the
      struct-field `Box` rule, SPEC §5; the binding/ownership disambiguation
      is A-T07, the per-element destructure lowering is A-T12, construction
      opcodes A-T10).
- [x] Every node carries a `Span` (SPEC §5) — verified on all four.
- [x] `Box` for recursive elements; `Vec` for the element list —
      verified (no struct-field `Box` except the expression-value field,
      which is the recursion point).

### A-T06 — Resolver: tuple pattern names, `DuplicateBinding`

> **Status: done** (2026-03-14; review-revised the same day) —
> `classify_destructure` decides the binding form (D11) or the assignment
> form (D33, which reopens D12) for the *whole* pattern before anything is
> declared, then `resolve_pattern` runs with `Option<DestructureMode>`
> (`None` = a `choose` arm; `Some(Bind)` / `Some(Assign)` = a destructuring
> statement), so there is no parallel pattern-mode enum to keep in step.
> As-built corrections to the card text (written before the resolver arm
> landed):
> (1) tuple patterns needed **no new** duplicate machinery — `Pattern::Tuple`
> recurses through the 0.0.7 `resolve_pattern`, so `when (a, a)` already
> yields `DuplicateBinding` from `declare_pattern_binding` (the fixture and
> test pin it); what was missing was the tuple arm itself, not the check.
> (2) Bullet 2's "assignment (D12)" is decided per name by the **same**
> predicate the plain `x = expr` statement uses —
> `ScopeStack::find_assign_target` (current scope, or the enclosing binding a
> loop body updates up to the function boundary, DESIGN §4.5) — so the two
> statement forms can never disagree about what "already bound here" means.
> A pre-bound identifier resolves to the existing `BindingId` (nothing is
> declared, `binding.hir_id` is refreshed exactly as the `x = e` assignment
> path does it) and `const` / function / immutable targets are rejected with
> the same `AssignToImmutable` / `DuplicateBinding` diagnostics. Since the
> review, both forms share **one** helper (`Resolver::writable_assign_target`)
> so the diagnostics cannot drift apart.
> (3) The statement's **value resolves first** (`(a, b) = (b, a);` reads the
> outer names), which is what makes the assignment form meaningful.
> (4) `StmtHir::Destructure` gained `mode: DestructureMode` (`Bind` /
> `Assign`, `resolver/hir.rs`) so A-T12 can lower the two forms without
> re-deriving the classification; typeck still matches the node with `..`
> (A-T08).
> (5) A mixed pattern is `DestructureMixedNewExisting { existing, fresh }`,
> spanning the whole statement and naming one example of each kind.
> (6) The names collected for the classification skip bare identifiers that
> resolve as zero-payload **variant references** (0.0.9 D1), so
> `(None, None)` inside a destructuring pattern is not a duplicate and not a
> mix.
> (7) D12 said the assignment form was **not** in 0.1.0; it landed because it
> falls out of the unified `=` rule with no extra machinery. The supersession
> is recorded as **PLAN D33** (post-plan revisions) — the new decision entry
> the TICKETS header requires; D12's mixed-name rejection is unchanged, and
> D11's "each immutable" is corrected there too (pattern bindings are
> mutable, the declaration site's mutability).
> Known gap (**now owned**): the `for` loop-variable pattern slot is
> **A-T16** (parser slot + resolver + typeck + lower). A-T04's record points
> there and B-T09 declares the dependency. What exists today is the ident
> form: `resolve_for_expr` enters a fresh loop scope and declares `i` there,
> so the body's references resolve to that binding (pinned by
> `for_loop_var_is_the_binding_the_body_uses`).
>
> Files: `fleen-compiler/src/resolver/mod.rs`,
> `fleen-compiler/src/resolver/{hir,error}.rs`,
> `fleen-compiler/tests/resolver_integration.rs`, five fixtures under
> `tests/resolver/{valid,invalid}/`, `docs/0.1.0/{TICKETS,PLAN}.md`.

- [x] A tuple pattern's binding names are collected and checked for
      duplicates **within the pattern** (`DuplicateBinding`, the 0.0.7
      precedent) — via the shared 0.0.7 recursion; fixtures
      `tests/resolver/invalid/destructure_dup.fln` and
      `tests/resolver/invalid/tuple_pattern_dup.fln`.
- [x] A destructuring binding `(a, b) = expr;` introduces each name as a
      fresh binding; a name already bound in scope makes the statement an
      assignment (D33, reopening D12) — the resolver distinguishes the two
      cases and reports `DestructureMixedNewExisting` for a mix.
- [x] A `for (k, v) in …` loop variable's names join the loop scope
      (D17). — **deferred to A-T16**, which owns the parser slot, the
      resolver, typeck and the lowering; A-T04's record and B-T09 point
      there. *(landed with A-T16)*

### A-T07 — Typeck: tuple type, field index, `is_copy` — **DONE**

- [x] Type inference for `Expr::Tuple` → `Type::Tuple` of the element types.
      Each element is checked in source order; each element type is sealed
      with the shared `check_payload_storable` walk (a `channel` / `Future` /
      `ptr` element is rejected at construction — the struct/array/box
      posture; D6 governs *deep-copy* at a read, not the storable seal).
- [x] Field access `t.i`: `i` must be a valid index into the tuple arity;
      out-of-range is `TupleIndexOutOfRange` (compile-time — arity is part
      of the type). A named segment `t.x` is the distinct
      `TupleFieldNotFound` (tuples are positional-only, D4), so the fix is
      actionable. The parser accepts `t.0` / `t.1` … (the `.` is followed by
      an integer literal, whose decimal spelling becomes the field string;
      non-numeric segments stay ordinary field / module access).
- [x] `is_copy((T₁, …, Tₙ)) = conjunction of elements` (D5); the
      argument-dependent rule (0.0.7 D2) carries over for tuples containing
      type-parameter elements. This **revises** the A-T05 staging note that
      a tuple is "always owned" (which cited D12 — D12 governs
      *destructuring*, not ownership).
- [x] `()` in type position unifies with `unit` (D3) — landed with A-T04
      (`()` parses as `Type::Unit`; expression `()` is still rejected, so
      only the type-position alias exists, per D3).
- Pulled forward (implemented + fixtures verified here, ahead of their own
  cards so the tuple surface is coherent): D7 `==` / `!=` →
  `EqNotComparable`, D8 `as string` → `ToStrUnsupported`, and the D9 map-key
  fixture (`tuple_as_map_key.fln`, verified to report
  `MapKeyNotComparable`). A-T08's scope (destructuring typeck, refutable-
  pattern rejection) is done; A-T09's scope (the D9 map-value `MapValueNotOwned`
  check) is done.

### A-T08 — Typeck: tuple typing + `==` and `as string` rejections

- [x] Typeck the destructuring statement the resolver emits (A-T05's
      placeholder is "destructuring bindings … not supported yet"): unify each
      pattern position against the value's element type (a tuple arity
      mismatch is `ArityMismatch`); each element's ownership follows D6
      (Copy → copy; owned → deep copy) for the `Bind` form and is a plain
      assignment for the `Assign` form (D33). *As-built*: `TypedStmtHir::Destructure`
      walks the value (a non-tail read), then marks each `Bind`-form binding
      alive via `pattern_bindings`; the `Assign`-form targets are already tracked
      and stay a sound conservative read. Tuple patterns in `choose` now
      exercise the element patterns against the scrutinee's element types, and
      `patterns_are_total` + `check_exhaustiveness` handle tuple scrutinees.
- [x] Reject a refutable pattern at the statement position —
      `NonExhaustiveDestructure` (D11), the check A-T06's record attributes
      here. `(1, a) = t;` and `(Some(a), b) = t;` are the two shapes; the
      fixture is `tests/typeck/invalid/destructure_refutable.fln` (A-T13).
      *A-T10 review addition (2026-12-12)*: a bare zero-payload variant
      position (`(None, b) = t;`) is refutable too — it reaches typeck as a
      `PatternHir::Ident` (0.0.9 D1 keeps the HIR shape) and is reclassified
      against the scrutinee, so the statement form rejects the reclassified
      variant position (the second layer `typed_pattern_has_variant_position`,
      after typing); fixture
      `tests/typeck/invalid/destructure_zero_payload_variant.fln` (A-T13). The
      original classification treated zero-payload variants as irrefutable —
      wrong against the D11 wording (the scrutinee need not be that variant).
      Shadowed bare names still bind.
- [x] `==` on a tuple → `EqNotComparable` (D7); hint: "deep equality
      arrives with 0.1.1". Fixture: `tests/typeck/invalid/tuple_eq.fln`.
- [x] `as string` on a tuple → `ToStrUnsupported` (D8); also rejected as
      an interpolation operand (`InterpUnsupportedType`, 0.0.10 D5
      extension). Fixture: `tests/typeck/invalid/tuple_tostring.fln`.

  **As-built (2026-12-10)**: `TypedStmtHir::Destructure` consumes the resolver's
  `mode` field (D11 `Bind` / D33 `Assign`) — the typeck arm now matches it
  instead of using `..` (the A-T06 record's "typeck still matches with `..`"
  note is obsolete from this card on). `pattern_is_refutable` treats
  `PatternHir::Error` as refutable (one whose shape parse-recovery could not
  establish must not be accepted into the statement); `patterns_are_total`
  gained a shared `non_tuple_pattern_is_total` fallthrough (factored out of
  the duplicated `_` arm, the 0.1.0 A-T08 review's Duplicated-Code finding)
  plus a `Type::Tuple` arm so tuple scrutinees in `choose` exhaust against
  their element types. The SPEC §11 `expect()` sweep found the two residual
  `.expect("one-element …")` calls at `parser/mod.rs:1570` / `parser/expr.rs:902`
  (both now `let...else` slice patterns — see LESSON.md L13 follow-up).
  The fixture `destructure_refutable.fln` carries its `expect-typeck:`
  directive; the TICKETS A-T13 checkbox is the A-T13 card's to close.

### A-T09 — Typeck: tuple in map K/V slots — **DONE**

- [x] Tuple as map **key** → `MapKeyNotComparable` (the whitelist
      `{int, bool, string}` is unchanged, D9). Verified: `check_map_key`
      already rejects any type outside the whitelist, including tuples.
      Fixture: `tests/typeck/invalid/tuple_as_map_key.fln` (landed with
      A-T07's D9 pull-forward).
- [x] Tuple as map **value** → accepted iff every element is Copy; otherwise
      `MapValueNotOwned` (D9). The element-Copy check reuses the D5
      `is_copy` conjunction rule (`Type::is_copy` on the tuple type).
      The check lives in `check_map_value_storable` (the shared seal that
      runs at type annotation, literal inference, and `m[k]` read routes),
      so all four call sites are covered.

  **As-built (A-T09's commit + the review-fix commit)**: `MapValueNotOwned
  { found: Type }` added to `TypeckErrorKind` (the D9 diagnostic, named after
  the value slot's requirement). The tuple arm in
  `check_map_value_storable` uses `Type::is_copy` on the element list (the D5
  conjunction, already implemented by A-T07) and is judged **before** the D6
  `contains_*` seal, so a tuple wrapping a `Future` / `channel` / `ptr`
  element reports `MapValueNotOwned` in every case rather than one of the
  three storable kinds — the ordering is what keeps the D9 diagnostic
  independent of how far the shared walk descends.
  10 new unit tests in `typeck/tests.rs` (the annotation route table-driven:
  `string`, `[int]`, `box`, `map`, an owned struct / enum, and a nested tuple
  rejected; all-Copy accepted, including a Copy struct / enum / `Result`;
  a message-content assertion; the literal route both ways; the `m[k]` read
  route as an acceptance check; the tuple key); 1 new fixture
  `tests/typeck/invalid/tuple_owned_in_map.fln`. `cargo fmt --check`,
  `cargo clippy --workspace --all-targets -- -D warnings`, and
  `cargo test --workspace` are clean / green.

  **Review fixes applied on top of the card**:
  - Error text: the first draft ended its `write!` lines with `\"` instead of
    the `\` continuation, so the rendered message leaked quotes and source
    indentation (`map value type … `V` slot "` + newline …). It is now
    single-line and names the element that breaks the rule (`… but
    `map[int, int]` is not Copy …`), guarded by
    `map_value_not_owned_message_names_the_offending_element`.
  - Rationale: D9's Copy requirement is deliberately conservative, **not** a
    copy-safety causation — a bare `string` / `[T]` value is legal in `V`
    today and deep-copies fine on a read. The variant doc, the code comment,
    and the message now state the rule instead of the false cause. D9's text
    itself is unchanged.
  - `contains_in_value_position` now descends into `Type::Tuple` — the gap
    A-T07 left and this card's tuple arm had been compensating for. A
    `(int, Future<int>)` can no longer hide a handle behind a tuple at an
    array-element / struct-field / box-cell / payload type position, and the
    array element-read route reports `FutureIndexRead` for such a tuple
    (`tuple_element_future_read_is_rejected`, `tuple_contains_walks_its_elements`).
  - The read-route claim is narrower than first written: a *rejected* tuple
    `V` cannot reach `m[k]` (its annotation fails first), so the read-route
    test is an acceptance check, not a rejection one.
  - The first draft's "12 new unit tests" was wrong (11 were added, and six
    of them were near-identical reject tests the follow-up folded into the
    table) — corrected here.
  - Cross-card note for **B-T04**: D16 says a bare `Future` / `channel` /
    `ptr` value in the write is `MapValueNotOwned`, but the D6 kinds
    (`FutureNotStorable` / `ChannelNotStorable` / `PtrNotStorable`) are what a
    non-tuple `V` reports today, and this card keeps that split. B-T04 must
    reconcile its card wording with the split before it lands.
    **Settled by B-T01**: D16 is corrected in PLAN.md to name the D6 kinds,
    and B-T04's bullet is marked as inherited-by-construction (no new
    `V`-slot check at the write site) — probed: a bare `channel` `V`
    reports `ChannelNotStorable`, a tuple `V` reports `MapValueNotOwned`,
    and a bad `V` type position reports the seal more than once (2×–3×).

### A-T10 — Lower: `TupleNew` / `TupleGet`; tuple pattern attempt chain

- [x] `TupleNew` lowering: evaluate each element in source order, then emit
      `TupleNew n`.
- [x] `TupleGet` lowering for `t.i`: evaluate `t`, push the index `i`, emit
      `TupleGet`.
- [x] Tuple pattern in `choose`: reuse the 0.0.7 attempt chain — a
      `TupleIs` guard then one `TuplePayload` per bound position (the same
      slot discipline as `EnumIs` / `EnumPayload`).
- [x] The destructuring binding `(pattern) = expr;` lowers to: evaluate
      `expr` once into a temp slot, then one field read per position (D6:
      Copy → copy; owned → deep copy).

> **Status: done** (2026-12-12). Four MIR instructions landed in
> `lower/mir.rs` — `TupleNew(u16)`, `TupleGet` (index on the stack, per
> BYTECODE §5.22), `TupleIs`, `TuplePayload(u16)`. Lowering:
> `TupleLit` emits elements in source order then `TupleNew(n)` (in a
> function body **and** on the flat global-init path, where a tuple literal
> is just as reorder-free as an array); a tuple
> `Field` emits `Const i; TupleGet` (struct fields keep `GetField`); the
> generic `choose` chain gained an irrefutable tuple-pattern arm
> (`TupleIs`, then `Dup; TuplePayload(i); StoreLocal` per position, with
> the arm's guard still retrying the next alternative); and
> `lower_subpattern_match` gained a recursive `Tuple` arm so a tuple
> pattern nested in an `Ok`/`Err`/enum payload reuses the same attempt
> chain (the failure edge adds one to `extra_below` for the tuple subject).
>
> **As-built corrections / gaps**:
> - `TupleIs` is an **identity that validates the value is a tuple**
>   (`t → t`, stack-neutral), not a bool-producing test. Because a tuple
>   has no variants, a tuple pattern's test cannot fail for well-typed
>   code, so the lowering emits no conditional jump for it; the
>   per-element sub-patterns carry the only failure edges. This matches
>   the `t → t` stack column in BYTECODE §5.23 and makes the "guard"
>   always true.
> - `TuplePayload` needs a `u16` element index. The planning table's
>   operand column said `—`, but an operand-less form cannot select a
>   position (an index on the stack would make the delta `−2+1`, not the
>   documented `−1+1`). BYTECODE §5.23 was corrected in this change;
>   **A-T11 must encode `TuplePayload` with that `u16` operand**.
> - A-T11's `TupleGet` bullet says "Verify checks the index operand
>   `0 ≤ i < n`". There is **no** index operand: BYTECODE §5.22 and this
>   lowering put the index on the runtime stack (`Const i; TupleGet`), so
>   verify can only check the stack shape (`pops 2, pushes 1`) and the VM
>   must do the range check (`TupleIndexOutOfRange`). Correct that bullet
>   when A-T11 lands.
> - The destructuring statement implements the **flat `Bind` form** only
>   (every element an `Ident`/wildcard). The `Assign` form (D33) keeps
>   the A-T08 `Unit; Pop` placeholder and nested element patterns
>   (`(None, b) = t;`) are a loud `UnsupportedFeature` naming **A-T12**,
>   which owns the per-element recursion and the existing-slot writes.
>   The top-level generic `choose` arm is likewise flat-binding-only;
>   nested element patterns there name **A-T12/A-T15** — *closed by A-T12*:
>   both routes now go through `lower_subpattern_match`, the `Assign` form
>   writes the pre-bound slots, and `choose` nested element patterns lower
>   (see A-T12's as-built record).
> - Codegen is a deliberate staging gate: `codegen/encoder.rs`
>   `mir_opcode` rejects all four MIR tuple instructions with "tuple
>   opcodes … land in A-T11". A valid tuple program therefore lowers to
>   MIR but does not encode yet — the A-T11 card flips the gate and adds
>   `FieldTypeTag::Tuple = 14` plus the v10 content trigger.
>
> **A-T11 handoff (integration gaps found while probing this card)**:
> - `FieldTypeTag::of` still carries the A-T05 `debug_assert!(false)` arm
>   for `Type::Tuple`. A tuple **struct field** is *not* rejected by
>   typeck today (the A-T05 note's claim is stale; a `struct P { a: (int,
>   int) }` probe type-checks), it is only masked because function
>   encoding reaches the tuple-opcode gate before `struct_defs` is built.
>   A-T11 must replace that arm with `FieldTypeTag::Tuple = 14`.
> - `ast_type_is_copy` (the declaration-level verdict used for
>   struct/enum `copy` flags) still returns `false` for `Type::Tuple`,
>   while `Type::is_copy` implements the D5 conjunction. A struct with an
>   all-Copy tuple field is therefore marked non-Copy today; A-T11 (or an
>   A-T07 follow-up) must align the declaration-level rule.
>
> Seven new lower tests (`lower/tests.rs`): literal construction, positional
> read, owned-tuple destructuring reads, flat `choose` bindings, a tuple
> pattern nested in a `Result` payload, the global-initializer path, and the
> A-T12 nested-destructure staging error. `cargo fmt --check`, `cargo clippy
> --workspace --all-targets -- -D warnings`, and `cargo test --workspace`
> are clean / green.

### A-T11 — Bytecode v10: the four tuple opcodes + `FieldTypeTag::Tuple`

> **As-built**: implemented on the TDD seams — codegen (opcodes + operand widths, the tag,
> the content-driven v10 trigger scan, the reader's `{1..10}` + tag `{0..=14}`), verify (the
> stack-effect rows, the `n ≥ 2` walk check, the explicit v10 set gate with the new
> `V10OpcodeInV1V2V3V4V5V6V7V8V9Module` error), the VM (run gate `1..=10`, the non-serialized
> `Value::Tuple`, `PayloadKind::Tuple`, the four dispatch arms with the runtime
> `TupleIndexOutOfRange` for `TupleGet` and the `StackShape` backstops for the forged routes,
> the `deep_fork_kind` tuple container arm), and typeck (the A-T10 handoff item: the
> declaration-level `ast_type_is_copy` / `ast_type_is_copy_with_enums` tuple verdicts now
> implement the D5 conjunction — Copy iff every element is — replacing A-T07's conservative
> non-Copy staging; a struct with an all-Copy tuple field is Copy, witnessed by
> `MoveOfCopyType` on `move p`). Non-tuple modules stay byte-identical (the v10 trigger is
> `TupleNew` only, scanned structurally over the MIR including global initializers).
> Handoff item 1 (the `FieldTypeTag::of` staging gate) is retired — the tag branch is live.
>
- [x] `TupleNew` **`0xA7`**: operand `u16 n`, stack `−n+1`. Verify checks
      `n ≥ 2` (D1). VM pushes a fresh `Tuple` value.
- [x] `TupleGet` **`0xA8`**: stack `t i → v` (the index is a **runtime
      stack value**, not an operand — A-T10 as-built). Verify checks the
      stack shape (`pops 2, pushes 1`); the range check `0 ≤ i < n` is
      runtime (`TupleIndexOutOfRange`), because the index is generally not
      a compile-time constant.
- [x] `TupleIs` **`0xA9`**: stack `t → t` (identity — validates the value
      is a tuple; the attempt chain's always-true slot-filler, mirroring
      `EnumIs`).
- [x] `TuplePayload` **`0xAA`**: operand `u16 index`, stack `t → v` (the
      pattern-attempt form of `TupleGet`, mirroring `EnumPayload`'s
      payload index — A-T10 as-built).
- [x] `FieldTypeTag::Tuple = 14` in `fleen-compiler/src/codegen/bytecode.rs`
      (alongside `Map = 13`); the `.flnc` reader accepts `{0..=14}`.
- [x] The `Tuple` runtime value is **not serialized** (the `Map` / `Enum`
      posture).
- [x] The v10 content-driven trigger set includes `TupleNew` (PLAN §2).

> **Status: done** (2026-12-12). Committed as `9676802`; the two-axis review
> (standards + spec) ran over that commit and its findings were folded in the
> same card before closing. Test coverage added here: 8 codegen tests, 7 verify tests
> (including the v9-module-with-a-v10-opcode rejection), 9 VM tests (dispatch,
> `TupleIndexOutOfRange`, the forged-route `StackShape` backstops, the run
> gate), the `value_tuple_display` witness added in the review fold (10 VM tests
> total), and the `MoveOfCopyType` typeck
> witness. `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D
> warnings`, and `cargo test --workspace` are clean / green.
>
> **As-built corrections from the review round**:
> - The version gate in `fleen-verify` is now **one table**: `VersionGate::From(base)`
>   for the contiguous v2–v8 blocks and `VersionGate::Only(&[Opcode])` for the
>   sets a range cannot express. `NewMap` (v9) and the tuple block (v10) were
>   folded into it, replacing the two hand-written `if` checks — so the v10
>   membership list has exactly one home and boards B/D grow it by adding
>   members (`MapSet` with B-T05; `ChanClose` / `Select` with D-T07, since
>   0xCF/0xD0 sit above `V8_OPCODE_BASE` where no base byte separates them from
>   v8's `PartialApply`).
> - `V10_OPCODES` moved out of the per-instruction loop body to the gate table
>   (it was re-declared on every instruction).
> - `TupleNew`'s arity read now goes through the new `u16_operand` reader rather
>   than `slot_index` — the operand names no table slot, and the old name was
>   misleading at that call site.
> - `ArrNew` / `TupleNew` share one `Vm::take_n_values(n)` helper (they were a
>   verbatim duplicate; the defensive underflow check moved inside it).
> - `Value::Tuple`'s `Display` arm existed without a witness and its comment
>   claimed the value was "not user-visible text" while rendering positionally;
>   the comment now says runtime-state-not-source-syntax (reachable from VM
>   diagnostics and tests; typeck rejects `as string` with `ToStrUnsupported`,
>   D8) and `value_tuple_display` pins `(1, 2)` / `(x, [1])`.
> - Removed the unrelated `/// Ref handle read-only borrow. 0.0.4 T08.` line the
>   commit had added to `PayloadKind::Ref` (scope creep — the sibling variants
>   carry no docs, and the attribution was never verified).
> - Doc drift fixed: `flnc.rs`'s module doc said the reader accepted "through
>   0.0.11 (v9)" while `READ_VERSIONS` was already `{1..10}`; `MODULE_VERSION_V10`'s
>   doc and the `has_v10_trigger` comment claimed the scan checked "the other
>   three" while `is_v10_trigger` matches `TupleNew` only; `convert_type`'s tuple
>   comment still said the declaration-level `is_copy` walk "stays conservatively
>   false" after A-T11 aligned it (and named a non-existent `ast_type_is_storable`).
> - `docs/BYTECODE.md` §9 now states the `FieldTypeTag` decoding is
>   **version-blind** (any byte `<= 14` at every version; the opcode gate is what
>   ties a tag to its version) — the spec gap the review found, since a forged
>   `v9` module may carry tag 14 and still fails at the opcode gate, not here.
> - Recorded as accepted, not fixed: `TuplePayload`'s index is not
>   arity-checked at verify time (the `EnumPayload` posture — the VM's
>   `StackShape` / payload lookup is the backstop), and `Value::Tuple` /
>   `Value::Arr` remain two variants over the same `Box<[Value]>` shape (the D2/D6
>   ownership distinction is the reason they are separate types).

### A-T12 — Lower: destructuring binding

- [x] `StmtDestructure` lowers to: evaluate `expr` into a temp slot; for
      each pattern position, emit the field read (a tuple position reads
      with `TupleGet`; a nested enum position reuses the 0.0.7 attempt
      chain); bind the result.
- [x] The assignment form (D33, all names pre-bound) lowers to field
      reads followed by ordinary assignments into the existing slots.
- [x] This card is one of B-T09's dependencies (`for (k, v)`; the other is
      A-T16, the loop-variable pattern slot).

> **As built**: `lower_destructure_stmt` evaluates the value once into a
> temp slot (`(a, b) = (b, a);` reads the outer names before any write), then
> reads one top-level position per `TupleGet` (`LoadLocal tmp; Const i;
> TupleGet`) and hands the element to `lower_subpattern_match` — the 0.0.7
> attempt discipline: a nested tuple recurses, an or-pattern tries its
> alternatives in order, an identifier stores with one `StoreLocal`. Both
> statement forms ride that one path (a `Bind` pattern carries fresh
> `BindingId`s, an `Assign` one the pre-bound targets, and
> `SlotAlloc::slot_for` is idempotent); the assign form's invariant — every
> name already owns a local slot — is checked up front by
> `check_destructure_targets`, because a violated invariant would silently
> allocate a fresh slot and swallow the write instead of failing.
>
> **Review round (folded into this card)**:
> - S1: a duplicated `#[test]` attribute on
>   `lower_choose_tuple_pattern_binds_each_position` (an attribute cannot be
>   duplicated, but only one took effect) removed.
> - S2: the generic `choose` tuple arm was a *second*, hand-rolled
>   projection (`TupleIs` + `TuplePayload` per position, binding-only
>   elements) on top of the destructuring path — the exact drift D6 warned
>   about. It now calls the same `lower_subpattern_match`, so the two routes
>   cannot diverge: the tuple subject is copied, matched, and consumed on
>   success; element patterns carry the only failure edge (a tuple has no
>   discriminant) and both it and a guard failure retry at the next test
>   point with the parked scrutinee intact. Consequence: nested element
>   patterns in `choose` (`when (1, b)`, `when ((a, b), c)`,
>   `when (Circle(r), n)`) lower instead of being staged — A-T10's
>   `UnsupportedFeature` gate and its `lower_nested_destructure_is_staged_for_a_t12`
>   test are gone, replaced by `lower_choose_tuple_with_a_literal_position_retries_at_the_next_arm`.
> - S3: the statement's failure edge now names the continuation instead of a
>   dedicated `Jump`-only dead block. The pattern is irrefutable by typeck
>   (`NonExhaustiveDestructure`), and the attempt chain's cleanup already pops
>   the failed subject back to the statement's entry depth, so the edge can
>   never be taken; `lower_destructure_binding_nested_tuple_reads_each_leaf`
>   pins it by asserting no block is unreferenced.
> - S5: the stale "nested element patterns are A-T12/A-T15" comments
>   (A-T10's record, `typed_hir`'s `Tuple` doc, the destructure call site) and
>   the statement path's claim to reuse the "nested enum / `Result` attempt
>   chain" were corrected.
>
> **Findings recorded, not fixed here**:
> - Typeck's `NonExhaustiveDestructure` admits only irrefutable positions
>   (an identifier, a nested tuple of them, an or-pattern of irrefutable
>   alternatives), so the recursion's refutable arms (literal / enum /
>   `Result`) are reachable only from a `choose` arm. The destructuring
>   statement therefore never exercises them — deliberate, and the reason the
>   `choose` path is the one that needed the retry point.
> - Typeck's tuple exhaustiveness is all-or-nothing per position
>   (`patterns_are_total`: every element pattern must be total), with no
>   joint coverage across positions: `choose` on `(Shape, int)` with
>   `when (Circle(r), n)` + `when (Point, n)` is *not* exhaustive and needs
>   `otherwise`, even though the two arms cover `Shape` jointly. Lowering
>   already retries correctly; widening the check is an A-T15/A-T08 question
>   (the same joint-coverage disjunct 0.0.9 D7 recorded for enums).

### A-T13 — Tuple invalid fixtures

- [x] `tests/typeck/invalid/tuple_eq.fln` (`EqNotComparable`).
- [x] `tests/typeck/invalid/tuple_tostring.fln` (`ToStrUnsupported`).
- [x] `tests/typeck/invalid/tuple_as_map_key.fln` (`MapKeyNotComparable`).
- [x] `tests/typeck/invalid/tuple_index_oob.fln` (`TupleIndexOutOfRange`).
- [x] `tests/typeck/invalid/tuple_bad_field.fln` (named access `t.x` — the
      diagnostic is the field-not-found form, not `TupleIndexOutOfRange`).
- [x] `tests/typeck/invalid/tuple_owned_in_map.fln`
      (`MapValueNotOwned`).
- [x] `tests/parser/valid/tuple_single.fln` (`(1)` is grouping, not a
      one-tuple — the fixture pins that `(1)` still *parses*, as `1`).
      **As built the file sits in `valid/`, not `invalid/`**: the invalid
      harness can only assert a parse *error*, whereas the point here is that
      `(1)` is accepted. The AST-shape pin — no one-element `TupleLit` — is
      the parser unit test
      `parse_paren_single_expr_is_grouping_not_one_tuple`; the fixture itself
      asserts no shape.
- [x] `tests/resolver/invalid/destructure_dup.fln` (`DuplicateBinding`).
- [x] `tests/resolver/invalid/destructure_mixed.fln`
      (`DestructureMixedNewExisting`).
- [x] `tests/typeck/invalid/destructure_refutable.fln`
      (`NonExhaustiveDestructure` — a refutable enum pattern in a
      destructuring binding).

> **Bookkeeping note**: the six typeck tuple fixtures and the destructuring
> fixtures landed with A-T07 / A-T08's pull-forward commits; A-T09's commit
> performed the sweep that checked them off. This card's own item,
> `tuple_single.fln`, is closed above — with the `valid/` path correction.
>
> **Related finding from A-T12 — resolved here** (this is the
> `tuple_single.fln` question, settled as **PLAN D34**). Pattern position
> groups exactly like value position: the parser collapses a one-element
> `(p)` to `p` (`parser/expr.rs`, `parse_constructor_pattern`'s `LParen`
> arm), so there is no one-element tuple pattern and no grouping node — the
> parentheses simply disappear. The A-T12 record's claim that
> `when ((1 | 2), b)` types the inner `(1 | 2)` as a 1-tuple against the
> element type is **not what the code does**: the inner parentheses collapse
> to the `Or` pattern, which the tuple element position accepts like any
> other recursive pattern. Pinned two ways — the parser unit tests
> `parse_paren_single_pattern_is_grouping`,
> `parse_or_pattern_inside_a_tuple_element` and
> `parse_one_element_tuple_pattern_is_error`, and a full-pipeline check: with
> an `(E, int)` scrutinee (`enum E { A, B, C }`), `when ((A | B), n)`
> matches `E.B` and binds `n`. A-T14 may therefore parenthesize or-patterns
> inside tuple elements freely; the earlier "must use the unparenthesized
> spelling" constraint was based on the superseded finding.
>
> **Card status: done.** The file-level pin is
> `tests/parser/valid/tuple_single.fln`; the shape pins are the parser unit
> tests named in the finding note above. Every other A-T13-listed
> fixture was already in place and is unchanged.
>
> **A-T13 review fixes (2026-12-13)** — the two-axis review found three of the
> notes above wrong and the parser/docs out of step on several points; the
> corrections follow.
>
> - **Fixture provenance (S1)** — the earlier "A-T07 / A-T08 pull-forward,
>   A-T09 swept" sentence is **superseded**. Actual provenance
>   (`git log --diff-filter=A`): five typeck tuple fixtures (`tuple_eq`,
>   `tuple_tostring`, `tuple_as_map_key`, `tuple_index_oob`,
>   `tuple_bad_field`) from A-T07 (`530be6e`); `tuple_owned_in_map` from A-T09
>   (`eddb690`); `destructure_dup` / `destructure_mixed` from A-T06
>   (`9e34ad0`); `destructure_refutable` from A-T08 (`c73fd8d`); and
>   `tuple_single.fln` from A-T13 itself (`fccd4b0`).
> - **"Pinned two ways" (S2)** — there was no full-pipeline test, and the
>   quoted program does not typecheck as written: `(A | B)` leaves `E.C`
>   uncovered, so the single arm needs `otherwise`. What is actually pinned:
>   the parser unit tests pin the AST shape, and the **typeck** exhaustiveness
>   behaviour is now pinned by `tuple_scrutinee_single_total_arm_is_exhaustive`
>   (accepts `when ((A | B | C), n)` without `otherwise`) and
>   `tuple_scrutinee_partial_single_arm_needs_otherwise` (rejects `(A | B)`
>   without `otherwise`) in `fleen-compiler/tests/typeck_integration.rs`. The
>   runtime match is `tests/e2e/valid/tuple_or_pattern.fln` (A-T14).
> - **`tuple_single.fln` wording (S3)** — corrected in the checklist item
>   above: the fixture asserts that `(1)` *parses*, not its AST shape.
> - **Pattern-position tuple grammar (F2/F8)** — `tuple_pattern` now accepts
>   the trailing comma the grammar always advertised (`when (a, b,)`), and
>   `(p,)` / `()` are now `TupleNeedsAtLeastTwoElements` at parse (they were
>   previously an `Expected` error and a zero-element `Pattern::Tuple`
>   respectively). Pinned by `parse_tuple_pattern_trailing_comma_ok` and
>   `parse_empty_tuple_pattern_is_error`.
> - **One-element destructuring (F1)** — `try_parse_destructure_stmt` now
>   requires a top-level tuple pattern, so `(a) = 1` is the ordinary
>   assignment `a = 1` (grouping on the target), which makes DESIGN §3.10's
>   "never reaches this form" true. Pinned by
>   `parse_grouped_single_pattern_lhs_is_not_destructure`.
> - **E-T08 status (S5)** — its two `[x]` items (tuple grammar, pattern
>   grouping) are committed with this change; `fccd4b0` had left them `[ ]`.

### A-T14 — Tuple valid e2e

- [x] `tests/e2e/valid/tuple_demo.fln` + `.expected`: construct, index,
      pass to a function, return from a function.
- [x] `tests/e2e/valid/tuple_pattern.fln` + `.expected`: `choose` over a
      tuple scrutinee with a nested enum pattern inside.
- [x] `tests/e2e/valid/tuple_destructure.fln` + `.expected`: the
      destructuring binding, both the Copy-tuple and owned-tuple paths.
- [x] `tests/e2e/valid/tuple_copy_vs_owned.fln` + `.expected`: `is_copy`
      behavior difference observable through a function that takes the tuple
      by value.
- [x] `tests/e2e/valid/tuple_or_pattern.fln` + `.expected`: the A-T13 S2
      runtime pin — a single total arm `when ((A | B | C), n)` over `(E, int)`
      needs no `otherwise` and selects the right value (split out of
      `tuple_pattern` by the A-T14 review).
- [x] `tests/e2e/valid/tuple_places.fln` + `.expected`: the A-T16
      `[(int, int)]` walk, plus the grouped nested read `(nested.0).1` the
      `nested.0.1` lexer gap forces (split out of `tuple_demo` by the A-T14
      review).

> **As built (2026-12-13)**: four fixture pairs under `tests/e2e/valid/`,
> picked up automatically by
> `fleen-vm/tests/e2e.rs::valid_programs_print_expected_output` (no harness
> change). Each program was also run through the real `fleen-vm` binary;
> `cargo test -p fleen-vm --test e2e` is green (74 valid fixtures at the first
> commit of this card; the A-T14 review added `tuple_places` and
> `tuple_or_pattern`, so the count is 76 — see the review round below).
>
> - **`tuple_demo`** — literal construction with and without the `(int, int)`
>   annotation, `t.0` / `t.1` positional reads, a Copy tuple passed by value
>   to `sum`, and tuples returned from `make` / `swap` then indexed.
> - **`tuple_pattern`** — `choose` over a `(Shape, int)` scrutinee with
>   nested enum patterns (`Circle(r)` / `Square(s)`) and an `otherwise`
>   fallback. The fixture's comment records why the split-across-arms version
>   needs `otherwise` (D10 + A-T10: per-position totality is all-or-nothing,
>   with no cross-arm composition).
> - **`tuple_destructure`** — `(a, b) = copy` on a Copy tuple and
>   `(n, s) = owned` on `(int, string)`; both sources are printed afterwards,
>   pinning D6's read-not-move rule (the A-T13 review's F3 fix). It also pins
>   the nested pattern `((x, y), z) = ((4, 5), 6)` promised by
>   `DESIGN.md §3.10`, and both D33 statement forms: the binding form and the
>   assignment form (a Copy swap and an owned `(n, s) = (s, n)`).
> - **`tuple_copy_vs_owned`** — the `is_copy` difference through by-value
>   functions: `(int, int)` is passed twice with no `move` and stays usable;
>   `(int, string)` is passed once with `move` and once through a `clone`.
>   The compile-time half — `move` on a Copy tuple is rejected
>   (`move is meaningless`) — stays out of the valid e2e; it is pinned by the
>   typeck unit test `ownership_move_of_copy_tuple` (the tuple itself) and by
>   the invalid fixture `tests/typeck/invalid/tuple_move_copy.fln`
>   (`// expect-typeck: MoveOfCopyType`). `MoveOfCopyType`'s scalar witness
>   remains `ownership_move_of_copy_type`, and
>   `struct_with_all_copy_tuple_field_is_copy` covers the declaration-level
>   conjunction through a struct field, not a bare tuple.
>
> **Integration gap found (unowned)**: `nested.0.1` cannot be spelled. The
> lexer reads `0.1` as a single `FloatLit` after the first `.`, so the parser
> reports `expected module path member, found 0.1` instead of a second
> positional access. The same gap hits `nested.0.0`. The workaround is
> grouping — `(nested.0).1` and `(nested.0).0` both compile and read the
> second position — and `tuple_places` pins that spelling. This card adds no
> lexer change: the gap needs its own decision (a lexer context rule or a
> documented restriction) rather than a test-only card.
>
> **A-T14 review round (2026-12-13)** — the two-axis review found one wrong
> coverage claim, two overloaded fixtures, and one workaround that was
> described but never written; the corrections follow.
>
> - **Coverage claim (S1)** — the earlier note said `move` on a Copy tuple was
>   "unit-tested for a tuple element" by the two tests above. It was not:
>   `ownership_move_of_copy_type` only exercises `n = 42`, and
>   `struct_with_all_copy_tuple_field_is_copy` moves a **struct** whose field
>   is a tuple. Added `ownership_move_of_copy_tuple` (unit) and
>   `tuple_move_copy.fln` (invalid fixture), and corrected the note.
> - **`tuple_demo` overloaded (S2)** — it carried A-T16's `[(int, int)]` walk
>   on top of the construction/index/pass/return concern. The walk moved to
>   its own fixture, `tuple_places`, which also pins the grouped nested read
>   `(nested.0).1` the lexer gap forces. A-T16's cross-reference still holds:
>   the walk exists, and the bare loop variable stays A-T16's job.
> - **`tuple_pattern` overloaded (S3)** — the A-T13 S2 runtime pin (the single
>   total arm `when ((A | B | C), n)` over `(E, int)`) moved to its own
>   fixture, `tuple_or_pattern`; `tuple_pattern` is the nested-enum-pattern
>   fixture the card asked for.
> - **Unused workaround note (S4)** — the gap paragraph claimed "the fixtures
>   bind the inner tuple first (`pair = nested.0; pair.1`)", but no fixture
>   did. `tuple_places` now pins both spellings (the `pair` rebinding and the
>   grouped `(nested.0).1`), and the paragraph states the workaround that is
>   actually pinned.
> - **No e2e for the D33 assignment form (S5)** — `(a, b) = (b, a);` was only
>   a resolver fixture. `tuple_destructure` now pins both forms (a Copy swap
>   and an owned swap) with their values printed.

### A-T15 — 0.0.7 pattern regression (tuple must not break choose) — **DONE**

- [x] The full existing `choose` exhaustiveness suite stays green.
- [x] A tuple pattern's arity must not leak into enum exhaustiveness (an
      `enum` scrutinee's arms are unaffected by tuple pattern presence
      elsewhere in the same function).
- [x] A tuple pattern nested inside an enum payload pattern
      (`when Ok((a, b))`) works — the 0.0.7 nested-pattern rule extended to
      tuples.

> **As-built (2026-12-14)**: bullets 1 and 2 held on arrival — the whole
> `choose` suite (`fleen-compiler/tests/typeck_integration.rs`, the e2e
> `choose`/`enum`/`nested_pattern`/`or_pattern`/`result_choose_*`/`tuple_*`
> fixtures) is green and unchanged, and arity is a *type* fact (`Type::Tuple`),
> so a tuple pattern arm can only meet a tuple scrutinee: on an enum
> scrutinee it is `PatternTypeMismatch` (message: `` `tuple` pattern requires
> a matching scrutinee, found `Wrap` ``), on a tuple it is `ArityMismatch`.
> Bullet 2 is now pinned by `tests/e2e/valid/tuple_arity_no_leak.fln`, which
> runs a 2-element tuple `choose`, a 1-payload, a 3-payload and a zero-payload
> variant `choose` in **one function body** (`main` itself) and needs no
> `otherwise` anywhere.
>
> Bullet 3 held per arm — `when Ok((a, b))`, `when V((a, b))`,
> `when D(((a, b), c))`, and or-patterns inside tuple elements all worked —
> but the card found a real **regression the tuple feature introduced**: the
> 0.0.9 D7 joint-coverage engine treated a tuple-typed payload position as an
> opaque non-enumerable atom, so
> `when V((Some(x), None))` + `when V((None, Some(y)))` +
> `when V((Some(x), Some(y)))` + `when V((None, None))` was rejected as
> non-exhaustive although the same product spelled as two payload positions
> (`Pair<Option<int>, Option<int>>`) was accepted. A tuple made an existing
> 0.0.9 check **stricter** than before the feature — the exact thing this card
> exists to prevent.
>
> - **Fix**: `pattern_rows_cover` gained a `Type::Tuple` arm. A tuple is a
>   product, so a tuple position splits like a payload product: the row's
>   tuple pattern contributes one column per element and the element types
>   become the next columns; a wildcard-headed row contributes wildcards; any
>   other head cannot match and is dropped. The split stays **correlated** (the
>   engine's soundness property is untouched — per-position totality is still
>   never the verdict), and it terminates because a split replaces one
>   position with structurally smaller element types (recursive types are
>   banned).
> - **Tests**: `tuple_payload_position_composes_in_joint_coverage` (accepts
>   the four complementary arms), `tuple_payload_position_cross_gap_is_rejected`
>   (the soundness pin — `(Some, None)` + `(None, Some)` pools a binding per
>   position and must stay rejected; also
>   `tests/typeck/invalid/tuple_payload_cross_gap.fln`), and
>   `tuple_pattern_nested_in_enum_payload_is_total` (the per-arm rule,
>   bullet 3) in `fleen-compiler/tests/typeck_integration.rs`.
> - **e2e**: `tuple_payload_coverage.fln` (all four combinations at runtime
>   plus the zero-payload sibling) and `tuple_in_enum_payload.fln` (the nesting
>   matrix: enum payload, `Result` payload, or-pattern inside a tuple element).
>
> **Deliberately unchanged** (D10 as built): a **tuple scrutinee** still has no
> cross-arm composition — `choose` on
> `((Option<int>, Option<int>), int)` with the four complementary arms is still
> rejected and still needs `otherwise`. The new arm only widens coverage for
> tuple positions **inside** an enum variant's payload product; the top-level
> tuple-scrutinee rule is D10's and is untouched. Both behaviours are pinned
> (`tuple_scrutinee_*` and the `tuple_pattern.fln` e2e comment).
>
> **Adjacent finding, not this card's** (recorded, unowned): the **`Result`**
> branch of `check_exhaustiveness` still uses only `patterns_are_total`, never
> the coverage matrix, so a `Result` whose payload nests a constructor product
> rejects complementary arms: both
> `Result<(Option<int>, Option<int>), string>` with
> `Ok((Some(a), None))` + `Ok((None, Some(b)))` and the *pre-existing*
> `Result<Pair<Option<int>, Option<int>>, string>` with the same split report
> `missing Ok`. The second case predates board A entirely (0.0.9 D7 wired the
> matrix into the enum branch only), so this is **not** a tuple regression —
> tuples are consistent with the `Result` branch's existing posture
> (`Ok((a, b))` binds and is total; a split across arms is not composed).
> Widening the `Result` branch is a separate decision and was deliberately not
> folded into a regression card.

> **Review round (2026-12-14, fixes `c2417aa` + this commit)**: five findings,
> all fixed.
>
> - **S1 — the bullet-2 fixture did not test what the record claimed.** The
>   as-built said `tuple_arity_no_leak.fln` ran all four `choose`s "in one
>   function body"; the file actually split them across four helper
>   functions (`from_pair` / `from_triple` / `from_single` / `from_tuple`),
>   each seeing a fresh state — which is precisely the leak the bullet exists
>   to catch. The fixture was rewritten to put every `choose` in `main`
>   itself (it compiles and prints `12 / 77 / 123 / 11 / -1 / 0 / 0`), and its
>   own header comment — which repeated the false claim — was corrected.
>   The record above now says "one function body (`main` itself)".
> - **S2 — an unreachable branch described as reachable.** The tuple split's
>   comment said a mismatched-arity row "cannot match and is dropped"; the
>   arity case is caught earlier as `ArityMismatch` (`expected 2 arguments,
>   found 3`), so the guard is a defensive total match. Comment corrected.
> - **S3 — a self-contradictory spec line.** `docs/BYTECODE.md` §5.23 said
>   the projection opcodes are "neither a v10 trigger on its own — only
>   `TupleNew` triggers v10" *and* "both are rejected in v1–v9 modules".
>   Those cannot both hold. The rule that survives is **the trigger set equals
>   the verifier's gate set**; the spec line was corrected.
> - **S4 — a real regression the tuple feature introduced (found by this
>   review, not by the card).** `is_v10_trigger` matched `TupleNew` only,
>   while `fleen-verify`'s `V10_OPCODES` gates all four tuple opcodes. A
>   module whose only tuple use is a **pattern** (`TupleIs` / `TuplePayload`,
>   no `TupleNew` — a tuple arriving as a parameter) therefore encoded as v9
>   and verify rejected its own bytecode:
>   `verify: FAIL: opcode 0xa9 at pc 80 requires bytecode v10, module is
>   v1–v9`. The trigger now mirrors the gate set; the premise that pinned the
>   old behaviour ("cannot arise from source") was false, and the unit test
>   `tuple_projection_opcodes_alone_lift_the_module_to_v10` (renamed) now
>   pins the lift. e2e: `tests/e2e/valid/tuple_pattern_only_module.fln`.
> - **S5 — record accuracy.** The `PatternTypeMismatch` claim now quotes the
>   user-facing message; the `Result` adjacent-finding's scope was narrowed
>   to what `check_exhaustiveness` actually does (`is_wildcard()` accepts any
>   `Ident` named `_` or `otherwise`, and `collect_variant_rows` contributes
>   no row for a bare binding head, so the matrix only ever runs on rows the
>   per-arm rule already rejected).

### A-T16 — `for` loop-variable irrefutable-pattern slot (D17)

> The gap A-T04's and A-T06's records name: B-T09's `for (k, v)` has no other
> owner. The bare-ident form and the 0.0.3 lowering stay as they are; this
> card adds the pattern alternatives and threads them through the phases.

- [x] Parser: `for_binding = ident | irrefutable_pattern`, where
      `irrefutable_pattern = "_" | tuple_pattern` (the A-T02 EBNF rule). A
      refutable pattern (a literal, an enum pattern) at the loop-variable
      position is a parse error, not a typeck one — the loop head has no
      `choose` attempt chain to fail inside.
- [x] AST: the loop-variable slot accepts the pattern shape (the ident slot
      gains the alternatives; no new statement or expression node).
- [x] Resolver: each pattern name joins the fresh per-iteration loop scope
      exactly as the ident form does today (`resolve_for_expr`), and is
      **immutable** — the 0.0.3 D4 loop-variable posture, deliberately not
      D33's mutable statement-binding rule.
- [x] Typeck: each bound name takes its element type from the iterable's
      element type (`T` for `[T]`, the tuple element for `(k, v)`, `unit`
      for `_`); a pattern the element type cannot satisfy is `ArityMismatch`.
- [x] Lower: destructure each element into the per-iteration slots in the
      A-T10 `TuplePayload` discipline, so the body sees plain bindings.
- [x] Valid fixtures: `tests/parser/valid/for_pattern.fln`,
      `tests/resolver/valid/for_pattern_scope.fln`; e2e coverage arrives with
      B-T09 (`map_entries_for.fln`) and A-T14
      (`tests/e2e/valid/tuple_places.fln`, the `[(int, int)]` walk — landed
      with the A-T14 review, which moved it out of `tuple_demo`).

> **As-built (2026-12-15)**: the card is done, and **bullet 1's parser rule
> was wrong for this repo** — A-T02 had already settled the opposite
> (`SYNTAX.ebnf` §`irrefutable_pattern = constructor_pattern`, and
> `parse_irrefutable_pattern` in `parser/expr.rs` parses the *full* pattern
> shape on purpose: "the parser deliberately does not decide which shapes are
> irrefutable … typeck reports `NonExhaustiveDestructure`"). The loop head
> therefore parses `for Some(a) in xs` and typeck rejects it — one diagnostic
> kind for both pattern sites, and no second refutability rule to keep in
> sync with the first. The card's `"_" | tuple_pattern` alternative is
> superseded, not implemented.
>
> - **Parser / AST**: `ExprFor.var: String` → `binding: Box<Pattern>` (boxed
>   because `Pattern::Literal` carries an `Expr`, which closes a type cycle
>   through `Expr::For`); `Pattern` gained `Display` (the `Expr` printer needs
>   it). `for x in …` keeps parsing exactly as before.
> - **Resolver**: `ExprForHir.binding: PatternHir` replaces
>   `var` + `var_binding_id`; `resolve_for_binding` now runs the ordinary
>   pattern walk against a **new `PatternSite`** (`ChooseArm` | `LoopBinding`),
>   which is the one thing the sites disagree on: mutability. `LoopBinding`
>   is immutable (D4), `ChooseArm` is D33's mutable statement binding — the
>   split the card's bullet 3 asked for, now explicit instead of implied.
>   **`_` declares nothing** (new in this card): a wildcard is not a name, so
>   `for (_, _)` is not a `DuplicateBinding` and no body can read it. The rule
>   lives in `declare_pattern_binding` (ids are still allocated so lower has
>   a slot for the discarded position), and it is the same rule §3.10's
>   statement form needed.
> - **Typeck**: the slot is typed by `typeck_pattern_inner` against the
>   iterable's element type, guarded by the destructuring statement's two
>   layers (A-T08/A-T10): the syntactic `pattern_is_refutable` gate
>   (`NonExhaustiveDestructure`, reported on the pattern span) and the
>   post-typing `typed_pattern_has_variant_position` gate (a bare zero-payload
>   variant reclassified against the element type — a variant test, not a
>   binding). Arity mismatch rides the shared `ArityMismatch` from the
>   element walk, so `for (a, b, c) in [(1, 2)]` is diagnosed once.
> - **Lower**: the element is destructured with
>   `lower_subpattern_match` — the same walk `lower_destructure_stmt` uses —
>   with `FailEdge { on_fail: cont, extra_below: 0 }`; a bare `Ident` keeps
>   the direct `StoreLocal` path, so **the ident form's instruction stream is
>   byte-identical to 0.0.3–0.1.0** (the two lower instruction-by-instruction
>   tests are unchanged and green). Slots come from the existing
>   `collect_pattern_slots` walk.
> - **Fixtures**: `tests/parser/valid/for_pattern.fln` (ident / tuple /
>   nested tuple / `_` in the head), `tests/resolver/valid/for_pattern.fln` +
>   `for_pattern_scope.fln` (per-iteration scope, a second loop on the same
>   names, `_` positions), `tests/resolver/invalid/for_pattern_dup.fln`
>   (`for (a, a)` → `DuplicateBinding`), `tests/typeck/invalid/
>   for_pattern_refutable.fln` and `for_pattern_tuple_refutable.fln`
>   (`NonExhaustiveDestructure`), and the e2e
>   `tests/e2e/valid/tuple_for_pattern.fln` + `.expected` — a `[(int, int)]`
>   walk, a nested `((int, int), int)`, `_`-position drops, a helper taking
>   `[(int, int)]` (empty-array element inference and `move`), an enum
>   payload bound as a tuple element, and the `for _ in [1, 2]` wildcard
>   idiom. `tests/resolver/invalid/for_loop_var_assign.fln` still fails on the
>   immutable loop variable (the D4 posture the mutability split preserves).
> - **Review finding (dropped, recorded)**: the first cut added an
>   `IncompleteDestructurePattern` typeck error for a pattern that binds no
>   name (`for _ in xs`). It was **wrong**: `for _ in range(4) { … }` is the
>   0.0.3 "repeat an effect" idiom, used by five existing VM channel tests
>   (`fleen-vm/src/tests.rs`) — the new error turned them red. A pattern that
>   binds nothing is legal; `pattern_binds_a_name` and the error kind were
>   removed rather than the tests rewritten. The wildcard's *real* bug was the
>   duplicate-binding one above, which the resolver fix covers.

> **Review round (2026-12-16)**: two-axis review, all actionable findings
> fixed.
>
> - **Spec gap — `ArityMismatch` had no loop-head fixture.** Bullet 4 names
>   `ArityMismatch` for a pattern the element type cannot satisfy, but the
>   card's fixture list exercised only `NonExhaustiveDestructure`. Added
>   `tests/typeck/invalid/for_pattern_arity.fln` (`for (a, b, c) in [(1, 2)]`
>   → `ArityMismatch`), pinning the shared element walk at this site.
> - **Scope extension — `_` declares nothing is cross-site, now pinned.** The
>   resolver rule touches the choose-arm and destructuring-statement sites
>   too (the as-built records it as the §3.10 rule); a dedicated fixture
>   `tests/resolver/valid/wildcard_binds_nothing.fln` pins `when (_, _)` and
>   `(_, _) = (1, 2);` as non-duplicates at those sites.
> - **Standards (smells)**: inlined the pure-delegating
>   `parse_irrefutable_pattern` into `parse_for` (with its irrefutability
>   note); extracted `write_patterns_joined` for the three repeated
>   comma-joined `Display for Pattern` arms; `Pattern::TypeGuard` now renders
>   `{ty}` (Display) instead of `{ty:?}` (Debug); collapsed the four
>   duplicated `NonExhaustiveDestructure` error constructions into
>   `reject_refutable_destructure`; dropped the no-op `new_mutable` rename in
>   `declare_pattern_binding`. Behaviour unchanged (ident-form lowering and
>   all prior fixtures green).

---

## Board B — Map mutable write + iteration (9 cards)

### B-T01 — Decision recap: `m[k] = v` (D13–D16)

- [x] Confirm D13 (upsert), D14 (place requirement), D15 (no `Result` on
      write), D16 (value-slot ownership rule) are complete.
- [x] Confirm the breaking-set does **not** include `m[k] = v` (it is new
      syntax, additive).

> **Recap audit (this card)**: all four decisions are **complete** — every
> one has a rule the implementation can follow. D13 and D16 stand as
> decided (D16 with a diagnostic-name correction only, no rule change);
> D14 and D15 were **corrected in PLAN.md** because their stated rationale
> contradicted the code. Every check below names the probe that produced it
> (`fleen-vm` runs of throwaway `.fln` files under `/tmp`, not committed
> fixtures — this card adds no source and no test).
>
> - **D13 (upsert) — confirmed, and already implemented in the rule it
>   will reuse.** `NewMap`'s duplicate-key path (`fleen-vm/src/vm.rs`, the
>   `if !data.contains_key(&key) { order.push(k) }` guard) and
>   `builtin_map_insert` already give exactly D13's semantics: present →
>   overwrite in place, absent → append at the tail, one `order` entry per
>   key. Probe: `m = map { "a" -> 1, "a" -> 2 };` compiles and runs (the
>   duplicate literal key overwrites in place, no second `order` entry —
>   the D8 consistency rule). B-T06's VM arm is therefore a re-application
>   of an existing rule against a map popped off the stack, not a new
>   semantic.
> - **D14 (place) — corrected.** As written it demanded a *mutable*
>   local/global and cited the struct field-write rule, but that precedent
>   deliberately ignores `const` (`BYTECODE.md` §5.12: "writes in place, so
>   the `StoreGlobal` `mutable` gate does not apply"). Probed and legal
>   today: `const a = [1, 2]; a[0] = 9;`, `const p = P { x: 1 }; p.x = 9;`,
>   a global `const` array write, and a global `const` struct field write —
>   all compile and print the written value. Requiring mutability only for
>   the map form would be an unprincipled inconsistency, so the qualifier
>   is dropped and D14 now states place-ness.
>   What D14 actually rejects is a **non-bare receiver**, and the resolver
>   already rejects every such shape as `invalid assignment target`:
>   `mk()["a"] = 2` (call base), `p.m["a"] = 2` (field base),
>   `mm["a"]["b"] = 2` (chained index), `p.q.r["a"] = 2` (chained field)
>   and `deref_ptr p[0] = 2` (pointer base) — all five probed. `ref`
>   parameters are rejected separately (`AssignToRefParam`, also probed).
>   **D14's stage was undefined and is now settled in PLAN.md**: the five
>   shapes are *resolver*-stage, so B-T03 **re-attributes** the existing
>   `InvalidAssignmentTarget` to `MapIndexAssignNonPlace` rather than
>   re-detecting the shape; typeck's share is only the two receiver kinds
>   the resolver lets through (`const m = map {…}; m[k] = v` and a by-value
>   map parameter), which today report the generic `InvalidOperand { op:
>   "index assignment" }` — both probed.
> - **D15 (no `Result`) — confirmed in intent, corrected in rationale.**
>   The write produces no value, as decided. But the cited "`ArrSet`'s
>   posture" precedent is wrong: `ArrSet` is an expression yielding
>   `unit` — probed, `x: unit = a[0] = 7;` compiles and prints `7`, while
>   `x: int = a[0] = 7;` is `type mismatch: expected `int`, found `unit``.
>   The map write is instead specified as **statement-only**. That is a
>   deliberate divergence and it needs to be *implemented*, not inherited.
>   "Statement-only" is **two** rules and the earlier text named only one:
>   (1) a **consumed** write is an error — `x = m[k] = v;` — owed by
>   **B-T03**; (2) an **unobserved** write is an error — `m[k] = v;` as a
>   bare expression statement — owed by **B-T04**. Rule 2 has no mechanism
>   to inherit: the array form's `unit` is discarded by `typeck_stmt`
>   without a look, so "statement-only" ≠ "discardable" (the
>   `PartialApplicationDiscarded` guard is the precedent for rejecting a
>   discarded value, not the default). Without rule 2 the feature would
>   have **no legal source form** — the only spelling left is the one
>   rule 1 forbids.
> - **D16 (value slot) — confirmed, diagnostic name corrected.** The
>   `V`-slot rule is enforced for every container position — probed as a
>   parameter (`map<string, Future<int>>`, `map<string, ptr<int>>`), a
>   global, a struct field and a return type, each rejected. But the
>   rejecting diagnostics are `ChannelNotStorable` / `FutureNotStorable` /
>   `PtrNotStorable`; `MapValueNotOwned` is the **tuple** rule's kind
>   (board A D9), and `check_map_value_storable` judges D9 *before* the
>   seal precisely so a tuple reports `MapValueNotOwned` in every case —
>   probed: `map<string, (channel<int>, int)>` reports `MapValueNotOwned`
>   and never `ChannelNotStorable`.
>   D16 named the wrong one for the non-tuple case. Consequence for
>   B-T04: **no new `V`-slot check is needed at the write site** — a map's
>   `V` is fixed at its type, so a write site always has a `V` to seal.
>   **But the invariant is "the annotation seals every map type
>   position", not "the literal rejects the V"** (corrected in PLAN.md):
>   probed, an **annotated empty** literal passes its own site (no
>   literal-site error) and the seal comes only from `convert_type`'s
>   annotation walk — `const g: map<string, channel<int>> = map {};` and the
>   local spelling each report `ChannelNotStorable` **twice** — while a bare
>   `m = map {};` is `CannotInferMapType`. B-T04's `MapValueNotOwned`
>   mention in the ticket body is thereby superseded.
> - **Seal diagnostic counts — recorded so B-T04 does not assume one.**
>   Probed: a `map<string, channel<int>>` return type reports the seal 3×,
>   a parameter 2×, a struct field 2×, a global 2×, an annotated local 2×;
>   the existing `tests/e2e/invalid/map_value_channel.fln` (non-empty
>   literal in `main`) reports it 1×. The write form adds a third site.
> - **Breaking set — confirmed empty for this feature.** `m[k] = v` is new
>   syntax, and `map` was already a reserved word as of 0.0.11 D1, so no
>   identifier can change meaning. D13–D16 introduce no source break; the
>   only 0.1.0 breaks remain `select` reserved (D29) and the four escapes
>   becoming valid (D18).
> - **Dependencies confirmed present**: the array index-assign path
>   (`AssignIndex` → `typeck_assign_index` → `ArrSetLocal`/`ArrSetGlobal`)
>   and the map value machinery both exist, so B-T03–B-T06 are an extension
>   of working code, not new substrate. *(Correction: the earlier draft of
>   this note named `MapCell`/`MapKey`/`NewMap` as if they were a `MapSet`
>   substrate — `MapCell` and `MapKey` are `fleen-vm` runtime types
>   (`value.rs`), and `NewMap` is the literal's codegen opcode; the write
>   opcode `MapSet` does not exist yet, which is B-T05/B-T06's work.)*
>
> *Nothing in this card changed compiler behavior; the three PLAN edits are
> decision-text corrections (D14, D15, D16).*

### B-T02 — Decision recap: `std.map.entries` + tuple (D17)

- [x] Confirm D17 (`entries` returns `[(K, V)]`, the ninth `std.map`
      intrinsic; `for x in m` stays 0.1.1).
- [x] Confirm the `for` loop-variable irrefutable-pattern slot (board A
      dependency) is the mechanism, not a `for`-over-user-type protocol.

> **As-built (2026-12-17)**: both bullets confirmed **by probe**, not by
> reading. D17 is sound, but D17's `entries` row is not self-sufficient on
> the compiler side: one thing the card and B-T07 leave unsaid is the
> `rewrite_type` gap (below), and five behaviors are pinned here so the
> downstream cards do not rediscover them. **Nothing in this card changes
> compiler behavior** — the throwaway rows and the throwaway rewriter arm
> used for the probes were all reverted, and the tree is byte-identical
> before and after it.
>
> - **D17 stands as written, modulo the rewriter arm below.** `entries` is a
>   single-argument schematic intrinsic (`fleen-compiler/src/typeck/builtins.rs`,
>   the `std.map.keys`-shaped `Schematic` arm), so B-T07 adds a table row plus
>   a VM arm — the ninth entry, as decided. No opcode, no lowering change (an
>   `Intrinsic` falls through `lower`'s arm to an ordinary `Call`). One
>   subtlety the "ninth entry" gloss hides: its *return* type `[(K, V)]` puts
>   a tuple inside an array — a composite no existing `std.map` row builds —
>   and that is what forces the `rewrite_type` arm below.
> - **The mechanism is the A-T16 slot, and only that.** The `for`-over-user-
>   type protocol is *not* involved: the iterable is a plain `[(K, V)]`, the
>   0.0.3 `for`-over-`[T]` path. `for x in m` still reports the 0.0.3
>   iteration error ("cannot iterate type `map[string, int]` with `for`: the
>   iterable set is `[T]` and `Range` …") and stays 0.1.1. The *runtime*
>   behaviors (walks insertion order, an empty map's body never runs, `es[i].j`
>   reads the tuple elements) were confirmed **by run with the rewriter arm
>   in the tree as well** (row + VM arm + the arm, all reverted after):
>   `map { "b" -> 2, "a" -> 1 }` prints `b=2` then `a=1`, `map { true -> 1,
>   false -> 2 }` prints `true1`/`false2`, and an empty map's loop body runs
>   zero times.
> - **The D17 path needs the `rewrite_type` `Type::Tuple` arm, which B-T07 owns**
>   (correcting the earlier "recorded for B-T07" attribution). Without it,
>   `for (k, v) in std.map.entries(m)` over a plain `map[string, int]`
>   fails to type-check: `argument 1 type mismatch: expected `string`, found
>   `?T0`` — the schematic substitution never rewrites `Type::Tuple` (no
>   `Tuple` arm in `rewrite_type`, `fleen-compiler/src/typeck/typed_hir.rs`),
>   so the return type keeps its type variables. Adding the one arm makes the
>   same program reach the VM (probed). This is *the* gap, not an A-T11-lane
>   side note: it gates D17's own `for (k, v)` path, so it is a bullet of
>   B-T07's card (next), not of the later tuple-lane cards. A tuple-valued
>   `V` (`m: map<string, (int, int)>`) is the same root cause and is likewise
>   closed by that arm.
> - **`std.map.entries` must be imported, like every `std.map` name.**
>   Probed: `import std.io;` + `std.map.entries(m)` is `undeclared variable
>   `std`` (two of them — the call and the `es` binding). B-T09's fixtures
>   therefore carry `import std.map;`.
> - **A wrong-arity pattern in the head is `ArityMismatch`.** Probed: `for
>   (a, b, c) in std.map.entries(m)` (a `[(string, int)]` element) reports
>   `expected 2 arguments, found 3` — the A-T16 element walk, unchanged by
>   the tuple being an intrinsic's return type.
> - **`[(K, V)]` is neither printable nor comparable.** `es as string` on
>   the entry list is `unsupported cast: cannot cast `[(string, int)]` to
>   `string`; 0.0.2 only supports scalar → string casts …` (A-T08's D8
>   rule). B-T09's fixtures print `k` / `v` element-wise inside the loop,
>   never the list itself.
> - **`std/map.fln` carries no declarations** (24 lines, all comment), so
>   B-T07's "documentation gains the `entries` entry" lands in the header
>   block where the eight are listed.

### B-T03 — Parser: assignment LHS with an index suffix

- [x] The assignment LHS accepts `expr[index] = rhs;` where `expr` is a
      place. Reuses the `AssignIndex` path (`fleen-compiler/src/lower/
      slots.rs`); the parser emits `AssignIndex { target, index, rhs }`.
- [x] The array case `a[i] = v` is unchanged (existing behavior); the map
      case is dispatched by the target's type at typeck.

> **Added by B-T01**: D15 makes the map write **statement-only** (no
> `unit` value), which is a deliberate divergence from the array form —
> `ArrSet` *is* an expression and `x: unit = a[0] = 7;` binds `x: unit`
> today (probed; `x: int = a[0] = 7;` is `type mismatch`). This card owes
> **rule 1 of two**: reject a map index-assign whose value is **consumed**
> (`x = m[k] = v;`, an argument, a tail expression). Nothing in the parser
> distinguishes the two today, because map index-assignment does not exist
> yet — the check is new work this card owes, not existing behavior it
> must preserve. **Rule 2 — the unobserved `m[k] = v;` statement — is
> B-T04's** (see D15's correction in PLAN.md); it is not inherited, because
> `typeck_stmt` discards a statement's `unit` without a look.

> **As-built (2026-02-14)** — the rule-1 guard landed as a *positional*
> check, not a per-site one. The first cut repeated a
> `matches!(… MapIndexAssign …)` test at six call sites (two binding
> paths, three call-argument loops, the enum-constructor loop) and still
> missed every value position those sites do not own. It now lives in one
> place: `typeck_expr` wraps the checker and rejects a `MapIndexAssign`
> result, while `typeck_stmt_expr` (used only by `typeck_stmt` and
> `typeck_item`) is the statement position that skips the guard. Any new
> value position is covered by construction.
>
> **The resolver re-attribution was withdrawn.** The first cut moved
> `InvalidAssignmentTarget` → `MapIndexAssignNonPlace` in `resolve_assign`
> via a shape test (`map_access_kind`). The resolver has no types, so that
> test also fired on non-bare **array** bases: `a = [[1, 2]]; a[0][0] = 9;`,
> `deref b[0] = 9;` and `deref_ptr p[0] = 9;` all reported the map message
> instead of `invalid assignment target` — a regression pinned by no
> fixture. It was also incomplete in the other direction (2 of 5 D14
> shapes: `p.m["b"]` and `mk()["b"]` still fell through to the generic
> message). The resolver now keeps the generic verdict for every non-bare
> base, and the three array shapes have fixtures
> (`array_index_assign_{nested,box_base,ptr_base}`). The map-specific
> diagnostic is left to a stage that knows the receiver's type — see
> B-T04.
>
> **D15 rule-1 fixtures** (`tests/e2e/invalid/`): `map_write_consumed`,
> `map_write_call_arg`, `map_write_tuple_elem`, `map_write_array_elem`,
> `map_write_map_value`, `map_write_struct_init`, `map_write_box`,
> `map_write_unit_annot` (all `MapWriteConsumed`), plus
> `map_write_tail_int` (a declared `int` return — `type mismatch`).
> `map_write_unit_annot` records the corrected rule: `x: unit = m[k] = v;`
> is a consumption too, so the old `expected`-based test (which let a
> `unit` annotation through) was wrong and is gone.
>
> **Still open for B-T04**: the bare `m[k] = v;` statement. Three shapes
> reach lower and report `unsupported feature: map write lowering
> (MapSet)` today — the bare statement, an assignment-shaped block tail
> (`{ m[k] = v }`, which the parser demotes to a statement), and an
> `if`-arm tail. That is rule 2, not a rule-1 leak.
>
> **`AsyncGlobalWrite` in the map branch is parity, not creep**: the array
> path already rejects a global element write inside an async body
> (`in_async_context` + `global_ids`), and 0.0.4 D5's borrow-free async
> rule applies to a global map identically.

### B-T04 — Typeck: place check + the statement-only rule

> **Superseded wording (B-T01)**: two bullets below were written against
> the pre-correction D14/D16 text and no longer match PLAN.md. See the
> note after the bullets; the corrected obligations are those. The card's
> title also drops `MapValueNotOwned` (it is board A's tuple kind).

- [x] The map-case write checks the target is a **place** (bare local /
      global binding); otherwise `MapIndexAssignNonPlace` (D14).
      **As-built note (B-T04)**: the place check is the resolver's shape
      rule plus a typeck verdict. The resolver hands every non-bare index
      receiver to typeck as `ExprHir::AssignIndexNonPlace` (receiver /
      index / rhs resolved; box and pointer bases too, since
      `deref b[k] = v` parses as `deref (b[k])` and arrives as
      `Deref(Index(..))`); typeck types the receiver and reports
      `MapIndexAssignNonPlace` when it is a map (or the chained map read's
      `Result[map, string]` base), `InvalidAssignmentTarget` otherwise —
      `const m` and a by-value map parameter are places (D14's corrected
      reading), so they write normally. The `ref` parameter base stays
      `AssignToRefParam` (resolver). Probed: all five D14 shapes plus the
      box base give the map message for a map receiver and
      `invalid assignment target` for an array one.
- [x] The value-slot rule extends to the write: `Future` / `channel` /
      `ptr` values are `MapValueNotOwned` (D16).
      **As-built note (B-T04)**: inherited by construction (see the bullet
      2 note below); no new `V`-slot check.
- [x] The key type is re-checked against the whitelist (the write cannot
      introduce a non-whitelist key).
      **As-built note (B-T04)**: already owned by B-T03's
      `typeck_assign_index` map branch — the index is unified against the
      declared `K` (`map_write_map_key_index` fixture).
- [x] A map index-assign that is **not** consumed by anything is rejected
      (D15's statement-only rule 2 — the bare `m[k] = v;` statement).
      **As-built note (B-T04)**: `TypeckErrorKind::MapWriteDiscarded`,
      raised by `typeck_stmt` when the statement has a trailing `;` and by
      `typeck_item` for a top-level write. The demoted block-tail statement
      (`{ m[k] = v }`, `if`-arm tail, no `;`) stays legal — the one source
      form rules 1 and 2 leave; it is what reaches lower (B-T05).

> **Corrected by B-T01** (after the bullets above were written):
>
> - **Bullet 1, "mutable local / mutable global"** — D14 no longer requires
>   mutability (field and element writes ignore `const`; see D14's
>   correction). The check is **place-ness** only: a bare local (by-value
>   parameter included) or a global. **This card owns only half of it.**
>   The non-bare-receiver shapes (`foo()[k]`, `p.m[k]`, `m[k][k2]`,
>   `p.q.r[k]`, `deref_ptr p[k]`) never reach typeck — the resolver's
>   `resolve_assign` requires a bare `Expr::Ident` and reports
>   `InvalidAssignmentTarget` first (all five probed). **Corrected by the
>   B-T03 review**: B-T03 was to re-attribute that one diagnostic to
>   `MapIndexAssignNonPlace` in the resolver, but the resolver has no types,
>   so it cannot tell a non-bare *array* base from a map one — built that
>   way it mislabelled three array shapes and still missed two of the five
>   map shapes. The re-attribution is **this card's** work and needs the
>   receiver's type. What is genuinely typeck's here is those five shapes
>   plus the **two receiver kinds the resolver lets through** (`const m`
>   and a by-value map parameter), which report the generic
>   `InvalidOperand { op: "index assignment" }` today — both probed. Do not
>   re-derive place-ness in typeck; reuse the resolver's shape verdict.
> - **Bullet 2, `MapValueNotOwned`** — wrong diagnostic for the non-tuple
>   case. `MapValueNotOwned` is the **tuple** rule (board A D9). A bare
>   `Future` / `channel` / `ptr` in `V` reports `FutureNotStorable` /
>   `ChannelNotStorable` / `PtrNotStorable`, which is what
>   `check_map_value_storable` does today (probed). **B-T04 adds no new
>   `V`-slot check**: a write site always has a `V` to seal, and the
>   annotation already seals every map type position. This bullet closes as
>   "inherited by construction" rather than as new work — which also
>   settles the A-T09 cross-card note.
> - **Bullet 4, statement-only rule 2 (new, this review).** D15's
>   statement-only-ness is two rules and B-T03 carries only rule 1 (the
>   *consumed* write). This card carries rule 2: a bare `m[k] = v;`
>   expression statement must be rejected. Nothing inherits it —
>   `typeck_stmt` discards a statement's value without inspecting it (the
>   `PartialApplicationDiscarded` guard is the precedent for *adding* such
>   a rejection). The two rules together must leave exactly one legal
>   source form; without rule 2 the only legal spelling would be the one
>   rule 1 forbids.
> - **Fixture expectations (from B-T01's probes).** The seal reports **more
>   than once** per bad `V`: a `map<string, channel<int>>` return type 3×,
>   a parameter 2×, a struct field 2×, a global 2×, an annotated local 2×;
>   the existing `tests/e2e/invalid/map_value_channel.fln` (non-empty
>   literal in `main`) reports it 1×. State the expected count per fixture
>   instead of assuming one diagnostic per bad `V`.

### B-T05 — Lower: `MapSet`

- [x] `m[k] = v` lowers to: evaluate `m` (the place's address), evaluate
      `k`, evaluate `v` (with the ordinary ownership transfer rules), emit
      `MapSet`.
      **As-built note (B-T05, corrected after review)**: `MapSet` pops
      `m k v` and pushes the upserted map back (`m k v → m`); no `Dup` /
      `DupDeep` is emitted. A **local** place lowers to `LoadLocal` / key /
      value / `MapSet` / `StoreLocal` — `StoreLocal` consumes the map that
      `MapSet` hands back, and it has no `mutable` gate (a write does not
      rebind). A **global** place lowers to key / value / `MapSetGlobal`
      (0xAB), which upserts in place: `LoadGlobal` would deep-copy the owned
      map and `StoreGlobal` is rejected on a `const` global
      (`StoreToConstGlobal`), so the copy-and-store-back shape cannot serve
      a global. The write lowers to a stack-neutral shape (`MapSetGlobal`
      pushes nothing; the local path's `StoreLocal` pops the map), so the
      demoted-tail statement wrapper's ordinary `Pop` rule needs no
      map-write special case.
- [x] The array case still lowers to `ArrSet` (unchanged).

### B-T06 — Bytecode v10: `MapSet` + verify + VM

- [x] `MapSet` **`0xA6`**: stack `m k v → m`. Upsert semantics in the VM
      (key present → overwrite in place; absent → append at tail,
      insertion order preserved).
- [x] Verify checks the stack shape (`pops 3, pushes 1` → delta -2, min 3).
- [x] `MapSetGlobal` **`0xAB`** (`u16 gid`): stack `k v →`. Upserts into
      the global's map in place (no rebind, so the `mutable` gate does not
      apply — the `ArrSetGlobal` rule); verify checks `pops 2, pushes 0`
      and the global index range.
- [x] The v10 content-driven trigger set includes `MapSet` and
      `MapSetGlobal`, mirroring verify's `V10_OPCODES` exactly (PLAN §2,
      the A-T15 rule). A module encoding only a map write is emitted v10 —
      covered by `map_write_opcodes_alone_lift_the_module_to_v10`.
- [x] Fixture `tests/e2e/valid/map_write.fln` observes the written map
      itself (a `const` global written by two functions, plus a local
      written from inside an `if` body) — deleting the writes changes the
      output.

### B-T07 — std: `std.map.entries` (ninth intrinsic)

- [x] `std.map.entries(m) -> [(K, V)]` VM intrinsic; returns the entries in
      insertion order as an array of 2-tuples.
- [x] `std/map.fln` documentation gains the `entries` entry (and the `for
      (k, v)` example).
- [x] The builtins table (`fleen-compiler/src/typeck/builtins.rs`) gains the
      schematic signature.
- [x] The VM implementation (`fleen-vm/src/`) gains the intrinsic; no new
      opcode (it is a `Call std.map.entries`).
- [x] **The `rewrite_type` rewriter gains a `Type::Tuple` arm** (`fleen-
      compiler/src/typeck/typed_hir.rs`). Without it the `[(K, V)]` return
      type keeps its type variables and `for (k, v) in std.map.entries(m)`
      over a plain `map[string, int]` fails to type-check
      (`argument 1 type mismatch: expected `string`, found `?T0``). This
      arm is D17's load-bearing compiler-side edit (per B-T02's as-built
      correction), not an optional add-on: it is what makes B-T09's
      `for (k, v)` fixture compile and is the same root cause that blocks a
      tuple-valued `V` (`m: map<string, (int, int)>`).

**As-built (2026-12-19)**: `std.map.entries` is the ninth `std.map`
intrinsic (`fleen-compiler/src/typeck/builtins.rs`), returning
`Type::Array(Type::Tuple([T0, T1]))`; `rewrite_type` now recurses through
`Type::Tuple`. The VM dispatch includes the name and
`builtin_map_entries` walks `MapCell.order`, cloning each key/value into a
2-tuple (no new opcode, no lowering change). Verified by typeck schematic and
full-pipeline tests (`schematic_map_entries_resolves_tuple_element_type`,
`std_map_entries_for_destructuring_compiles`,
`std_map_entries_supports_tuple_valued_v`) and VM tests
(`std_map_entries_returns_ordered_pairs_as_tuples`,
`std_map_entries_of_empty_map_is_empty_array`). Bookkeeping re-pins
(each +39 bytes: a 20-byte name constant + a 19-byte builtin function
record): the `fleen-compiler/src/codegen/tests.rs` v7 golden, the
`fleen-vm/tests/std_byte_identity.rs` std probe, and the regenerated
`tests/fixtures/v3/aggregate.flnc`. B-T09 owns the e2e fixtures.

### B-T08 — Map-write invalid + valid fixtures

- [x] `tests/typeck/invalid/map_set_non_place.fln`
      (`MapIndexAssignNonPlace` — the two typeck-visible receivers only:
      `const m` and a by-value map parameter; the resolver-stage shapes
      belong to B-T03's resolver fixture).
      **Corrected by the as-built note**: the pre-correction D14 that this
      bullet quotes has it inverted. `const m` and a by-value map parameter
      are **places** and write legally (pinned by
      `tests/typeck/valid/map_set_place_receivers.fln`); the fixture pins
      D14's six non-bare shapes instead.
- [x] `tests/typeck/invalid/map_set_value_discarded.fln`
      (`MapIndexAssignValueDiscarded`-style: the bare `m[k] = v;`
      statement, D15 rule 2 / B-T04) **and** the consumed
      `x = m[k] = v;` form (D15 rule 1 / B-T03) — the pair is what pins
      "statement-only" as exactly one legal source form.
- [x] The `V`-slot fixture must **not** expect `MapValueNotOwned` for a
      bare `channel` value — that is board A's tuple kind. Use the
      existing storable set (`ChannelNotStorable`), and state the
      expected **count** (2× at an annotated local, per B-T01's probe).
- [x] `tests/e2e/valid/map_mutable.fln` + `.expected`: upsert overwrite,
      upsert insert, insertion-order preservation observable through
      `std.map.keys`.

**As-built (2026-12-20)**: five fixtures plus one harness extension; no
compiler or VM change (B-T01–B-T07 already implemented the feature, so
this card is the pin, not the work).

- **Bullet 1's receiver list is the pre-correction D14 and is inverted by
  it.** `const m` and a by-value map parameter are **places** — a write
  does not rebind, so immutability is irrelevant — and they write legally
  (probed; pinned by `tests/typeck/valid/map_set_place_receivers.fln`,
  which also covers a global place). The receivers that *are*
  `MapIndexAssignNonPlace` are the **six** non-bare shapes D14 names
  (`PLAN.md` D14, and its `Corrected by B-T04` note): `m[k][k2]`,
  `p.m[k]`, `p.q.r[k]`, `mk()[k]`, `deref b[k]`, `deref_ptr p[k]`. The
  fixture pins all six (`x 6`, probed: six map diagnostics and nothing
  else), so the resolver-stage re-attribution B-T03 withdrew is not
  re-attempted here.
- **Harness**: `fleen-compiler/tests/typeck_integration.rs` read only the
  *first* `// expect-typeck:` directive and only "at least one". It now
  collects every directive and supports an exact count
  (`// expect-typeck: <Kind> x <N>`), which is what makes the
  `map_set_value_discarded` pair (both kinds in one file) and D16's count
  assertable at all. Verified live: flipping the channel fixture's count
  to 3 fails with "Expected 3× ChannelNotStorable …".
- **D16 kind and count**: the `V`-slot fixture reports
  `ChannelNotStorable` (never `MapValueNotOwned` — that is board A's tuple
  kind, judged before the seal). It pins **both** shapes B-T01 probed, each
  at 2×: a `map<int, channel<int>>` parameter and an annotated local, four
  in total. The local is not written — a failed annotation drops the
  binding, so a write there adds the `undefined variable` cascade that
  `x: int = "s"` produces too (probed) — and the total being exactly four
  is what makes "the write site adds no check of its own" checkable.
- **`map_set_value_discarded`** carries the pair: `m["b"] = 2;` as a
  statement (`MapWriteDiscarded`, D15 rule 2) and `x = m["c"] = 3;`
  (`MapWriteConsumed`, D15 rule 1) — one directive each, so relaxing
  either rule breaks the fixture.
- **`map_mutable.fln`** observes the write through `std.map.len` /
  `std.map.keys` / a keyed read. The literal is seeded out of sorted order
  (`map { "c" -> 1, "a" -> 2 }`) so `keys=c,a,b` pins insertion order
  rather than agreeing with a sorted `keys` by luck; the present-key
  overwrite keeps its position, the absent-key insert appends, a `const`
  local and a by-value parameter write too, and the global path
  (`MapSetGlobal`) is exercised alongside `map_write.fln`'s deeper cover.
  The legal source form is the demoted block tail throughout — the `;`
  statement is the invalid pair's shape.

### B-T09 — `for (k, v)` valid e2e (depends on A-T12, A-T16)

- [x] `tests/e2e/valid/map_entries_for.fln` + `.expected`:
      `for (k, v) in std.map.entries(m) { … }` walks the map in insertion
      order; the loop body uses both `k` and `v`.
- [x] `tests/e2e/valid/map_entries_empty.fln` + `.expected`: `entries` of
      an empty map is `[]`; the loop body does not run.

**As-built (2026-12-20)**: two valid e2e fixtures plus the card check-off; no
compiler or VM change (B-T07's `std.map.entries` intrinsic and A-T16's `for`
loop-variable pattern slot already implemented the D17 path, so this card is
the pin, not the work).

- **`map_entries_for.fln`** uses a deliberately unsorted literal (`c, a, b`)
  so the printed order `c=3 / a=1 / b=20` pins insertion order (0.0.11 D8)
  rather than agreeing with a sorted `keys` by luck; the loop body uses both
  bindings and accumulates `total=24`. It carries no map write (the
  overwrite-position case is B-T08's `map_mutable.fln`).
- **`map_entries_empty.fln`** pins "`entries` of an empty map is `[]`" as
  `std.arr.len(es) == 0` plus `count=0` from the never-running loop body —
  structural `==` on a tuple array is not observable before 0.1.1, so length
  is the observable form of `[]`. `import std.arr` is needed for the length
  check.

---

## Board C — String escapes + intrinsics (7 cards)

### C-T01 — Decision recap (D18–D25)

- [x] Confirm the four escapes, `\u` strictness, the `\xHH` drop, the three
      intrinsics' signatures, the `Result` failure mode, and the zero-opcode
      rule are complete.

> **Recap audit (this card)**: the eight decisions are **complete and
> non-overlapping** — the escape surface is partitioned three ways (D18 the
> four that land, D19 `\u` strictness, D20 `\xHH` dropped), the intrinsic
> surface is three distinct signatures (D21/D22/D23, one failure-mode rule
> D24 that explicitly excludes D23, one bytecode rule D25 covering the
> board). Every check below names the probe that produced it (`fleen-vm
> --no-color` runs of throwaway `.fln` files under `/tmp/ct01/`, not
> committed fixtures — this card adds no source and no committed test; its
> only edits outside this card's own record are the PLAN.md post-plan entry
> D35 and the matching pointer notes on D21/D22).
>
> - **D18 (the four escapes) — confirmed.** Probes:
>   `func main() { print("\0"); }` → `Compile error: lex: 1 error(s)` /
>   `invalid escape sequence '\0' at 21..23`; `\b` and `\f` likewise give
>   `invalid escape sequence '\b' at 21..23` / `'\f'` (1 error each);
>   `\u0041` → `Compile error: lex: 2 error(s)` /
>   `invalid escape sequence '\u' at 21..23` /
>   `unterminated string literal at 27..32` (the lexer does not consume
>   hex digits — the error count is C-T02's to change, not a recap
>   concern). The lexer's escape arm (`fleen-compiler/src/lexer/lexer_impl.rs`,
>   the `Some('n')` … `Some('$')` arms, then `Some(bad) =>`) accepts exactly
>   `\n` `\t` `\r` `\\` `\"` `\'` `\$`; probe
>   `print("a\nb\tc\rd\\e\"f\'g\$h")` exits 0 and prints
>   `a\nb\tc\rd\e"f'g$h` (`od -c`: `a \n b \t c \r d \ e " f ' g $ h \n`);
>   its comment still cites DESIGN §18.
> - **D19 (`\u` strictness) — confirmed, no overlap with D18.** Probes:
>   `\uD800` (surrogate) → `Compile error: lex: 2 error(s)` /
>   `invalid escape sequence '\u' at 21..23` /
>   `unterminated string literal at 27..32`; `\u00` (short) → same two
>   kinds with spans `21..23` and `25..30`; `\u{1F600}` (braced) → same
>   with spans `21..23` and `30..35`; `\uD83D\uDE00` → `Compile error:
>   lex: 3 error(s)` / `invalid escape sequence '\u' at 21..23` /
>   `invalid character '\\' at 27..28` /
>   `unterminated string literal at 33..38`. Today's first error is always
>   `invalid escape sequence '\u'`; the decision's stricter shape (each
>   surrogate half is in `D800`–`DFFF`, and fewer/more than four hex digits
>   is `InvalidEscape`) is the rule C-T02 implements — the post-C-T02
>   diagnostic shape is **unverified** until that card runs it. Four hex
>   digits cap at `U+FFFF`, so nothing beyond `10FFFF` is spellable; every
>   non-surrogate 4-hex value is a scalar — the range side of the rule
>   needs no extra clause.
> - **D20 (`\xHH` dropped) — confirmed.** Probe:
>   `func main() { print("\x41"); }` → `Compile error: lex: 2 error(s)` /
>   `invalid escape sequence '\x' at 21..23` /
>   `unterminated string literal at 25..30`. Cross-refs checked by reading:
>   DESIGN §18's 0.1.0 row still mentions `\xHH` parenthetically as dropped
>   (`\xHH` **dropped**, D20, D18–D20) and points at
>   `docs/0.1.0/PLAN.md` `(A/B/C/D D-cards)`, not specifically board C — so
>   C-T07's checklist item (drop `\xHH` from the escape list and point at
>   board C) is not yet literally satisfied; C-T07 must adjust the row
>   wording/pointer, not treat it as done. PLAN §0.1 lists the deferral
>   origin (`0.0.9 D3, 0.0.10 §8`) and the not-planned row; PLAN §0.3
>   lists the four escapes in the breaking set (the regression-first
>   trigger, SPEC §7).
> - **D21 (`substring`) — complete after D35.** The end-exclusive
>   `[start, end)` claim matches the probe: `range_from(2, 5)` prints
>   `2 3 4` (0.0.3 V04). Indices-as-scalars matches:
>   `std.str.len("héllo")` prints `5` (not bytes), `len("👍🏽")` prints `2`,
>   `len("👨‍👩‍👦")` prints `5` (grapheme ≠ scalar — the same unit D21 names)
>   (`/tmp/ct01/p1.fln` output `5 2 5 2 3 4`). Calling
>   `std.str.substring("abc", 0, 1)` prints
>   `Compile error: resolve: 1 error(s)` / `error: undeclared variable std`.
>   **Clarified by D35** (new post-plan entry, attributed this card): the
>   ordered checks are `end < start`, then `start` bound, then `end` bound,
>   so `substring("abc", 5, 3)` reports the invalid range (`5..3`); D35
>   carries the predicate probe (`(5, 3)` prints `(end < start)` → `true`,
>   `(start > len("abc"))` → `true`).
> - **D22 (`slice`) — one real gap found and closed by D35.** The earlier
>   two checks (`len < 0`, `start + len > std.str.len(s)`) admit a
>   **negative `start`**: probe `s = "abc"; start = -1; len = 1;` prints
>   `(len < 0)` → `false`, `(start + len > std.str.len(s))` → `false`,
>   `start + len` → `0` (`/tmp/ct01/d22_gap.fln`) — both checks pass from a
>   nonsense offset. D21's `[0, len(s)]` bound covers this for `substring`
>   but D22 never restated it. Calling `std.str.slice("abc", 0, 1)` prints
>   `Compile error: resolve: 1 error(s)` / `error: undeclared variable std`.
>   **Corrected by D35** (new post-plan entry, attributed this card): a
>   negative `start` is `Err("index out of range: <start>")`, and the
>   checks run `len < 0`, then `start < 0`, then `start + len > len(s)`
>   (that last `<n>` is `start + len`); `slice("abc", -1, 5)` reports `-1`,
>   not the upper bound. With that, D22 is complete.
> - **D23 (`chars`) — confirmed.** `-> [string]`, cannot fail, per-scalar
>   split. The per-scalar claim is consistent with the unit probe above
>   (`len` of the ZWJ sequence prints `5`, so a per-scalar `chars` yields
>   five one-scalar strings — the documented non-grapheme behavior).
>   `chars` cannot fail is total (no error path exists to specify). No name
>   collision: probes of `std.str.substring("abc", 0, 1)`, `slice("abc", 0,
>   1)` and `chars("abc")` each print `Compile error: resolve: 1 error(s)` /
>   `error: undeclared variable std`; none exists in `std/` or the builtins
>   table today (a call resolves as the module-member miss — the diagnostic
>   C-T03's signatures retire).
> - **D24 (failure mode) — confirmed, including the `std.map.get`
>   exemplar.** Code inspection: `typeck/builtins.rs` marks the `std.str`
>   group `BuiltinLowering::Intrinsic` with `Result` return types where
>   failure is possible (`parse_int` / `parse_float` / `index_of`), and
>   `std.map.get` is also `BuiltinLowering::Intrinsic` with
>   `Result<V, string>`; the VM arms return `Value::Err` (`vm.rs`, the
>   0.0.9 T05 comment block, and `builtin_map_get`'s `Err("key not found")`)
>   — never a panic, never a runtime error. Probe (`/tmp/ct01/d24_res.fln`)
>   prints `invalid int: 4x2`, `invalid float: x1`,
>   `substring not found: z`, `key not found` (one Err value per
>   intrinsic). `chars` excluded explicitly. Complete.
> - **D25 (zero opcodes) — confirmed for the code as it stands; the
>   future-version prediction is unverified.** The two cited precedents
>   are real (read from their PLAN files): 0.0.9 D6 ("No bytecode change:
>   version stays v8") and 0.0.11 D3 ("`std.map` is a batch of VM
>   intrinsics with zero new opcodes for access and the eight helpers").
>   Code inspection: all existing `std.str.*` entries are
>   `BuiltinLowering::Intrinsic` (`typeck/builtins.rs`), dispatched by name
>   in the VM (`vm.rs`, `"std.str.len" => …`); runtime probe
>   `print(std.str.len("abc"))` prints `3` (`/tmp/ct01/p5.fln`). The claim
>   that a board-C-only module stays byte-identical at its 0.0.11 version
>   is **unverified** — the lexer/signature changes land in C-T02/C-T03,
>   and no board-C opcode exists to probe yet; it rests on the decision
>   (board C introduces no token and the three signatures introduce no
>   opcode, so the v10 trigger set is untouched).
>
> PLAN.md edit (the one entry this card adds): post-plan **D35**, which
> records the D21 check precedence and the D22 negative-`start` bound plus
> the full check order. The D18–D25 text is unchanged (D21/D22 carry only
> pointer notes, the D12/D33 pattern), so no decision was reopened in
> place — the TICKETS header's new-entry rule is met by D35.

### C-T02 — Lexer: the four escapes (regression-first)

- [x] **Regression-first**: pin today's `InvalidEscape` for `\0` `\b` `\f`
      `\uXXXX` at the merge-base (four fixtures, one per escape), then flip
      to the expected acceptance in the same commit.
- [x] `\0` → `U+0000`, `\b` → `U+0008`, `\f` → `U+000C` (D18).
- [x] `\uXXXX` → exactly four hex digits (D19). A surrogate-range code
      point (`D800`–`DFFF`) is `InvalidEscape`. Fewer than four hex digits
      or a non-hex digit is `InvalidEscape`.
- [x] `\xHH` remains `InvalidEscape` (D20) — a fixture pins this stays an
      error.

> **As-built (this card)**: two commits — `4954305` pins the merge-base
> behavior (four lexer unit tests, one per escape, all asserting
> `InvalidEscape`; `cargo test -p fleen-compiler --lib lexer` was 65 passed /
> 0 failed at that commit, with no lexer change), then the flip lands in the
> same commit as the escape arm (the 0.0.11 T01 precedent). That commit's
> `mod tests` block ends with **nine** C-T02 tests: the four pins flipped
> (`\b`/`\f` share one test) plus pins for case-insensitivity, the surrogate
> boundary and pair spelling, short/non-hex rejection, `\xHH`, interpolation,
> and newline recovery.
> The pins live in
> `fleen-compiler/src/lexer/lexer_impl.rs`'s `mod tests` rather than as
> `tests/lexer/invalid/*.fln` files because the integration harness can only
> assert "tokenize fails" — it cannot express the flip to acceptance, and
> C-T05/C-T06 own the file fixtures. The span/error-count assertions in the
> pins were load-bearing: the flip changes both (the escape span grows past
> the four hex digits, and the `\u` recovery cascade disappears), so an
> "is an error" pin would not have noticed.
>
> The escape arm is the single `\\` match in `scan_string`, so plain literals
> and the literal chunks of a `StringInterp` token both get the four escapes
> (pinned by `escapes_work_inside_an_interpolation`). Probes run against the
> built `fleen-vm --no-color` on throwaway `/tmp/ct02/*.fln` (not committed
> fixtures):
>
> - **D18 accepted**: `print("a\0b")` → `a \0 b \n`; `print("a\bb\fc")` →
>   `a \b b \f c \n` (both `od -c`). `\0` is the NUL **scalar**, not an
>   octal escape — `"a\0b\01"` lexes to `a\u{0}b\u{0}1`, the trailing `1`
>   staying an ordinary character.
> - **D19 accepted**: `print("\u0041\u00e9\u00E9")` → `A 303 251 303 251 \n`
>   (`od -c`), i.e. `Aéé`; hex is case-insensitive and exactly four digits
>   are consumed, so `"\u00e9x"` is `éx` and `"\u00411"` is `A1` (both
>   unit-pinned by `escape_unicode_four_hex_digits`).
> - **D19 surrogate rejected**: `"\uD800"` / `"\uDFFF"` / `"\uDC00"` are each
>   `lex: 1 error(s)` / `invalid escape sequence '\u' at 21..27` (the span
>   covers the whole six-byte `\uXXXX`, digits consumed); the pair spelling
>   `"\uD83D\uDE00"` fails on its first half the same way (unit-pinned by
>   `escape_unicode_rejects_surrogate_range`). The boundary is the
>   range, not a blanket high-half rejection: `"\uD7FF\uE000"` lexes cleanly.
> - **D19 short / non-hex rejected**: `"\u00"` → `1 error(s)` /
>   `invalid escape sequence '\u' at 21..25`; `"\u{1F600}"` and `"\u00ZZ"`
>   likewise `InvalidEscape('u')`. The offending character is deliberately
>   **not** consumed on these paths — otherwise `\u{1F600}` would swallow the
>   `{`, `"\u00"` the closing quote, and `\u00`+newline the line break (that
>   last one is pinned by
>   `escape_unicode_rejects_newline_without_swallowing_it`). The error span
>   covers only the consumed bytes (`\u` plus the hex digits read), so for
>   `"\u00ZZ"` it stops before the first `Z` (unit-pinned at `1..5`);
>   contrast the unlisted-escape arm, whose span includes the offending char
>   because it consumes it.
> - **D20 unchanged**: `print("\x41")` still prints `lex: 2 error(s)` /
>   `invalid escape sequence '\x' at 21..23` / `unterminated string literal
>   at 25..30` — byte-for-byte the merge-base output.
>
> **Implementation note**: the three D19 rejection rules collapse into one
> `char::from_u32` check — the rationale lives in the `scan_string` `\u` arm
> comment in `lexer_impl.rs` (single home, not repeated here).
> `char::to_digit(16)` is exactly the EBNF `hex` set — probed to reject
> full-width `１`, Arabic-Indic `٠`, `g`/`G`/`_`/`{`/`"`/newline/backslash.
>
> **Gates**: `cargo fmt -- --check`, `cargo clippy --workspace --all-targets
> -- -D warnings`, `cargo test --workspace` (all suites `0 failed`) and
> `cargo doc --no-deps` are green. `fleen-vm --test std_byte_identity`
> (`std_probe_dump_is_pinned`) is **unchanged** — no `.fln` in the repo
> contains any of the four escapes (whole-repo grep), so the std module
> stream is byte-identical and the version stays v8 (D25: board C adds no
> opcode).
>
> **Unowned gap (not this card's to close)**: the `\`-at-EOF arm reports
> `InvalidEscape('\0')`, a sentinel that now collides in spelling with the
> **legal** `\0` escape. Probed: input `"abc\` + EOF (5 bytes, `22 61 62 63
> 5c`) → `lex: 1 error(s)` / `invalid escape sequence '\0' at 4..5` (the
> quoted char is a literal NUL byte in the diagnostic). Changing it is a
> diagnostic-shape decision outside C-T02's four checkboxes; it is recorded
> here for whoever owns the lexer diagnostic wording (C-T05's invalid
> fixtures may want to settle it).
>
> **Adjacent observation (E-T08's box, left unchecked)**: E-T08's "The four
> escapes in the string-literal production (C-T02 dependency)" is still
> `- [ ]`, but `docs/SYNTAX.ebnf` **already carries** the production — read
> at `escape = "\\" , ( … | "0" | "b" | "f" | ( "u" , hex , hex , hex , hex ) )`
> with the D18–D20 comment block above it (it landed at planning time, not
> with this card). So the dependency C-T02 was named as is satisfied by
> content; whether E-T08 closes its box is E-T08's call, not this card's.

### C-T03 — `substring` / `slice` / `chars` intrinsics

- [x] `std.str.substring(s, start, end) -> Result[string, string]`
      (end-exclusive, scalar indices, D21).
- [x] `std.str.slice(s, start, len) -> Result[string, string]` (D22).
- [x] `std.str.chars(s) -> [string]` (D23).
- [x] The builtins table gains the three signatures; the VM gains the three
      implementations. No new opcode (D25).

> **As-built (this card)**: three `BuiltinSig` entries appended to
> `fleen-compiler/src/typeck/builtins.rs` (`substring` / `slice` are
> `(string, int, int) -> Result[string, string]`; `chars` is
> `(string) -> [string]`; all `BuiltinLowering::Intrinsic`), and three
> by-name arms in `fleen-vm/src/vm.rs` beside `std.str.index_of` /
> `std.str.replace`. No opcode, table, or version change (D25): the
> content-driven rules keep every existing module at its old version
> (probe module still v8, v3 fixture still v3).
>
> **D21/D22/D35 behavior as built** (scalar indices via
> `chars().count()`, never byte offsets):
> - `substring`: check order is (1) `end < start` →
>   `Err("invalid range: <start>..<end>")`, (2) `start < 0 || start > len`
>   → `Err("index out of range: <start>")`, (3) `end < 0 || end > len` →
>   `Err("index out of range: <end>")`; `start == end` yields `Ok("")`.
>   Thus `substring("abc", 5, 3)` is `Err("invalid range: 5..3")` and
>   `substring("abc", 4, 4)` names `4`.
> - `slice`: (1) `len < 0` → `Err("negative length: <len>")`,
>   (2) `start < 0` → `Err("index out of range: <start>")`, (3)
>   `start + len > len(s)` → `Err("index out of range: <start+len>")`;
>   `len == 0` with a valid start yields `Ok("")`. The sum uses
>   `saturating_add`, so `slice("abc", i64::MAX, 1)` reports the saturated
>   end instead of panicking (D24, no `unwrap`).
> - `chars`: one single-scalar `string` per Unicode scalar (no grapheme
>   clustering — `"a👍🏽"` is three entries; ZWJ sequences split), and
>   `chars("")` is the empty array. Cannot fail.
>
> **Tests**: five VM unit tests in `fleen-vm/src/tests.rs`
> (`std_str_substring_ok_and_end_exclusive`,
> `std_str_substring_d35_check_order`,
> `std_str_slice_ok_and_scalar_indices`,
> `std_str_slice_d35_check_order_and_overflow`,
> `std_str_chars_splits_per_scalar`) through one `const_call` helper that
> takes arbitrary constant arguments (the old string-only `str_call` /
> `str_int2_call` wrappers were folded into it by the C-T03 review).
> **Pins regenerated** (builtin table growth only, 47 → 50 builtins):
> `FLAG_OFF_V7_EXPECTED_HEX` in `fleen-compiler/src/codegen/tests.rs`
> (2044 → 2159 bytes), `STD_PROBE_EXPECTED` in
> `fleen-vm/tests/std_byte_identity.rs` (2518 → 2633 bytes; version byte
> still 8), and `tests/fixtures/v3/aggregate.flnc` (3489 → 3604 bytes;
> version still 3) via the ignored `regenerate_fixtures` test. The
> per-module delta is 115 bytes: three name constants of 17/13/13 bytes
> (`22 + 18 + 18 = 58`) plus three 19-byte builtin function records (57).
>
> **Runtime probes** (throwaway `/tmp/c03_probe.fln`, not committed):
> `substring("héllo", 1, 3)` → `él`, `slice("héllo", 1, 3)` → `éll`,
> `chars("héllo")[1]` → `é`, `substring("héllo", 5, 3)` →
> `invalid range: 5..3`, `slice("héllo", -1, 1)` →
> `index out of range: -1` — all through source-level typeck/lower and the
> VM dispatch.
>
> **Gates**: `cargo fmt -- --check`, `cargo clippy --workspace --all-targets
> -- -D warnings`, `cargo test --workspace` (all suites `0 failed`) and
> `cargo doc --workspace --no-deps` are green.
>
> **Not this card**: `std/str.fln` doc comments are C-T04; the file fixtures
> are C-T05/C-T06; `docs/DESIGN.md` §18's `\xHH` narrowing is C-T07.

### C-T04 — `std/str.fln` documentation

- [x] `std/str.fln` gains doc comments for the three new intrinsics,
      following the 0.0.9 T05 batch template (signature + failure mode +
      a one-line example).

> **As-built (this card)**: three comment blocks appended after `replace`
> under a shared 0.1.0 header (`C-T03 (intrinsics) / C-T04 (docs)`,
> D21–D25 + D35) — the file-wide scalar-index and `Err`-not-crash notes
> stay in the 0.0.9 T05 header above, said once. Each block names the
> signature (`-> Result[string, string]` / `-> [string]`), the failure
> modes in D35 check order (`<start>` / `<end>` / `<len>` / `<start + len>`,
> with the saturated sum), a one-line example, and the VM intrinsic it
> wraps. Files changed: `std/str.fln`, this card and the board header
> note. Comments only — pins re-checked green: `cargo test -p fleen-vm
> --test std_byte_identity` and `--test compat`.

### C-T05 — String invalid fixtures

- [x] `tests/lexer/invalid/escape_bad_u.fln` (surrogate `D800`).
- [x] `tests/lexer/invalid/escape_short_u.fln` (`\u00` + EOF).
- [x] `tests/lexer/invalid/escape_x.fln` (`\x41` is still `InvalidEscape`).
- [x] `tests/e2e/invalid/str_substring_reversed.fln` + `.exit` + `.stderr`
      (the `Err` path surfaces through `?` or `choose`).
- [x] `tests/e2e/invalid/str_slice_oob.fln` + `.exit` + `.stderr`.

> **As-built (this card)**: fixtures only — no compiler, VM or std change, so
> every pin was recorded against the built binary before the file was written
> and no pin moved. Committed as `8a07922`. Files changed:
> `tests/lexer/invalid/escape_{bad_u,short_u,x}.fln`,
> `tests/e2e/invalid/str_{substring_reversed,slice_oob}.{fln,exit,stderr}`,
> this card and the board header note.
>
> **Lexer fixtures** — `lexer_invalid_files` asserts only `is_err()`, and
> all three fixtures are `InvalidEscape`, so **the sweep alone cannot tell
> them apart, and the error counts and spans below are pinned by no test**:
> they are a record of the observed behaviour, not an enforced contract
> (C-T02's note on why the span matters). Re-measured with
> `fleen-vm --no-color` after the final header rewrite:
> - `escape_bad_u.fln` — `s = "\uD800";` → `Compile error: lex: 1 error(s)` /
>   `invalid escape sequence '\u' at 226..232` (exit 1). The span covers the
>   whole six-byte escape because the four digits are consumed before the
>   surrogate range check (D19).
> - `escape_short_u.fln` — `s = "abc\u00` + EOF → `1 error(s)` /
>   `invalid escape sequence '\u' at 336..340` (exit 1): `\u` plus the two
>   digits read, so the span stops where the input does. The file's missing
>   final newline is load-bearing for the *count*: with one, the closing
>   quote is gone and a second `unterminated string literal` joins it. Only
>   that count makes this file's behaviour differ from `escape_bad_u`'s, and
>   no test watches it — an editor adding the newline breaks nothing that
>   fails.
> - `escape_x.fln` — `s = "\x41";` → `2 error(s)` /
>   `invalid escape sequence '\x' at 227..229` **and** `unterminated string
>   literal at 231..233` (exit 1): D20 keeps `\xHH` out, and the unlisted-
>   escape arm consumes the offending char, so the closing quote is
>   swallowed.
>
> The absolute offsets are large because the header comments are part of the
> file, so these spans shift if a comment is re-wrapped — this record was
> rewritten once for exactly that reason (the `escape_short_u` header grew by
> two lines and its span moved from `226..230` to `336..340`).
>
> **e2e fixtures** — both use the 0.0.2 D8 entry-point contract (a
> `Result`-returning `main` whose `Err` propagates out of `?` is printed to
> stderr and exits 1), which is how the `Err` value reaches the outside world:
> - `str_substring_reversed.fln` — `std.str.substring("héllo", 5, 3)?` →
>   stderr `error: invalid range: 5..3`, exit 1. Both indices are in bounds,
>   so this is the one fixture that pins the **D35 check order** rather than
>   a bounds check.
> - `str_slice_oob.fln` — `std.str.slice("héllo", 2, 9)?` → stderr
>   `error: index out of range: 11`, exit 1. The reported index is the
>   saturated `start + len`, not `start` (5 scalars < 11). Why `start` is 2
>   rather than 1 is argued in the fixture's own header — the `: 1`-is-a-
>   prefix hazard lives there (single home). Probe record: with `start = 1`
>   the fixture passed even when the pin was corrupted to `: 1`; at
>   `start = 2` the corrupted pin `: 2` fails against the real `: 11` (both
>   runs recorded, first `15 passed`, then `14 passed; 1 failed`). The same
>   probe was run on `str_substring_reversed.stderr` (`3..5` vs the real
>   `5..3` → fails), so both e2e pins are sensitive to a swapped or
>   prefix-overlapping value.
>
> **A finding for the next card (C-T06)**: because the e2e contract is a
> substring match, any pinned number that is a **prefix** of the real one
> (`: 1` against `: 10`) pins nothing. When C-T06 writes the `Ok`-path
> fixtures, keep a wrong-value candidate from being a prefix of the right
> one.
>
> **Gates**: `cargo test -p fleen-compiler --test lexer_integration` (2 passed),
> `cargo test -p fleen-vm --test e2e` (15 passed), then the full workspace
> suite, `cargo fmt -- --check` and `cargo clippy --workspace --all-targets --
> -D warnings` — all green.

### C-T06 — String valid e2e

- [x] `tests/e2e/valid/string_escapes.fln` + `.expected`: a string built
      with `\0` `\b` `\f` `\uXXXX` prints its `std.str.len` (scalar count,
      not byte count).
- [x] `tests/e2e/valid/str_substring.fln` + `.expected`: the `Ok` path, the
      `start == end` empty path.
- [x] `tests/e2e/valid/str_chars.fln` + `.expected`: `chars("") == []`; a
      multi-scalar string splits per scalar (a ZWJ emoji sequence splits —
      the D23 documented behavior).

> **As-built (this card)**: three valid e2e fixtures, **no source change**
> (a pure pin card — the intrinsics and escapes they exercise landed in
> C-T02/C-T03). Committed as `aca6fc2`. Files changed:
> `tests/e2e/valid/str_{chars,substring}.{fln,expected}`,
> `tests/e2e/valid/string_escapes.{fln,expected}`, this card and the board
> header note. Each fixture's header is the single home for the arithmetic
> its pins depend on (the C-T02/C-T05 precedent):
> - `string_escapes.fln` — nine scalars / ten bytes; the control escapes
>   are probed through independent `\uXXXX` needle spellings so a
>   mis-mapped simple escape fails, and `\u00e9` is checked against a
>   literal `é`.
> - `str_substring.fln` — end-exclusive `(1, 3)` on `"héllo"`, the
>   `end == len` bound as `Ok`, and the D21 `(2, 2)` empty path as
>   `Ok("")`, extracted through one shared `pick` helper.
> - `str_chars.fln` — `chars("")` empty, `"héllo"` per-scalar split, and
>   the five-scalar ZWJ family emoji (D23 documented non-grapheme
>   behavior).
>
> **Probe record (closes the C-T05 prefix-hazard finding)**: the C-T05
> note warned that a pinned number could be a prefix of the real one under
> a substring match. That hazard applies to the **invalid** e2e contract
> only (`stderr` needle match). The **valid** contract is an exact stdout
> comparison (`valid_programs_print_expected_output`) — probed by
> corrupting `string_escapes.expected`'s `9` to `19`: the suite fails
> (`14 passed; 1 failed`), restored and green (`15 passed`). The C-T06
> pins still keep wrong-value candidates off-prefix (`9`/`10`, `2`/`3`,
> `5`/`18`, `7`/`8`) for defense in depth, but no fixture depends on the
> prefix rule.
>
> **Gates**: `cargo test -p fleen-vm --test e2e` (15 passed, corrupted-pin
> probe first failed then restored), `cargo fmt -- --check`,
> `cargo clippy --workspace --all-targets -- -D warnings`,
> `cargo test --workspace` (35 suites, 0 failed), `cargo doc` — all green.

### C-T07 — DESIGN §18 roadmap row narrowing

- [x] `docs/DESIGN.md` §18's 0.1.0 row drops `\xHH` from the escape list
      (D20) and points at `docs/0.1.0/PLAN.md` board C.

> **As-built (this card)**: docs only — no source, test or std change.
> `docs/DESIGN.md` §18's 0.1.0 row now reads the four scalar escapes
> `\0`/`\b`/`\f`/`\uXXXX` with an explicit `(D18–D20, docs/0.1.0/PLAN.md
> board C)` pointer, in addition to the row's trailing `(A/B/C/D D-cards)`
> pointer, satisfying the C-T01 recap finding that the escape list still
> named `\xHH` and board C had only the generic pointer. The same row's
> trailing status now reads boards A–C complete / D-T01 next, and its
> bytecode clause lists all eight v10 opcodes and says eight new opcodes
> (it had four and seven). Files changed: `docs/DESIGN.md`, this card
> (C-T07 and the E-T04 bullet) and the board header note. Committed as
> `ac1f2c8`, with the review fixes folded into this follow-up commit.
> Gates: docs-only, so the primary check is textual — `git diff` shows the
> row's escape list no longer names `\xHH` and the board C pointer is
> explicit; `cargo fmt -- --check`, `cargo clippy --workspace --all-targets
> -- -D warnings`, `cargo test --workspace` (all suites `0 failed`) and
> `cargo doc --workspace --no-deps` are green.

---

## Board D — Channel `close` + `select` (10 cards)

### D-T01 — Decision recap (D26–D32)

- [x] Confirm `close` semantics (idempotent, `recv` EOF returns `unit`,
      `send` rejects), the `unit`-sentinel choice over `Result` (D27), and
      the `select` tag semantics (D29).

> **Recap audit (this card)**: the seven decisions are **complete and
> non-overlapping** — D26 is the close contract, D27 the type/runtime
> split of the `unit` sentinel, D28 the not-a-keyword rule, D29 the syntax
> and tag, D30 readiness/suspension, D31 the arm-body contract, D32 the
> deadlock extension. Every check below names the probe that produced it
> (`fleen-vm --no-color` runs of throwaway `.fln` files under `/tmp/dt01/`,
> not committed fixtures — this card adds no source and no committed test).
> Its edits are the PLAN.md post-plan entry **D36**, the matching pointer
> notes on D26–D32 (D28's pointer records the unchanged rule and the D-T05/
> D-T06 wiring assignment), the PLAN test-matrix `select_refutable.fln` line
> removal, the BYTECODE.md §5.24 operand update and §5.25 `Select` rewrite,
> the DESIGN.md §18 roadmap status row (`D-T01 complete; D-T02 next`), this
> record and the "Added by D-T01" notes on D-T04–D-T10.
>
> - **D26 (`close` semantics) — confirmed in intent; edge cases settled by
>   D36 §2.** `close` is absent today: `import std.concurrent;
>   func main() { ch = channel<int>(1); std.concurrent.close(ch); }` →
>   `Compile error: resolve: 1 error(s)` / `error: undeclared variable
>   std` (the same miss `std.concurrent.bogus(ch)` gives — the resolver
>   checks `find_builtin`). Code inspection: `ChannelInner`
>   (`fleen-vm/src/value.rs`) has `cap` / `buffer` / `senders` /
>   `receivers` / `payload_kind` and **no** `closed` flag; `ChannelSend` /
>   `ChannelRecv` / `ChannelSplit` exist as 0xC5–0xC7, and
>   `ChannelDeadlock` is already raised in `drive_join`, `join_spawn_ids`
>   and `park_on_channel`. A `closed: bool` on the shared `ChannelInner`
>   gives idempotence and split visibility for free. Handle ownership is
>   read-only (`ownership.rs` walks `channel` with `false` for
>   send/recv/split): `import std.io; func main() { const c =
>   channel<int>(1); c.send(7); std.io.println(c.recv() as string); }`
>   prints `7`, and parameters are assignable
>   (`p = 2` in a function compiles), so "mutable local/global/parameter"
>   wording carries no gate. A channel global is impossible — top-level
>   `g = channel<int>(1);` is `Compile error: typeck: 1 error(s)` /
>   `channels cannot be stored in structs, arrays, boxes, globals, or map
>   values…`. Two edges the decision left open are now in D36: sends
>   parked *before* close (the rendezvous handoff D26 names, and a full
>   buffer's parked senders) remain deliverable by `recv`; only sends
>   attempted after close raise `SendOnClosedChannel`. Close must wake
>   parked receivers (deliver the EOF sentinel; non-unit → mismatch per
>   D27's clarification) and select waiters (closed is recv-ready),
>   otherwise those tasks strand in the channel queues and turn into
>   `ChannelDeadlock`.
> - **D27 (`unit` sentinel over `Result`) — choice confirmed; mechanism gap
>   closed by D36 §1.** Probes: `x: int = ch.recv();` compiles and runs
>   (the empty channel then hits `runtime error: channel deadlock…`);
>   `x: unit = ch.recv();` is `Compile error: typeck: 1 error(s)` /
>   `type mismatch: expected `unit`, found `int``. So `recv` keeps its
>   `T` return type as decided (`typed_hir.rs:1130` returns `payload_ty`;
>   `typeck` requires no `unit` handling). The backstop had no mechanism:
>   `ChannelRecv` has **no operand** and the encoder discards MIR's
>   `payload_ty` (`MirInstrKind::ChannelRecv(_) => Opcode::ChannelRecv`),
>   and its encoding cannot change because v1–v9 modules stay
>   byte-identical; `ChannelInner.payload_kind` is only recorded by the
>   first accepted send, so a channel closed with no send has no kind at
>   all. D36 §1 adds a `u8 payload_is_unit` boolean discriminant (`0`/`1`)
>   operand to the new v10
>   `ChanClose` (0xCF) so the VM knows whether `T = unit`; closed-drained
>   `recv` pushes `Value::Unit` when `payload_is_unit == 1` and raises
>   `RecvOnClosedChannelTypeMismatch` when `payload_is_unit == 0` (at recv;
>   at close for an
>   already-parked receiver). Consequence recorded for D-T10: the unit EOF
>   is type-correctly observable only on `channel<unit>`; a non-unit
>   channel's closed-drained `recv` is the invalid `recv_type_mismatch`
>   path, so `close_drain.fln` uses `channel<unit>` (or observes only the
>   residuals).
> - **D28 (`close` is not a keyword) — confirmed.** Probe: `close = 1;
>   std.io.println("ok");` prints `ok` (the keyword path would reject the
>   binding). `std.concurrent.split` is the one existing row in
>   `typeck/builtins.rs` (Schematic `channel<T> → channel<T>`, Intrinsic)
>   and the resolver registers builtin paths from that table
>   (`resolver/mod.rs`, the `find_builtin(&qualified)` gate) — read from
>   source, **not run** (no `close` row exists yet); whether the row plus
>   the typeck rewrite is sufficient is **unverified** until D-T05 implements
>   it.
> - **D29 (`select` syntax / tag) — confirmed; place and arm-body rules
>   settled by D36 §3.** Probes: `select = 1; std.io.println("ok");`
>   prints `ok` — a binding named `select` compiles today (the D-T03
>   regression pin); `select { }` reaches typeck as an unknown struct
>   (`unknown struct `select``), not a select expression. `when` and
>   `otherwise` are already `TokenKind` keywords; `select` is not. Tag
>   semantics stand: `select` is an `int` expression (0-based index of the
>   first ready arm in declaration order, `-1` for `otherwise`), and a
>   statement discards it through the ordinary statement-discard rule
>   (`typeck_stmt` only rejects discarded `Result`, partials and map
>   writes). Place rule corrected: a channel place is a bare `Ident`
>   binding of channel type — local or parameter; channel globals cannot
>   exist (probed above), `const` channel locals work (`import std.io;
>   const c = channel<int>(1); c.send(7); std.io.println(c.recv() as
>   string)` prints `7`), and mutability is
>   irrelevant because channel ops read the handle. Any non-place or
>   non-channel ident is `SelectNonChannelPlace`. Parser requires ≥ 1
>   `when` arm (`select {}` / otherwise-only are parse errors; D-T07
>   `Select` requires `n ≥ 1`); the PLAN test matrix's
>   `select_refutable.fln` line was a planning leftover (select has no
>   patterns) and is removed.
> - **D30 (readiness / suspension) — corrected by D36 §4.** The arm syntax
>   has no send/recv marker, so "send-arms" and "waiting peer" are
>   undefined; readiness is **recv-readiness** (buffer non-empty, parked
>   sender, or closed — closed is always ready, draining residuals before
>   EOF; a parked receiver is not a readiness condition). The suspension
>   machinery is also not reusable as written: **read from source**
>   (`fleen-vm/src/vm.rs`: the `drive_join` `Suspend` branch re-enqueues the
>   task round-robin; `park_on_channel` only detaches the chain and returns
>   `ChannelDeadlock` for a sync frame — the caller puts it in one channel's
>   `senders`/`receivers` queue), **not probed by a run** — a select waits on
>   several channels. D36 §4 requires a multi-channel select-waiter
>   registry rooted like `channel_waiters`, woken by any arm becoming
>   recv-ready (send/close), pruned, and counted by
>   `has_blocked_channel_tasks` for D32.
> - **D31 (arm body) — confirmed, with the D-T05 contradiction withdrawn.**
>   The body is a statement block responsible for `recv`/`send`; the tag
>   tells which arm, not what value. D-T05's "arm bodies evaluate to the
>   `int` tag" contradicts D29's example (`when ch1 { x = ch1.recv(); … }`)
>   and D31; D36 §3 settles that the select expression yields the tag, arm
>   bodies (including `otherwise`) are `unit`-typed statement blocks whose
>   own value is discarded, and a non-unit arm body is
>   `SelectArmTypeMismatch`. Readiness being recv-only means a body that
>   calls `send` may still park.
> - **D32 (deadlock extends) — confirmed in intent.** The existing
>   `ChannelDeadlock` scan (`has_blocked_channel_tasks`) looks only at
>   channel `senders`/`receivers` queues, so select waiters must be
>   included in the same scan (D36 §4); a sync-frame no-`otherwise` select
>   with no ready arm hits the immediate `park_on_channel` sync guard.
> - **Ownership gap found and attributed.** No board-D card owned the
>   compiler wiring for `std.concurrent.close` (builtin-table row, typeck
>   rewrite, ownership walk, lowering, encoding): D-T05/D-T06 named only
>   `select` and D-T07 only the bytecode. D36 §2 assigns it to D-T05
>   (typeck) and D-T06 (lowering), with "Added by D-T01" notes on those
>   cards.
>
> No decision was reopened in place: D36 is a new post-plan entry and
> D26–D32 carry only pointer notes, satisfying the TICKETS header rule.

### D-T02 — Bytecode slot confirmation

- [x] Confirm `0xCF` (ChanClose) and `0xD0` (Select) are free in BYTECODE.md
      §4.2 (re-confirmed this card — §4.2 gives the pair its own
      `0xCF–0xD0  channel close / select (0.1.0, §5.24–§5.25)` row above the
      `0xD1–0xDF  Reserved` block, and `from_byte(0xCF)` / `from_byte(0xD0)`
      return `None`; see the as-built note).
- [x] Confirm neither aliases an operand byte of an existing instruction in
      a way that breaks the structural MIR-scan version trigger (the 0.0.8
      D16 / 0.0.11 D7 concern).

> **As-built (this card)**: confirmation only — no compiler, verifier or VM
> change, and no opcode is allocated yet (`ChanClose` / `Select` belong to
> D-T07). The card adds four regression pins that make the two confirmations
> durable facts instead of prose, so a later card cannot silently take
> `0xCF` / `0xD0` or reintroduce a byte-scan trigger.
>
> **Bullet 1 — the two slots are free.** `Opcode::from_byte` is the
> authority (it is what the reader and the VM call): `from_byte(0xCF)` and
> `from_byte(0xD0)` both return `None` (checked — and pinned by
> `chan_close_and_select_slots_are_unallocated`, see the pin line below),
> so board D claims two genuinely unallocated bytes. `0xCE` is still
> `PartialApply`, so the pair sits *beside* the v8 opcode rather than on it;
> the bytes above the pair, `0xD1–0xDF`, are `Reserved`. BYTECODE.md §4.2
> records the reservation as
> ``0xCF–0xD0  channel `close` / `select` (0.1.0, §5.24–§5.25)`` and
> `0xD1–0xDF  Reserved`, so the doc and the code agree. The MIR variants
> and lowering for `ChanClose` / `Select` belong to D-T06; D-T07 adds the
> two `Opcode` variants, their `from_byte` arms and `operand_len` entries,
> the encoder path, and `V10_OPCODES` membership — §5.24/§5.25 already
> spell out both encodings, so BYTECODE.md's opcode text needs no edit.
> Pin: `fleen-compiler/src/codegen/tests.rs::chan_close_and_select_slots_are_unallocated`
> (asserts both `None` and `0xCE == PartialApply == V8_OPCODE_BASE`; it
> deliberately does **not** pin the neighbouring `0xD1–0xDF` / `0xE0–0xFF`
> bytes, whose allocation is a future card's business — a test that forbade
> them would have to be edited the day one is legitimately taken).
>
> **Bullet 2 — operand aliasing cannot break the trigger (probed on both
> sides).** The v10 version decision is `is_v10_trigger` over the **MIR**
> (`fleen-compiler/src/codegen/mod.rs`), never a byte scan, and the reader
> side decodes by instruction length (the `walk_function` decode walk steps
> `pc += d.len`; `fleen-verify::verify::decode` returns that `len`), so an
> operand byte is never visited as an opcode. Both halves are pinned:
> - **Writer** — `operand_bytes_equal_to_0xcf_or_0xd0_do_not_lift_the_version`
>   builds a MIR function whose only instructions are `LoadLocal(0x00CF)`,
>   `LoadLocal(0x00D0)`, `Pop`, `Pop`, `ConstInt(0)`. The encoded stream
>   really contains `0x10 CF 00` and `0x10 D0 00` (asserted with a
>   `code.windows(..)` search), yet the module keeps the `MODULE_VERSION`
>   default (v8 — 0.0.11's baseline only because no `NewMap` is encoded)
>   instead of lifting to `MODULE_VERSION_V10`. Scope: this pin does not
>   discriminate today, because `is_v10_trigger` has no `ChanClose` /
>   `Select` arm until D-T06 adds the MIR variants; it becomes the guard the
>   moment D-T07 puts the two bytes in the trigger set.
> - **Reader** — `operand_bytes_0xcf_and_0xd0_decode_as_operands_not_opcodes`
>   verifies the same shape by hand (`LoadLocal 0x00CF; Pop; LoadLocal
>   0x00D0; Pop; Unit; Return`): `verify()` accepts it, `decode(code, 0)`
>   reports `LoadLocal` with `len == 3` (the `u16` operand is skipped whole),
>   and `code[1]` is confirmed to be `0xCF` — the byte a scan would misread.
>
> **The complement is pinned too** (so the confirmation cannot go stale
> silently): `a_0xcf_byte_on_an_instruction_boundary_is_a_bad_opcode`
> asserts that a `0xCF` / `0xD0` byte *on a real instruction boundary* is
> rejected with `VerifyError::BadOpcode { pc: 0, byte: 0xCF | 0xD0 }` today.
> That is the state D-T07 flips by allocating the bytes; since these two
> bytes have an owner (D-T07), this pin is temporary and replaced when D-T07
> lands — which is why `0xD1–0xDF` (no owner yet) is not pinned.
>
> **Files changed**: `fleen-compiler/src/codegen/tests.rs` (two tests),
> `fleen-verify/src/tests.rs` (two tests), `docs/0.1.0/TICKETS.md` (this
> card and the board-D header note, same file), and `docs/DESIGN.md` (§18
> roadmap status row). No source, no BYTECODE.md text and no version
> change — the confirmation confirmed what the plan already said, and the
> pins are what makes that durable. Pins re-checked green
> (`cargo test -p fleen-compiler --lib codegen` → 68 passed;
> `cargo test -p fleen-verify --lib` → 104 passed).

### D-T03 — Lexer: `select` reserved word (regression-first)

- [x] **Regression-first**: pin today's behavior (a program that names a
      binding / type / function `select` compiles) at the merge-base, then
      flip to the expected rejection in the same commit (§0.3 breaking set).
- [x] `select` becomes `TokenKind::Select`; joins `is_keyword()` /
      `keyword_str()`; joins the ASI `can_start_stmt` set (it can begin a
      `select { … }` expression statement).
- [x] `close` is **not** a keyword (D28) — it stays `std.concurrent.close`.

> **As-built (this card)**: two commits, the 0.0.11 T01 / 0.1.0 C-T02
> precedent.
>
> 1. `37d6c6b` pins the merge-base behavior: the e2e fixture
>    `tests/e2e/valid/select_as_identifier.{fln,.expected}` names a binding
>    and a struct type `select` (the `const` and the function use distinct
>    names, `selected` / `select_it`, so the fixture compiles — the merge-base
>    `KEYWORDS` list is not the live rejection path), prints all four, and
>    byte-pins the output (`1\n2\n42\n7\n`). Green at the merge-base with no
>    source change (`cargo test -p fleen-vm --test e2e
>    valid_programs_print_expected_output` → 1 passed).
> 2. The flip lands with the lexer change: the fixture moves to
>    `tests/e2e/invalid/select_as_identifier.{fln,.exit,.stderr}` (exit 1,
>    stderr `keyword `select` cannot be used as identifier`), the 0.0.9/0.0.11
>    `*_as_identifier` shape. The two commits are separate because the pin
>    must exist at the merge-base to mean anything (the C-T02 note records
>    the same split).
>
> **All three breaking-set positions are pinned**, one invalid fixture each
> (the e2e harness takes a single `.stderr` needle per file): the binding
> (`select_as_identifier.fln`, the keyword-naming diagnostic through
> `reject_keyword_binding_name`), the type (`select_as_struct_name.fln`)
> and the function (`select_as_function_name.fln`). The last two fail in
> `parse_ident` with the generic `expected identifier, found select` — the
> keyword-naming message is a statement-start path only, and widening it
> belongs to D-T04's parser work, not this card. The merge-base valid pin
> is deleted by the flip, so without these two the type and function
> positions would have no regression coverage.
>
> **Why e2e and not a lexer unit test**: the pin has to show that the
> *program compiles and runs* (a lexer-only pin could not express the flip to
> a parser rejection). The lexer unit tests do exist, but they assert the new
> token shape (`select` lexes to `TokenKind::Select`; `selected` / `select_x`
> / `selects` stay identifiers; `is_keyword` / `keyword_str` / `Display`).
>
> **The five landing points** (the `map` precedent, 0.0.11 T01):
> - `TokenKind::Select` in `lexer/token.rs`, with the variant comment recording
>   the staging (reserved here, wired by D-T04).
> - `"select" => TokenKind::Select` in the lexer keyword table.
> - `is_keyword()` / `keyword_str()` arms — `Display` needs no separate arm
>   (its catch-all renders keywords through `keyword_str`, and the
>   non-keyword variants are matched exhaustively above it).
> - ASI: `TokenKind::Select` joins `can_start_stmt` (it will begin a
>   `select { … }` expression statement) and therefore `implies_stmt_end`
>   (`implies_stmt_end` is the start set minus the continuation tokens, so the
>   one edit covers both; both tables are asserted in `parser/asi.rs`'s tests).
>   Statement-starting is also what routes `select = 1` past the
>   statement-entry guard into `reject_keyword_binding_name`.
> - Parser: `reject_keyword_binding_name` names `select`, so `select = 1`
>   reports `expected identifier (keyword `select` cannot be used as
>   identifier)` instead of a statement-separator error.
>
> **`close` stays unkeyworded (D28) — pinned, not just asserted in prose**:
> `close = 1;` plus a `close_it` function compile and run (`1\n42\n`), pinned
> by `tests/e2e/valid/close_as_identifier.{fln,.expected}` (no source change;
> it stops compiling the day `close` becomes a reserved word).
> Renaming the function to `close` collides with the binding in the same
> scope (`duplicate declaration`), which is the ordinary resolver rule, not a
> keyword rule — so the fixture deliberately uses a distinct function name.
> No pre-existing `std` / `examples` / `tests` file uses `select` as an
> identifier (`rg '\bselect\b' std/ examples/` → no hits; the only hits in
> `tests/` are the fixtures this card adds), so the breaking set
> costs no rename inside the repo.
>
> **`select` as a dotted-path member is not carved out** (unlike `map`, whose
> `std.collection.iter.map` needed the `parse_namespace_segment` carve-out):
> nothing in std or the fixtures names a member `select`, and D29 gives
> `select` no member position — it is a statement-start expression form, so a
> carve-out would only invite a future collision. If a std helper ever needs
> the name, the `map` carve-out is the pattern to copy.
>
> **Files changed**: `fleen-compiler/src/lexer/token.rs`,
> `fleen-compiler/src/lexer/lexer_impl.rs` (keyword table + two unit tests),
> `fleen-compiler/src/parser/asi.rs` (two tables + their assertions),
> `fleen-compiler/src/parser/mod.rs` (`reject_keyword_binding_name`),
> `fleen-compiler/src/parser/tests.rs` (`reject_select_as_binding_name`),
> `tests/e2e/invalid/select_as_identifier.{fln,.exit,.stderr}` (the flipped
> pin), `tests/e2e/invalid/select_as_struct_name.{fln,.exit,.stderr}`,
> `tests/e2e/invalid/select_as_function_name.{fln,.exit,.stderr}` (the other
> two breaking-set positions), `tests/e2e/valid/close_as_identifier.{fln,.expected}`
> (the D28 pin), `docs/DESIGN.md` §2 keyword table + reserved-word note + §18
> roadmap status row, and this card. No parser production, no AST node, no typeck / lower / codegen /
> verify / VM change — D-T04 owns the `select { … }` syntax, D-T05–D-T08 the
> semantics. No bytecode change (version stays v10-by-content; `select` adds
> no opcode here).

### D-T04 — Parser: `select { when … otherwise … }`

- [x] `ExprSelect { arms: Vec<SelectArm>, otherwise: Option<Block>, span }`,
      where `SelectArm { channel: Expr, body: Block }` — named structs rather
      than the card's tuple, so both arm positions are readable at every
      match site (the AST's own shape convention).
- [x] Each arm's condition is a channel place expression; the arm body is a
      block. `otherwise` is optional.
- [x] The whole `select` is an expression returning `int` (D29).

> **As-built (this card)**: two commits, the D-T03 / C-T02 regression-first
> precedent.
>
> 1. `ef850dc` pins the three parse errors at the merge-base, before any
>    parser code: `select` is reserved (D-T03) but no expression form exists,
>    so the PLAN matrix's two parser-valid fixtures fail
>    `cargo test -p fleen-compiler --test parser_integration
>    parser_valid_files` with `ParseError { kind: Expected { expected:
>    "expression", found: Select } }` (probed on each file separately), and
>    `select {}` fails with the same message (`select_no_arm.err`).
> 2. The flip: `tests/parser/valid/select_basic.fln` / `select_otherwise.fln`
>    parse; `select_no_arm.err` becomes `select requires at least one \`when\`
>    arm`; four unit tests in `parser/tests.rs` cover the single arm, the
>    arms' declaration order (the tag is the declaration index, so order is
>    load-bearing), the no-`otherwise` form, and both no-arm rejections.
>
> The arm condition is parsed with `parse_cond` (struct literals disabled), so
> `when c {` reads the `{` as the arm body — the ident-`{` rule `choose` /
> `while` use. The staging gate is the 0.0.11 T02 shape: the resolver
> walks the arm **channels** into `ExprHir::Select(Vec<ExprHir>, Span)`, and
> typeck type-checks each channel expression, then rejects the select with
> `UnsupportedFeature { feature: "select" }`. **Known staging gap, folded
> into D-T05:** the HIR node carries only the channels — arm bodies and the
> `otherwise` block are not walked, so an error inside an arm body reports
> only `select is not supported yet` (probed: `when c { y = not_there; }`
> → `typeck: select is not supported yet`, while the same body under
> `choose` → `resolve: undeclared variable`); D-T05 rebuilds the node with
> the bodies before it owns them. The gate itself is pinned in-tree by
> `tests/typeck/invalid/select_staging_gate.fln`
> (`// expect-typeck: UnsupportedFeature`). No lowering / codegen / verify /
> VM / bytecode change; the version stays v10-by-content (D-T02's posture).
> `docs/SYNTAX.ebnf`'s `select_expr` is now `select_arm, { select_arm }`
> with the n ≥ 1 note (it allowed zero arms).

> **Added by D-T01**: a select requires at least one `when` arm — reject
> `select {}` and otherwise-only (`tests/parser/invalid/select_no_arm.fln`,
> the PLAN test matrix's only parser-invalid select fixture; the matrix's
> `select_refutable.fln` line was a leftover and is removed). `when` and
> `otherwise` are already keywords; `select` becomes one in D-T03.

### D-T05 — Resolver + typeck: `select`

> **Carried over from D-T04's review:** `ExprHir::Select(Vec<ExprHir>, Span)`\n> is channels-only — D-T05 must first reshape the node to carry the arm\n> bodies and the `otherwise` block (as `ExprSelect` does) before it can own\n> them; today an error inside an arm body never reports (the staging gate\n> rejects first).\n\n- [x] Each arm's condition must be a channel place (a mutable local /
      global / parameter of channel type); otherwise
      `SelectNonChannelPlace`. *(Place rule superseded by D36 §3 — bare
      `Ident` of channel type, local or parameter; see note below.)*
- [x] All arm bodies must have the same type (they all evaluate to the
      `int` tag — the arm bodies are statements that end in the tag
      expression; typeck enforces the tag-returning convention). Arm-type
      mismatch is `SelectArmTypeMismatch`. *(Withdrawn by D36 §3 — arm
      bodies are `unit` statement blocks; the select yields the tag; see
      note below.)*
- [x] The `otherwise` arm, when present, also returns the tag (`-1`).
      *(Withdrawn by D36 §3 — `otherwise` is a `unit` block; tag `-1` is the
      select's value; see note below.)*

> **Added by D-T01** (D36 §3/§2): arm conditions are bare `Ident`s of
> channel type (local or parameter; channel globals are `ChannelNotStorable`;
> `const` channel locals work, so no mutability gate), read-only; anything
> else is `SelectNonChannelPlace`. Arm bodies (including `otherwise`) are
> `unit` statement blocks — a non-unit arm body is `SelectArmTypeMismatch`.
> **This card also owns `std.concurrent.close` typeck wiring** (D36 §2):
> builtin row `(channel<T>) -> unit`, rewrite carrying the static
> `payload_is_unit` flag, read-only ownership walk; the resolver picks the
> row up automatically.
>
> **As-built (this card)** (2026-12-22): resolver + typeck for `select` and
> the `std.concurrent.close` typeck wiring, closing the D-T04 staging gap
> (the HIR node now carries the arm bodies and the `otherwise` block).
> - **Resolver** (`resolver/hir.rs`, `resolver/mod.rs`):
>   `ExprHir::Select(ExprSelectHir)` replaces the channels-only tuple;
>   `ExprSelectHir { arms: Vec<SelectArmHir>, otherwise: Option<BlockHir>,
>   hir_id, span }` and `SelectArmHir { channel, body }`.
>   `resolve_select_expr` resolves each channel in the enclosing scope and
>   each body + `otherwise` through `resolve_block` (fresh block scopes).
>   Probe (`/tmp/dt05/select_body_error.fln`): `select { when c { y =
>   not_there; } };` → `Compile error: resolve: 1 error(s)` /
>   "undeclared variable `not_there`" (the D-T04 staging gate previously
>   reported `select is not supported yet`).
> - **Typed HIR** (`typeck/typed_hir.rs`): `TypedExprHir::Select(
>   TypedExprSelectHir)` with `TypedSelectArmHir { channel, body }`,
>   `otherwise: Option<TypedBlockHir>`, `ty: int`, `hir_id`, `span`; and
>   `TypedExprHir::ChannelClose { channel, payload_is_unit: bool, span }`
>   carrying the static `T = unit` verdict for D36 §1.
> - **Typeck** (`typeck/infer.rs`, `typeck/error.rs`): `typeck_select_expr`
>   requires each arm condition to be a bare `Ident` of `Type::Channel`
>   (`SelectNonChannelPlace { found }` otherwise; params and `const` locals
>   pass, mutability irrelevant) and types each body/`otherwise` through
>   `typeck_select_block` (a statement block with `expected = None`, loop
>   depth cleared like a `choose` arm, required to be `unit` or
>   `SelectArmTypeMismatch { found }`); the select yields `int`. Ownership
>   (`typeck/ownership.rs`) walks channels read-only and merges
>   arm/`otherwise` exits with `may_fallthrough = false` (`walk_select` +
>   the back-edge scan). `std.concurrent.close` is a new Schematic
>   `(channel<T>) -> unit` Intrinsic row after `std.concurrent.split`;
>   `typeck_schematic_builtin_call` rewrites it to `ChannelClose` with
>   `payload_is_unit = matches!(payload_ty, Type::Unit)` (same arity and
>   `InvalidOperand` diagnostic shape as `split`); the resolver picks the
>   row up automatically from the builtin table.
> - **Lower staging** (`lower/mod.rs`, `lower/slots.rs`): no opcode yet —
>   `ChannelClose` and `Select` reject at lowering with
>   `UnsupportedFeature { feature: "channel close lowering (ChanClose)" }`
>   / `{ feature: "select lowering (Select)" }` (D-T06 owns the CFG and
>   encodings, D36 §2/§4); `slots.rs` walks both new node shapes.
> - **Tests**: 12 typeck unit tests in `fleen-compiler/src/typeck/tests.rs`
>   (tag/places, `SelectNonChannelPlace`, `SelectArmTypeMismatch`, body
>   typeck, read-only channel, arm loop boundary + depth restore, ownership
>   merge, discarded unit tail-expression moves, `ChannelClose`
>   `payload_is_unit` true/false, read-only close, close non-channel/arity)
>   plus `fleen-compiler/tests/resolver_integration.rs::
>   resolve_select_walks_arm_bodies_and_otherwise`; the `typeck_with_std`
>   helper runs the compiler's shared `typeck_pre_parsed` prefix so the
>   close tests can inspect `ChannelClose`. Removed the D-T04 temporary
>   `tests/typeck/invalid/select_staging_gate.fln` (the gate moved to
>   lower).
> - **Review fixes folded**: (1) `ownership.rs` `walk_block` previously
>   skipped a block's tail expression whenever `tail_producer` was `false`,
>   which dropped moves/reads inside a unit-typed tail of a `select` arm or
>   `otherwise` block (and in `while`/`for` bodies); the tail is now walked
>   with `producer = false` (still discarded as a value). (2) `SelectNonChannelPlace`
>   with `found: Type::Channel(_)` (a channel-typed non-identifier
>   expression such as `get(move c)`) now explains that a bare identifier is
>   required rather than printing "found `channel<int>`". (3) The `split` and
>   `close` rewrites in `typeck_schematic_builtin_call` share one arm for
>   arity and non-channel `InvalidOperand` checks. (4) `lib.rs` factors
>   `typeck_pre_parsed` out of `compile_pre_parsed` so `typeck_with_std`
>   reuses the compiler's real pipeline prefix.
> - **Probes** (`fleen-vm --no-color` on `/tmp/dt05/*.fln`): valid select →
>   "Compile error: lower: unsupported feature: select lowering (Select)";
>   `when n` / `when 1 + 2` → "select arm condition must be a channel place
>   — a bare identifier of type `channel<T>`, found `int`"; `when c { 1 }` →
>   "select arm body must have type `unit`, found `int` — arm bodies are
>   statement blocks whose value is discarded"; `break` in an arm → the
>   break diagnostic naming the `choose`/`select` arm boundary; valid close
>   (const channel, double close, send after close) → "Compile error:
>   lower: unsupported feature: channel close lowering (ChanClose)" (typeck
>   + ownership passed); non-channel close → "invalid operand type `int` for
>   operator `std.concurrent.close`"; `close()` → "expected 1 arguments,
>   found 0".
> - **Builtin-table pins regenerated** (50 → 51 builtins): the new row
>   adds a 26-byte `std.concurrent.close` name constant (20-char name + `02`
>   tag + 4-byte length) plus an 18-byte builtin function record = +44
>   bytes. `fleen-compiler/src/codegen/tests.rs` `FLAG_OFF_V7_EXPECTED_HEX`
>   2159 → 2203 bytes; `fleen-vm/tests/std_byte_identity.rs`
>   `STD_PROBE_EXPECTED` 2633 → 2677 bytes (version still v8);
>   `tests/fixtures/v3/aggregate.flnc` 3604 → 3648 bytes (still v3,
>   regenerated via `regenerate_fixtures`).
> - **Unowned gap found**: PLAN §4's `std/concurrent.fln` close
>   documentation row has no owning card; it is not updated here because
>   close's runtime behavior is not observable until D-T08 (L14 — no
>   unprobed behavior claims in shipped docs). D-T06–D-T10 or a docs card
>   should land it.
> - **Gates**: `cargo fmt --all -- --check`, `cargo clippy --workspace
>   --all-targets -- -D warnings`, `cargo test --workspace` (all suites `0
>   failed`) and `cargo doc --workspace --no-deps`.

### D-T06 — Lower / CFG: `Select`

- [x] `Select` lowers to a CFG block that emits `Select n` (the arm count),
      then tag dispatch over the tag; each arm's body is a CFG block; the
      `otherwise` arm is the default target. *(Planning text said "jump
      table"; a `Dup`/`ConstInt`/`Eq`/`JumpIfFalse` chain replaces it — no
      jump-table opcode exists. See As-built below.)*
- [x] No-ready-and-no-`otherwise` takes the `Select` suspension path.
      *(Superseded by D36 §4 — suspension runs inside the VM `Select` opcode
      via D-T08's multi-channel waiter registry, not MIR `Suspend` emitted
      by lowering; see note below.)*

> **Added by D-T01** (D36 §2/§4): **this card also owns `std.concurrent.close`
> lowering** — emit `ChanClose` with the `u8 payload_is_unit` operand from
> the static payload type (D36 §1). `Select` pushes arm channels in
> declaration order (arm 0 deepest) before the opcode. The no-ready path is
> D-T08's multi-channel waiter registry, not the single-channel
> `park_on_channel` queue (D36 §4).

> **As-built (this card)** (2026-12-23): `ChanClose` + `Select` MIR and
> lowering; the bytecode encoding and verify gate stay with D-T07.
> - **MIR** (`lower/mir.rs`): `MirInstrKind::ChanClose(bool)` (`ch → unit`,
>   Δ0, min 1; `bool` = static `payload_is_unit`, which D-T07 encodes as the
>   `u8` `0`/`1` operand) and `MirInstrKind::Select(u16)` (pops `n` handles,
>   arm 0 deepest, pushes the `int` tag; stack delta `1 - n`, min `n`;
>   stack/operand shapes checked against `docs/BYTECODE.md` §5.24/§5.25).
> - **Lower** (`lower/mod.rs`): `ChannelClose` lowers its channel with
>   `lower_expr_into` (`Access::Copy` → `LoadLocal`, an Rc handle bump — no
>   `MoveLocal`/`CloneLocal`) then `ChanClose`; the `unit` result rides the
>   ordinary statement `Pop`. `lower_select` loads arm channels in
>   declaration order (arm 0 deepest) then `Select(n)`; `n` is checked with
>   `u16::try_from` and `n == 0` is a defensive `UnsupportedFeature` (parser
>   `SelectNeedsArm` and typeck already enforce `n ≥ 1`). The tag stays on
>   the stack: each test block emits `Dup; ConstInt(i); Eq; JumpIfFalse` to
>   the next test block, and its untaken edge falls through to the
>   physically next arm block (`fb.spill_for_fallthrough()` before tests
>   protects `if`/`while` callers that pre-allocated blocks). Each arm body
>   and the `otherwise` body run `lower_block` + `Pop` (discarding the
>   block's `unit`, leaving `[..., tag]`) and `Jump(merge)`. The last test
>   block's unconditional default `Jump` targets the `otherwise` block (tag
>   is already `-1`), or `merge` directly when `otherwise` is absent. Merge
>   therefore has the tag as the select's `int` value with no temp slot.
>   **No `Suspend` is emitted** — suspension is inside the VM's `Select`
>   implementation (D-T08 multi-channel waiter registry, D36 §4 / BYTECODE
>   §5.25).
> - **Encoding boundary vs D36 §2's "lowering, encoding" wording**: D36 §2
>   and D-T01's note loosely name "encoding" for D-T05/D-T06, but D-T02's
>   as-built and D-T07's card explicitly assign the `Opcode` variants,
>   encoder path and `V10_OPCODES` to D-T07. This card follows the A-T10
>   precedent: `codegen/encoder.rs::mir_opcode` rejects
>   `ChanClose(_)` and `Select(_)` with `CodegenError` ("channel close /
>   select opcodes (ChanClose/Select) land in D-T07"). `is_v10_trigger` and
>   `V10_OPCODES` are untouched, so non-feature modules stay byte-identical
>   and no golden pin or fixture moved.
> - **Comment ticket refs updated**: `lower/slots.rs` (select slot walk),
>   `codegen/mod.rs` (two trigger comments now name D-T07 for the
>   `ChanClose`/`Select` trigger arms), `typeck/builtins.rs` (close comment:
>   lower D-T06, encoding D-T07, VM D-T08), `typeck/tests.rs`
>   (`typeck_with_std` doc comment).
> - **Tests** (`lower/tests.rs`): 5 tests
>   (`dt06_channel_close_loads_handle_read_only_and_passes_static_unit_flag`,
>   `dt06_select_with_otherwise_pushes_channels_in_order_and_dispatches_tags`,
>   `dt06_select_without_otherwise_defaults_to_merge_with_minus_one_tag`,
>   `dt06_select_as_statement_and_nested_if_bodies_stay_stack_balanced`,
>   `dt06_chan_close_and_select_hit_the_d_t07_codegen_staging_gate` — the
>   last runs `codegen` on close-only and select-only MIR separately so
>   each `mir_opcode` arm is pinned on its own). `stack_delta` gained the
>   `ChanClose` (`0`) and `Select` (`1 - n`) entries, and the worklist body
>   of `lower_block_entry_stack_depths_are_consistent` was extracted into
>   `assert_consistent_stack_depths(&Mir)` (also skipping builtin
>   placeholders and asserting `d >= 1` before a conditional pop); all four
>   CFG tests run it, so cross-predecessor merge depths and `Return` depth
>   are checked structurally, not by inspection.
> - **Probes** (`./target/debug/fleen-vm --no-color` on `/tmp/dt06/`):
>   `/tmp/dt06/select_ok.fln` (two `channel<int>` params, `a.recv()` /
>   `b.recv()` inside arms, `otherwise`, passed via `f(move a, move b)`)
>   and `/tmp/dt06/close_ok.fln` (`std.concurrent.close` on a `channel<unit>`)
>   both print `Compile error: codegen: codegen error: channel close /
>   select opcodes (ChanClose/Select) land in D-T07` — they clear resolve,
>   typeck, ownership and lower and stop at the D-T07 gate (D-T05 stopped
>   both at `lower: unsupported feature: …`). Side observation from probing
>   (not a select rule): passing `f(a, b)` without `move` fails earlier in
>   typeck with the pre-existing channel ownership-boundary error
>   (`cannot use owned value \`a\` (\`channel<int>\`) without transferring
>   ownership`).
> - **Docs**: this card's checkboxes + record, the TICKETS header status
>   line, the D-T07 `Added by D-T06` handoff note, and the `docs/DESIGN.md`
>   §18 roadmap status string (`D-T06 complete; D-T07 next`).
> - **Gates**: `cargo fmt --all -- --check`, `cargo clippy --workspace
>   --all-targets -- -D warnings`, `cargo test --workspace` (all suites `0
>   failed`) and `cargo doc --workspace --no-deps` all pass.

> **Review fixes** (2026-12-24, folded after the two-axis review of `cdcf2ba`):
> - **HIGH — `merge`/`otherwise` physical block order** (`lower/mod.rs`):
>   `lower_select` used to allocate `merge` before `ob` and return on `merge`,
>   leaving `otherwise` (and any blocks its body created) physically *after*
>   `merge`. A caller such as `lower_if` emits `JumpIfFalse` into the block
>   `lower_select` leaves current without spilling afterwards, so when a
>   select-with-`otherwise` sat in condition/scrutinee position (`if`/`while`
>   condition, `and` LHS), `merge`'s untaken fallthrough landed in the
>   `otherwise` body and re-entered `merge` at stack depth 0 instead of 1
>   (reproduced by the new regression test on the pre-fix layout:
>   `inconsistent entry depth at BlockId(3) in f`). Fixed by emitting
>   `otherwise` (with a deferred `jump_later` to `merge`) *before* allocating
>   `merge`, so `merge` is physically last and is the block left current.
> - **`n == 0` guard**: the defensive `UnsupportedFeature` return described
>   above is replaced by `unreachable!` with the parser/typeck invariant
>   comment (SPEC §4 invariant-violation rule). `u16::try_from` for > 65535
>   arms stays `UnsupportedFeature`.
> - **Doc comment**: `lower_select`'s doc no longer claims `-1` is on the
>   stack on the no-`otherwise` default edge — on a real no-ready poll the VM
>   suspends inside `Select`; that edge is a defensive fallback only.
> - **Test helpers de-duplicated**: `typeck_with_std` moved to `lib.rs`
>   (`#[cfg(test)] pub(crate)`) and is shared by `typeck/tests.rs` and
>   `lower/tests.rs`; `block_pos` is shared with `assert_consistent_stack_depths`,
>   and the older `assert_stack_depths_consistent` now delegates to
>   `assert_consistent_stack_depths` (it was the copied worklist source, not a
>   `lower_block_entry_stack_depths_are_consistent` extraction as stated above).
> - **Tests**: added a sixth test,
>   `dt06_select_with_otherwise_in_condition_positions_stays_stack_balanced`
>   (`if` condition, `while` condition, `and` LHS). The two D-T06 checkboxes
>   above now carry their inline amendments ("jump table" → tag-dispatch
>   chain; `Suspend` → VM `Select` suspension), and the `docs/DESIGN.md` §18
>   status string restores the accidentally dropped `D-T05 complete`.

### D-T07 — Bytecode v10: `ChanClose` + `Select` + verify

- [x] `ChanClose` **`0xCF`**: stack `ch → unit`. Verify checks the stack
      shape.
- [x] `Select` **`0xD0`**: operand `u16 n`, then `n` channel operands are
      popped (`−n+1`); pushes the `int` tag. Verify checks `n ≥ 1` and the
      stack shape.
- [x] Both are rejected in v1–v9 modules (`OpcodeNotAllowedInVersion`).
- [x] The v10 content-driven trigger set includes both (PLAN §2).

> **Added by D-T01** (D36 §1): `ChanClose` carries an added operand — a
> `u8 payload_is_unit` boolean discriminant (`0`/`1`, `verify` validates
> it), which makes the D27 `RecvOnClosedChannelTypeMismatch` backstop
> computable without touching v1–v9 `ChannelRecv`.

> **Added by D-T06** — exact handoff points now that MIR and lower exist:
> - `codegen/bytecode.rs`: add `Opcode::ChanClose = 0xCF` and
>   `Opcode::Select = 0xD0`, their `operand_len` entries (`1` and `2` — the
>   `instr_len` length assertion in `encoder.rs` catches any mismatch) and
>   `from_byte` arms. Update the D-T02 pin
>   `chan_close_and_select_slots_are_unallocated` (and the `0xCF` assertions
>   in `enum_opcode_numbers_lock_the_v6_range` and
>   `partial_apply_opcode_numbers_lock_the_v8_range`) which assert
>   `from_byte(0xCF)` returns `None` today.
> - `codegen/encoder.rs`: replace D-T06's two-arm `mir_opcode` staging gate
>   with `Opcode::ChanClose` / `Opcode::Select` and add `emit_instr` operand
>   arms (`ChanClose(flag)` → `emit_u8(u8::from(*flag))` so `0`/`1` matches
>   D36 §1; `Select(n)` → `emit_u16(*n)`). `codegen/mod.rs` `is_v10_trigger`
>   gains both variants in the same commit as verify's `V10_OPCODES` (the
>   A-T15 rule). `lower/tests.rs::
>   dt06_chan_close_and_select_hit_the_d_t07_codegen_staging_gate` asserts
>   the staging gate rejects both — invert or replace it when the gate
>   comes out.
> - Verify: `V10_OPCODES` membership (v1–v9 rejection), `ChanClose` operand
>   `0`/`1` + `pops 1, pushes 1`, `Select` `n ≥ 1` + `pops n, pushes 1`
>   (BYTECODE §5.24–§5.25, §8).

> **As-built (2026-12-24)**: `Opcode::ChanClose = 0xCF` (`operand_len = 1`,
> `u8 payload_is_unit` emitted as `u8::from(bool)`) and `Opcode::Select =
> 0xD0` (`operand_len = 2`, `u16 n`) were added to `from_byte`; `mir_opcode`
> replaced D-T06's loud staging gate with the two variants. `codegen::mod::is_v10_trigger`
> gained `ChanClose(_)` / `Select(_)` in the same commit as `fleen-verify`'s
> `V10_OPCODES` (now 8 members, A-T15 symmetry); v1–v7 trip the ascending V8
> range gate first, v8–v9 the V10 membership gate. Verify's new errors are
> `ChanClosePayloadIsUnitInvalid { pc, flag }` and `SelectArmCountZero { pc }`
> (with a private `u8_at` helper alongside `u16_at`), and `stack_effect` is
> `(0, 1)` for `ChanClose` and `(1 - n, n)` for `Select`. `fleen-vm`'s
> exhaustive dispatch gained a loud `Unimplemented("ChanClose")` /
> `Unimplemented("Select")` staging arm — execution is D-T08.
> All five staged pins were inverted/replaced: `chan_close_and_select_slots_are_allocated_to_0xcf_and_0xd0`,
> the `0xCF` assertions in the v6/v8 numbering tests,
> `dt07_chan_close_and_select_encode_to_v10`, and D-T02's verify boundary
> pin (now six verify tests covering decode, v1–v9 rejection, operand
> validation, stack shape, and full source→bytecode→verify for close/select).
> `cargo fmt -- --check`, `cargo clippy --workspace --all-targets -- -D
> warnings`, `cargo test --workspace` (all suites 0 failed), and `cargo doc
> --no-deps` all pass; flag-off `.flnc` byte-identity snapshot unchanged.
>
> **Review fold (2026-12-24)**: folded both review axes — deduplicated the u8
> operand readers behind `u8_at` and removed the redundant `u8_operand`
> wrapper; collapsed the repeated `v10_module` test boilerplate into
> `v10_code` and dropped `compile_src` in favour of `fleen_compiler::compile`;
> switched the VM staging arm from `InvalidOpcode` (which means an unknown
> byte) to `RuntimeErrorKind::Unimplemented`; added the `ChanClose` / `Select`
> rows to BYTECODE §8's Δdepth table; and reconciled PLAN §2 with BYTECODE §8's
> ascending range-gate order for v1–v7 rejection of `0xCF` / `0xD0`.
>
> **Updated by D-T08**: `Select` gained a second operand, `u8 has_otherwise`
> (so `Opcode::Select.operand_len()` is `3`, MIR is `Select(u16, bool)`, and
> verify rejects `has_otherwise` values outside `0`/`1` with
> `SelectHasOtherwiseInvalid`). D-T07's `u16 n`-only encoding could not tell
> the VM whether to push `-1` or suspend on a no-ready poll. `ChanClose`'s
> encoding and both v10 gates are unchanged; the `Unimplemented` staging
> arms in `fleen-vm` were replaced by real execution in D-T08.

### D-T08 — VM: closed-channel state, EOF sentinel, `SendOnClosedChannel`

- [x] A channel value gains a `closed: bool` flag (set by `ChanClose`,
      idempotent).
- [x] `send` on a closed channel → runtime error `SendOnClosedChannel`.
- [x] `recv` on a closed channel: drains residuals first; once empty,
      returns `unit` (D26). The `recv` signature in the type system is
      unchanged (D27) — the `unit` sentinel is a runtime fact, and the
      `RecvOnClosedChannelTypeMismatch` backstop fires only when a
      closed-drained `unit` flows into a `T`-typed slot. *(Superseded by
      D36 §1 — EOF yields `Unit` only on `channel<unit>`; on a non-unit
      channel closed-drained `recv` raises `RecvOnClosedChannelTypeMismatch`
      at the recv, or at close for a parked receiver; see note below.)*
- [x] `select` polls each arm's channel for readiness (D30); the first
      ready arm in declaration order wins; no-ready + `otherwise` → tag
      `-1`; no-ready + no `otherwise` → suspend (D30). *(Readiness is
      recv-readiness only, D36 §4 — see note below.)*

> **Added by D-T01** (D36 §1/§2/§4): readiness is **recv-readiness**
> (buffer non-empty, parked sender, or closed; a parked receiver is not a
> readiness condition). `ChanClose`'s `payload_is_unit` operand decides
> closed-drained `recv`: `Value::Unit` on unit channels, else
> `RecvOnClosedChannelTypeMismatch`. Close marks the shared `ChannelInner`
> closed (idempotent through `split`), rejects only post-close sends
> (`SendOnClosedChannel`), keeps pre-close parked senders deliverable, and
> wakes parked receivers and select waiters. Select waiters need a
> multi-channel registry rooted like `channel_waiters`, pruned, and counted
> by `has_blocked_channel_tasks`; a sync-frame no-ready no-`otherwise`
> select is the immediate `ChannelDeadlock`.

> **As-built (2026-12-24)**: VM execution of `ChanClose` (`0xCF`) and
> `Select` (`0xD0`) replaces D-T07's `Unimplemented` staging arms, plus the
> `has_otherwise` operand fix and the `std/concurrent.fln` doc row (the PLAN
> §4 row that previously had no owning card).
> - **Integration seam closed — `Select` encoding**: D-T07 encoded
>   `Select(n)` as `u16 n` and D-T06 emitted those identical bytes whether
>   or not `otherwise` existed, yet BYTECODE §5.25 makes the no-ready action
>   differ (push `-1` vs suspend). Added trailing `u8 has_otherwise` (`1` iff
>   `e.otherwise.is_some()`): `MirInstrKind::Select(u16, bool)`,
>   `Opcode::Select.operand_len()` `2 → 3` (encoder emits `emit_u16(n)` then
>   `emit_u8(0|1)`; stack effect `1 - n` unchanged), `lower_select` emits
>   `Select(n, e.otherwise.is_some())`, and verify validates the byte (`0`/`1`)
>   via new `VerifyError::SelectHasOtherwiseInvalid { pc, flag }` (its
>   Display is `Select at pc {pc} has_otherwise operand is {flag}, expected 0 or 1`).
>   BYTECODE §5.25 table + as-built correction updated; D-T06/D-T07 pins and
>   D-T07's verify tests updated to the 4-byte encoding (all still reject
>   `0xD0` in v1–v9 and keep `V10_OPCODES` membership unchanged). Only v10
>   `Select` bytes changed; non-feature modules remain byte-identical
>   (`std_byte_identity` pin and all e2e snapshots unchanged).
> - **`ChannelInner` state** (`fleen-vm/src/value.rs`): added `closed: bool`
>   and `payload_is_unit: bool` (both `false` at `ChannelNew`; shared by all
>   `Rc`/`split` handles, no serialized tag — `Value::Channel` runtime
>   layout only).
> - **Runtime errors** (`fleen-vm/src/error.rs`): `SendOnClosedChannel`
>   (Display `send on closed channel`) and `RecvOnClosedChannelTypeMismatch`
>   (Display text equals the `runtime error: ` suffix of the exact
>   `recv_type_mismatch.fln` stderr line quoted below).
> - **`ChanClose` execution** (`do_chan_close`): pops `ch` (`ChannelExpected`
>   on a non-channel), marks `closed = true` and records `payload_is_unit`
>   under one `borrow_mut` (idempotent), then handles `ch.receivers`: for
>   `payload_is_unit == true` each parked chain is popped FIFO with
>   `Value::Unit` injected after its `ChannelRecv` and pushed to scheduler
>   ready; for `payload_is_unit == false` a non-empty `receivers` queue makes
>   `close` itself return `RecvOnClosedChannelTypeMismatch` (D36 §1 — error
>   span is the `close` call, verified; queued chains are then released by
>   `release_channel_waiters` on the run-abort path). Pushes `Value::Unit`
>   (`ch → unit`). Select waiters on the closed channel see `closed` on the
>   next scheduling boundary. `do_channel_send` rejects with
>   `SendOnClosedChannel` right after borrowing `ch` when `ch.closed` (before
>   `payload_kind` mutation), leaving pre-close `ch.senders` untouched;
>   `do_channel_recv` keeps its existing buffer → parked-sender order and
>   only when both are empty and `ch.closed` pushes `Value::Unit` (unit) or
>   returns `RecvOnClosedChannelTypeMismatch` (non-unit) — never parking.
> - **`Select` execution and multi-channel registry** (`do_select`,
>   `SelectWaiter { channels, chain }` on `Vm::select_waiters`): reads `u16 n`
>   and `u8 has_otherwise`; polls handles in declaration order (slice
>   `[stack_len - n ..]`, arm 0 deepest) with `channel_is_recv_ready`
>   (`closed || !buffer.is_empty() || !senders.is_empty()` — parked receivers
>   are not readiness). Ready → truncate the `n` handles and push `Int(tag)`;
>   no-ready + `has_otherwise` → truncate and push `Int(-1)`; no-ready without
>   `otherwise` → leaves the `n` handles on the operand stack and calls the
>   existing `park_on_channel(select_pc)` guard (so sync frames fail
>   immediately with `ChannelDeadlock` and a parking `Select` returns early
>   from `step` without advancing `ip`). The detached innermost chain
>   resumes at `select_pc` (the `Select` instruction itself) with those `n`
>   handles restored on top of its operands, so it **re-polls from scratch**
>   on wake. `wake_ready_select_waiters` runs at the top of each `drive_join`
>   and `join_spawn_ids` loop body (just before `scheduler.next_task()`):
>   every waiter with at least one recv-ready channel is removed from
>   `select_waiters` and enqueued FIFO (`ready_at_ms: None`); re-polling on
>   resume handles competing consumers draining the channel first (loser
>   re-parks cleanly). `has_blocked_channel_tasks` returns `true` when
>   `select_waiters` is non-empty (so an all-select-blocked run raises
>   `ChannelDeadlock` instead of hanging or silently exiting the join);
>   `release_channel_waiters` also clears `select_waiters` on abort, and a
>   `#[cfg(test)] select_waiter_count()` observation point mirrors
>   `channel_waiter_count()`. Entries are removed on wake (not lazily pruned
>   by liveness), which keeps the registry exact while tasks are running.
> - **Tests**: 15 new `dt08_*` tests in `fleen-vm/src/tests.rs` (plus the
>   existing compiler/verify `Select` pins updated for `has_otherwise`,
>   including `SelectHasOtherwiseInvalid` for `2`/`0xFF` and 2-byte vs
>   3-byte `Select` operand truncation). New source tests run full
>   `compile → fleen_verify::verify → Vm::run` (asserting v10) with captured
>   stdout / return value / post-run registry counts. Covered: `const`
>   handle close, idempotent close, `split`-visible close, send-on-closed,
>   buffer drain before mismatch (pins `10`, `20` then error), repeatable
>   `channel<unit>` EOF into `unit`-typed slots in sync `main`, pre-close
>   rendezvous parked sender delivered after close (`got` / `42` /
>   `send-done` lines in that order), two parked unit receivers both woken
>   by close, non-unit parked receiver failing at the `close` source line,
>   tag tiebreak/`-1`/arm-body dispatch, closed arm ready + unit EOF recv in
>   arm body, park+wake on later send, park+wake on parked rendezvous sender,
>   park+wake on close, sync select `ChannelDeadlock` + one/two-task parked
>   select `ChannelDeadlock`, contending select consumers both receiving
>   without duplicate/lost values and both registries draining to 0, and
>   statement-position `select` stack balance. A hand-built v10 module test
>   pins the `Select` `has_otherwise` byte offset in the VM decoder directly.
> - **L14 CLI probes** (run with `./target/debug/fleen-vm --no-color` on
>   `/tmp/dt08/*.fln`, built from this tree):
>   - `send_on_closed.fln` (`close` then `ch.send(1)`): exit 1, stderr
>     first line `runtime error: send on closed channel` (span `ch.send(1)`).
>   - `select_deadlock.fln` (one task parked in no-`otherwise` `select`,
>     nothing else runnable): exit 1, stderr first line
>     `runtime error: channel deadlock: all tasks blocked with no ready task and no pending timer`.
>     Note for D-T09: this multi-task deadlock is detected in `drive_join`
>     after chains detached, so its span points at `main`'s `std.async.run`
>     line, whereas a sync-frame select fails at `park_on_channel` and its
>     span points at the `select` itself (both probed).
>   - `recv_type_mismatch.fln` (`close` non-unit then `ch.recv()`): exit 1,
>     stderr first line `runtime error: receive on closed and drained channel: EOF yields \`unit\`, which does not match the channel's non-unit payload type`
>     (span `ch.recv()`).
>   - `merge_ok.fln` (two producers sending `10,11` and `20,21` on buffered
>     channels, consumer looping 4 times on a no-`otherwise` two-arm select
>     that recvs in its arm body): exit 0, stdout lines `a`, `10`, `a`, `11`,
>     `b`, `20`, `b`, `21` in that exact order (declaration-order tiebreak
>     drains arm 0 before arm 1). All outputs above were observed in this run.
> - **`std/concurrent.fln` doc row (PLAN §4)**: updated the header note
>   (`split` / `close` builtins) and replaced "There is no `close`" with the
>   verified `close` / `recv`-EOF / `select` behavior above. Comment-only;
>   `fleen-vm/tests/std_byte_identity.rs` (`std_probe_dump_is_pinned`) and
>   the `FLAG_OFF_V7_EXPECTED_HEX` compiler pin pass unchanged.
> - **Files changed by this card**: `docs/BYTECODE.md`, `docs/DESIGN.md`,
>   `docs/0.1.0/TICKETS.md`, `docs/0.1.0/PLAN.md` (§4 row status marker only),
>   `std/concurrent.fln`, `fleen-compiler/src/codegen/{bytecode,encoder,mod,tests}.rs`,
>   `fleen-compiler/src/lower/{mir,mod,tests}.rs`,
>   `fleen-verify/src/{verify,tests}.rs`, and
>   `fleen-vm/src/{error,value,vm,tests}.rs` (L13 full-file accounting).
> - **Deliberately not in scope**: D-T09's `tests/e2e/invalid/{send_on_closed,select_deadlock,recv_type_mismatch}.*`
>   fixtures and D-T10's `tests/e2e/valid/{select_demo,select_otherwise,close_drain}.*`
>   fixtures are owned by those cards (`std/concurrent.fln`'s PLAN §4 doc row
>   is closed here). DESIGN §17's `close`/`select` matrix cells already read
>   `✅` (pre-existing).
> - **Gates**: `cargo fmt --all -- --check`, `cargo clippy --workspace
>   --all-targets -- -D warnings`, `cargo test --workspace` (all suites
>   `0 failed`), and `cargo doc --workspace --no-deps` all pass.
> - **Review fold (2026-12-24)**: folded the Standards axis findings —
>   `do_select` now polls `self.stack[base..]` directly and clones the `Rc`
>   handles only on the parking branch (removing the per-poll `Vec` allocation
>   on the two non-parking paths, AGENTS.md hot-path rule); synchronized
>   `PLAN.md` §2's `Select` row and verify summary with `BYTECODE.md` §5.25's
>   `u8 has_otherwise` operand; collapsed the `run_v10_src` /
>   `run_v10_captured` / `run_v10_full` test-helper chain into `run_v10_full`
>   alone. Spec axis had no findings.

### D-T09 — Concurrency invalid fixtures

- [x] `tests/e2e/invalid/send_on_closed.fln` + `.exit` + `.stderr`
      (`SendOnClosedChannel`).
- [x] `tests/e2e/invalid/select_deadlock.fln` + `.exit` + `.stderr`
      (`ChannelDeadlock` — every task blocked in a no-`otherwise` `select`,
      D32).
- [x] `tests/e2e/invalid/recv_type_mismatch.fln` + `.exit` + `.stderr`
      (`RecvOnClosedChannelTypeMismatch` backstop).
- [x] `tests/typeck/invalid/select_non_channel.fln`
      (`SelectNonChannelPlace`).
- [x] `tests/typeck/invalid/select_arm_type_mismatch.fln`
      (`SelectArmTypeMismatch`).
- ~~`tests/resolver/invalid/select_reserved.fln`~~ — **moved to D-T03**
      as `tests/e2e/invalid/select_as_identifier.{fln,.exit,.stderr}`: a
      reserved word is rejected by the *parser*, so a resolver-invalid
      fixture would fail the harness's `parse(...).expect(...)` instead of
      pinning the diagnostic (see D-T03's as-built note). No checkbox: this
      item is not a D-T09 deliverable.

> **Added by D-T01** (D36 §1): `recv_type_mismatch.fln` exercises the
> non-unit `channel<int>` closed-drained `recv` path; a `channel<unit>`
> closed-drained `recv` is valid (`Value::Unit`), not this error.

> **Added by D-T08** (verified stderr from the D-T08 L14 probes — `.stderr`
> matching is substring-based, so pin these lowercase phrases, not the Rust
> variant names): `send_on_closed.fln` → `send on closed channel`;
> `select_deadlock.fln` → `channel deadlock`; `recv_type_mismatch.fln` →
> `receive on closed and drained channel`. All three exit with code `1`.
> For `select_deadlock.fln`, a single task parked in `select` (or all tasks
> parked in `select`) raises `ChannelDeadlock` in `drive_join` whose span
> sits on the join caller's `std.async.run` line; an immediate sync-frame
> `select` without `otherwise` raises `ChannelDeadlock` at the `select`
> span. Both carry the `channel deadlock` needle.

> **As-built (this card)** (2026-12-25): fixtures only — no compiler, VM
> or std source change. All five pins were written from the current tree's
> behavior and verified through the real harnesses before recording.
> - **`send_on_closed`**: capacity-1 `channel<int>`, `std.concurrent.close(ch)`
>   then `ch.send(1)`. Running `./target/debug/fleen-vm --no-color` on
>   `tests/e2e/invalid/send_on_closed.fln` exited `1` with stderr first line
>   `runtime error: send on closed channel` and span `8:5` (`ch.send(1)`).
>   `.stderr` needle: `send on closed channel`.
> - **`select_deadlock`**: one `async func waiter(c: channel<int>)` executing
>   `select { when c { } };` on an empty, never-closed capacity-1 channel,
>   driven by `std.async.run([waiter(move ch)])` in `main` (only
>   `import std.async;` needed). Chosen over a sync-frame `select` so the run
>   parks in `select_waiters` and fails via `drive_join`'s deadlock accounting
>   (`has_blocked_channel_tasks`), rather than `do_select`'s immediate sync
>   check at the `select` span. `park_on_channel`'s sync guard is covered by
>   `tests/e2e/invalid/channel_deadlock.fln` (sync `recv`) and
>   `fleen-vm/src/tests.rs::dt08_select_deadlock_sync_guard_and_all_tasks_parked`
>   (sync `select`). Probe exit `1`,
>   stderr first line
>   `runtime error: channel deadlock: all tasks blocked with no ready task and no pending timer`
>   with span `13:5` on `main`'s `std.async.run` line — confirming the D-T08
>   handoff's span note on this fixture's committed line numbers. `.stderr`
>   needle: `channel deadlock`.
> - **`recv_type_mismatch`**: capacity-1 `channel<int>` closed with an empty
>   buffer, then `x = ch.recv()`. Probe exit `1`, stderr first line:
>   ``runtime error: receive on closed and drained channel: EOF yields `unit`, which does not match the channel's non-unit payload type``
>   (span `9:9`, `ch.recv()`). `.stderr` needle:
>   `receive on closed and drained channel`. Per D-T01/D36 §1 the EOF value
>   would be `unit`, which mismatches the static non-unit `int` payload — not
>   a compile-time type error (the binding `x` infers `int` and fails only at
>   runtime).
> - **Typeck fixtures carry `// expect-typeck:` directives**: without one,
>   `typeck_integration.rs::typeck_invalid_files` only asserts `is_err()`, so
>   an unrelated failure would fake a green pin. `select_non_channel.fln`
>   pins `SelectNonChannelPlace` (`when n` with `n = 1`; CLI probe exit `1`,
>   first two lines ``Compile error: typeck: 1 error(s)`` and
>   ``   error: select arm condition must be a channel place — a bare identifier of type `channel<T>`, found `int` ``).
>   `select_arm_type_mismatch.fln` pins `SelectArmTypeMismatch`
>   (`when c { 1 }` on a `channel<int>`; CLI probe exit `1`, `1 error(s)` and
>   ``   error: select arm body must have type `unit`, found `int` — arm bodies are statement blocks whose value is discarded ``).
> - **Moved resolver bullet left without a checkbox**: `select_reserved.fln`
>   was never meant to exist under `tests/resolver/invalid/`; its replacement
>   `tests/e2e/invalid/select_as_identifier.{fln,.exit,.stderr}` landed in
>   D-T03, so no new fixture was created for it.
> - **Files changed by this card** (12): `docs/0.1.0/TICKETS.md`,
>   `tests/e2e/invalid/{send_on_closed,select_deadlock,recv_type_mismatch}.{fln,exit,stderr}`
>   (9 files), and
>   `tests/typeck/invalid/{select_non_channel,select_arm_type_mismatch}.fln`
>   (2 files).
> - **Gates**: targeted `invalid_programs_fail_with_expected_error` and
>   `typeck_invalid_files` pass; full `cargo fmt --all -- --check`,
>   `cargo clippy --workspace --all-targets -- -D warnings`,
>   `cargo test --workspace`, and `cargo doc --workspace --no-deps` all pass.
> - **Review fold (2026-12-25)**: Standards/Spec review had no hard
>   violations or spec findings; folded all non-blocking notes — dropped the
>   checkbox from the moved `select_reserved` bullet (not a D-T09
>   deliverable), corrected the sync-deadlock coverage claim to distinguish
>   `do_select`'s sync check from `park_on_channel`'s sync guard (covered by
>   `channel_deadlock.fln` for sync `recv` and
>   `dt08_select_deadlock_sync_guard_and_all_tasks_parked` for sync
>   `select`), and quoted both typeck diagnostics with their exact
>   two-space indentation. All four gates re-run green.

### D-T10 — Concurrency valid e2e

- [x] `tests/e2e/valid/select_demo.fln` + `.expected`: two channels, one
      producer each, a `select` consumer that merges them; the output order
      is deterministic (declaration-order tiebreak).
- [x] `tests/e2e/valid/select_otherwise.fln` + `.expected`: the
      `otherwise` arm taken when no channel is ready.
- [x] `tests/e2e/valid/close_drain.fln` + `.expected`: a producer closes,
      the consumer drains the residuals then observes the `unit` EOF.

> **Added by D-T01** (D36 §1): the unit EOF is type-correct only on
> `channel<unit>`, so `close_drain.fln` uses `channel<unit>` — or observes
> only the residuals and the no-deadlock completion.

> **Added by D-T08** (probe note for `select_demo.fln`'s deterministic-output
> requirement): in `/tmp/dt08/merge_ok.fln` (D-T08 probe, verified exit 0),
> two buffered producers pre-send `10,11` and `20,21` and a consumer loops
> `while n < 4` with a `select` arm 0 on `a` / arm 1 on `b` — output was
> deterministically arm 0's two items then arm 1's (`a, 10, a, 11, b, 20,
> b, 21`) because declaration-order tiebreak favors arm 0 while ready and
> the loop's arm bodies run without yielding between poll and `recv`. A
> producer/consumer fixture that interleaves tasks across a shared join
> should pin interleaving that was observed, not assume round-robin FIFO
> task start implies alternating channel arrivals.

> **As-built (2026-12-25)**: three `.fln` + `.expected` pairs (6 files);
> fixtures only, no compiler/VM/std source change. Review fold resolved every
> Standards and Spec finding:
> - `close_drain.fln` sends `unit_value()` from a `func unit_value(): unit {}`
>   helper instead of `c.send(())`: `()` is the `unit` type alias in TYPE
>   position only (D36 §1; `TupleNeedsAtLeastTwoElements` in expression
>   position), so a unit-returning call supplies the two buffered residual
>   values before `std.concurrent.close(c)`; the consumer's third `recv`
>   observes the `unit` EOF (`residual 1`, `residual 2`, `eof`).
> - `select_otherwise.fln` was trimmed to the single no-channel-ready
>   `otherwise` arm (`none ready`), dropping the out-of-scope second select,
>   tag prints and unused imports; `select_demo.fln` and `close_drain.fln`
>   likewise dropped sentinel stdout lines and named split handles
>   (`a_peer`/`b_peer`, `peer`) to match neighbouring channel fixtures.
> - **Gates**: targeted `valid_programs_print_expected_output` passes; full
>   `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets
>   -- -D warnings`, `cargo test --workspace` (all suites `0 failed`), and
>   `cargo doc --workspace --no-deps` all pass.

---

## Board E — Documentation refactor (11 cards)

### E-T01 — `docs/0.1.0/PLAN.md` (done at planning time)

- [x] Landed with decisions D1–D12 / D13–D17 / D18–D25 / D26–D32 (and the
      post-plan D33–D36),
      the 0.1.0/0.1.1 split table (§0.1), the version-semantics note (§0.2),
      the breaking set (§0.3), the bytecode v10 section (§2), and the test
      matrix (§5).

> **As-built (2026-12-25)**: `docs/0.1.0/PLAN.md` (landed in `b8e1518`,
> amended decision-by-decision by the board recap cards A-T01 / B-T01 /
> C-T01 / D-T01) contains all required sections and 36 `### D<n>` decisions
> (D1–D32 + post-plan D33–D36); all 59 cards counted in §6 are present in
> this file. The audit found five stale/inaccurate statements in the PLAN,
> all corrected here without touching any decision body:
> - Header, the v10 trigger list named only 5 of the 8 opcodes and said
>   "stays v8/v9"; aligned with §2's `V10_OPCODES` set (all eight) and
>   "stays at its 0.0.11 version (v8/v9 or lower)".
> - §2 `std.map.entries` bullet said only `MapSet`/`TupleNew` in the same
>   module lift it to v10; corrected to any v10 opcode (e.g. `TupleGet`
>   emitted when destructuring the `entries` tuples).
> - §1 Board A's `STATUS: A-T04 complete … A-T05+ not started` block was
>   stale; replaced with a board-A-complete status pointing at A-T04's
>   as-built corrections, D33/D34, and the A-T10/A-T15 encoding corrections.
> - §2 verify paragraph claimed `TupleGet` checks an index operand against a
>   static arity; `TupleGet` is operand-less (A-T10), so verify checks only
>   stack shape and the VM raises `TupleIndexOutOfRange`. Added `ChanClose`'s
>   `payload_is_unit ∈ {0, 1}` check (D36 §1) and rewrote the broken
>   `for (k, v)` desugar bullet.
> - §5 gained an as-built note: the planned fixture names were settled card
>   by card, and the three-way content-driven pin is in
>   `fleen-compiler/src/codegen/tests.rs` (module-version assertions), not
>   `.flnc` e2e fixtures.
> - **Gates**: `node website/scripts/decisions.js` → `T19 OK: 11 version
>   PLAN(s), 122 decision(s)`, `0.1.0: 36 decision(s)`; `cd website &&
>   npm run build-docs` → `T06 OK: latest=0.1.0 … 16 chapters, 19 sidebar
>   entries`; `scripts/check-versions.sh` still fails until E-T09 bumps the
>   five version places (unchanged cross-card gap).

### E-T02 — `docs/0.1.0/TICKETS.md` (this file)

- [x] Landed with 58 cards (E-T11 is the 59th — added after A-T13, see its
      card). This card closes when the last implementation
      card closes and the release is cut.

> **As-built audit (2026-12-25)**: this file has **59 `### <Board>-T<n>`
> cards** (A 16, B 9, C 7, D 10, E 11, H 3, R 3), matching the card text
> and E-T11's note. The checkbox is deliberately left `[ ]`: per the card's
> own closing condition, E-T02 closes only when every implementation card
> closes and the release is cut. Still open at this audit: E-T04–E-T09,
> H-T01–H-T03, R-T01, R-T03 (R-T02's content work landed early), plus
> `scripts/check-versions.sh` (E-T09's five-place bump). The audit also found
> two stale `[ ]` boxes in A-T04 and A-T06 for the `for (k, v)` pattern slot
> and loop scope — both landed with A-T16 — and ticked them here with
> `*(landed with A-T16)*`. **Gates**: `cd website && npm run build-docs` and
> `node scripts/decisions.js` green.

> **Closed at the release cut (2026-12-26)**: every other card in this file
> is ticked (59/59), the `v0.1.0` tag and six target archives are cut and
> published (see R-T01 as-built), and this card's closing condition is met.

### E-T03 — `docs/DESIGN.md` §17 Feature Matrix

- [x] Add a `0.1.0` column.
- [x] Mark `✅` in the `0.1.0` column for: tuples, map mutable write,
      `std.map.entries`, string escapes (`\0`/`\b`/`\f`/`\uXXXX`),
      `substring`/`slice`/`chars`, channel `close`, channel `select`.
- [x] `Generics (function-level)` and `Operator overloading` move their
      `❌` marker from `(0.1.0)` to `(0.1.1)`.

> **As-built (2026-12-25)**: the matrix content landed with the planning
> commit `b8e1518` and was audited row-by-row here (all 59 rows have 13
> columns, i.e. header + 0.0.1–0.1.0). All seven required features are `✅`
> in the `0.1.0` column (tuples line 1953, mutable map write 1954,
> `std.map.entries` 1933, escapes 1956, `substring`/`slice`/`chars` 1957 and
> 1933, channel `close` 1958, channel `select` 1959). `Generics
> (function-level)` and `Operator overloading` show `❌ (0.1.1)` in the
> 0.0.11 and 0.1.0 columns; the historical `❌ (0.1.0)` annotations in
> 0.0.3–0.0.10 are kept as period-accurate records. One stale reference was
> fixed: the channels row (line 1940) said `(+ close, select; D1–D7)` — a
> copy-paste artifact from the 0.0.9/0.0.10 decision ranges — now `D26–D32`.
> `SPEC.md` §15 line 1168 carries the same `D1–D7` artifact (E-T05's scope;
> not touched here). **Gates**: `cd website && npm run build-docs` and
> `node scripts/decisions.js` green; `scripts/check-versions.sh` still fails
> until E-T09's version bump (unchanged cross-card gap).

### E-T04 — `docs/DESIGN.md` §18 Roadmap

- [x] The `0.1.0` row is rewritten to the four boards (tuples / map
      mutable + `entries` / string escapes + intrinsics / channel `close` +
      `select`) with a pointer to `docs/0.1.0/PLAN.md`.
- [x] A new `0.1.1` row lists the abstraction machinery: function-level
      generics / traits / `impl` / operator overloading / closures /
      recursive types revisit / full `as` matrix / file I/O / `for` over
      user types / lazy iterators.
- [x] `\xHH` is dropped from the escape list (D20, board C-T07).

> **As-built (2026-12-25)**: both rows landed with `b8e1518`; C-T07 narrowed
> the 0.1.0 row's escape list and E-T03 fixed the stale `D1–D7` channel
> reference. This card refreshed the 0.1.0 row's status tail from the stale
> "D-T08 complete; D-T09 next" to "implemented (boards A–D complete ...),
> version bumped to 0.1.0, release publication pending". **Gates**:
> `cd website && npm run build-docs` and `node scripts/decisions.js` green.

### E-T05 — `SPEC.md` §15 Feature Matrix

- [x] Mirror E-T03: the `0.1.0` column + the `Generics`/`Operator
      overloading` rows move to `(0.1.1)`.

> **As-built (2026-12-25)**: the matrix content landed with `b8e1518` and
> matches E-T03/`docs/DESIGN.md` §17 row-for-row (all 59 rows × 13 columns;
> all seven required features `✅` in `0.1.0`; `Generics` and `Operator
> overloading` show `❌ (0.1.1)` in the 0.0.11 and 0.1.0 columns). Fixed the
> one mirrored stale reference: the Channels row (line 1168) said `D1–D7`,
> now `D26–D32` (same artifact E-T03 fixed in DESIGN §17). **Gates**:
> `node scripts/decisions.js` green; `scripts/check-versions.sh` passes once
> E-T09's five-place bump lands.

### E-T06 — `SPEC.md` §13 Versioning + §14 roadmap cards

- [x] §13: `0.1.0` joins the released-version list once the release is cut.
- [x] §14: a new `**0.1.0 goal**` card (the four boards) is added; the
      existing `**0.0.x goal**` cards are unchanged; a `**0.1.1 goal**`
      card is added for the abstraction machinery.
- [x] The version-semantics note (PLAN §0.2) is reflected: 0.1.x is **not**
      a semver stability promise; 1.0.0 is.

> **As-built (2026-12-25)**: the `**0.1.0 goal**` and `**0.1.1 goal**` cards
> landed with `b8e1518` in **§13** (the ticket wrote "§14", which is the
> Quick Reference); all `**0.0.x goal**` cards are unchanged. The semver
> note was already in the 0.1.0 goal card and is now also an explicit `0.1.x`
> row in §13's version table (line 548). The 0.1.0 goal card's status was
> refreshed from the stale "in progress: board A complete" to implemented /
> version bumped / release publication pending; `0.1.0` therefore joins the
> §13 version list as **implemented**, while the `released` status (tag +
> six-target archives) awaits R-T01. **Gates**: `node scripts/decisions.js`
> green; `scripts/check-versions.sh` green after E-T09.

### E-T07 — `docs/BYTECODE.md`

- [x] §2: `FieldTypeTag::Tuple = 14` in the tag table.
- [x] §4.2: the eight new opcode slots are removed from the reserved groups
      (`0xA6–0xAB` and `0xCF–0xD0`).
- [x] §5.20 `MapSet` / `MapSetGlobal`, §5.21 `TupleNew`, §5.22 `TupleGet`,
      §5.23 `TupleIs` /
      `TuplePayload`, §5.24 `ChanClose`, §5.25 `Select`.
- [x] §8 verify: the v10 opcode range checks.
- [x] §9: the v10 row in the version-evolution table, with the
      **generalized** content-driven rule (the v10 opcode set as the trigger set).
- [x] The header "v0.1.0 additions" note.

> **As-built (2026-12-25)**: the substance landed incrementally with the
> implementation cards (A-T11 §2/§8/§10, B-T06, D-T07 §5.24–§5.25, D-T08's
> `has_otherwise` operand, plus the header note and §4.2 slots). This card
> closed the remaining document-level drift: §1 heading `v0.0.7` → `v0.1.0`
> (the planning note explicitly assigned that fix to E-T07); §2 `Module.version`
> comment (was `writes 8 … readers accept {1..8}`); §9 intro gained the v8 /
> v9 / v10 paragraphs, §9 File Header version row (was `0.0.7 compiler writes
> 7`), and §9 `FieldTypeTag` mapping gained `Tuple=14`. §8's v10 membership
> gate (`V10_OPCODES`, `V10OpcodeInV1V2V3V4V5V6V7V8V9Module`) and §10's v10
> row were already accurate. **Gates**: `cd website && npm run build-docs`
> and `node scripts/decisions.js` green.

### E-T08 — `docs/SYNTAX.ebnf`

- [x] Tuple literal / tuple type / tuple pattern / destructuring binding
      (A-T02 dependency). *(landed with A-T02/A-T13)*
- [x] The positional field suffix — `field_suffix` accepts `.` `int_lit`
      (`t.0`), the tuple type's only suffix production (E-T11 landed it;
      the original card did not name it).
- [x] Pattern grouping — `grouped_pattern` / `(p)` is the pattern `p`
      (A-T13 settled it as D34). *(landed)*
- [x] `select` expression (D-T04 dependency). *(landed with D-T04:\n      `select_expr` now requires at least one `select_arm`, per D36 §3 —\n      the production had allowed zero arms; D-T04's as-built records it)*
- [x] The four escapes in the string-literal production (C-T02 dependency).
- [x] The `for` loop-variable irrefutable-pattern slot (D17).

> **As-built (2026-12-25)**: both productions landed with `b8e1518` —
> `escape` (line 681) includes `0` / `b` / `f` / `u hex hex hex hex`, with
> `\xHH` explicitly dropped (D20); `for_binding = ident | irrefutable_pattern`
> (line 435) and `irrefutable_pattern` (line 497) cover the D17 `for (k, v)`
> slot. A-T16's as-built records the parser/typeck nuance (the parser
> accepts the full pattern shape there and typeck rejects refutable ones with
> `NonExhaustiveDestructure`). **Gates**: `node scripts/decisions.js` green;
> `website npm test` retains only the pre-existing 8 grammar/std failures
> owned by the website/grammar cards, with no new failures.

### E-T09 — `CHANGELOG.md [0.1.0]` + version bump

- [x] `CHANGELOG.md` gains a `[0.1.0]` section: the four boards, the eight
      opcodes, `FieldTypeTag::Tuple`, the two breaking changes (`select`
      reserved; four escapes now valid), and the version-semantics note
      (PLAN §0.2) at the top of the section.
- [x] `Cargo.toml` `version = "0.1.0"`.
- [x] `std/VERSION` → `0.1.0`.
- [x] `scripts/check-versions.sh` passes (five-place agreement: `Cargo.toml`
      / `std/VERSION` / `CHANGELOG` / `release/` / `lang_docs/`).

> **As-built (2026-12-25)**: `CHANGELOG.md`'s `[Unreleased]` planning record
> became `## [0.1.0] - 2026-12-25 (feature-completion release)` with the
> version-semantics note at the top and all four boards / eight opcodes /
> `FieldTypeTag::Tuple = 14` / two breaking changes in implemented form;
> `Cargo.toml` (`[workspace.package]` + `Cargo.lock`) and `std/VERSION` (no
> trailing newline) bumped to `0.1.0`.
> - **`release/0.1.0/` placeholder**: `check-versions.sh` takes the semver-max
>   `release/` directory name, so a `release/0.1.0/` directory is required for
>   the five-place agreement. Added `meta.json` (`status: "implemented"`,
>   `artifact_count: 0`, codename/emoji marked pending) and `RELEASE_NOTES.md`
>   stating that the `v0.1.0` tag, final codename/emoji and six target archives
>   are settled at R-T01; **no archives were fabricated**. `scripts/validate-meta.sh`
>   passes (9 metas), as do `check-versions.sh`, `node scripts/decisions.js`
>   and `cd website && npm run build-docs`.
> - **Known cross-card gap (not fixed here)**: because the latest version now
>   has `artifact_count: 0`, `website/scripts/releases.js` and
>   `website/scripts/download.js` (and `npm run build`) still fail their
>   six-target archive check until R-T01 cuts the six archives and R-T02
>   regenerates the website's release/roadmap config. `website npm test`
>   retains the same 8 `fleen-grammar.mjs` + `std.mjs` failures as the
>   pre-card baseline, with no new failures.

### E-T10 — `lang_docs/0.1.0/{en,zh}/`

- [x] Copy `lang_docs/0.0.11/{en,zh}/` to `lang_docs/0.1.0/{en,zh}/`
      (16 chapters each).
- [x] `01-lexical-structure.md`: the four escapes.
- [x] `04-types.md`: the tuple type (literal, `is_copy`, `==`/`as string`
      rejections, map-slot rules); the map K/V table row for tuples.
- [x] `05-operators.md`: `m[k] = v`; the tuple field access `t.i`.
- [x] `06-control-flow.md`: `for (k, v) in std.map.entries(m)`; the
      destructuring binding.
- [x] `11-channels.md`: `std.concurrent.close`; the `select` expression; the
      `unit` EOF sentinel.
- [x] `13-standard-library.md`: `std.map.entries`; `std.str.substring` /
      `slice` / `chars`.
- [x] `15-appendix.md`: the new diagnostics (`EqNotComparable` tuple row,
      `ToStrUnsupported` tuple row, `TupleIndexOutOfRange`,
      `DestructureMixedNewExisting`, `NonExhaustiveDestructure`,
      `MapIndexAssignNonPlace`, the D15 statement-only kind (B-T04 — named
      when it lands; the ticket drafts it as
      `MapIndexAssignValueDiscarded`-style, not as a settled name),
      `SelectNonChannelPlace`, `SelectArmTypeMismatch`, `SendOnClosedChannel`,
      `RecvOnClosedChannelTypeMismatch`, `OpcodeNotAllowedInVersion` v10
      rows).
- [x] **Historical-version references updated in the 0.1.0 copy only**: the
      0.0.11 strings "deep `==` arrives with 0.1.0" → "0.1.1";
      "the 0.1.0 string work" → "the 0.1.0 string intrinsics are here; the
      `for`-over-`string` decision is 0.1.1"; "推迟到 0.1.0 的字符串" →
      "已在 0.1.0 提供 substring/slice/chars；for over string 仍在 0.1.1".

> **As-built (2026-12-25)**: docs only — 34 files under
> `lang_docs/0.1.0/{en,zh}/` (16 chapters + `README.md` per locale, since
> `website/scripts/build-docs.js` reads `README.md` as well); `lang_docs/0.0.11/`
> is byte-unchanged. Both locales carry `<!-- decision: 0.1.0 Dn -->` markers
> on the new sections, so the website's T19 decision-link layer resolves them
> against `docs/0.1.0/PLAN.md` D1–D36.
> - **Diagnostic names settled by the code, not the ticket draft**: D15's
>   statement-only pair is `MapWriteConsumed` / `MapWriteDiscarded` (not
>   `MapIndexAssignValueDiscarded`); the v10 verify error is
>   `V10OpcodeInV1V2V3V4V5V6V7V8V9Module` (not
>   `OpcodeNotAllowedInVersion`). The appendix also records
>   `TupleFieldNotFound`, `TupleNeedsAtLeastTwoElements` and
>   `MapValueNotOwned`, plus `SendOnClosedChannel` /
>   `RecvOnClosedChannelTypeMismatch` in both the compile-time and runtime
>   tables as appropriate.
> - **Two as-built traps reflected in the prose**: `m[k] = v` is a block-tail
>   statement (`{ m[k] = v };`), because a bare `m[k] = v;` is
>   `MapWriteDiscarded` and `x = m[k] = v;` is `MapWriteConsumed`; `()` is
>   `unit` in **type** position only (`()` in expression position is
>   `TupleNeedsAtLeastTwoElements`), so the EOF example uses
>   `channel<unit>` rather than `c.send(())`.
> - **Historical-version strings as actually found in 0.0.11**: en/04 and
>   en/15 already said `0.1.1` for deep `==`; only zh/04 said `0.1.0`. en/13
>   said "they arrive in 0.1.0" and zh/13 "在 0.1.0 中提供"; both were
>   rewritten in the 0.1.0 copy to state the intrinsics are here and
>   `for`-over-`string` stays 0.1.1.
> - **Gates**: `cd website && npm run build-docs` →
>   `T06 OK: latest=0.1.0 … 16 chapters, 19 sidebar entries`;
>   `node scripts/decisions.js` → `0.1.0: 36 decision(s)`;
>   `cd website && npm test` has the same 8 `fleen-grammar.mjs` +
>   `tests/std.mjs` failures as the pre-card baseline (owned by the remaining
>   website/grammar E cards), with **no new failures**.
> - **Known cross-card gap (not fixed here)**: adding `lang_docs/0.1.0/`
>   makes `scripts/check-versions.sh` fail with
>   `lang_docs/ has 0.1.0, Cargo.toml has 0.0.11` until E-T09 bumps
>   `Cargo.toml` / `std/VERSION` / `CHANGELOG.md` (and R-T01 cuts
>   `release/0.1.0/`). E-T09 owns the five-place agreement.

### E-T11 — `docs/DESIGN.md` board-A type sections (§3.10 / §7 / §9.11)

> Added after A-T13: the tuple type had an EBNF production (A-T02) and a §17
> matrix row (E-T03) but **no body section** — §9 stopped at 9.10 (`map`) and
> §7 never mentioned tuple patterns, so the language reference documented a
> type it did not describe. No implementation change here: the sections record
> the D1–D12 / D34 rules as built.

- [x] §9.11 — the tuple type `(T₁, …, Tₙ)`: spelling and the `()` = `unit`
      type-position alias (D3), `(T)` grouping (D1/D34), the 0.0.8 legacy
      `(int, int) -> int` disambiguation (D2), the literal, positional field
      access with `TupleIndexOutOfRange` / `TupleFieldNotFound` (D4), the
      element read rule (D6), `is_copy` and ownership (D5), the `==` / `as string`
      rejections (D7/D8), the map-slot rules (D9), and the bytecode tie-in
      (`TupleNew` 0xA7 / `TupleGet` 0xA8 / `TupleIs` 0xA9 / `TuplePayload` 0xAA,
      `FieldTypeTag::Tuple = 14`, the content-driven v10 rule).
      *(landed with A-T13's docs pass)*
- [x] §9 "Composite Types" list gains the tuple (and the missing `map[K, V]`)
      line, with the corrected §9.4–§9.11 / `BYTECODE.md` §5.20–5.23 pointers.
- [x] §3.10 — the destructuring binding `(a, b) = expr;` (D11/D12/D33): the
      one-statement-one-decision rule, `DestructureMixedNewExisting`,
      irrefutability (`NonExhaustiveDestructure`), `DuplicateBinding`, the D6
      element-value rule, and the branch-free lowering. *(landed with A-T12/A-T13)*
- [x] §7 — tuple patterns (D10) in the pattern grammar and the rules list:
      element totality as the exhaustiveness rule, the single-arm limitation
      (cross-**arm** enumeration of a tuple scrutinee is not composed), and
      pattern grouping (D34, `grouped_pattern`).
- [x] `docs/SYNTAX.ebnf` `field_suffix` accepts the positional form —
      `.` `int_lit` (`t.0`), a production the tuple type needs and that
      E-T08's card does not name. *(flagged for E-T08; landed here)*

---

## Historical-PLAN annotations (optional, 3 cards)

> The historical PLAN / TICKETS files are **immutable decision records** and
> are not edited (PLAN §0.1). These cards add a short **append-only
> annotation** at the end of each file pointing at the split; they are
> optional and can be skipped without blocking the release.

### H-T01 — `docs/0.0.2`–`docs/0.0.11/PLAN.md` end-of-file annotation

- [x] Append a one-paragraph note: "The historical 'deferred to 0.1.0' items
      in this plan were split at 0.1.0 planning time — see
      `docs/0.1.0/PLAN.md §0.1`. Items needing generics/traits/closures
      moved to 0.1.1; items needing no abstraction machinery landed in 0.1.0."

> **As-built (2026-12-26)**: appended to all ten files
> `docs/0.0.2/PLAN.md` … `docs/0.0.11/PLAN.md`, after the last line, as a
> `---` thematic break plus one blockquote paragraph. The paragraph carries
> the card's two sentences word for word, behind a provenance lead-in
> (`Annotation (0.1.0 H-T01, appended 2026-12-26 — the text above is the
> unchanged historical record)`). Nothing above the append was edited: for
> every file the `HEAD` (`87fe28f`) blob is a byte-exact prefix of the new
> file (byte-prefix compare against `git show HEAD:<path>`); `git diff
> --numstat` is `8 0` for nine files and `9 1` for one — `0.0.4/PLAN.md`,
> which had **no trailing newline** at `HEAD`, so the append adds one first
> and `git diff` shows its last line as one modified line (the only other
> such file is `0.0.4/TICKETS.md`, H-T02). The note's claim was checked per
> file rather than assumed: at `87fe28f` every one of the ten plans carries
> "deferred to 0.1.0" lines (`grep -c '0\.1\.0'` = 6, 11, 9, 8, 6, 15, 5,
> 9, 6, 18 for 0.0.2 … 0.0.11). Consumers are unaffected by construction
> and by run: every script that reads these files keys on `### D<n>`
> decision headings or on mere existence
> (`website/scripts/decisions.js` and `website/scripts/build-docs.js`,
> `scripts/validate-meta.sh`; `website/scripts/roadmap.js`,
> `website/tests/t15-static.mjs`), and no Rust code reads them (a grep of
> the six crates finds comment references only).
> **Gates** (run on the final tree, covering H-T01–H-T03):
> `node website/scripts/decisions.js` → `T19 OK: decisions registry — 11
> version PLAN(s), 122 decision(s)`; `cd website && npm run build-docs` →
> `T06 OK: latest=0.1.0 …`; `scripts/check-versions.sh` → `OK: version 0.1.0
> agrees across …`; `scripts/validate-meta.sh` → `all meta.json files
> valid`; `cd website && npm test` → 95 tests, 87 pass, 8 fail — the same
> 7 `fleen-grammar.mjs` + 1 `std.mjs` failures as the pre-edit baseline
> (per-test signature compared), no new failures.

### H-T02 — `docs/0.0.2`–`docs/0.0.11/TICKETS.md` end-of-file annotation

- [x] Same note as H-T01, pointing at the same section.

> **As-built (2026-12-26)**: appended to all ten files
> `docs/0.0.2/TICKETS.md` … `docs/0.0.11/TICKETS.md` in the H-T01 form, with
> "in this plan" → "in this ticket file" (a ticket file is not a plan).
> - **Two wordings, because the card's sentence is false for three of the
>   ten files.** `0.0.6/TICKETS.md`, `0.0.7/TICKETS.md` and
>   `0.0.11/TICKETS.md` contain no "0.1.0" — nor any `0.1.x` or bare `0.1`
>   — at all (`grep -c '0\.1\.0'` = 0 at `87fe28f`; the first two defer
>   through an "Out of scope reminders (from PLAN §8)" list, the third has
>   no such list). "The 'deferred to 0.1.0' items in this ticket file were
>   split" would there assert items that do not exist, so those three read
>   "This ticket file defers no item to "0.1.0" by name; the items this
>   version's `PLAN.md` deferred under that label were split …" — true,
>   since the three plans carry 6 / 15 / 18 "0.1.0" lines. The other seven
>   (2, 4, 4, 1, 1, 1, 1 such lines at `87fe28f`, for 0.0.2, 0.0.3, 0.0.4,
>   0.0.5, 0.0.8, 0.0.9, 0.0.10) get the direct "in this ticket file"
>   wording.
> - **`0.0.3/TICKETS.md` lead-in.** It is the one historical file with an
>   edit above the append (H-T03's bracket), so its provenance sentence
>   reads "the text above — apart from the `[0.1.0 split: …]` bracket at
>   "tuples (0.1.0)" — is the unchanged historical record" instead of the
>   plain "the text above is the unchanged historical record".
> - **Append-only evidence** as in H-T01: byte-exact `HEAD` (`87fe28f`)
>   prefix for all ten; `git diff --numstat` = `8 0` ×5, `9 0` ×3 (the
>   six-line wording), `9 1` ×1 (`0.0.4/TICKETS.md` — no trailing newline
>   at `HEAD`) and `10 1` ×1 (`0.0.3/TICKETS.md` — its one removed line is
>   H-T03's `:1259`). Whole H-T01 + H-T02 + H-T03 diff: 20 files, 167
>   insertions, 3 deletions; `git diff --check` clean.
> - **Gates**: as H-T01 (one final-tree run covers the three cards).

### H-T03 — `docs/0.0.3/TICKETS.md` specific 0.1.0 lines

- [x] `docs/0.0.3/TICKETS.md:973` (`version = "0.1.0"` in a `flint.toml`
      example) and `:1259` (the "0.1.0" carries list) get a one-line
      bracketed annotation: `[0.1.0 split: see docs/0.1.0/PLAN.md §0.1]`.
      *(`:1259` annotated as written; `:973` deliberately **not** annotated —
      a false positive in this card, see the as-built note.)*

> **As-built (2026-12-26)**: one of the two named lines annotated.
> - **`:1259` annotated.** The line is the "0.0.3 still does not implement"
>   item's `tuples (0.1.0)` mention; the bracket sits directly after it
>   ("… operator overloading / tuples (0.1.0) [0.1.0 split: see
>   docs/0.1.0/PLAN.md §0.1], `break` / `continue` / …"). At the physical
>   end of the line it would have split the single item "struct /
>   array `==`", whose second half wraps onto `:1260`.
> - **`:973` not annotated — a false positive in the card.** The line is
>   `version = "0.1.0"`, but it is the example **package's own version**
>   inside the `flint.toml` snippet (`name = "myproj"` at `:972`; `version`
>   is "advisory metadata in 0.0.3 (D9) — the **lockfile is the pin**",
>   `:978`–`:979`), and it sits inside a `toml` code fence (`:969`–`:977`).
>   It does not refer to the "0.1.0" release label, so the bracket would be
>   a false pointer — and on that line it would land inside the TOML
>   example. The same grep artifact exists at `docs/0.0.3/PLAN.md:576`
>   (not named by the card, not touched).
> - **Genuine references the card does not name, left as-is (holder's
>   call):** `:774` ("rejected as 0.1.0 scope (generics)") and `:842` (the
>   `### API (… lazy waits for 0.1.0 generics, D8/§6.5)` heading — an
>   inline suffix would change the heading's anchor). Both are covered by
>   H-T02's end-of-file note.
> - `0.0.3/TICKETS.md` is the only historical file edited above the
>   append: undo the one bracket and its `HEAD` (`87fe28f`) blob is again a
>   byte-exact prefix.
> - **Gates**: as H-T01.

---

## Release / CI (3 cards)

### R-T01 — Release pipeline + `release/0.1.0/`

- [x] Cut the `v0.1.0` tag; the six-target release pipeline (0.0.5 T09)
      builds the archives.
- [x] `release/0.1.0/` mirrors the 0.0.11 layout (the previous version's
      `RELEASE_NOTES.md` + archives + `meta.json`).
- [x] `scripts/check-smoke-targets.sh` passes on all six targets.

> **As-built (2026-12-26)**:
> - **Codename settled at the release gate**: `Capstone Crane` `🏗️` in
>   `release/0.1.0/meta.json`, `RELEASE_NOTES.md` H1, `PLAN.md` header and
>   `CHANGELOG.md [0.1.0]` header (commit `d2f84d3`).
> - **Tag + pipeline**: annotated tag `v0.1.0` on `d2f84d3` pushed; Release
>   workflow run `51863032138` succeeded on all jobs (`test` workspace
>   suite, `build-linux` gnu/musl/aarch64, `build-macos-x86`, `build-macos-arm`,
>   `build-windows` incl. read_line smoke and sidecar checks, `publish`).
> - **GitHub release**: `Fleen 0.1.0` body set to `RELEASE_NOTES.md` via
>   `gh release edit`; asset list mirrors `v0.0.11` — the six archives
>   (the workflow's `.sha256` assets were removed from the GitHub release
>   after download; sidecars are tracked in git instead, which is also what
>   `site.yml`'s archive-only `gh release download` pattern relies on).
> - **Local archive verification**: `gh release download v0.1.0` fetched all
>   six archives + sidecars into `release/0.1.0/`; `sha256sum -c *.sha256`
>   passed 6/6. Extracted gnu and musl binaries both report `fleen-vm 0.1.0`
>   and match `.expected` stdout exactly on `map_write`, `map_entries_for`,
>   `select_demo`, `select_otherwise` and `close_drain`. `meta.json` now has
>   `status: "released"`, `artifact_count: 6`, `date: "2026-12-26"`.
> - `scripts/check-smoke-targets.sh` → `six-target smoke matrix complete:
>   x86_64-linux-gnu x86_64-linux-musl aarch64-linux x86_64-macos
>   aarch64-macos x86_64-windows` (the static `ci.yml` `fleenup-smoke` matrix
>   guard — R-T01's script checkbox; distinct from `fleenup-smoke`'s live CI
>   job health, which is unrelated to `release.yml`).

### R-T02 — Website roadmap regeneration

> NOTE: the content-correctness portion (the stale "0.1.0 之后" trio label) was
> done EARLY, ahead of the release, because the label was wrong the moment
> 0.1.0's scope was re-homed (Generics / overloading / FFI → 0.1.1) — see
> L2. The regeneration is repeated here at the release so the timeline also
> picks up the freshly cut `release/0.1.0/` node.

- [x] `website/src/config/roadmap.js` is regenerated by
      `website/scripts/roadmap.js` (not hand-edited — the file header says
      "Do not edit by hand"). *(done early; re-run at the release)*
- [x] The `POST_010` constant (`website/scripts/roadmap.js`) is renamed
      to `POST_011` (the `post010` OUTPUT field name is kept, so the config
      shape is unchanged) — its items (Generics /
      Operator overloading / FFI) are now "0.1.1 or later", not "0.1.0 or
      later".
- [x] `RoadmapContent.astro`'s "0.1.0 之后" / "After 0.1.0" copy becomes
      "0.1.1 之后" / "After 0.1.1" (and `nextBody` now names 0.1.0 as the
      feature-completion set).
- [x] `website/tests/roadmap.mjs` passes (import updated to `POST_011`); the
      full `npm test` suite is 95/95 (the 8 `build-docs` failures this work
      surfaced were caused by `docs/0.1.0/PLAN.md` not yet using the repo
      convention of `### D<n>` decision headings — fixed by renumbering the
      32 board cards to a continuous D1–D32).

> **Release-time re-run (2026-12-26)**: re-ran `node website/scripts/roadmap.js`
> against the cut `release/0.1.0/meta.json` (`codename: Capstone Crane`,
> `status: released`, `date: 2026-12-26`); the generated `src/config/roadmap.js`
> 0.1.0 node carries those values and `website/tests/roadmap.mjs` passes. Two
> stale notes in the early-work checkbox text above: at that time `npm test`
> was still 87/95 (7 `fleen-grammar` + 1 `std.mjs` failures), not 95/95 and not
> `build-docs` failures. Both real gaps had no owning card and blocked
> `site.yml` (`npm test` gate + `npm run build` generators), so they were fixed
> in the release-prep commit `d2f84d3`: `select` added to `CONTROL_FLOW` in
> `website/scripts/fleen-grammar.js`, `std.concurrent.close` added to
> `INLINE_EXPORTS.concurrent` in `website/scripts/std.js`, and
> `website/tests/std.mjs` updated to derive the version via `readVersionFacts`
> and pin 9 `std.map` exports (incl. `entries` @ 0.1.0) and 2 `std.concurrent`
> exports (incl. `close` @ 0.1.0). `website npm test` is now genuinely 95/95.

### R-T03 — Version-consistency gate

- [x] `scripts/check-versions.sh` passes (the five-place agreement).
- [x] `cargo fmt --check` / `cargo clippy -- -D warnings` / `cargo test` /
      `cargo doc --no-deps` all pass (SPEC §2 build checks).

> **As-built (2026-12-26)**: `scripts/check-versions.sh` → `OK: version 0.1.0
> agrees across Cargo.toml, std/VERSION, CHANGELOG.md, release/, lang_docs/`;
> `scripts/validate-meta.sh` (9 metas) and `scripts/check-smoke-targets.sh`
> green. Rust gates run on the release-prep tree: `cargo fmt --all -- --check`,
> `cargo clippy --workspace --all-targets -- -D warnings` (stricter CI variant
> of SPEC's clippy gate), `cargo test --workspace` (0 failed) and
> `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --workspace` all pass; no
> Rust source changed after that run (close-out is docs/meta only).
