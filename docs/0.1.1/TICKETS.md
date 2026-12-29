# 0.1.1 — The Generics Release (Tickets)

> Companion to `docs/0.1.1/PLAN.md`. One card = one unit of work, closed with
> tests. Decisions D1–D12 are **settled at planning level** (PLAN §1); a card
> may reopen one only by adding a new decision entry to `PLAN.md`, not by
> editing it silently.
>
> **Status**: planning complete; **G-T01–G-T16 + E-T01–E-T06 done**
> (D1–D13 recap + PLAN landed (D13 added in the G-T12–G-T16 review fold); SYNTAX.ebnf generics surface landed; D12
> regression pins committed — now four, the `arr()[0]` pin added in the G-T03
> review fold — and the lexer confirmed token-free; DESIGN.md §17/§18 and
> SPEC.md §13/§14/§15 generics board + monomorphization section landed as
> plan-of-record; G-T04 AST shape and G-T05 parser declarations / type-arg
> brackets landed with non-generic behavior unchanged; G-T06 resolver scope,
> G-T07/G-T08 typeck scheme signatures, `Param` conversion, explicit args,
> call-site inference and instantiation recording, and G-T09 parameterized
> struct literals landed with unit and e2e tests; G-T10/G-T11 monomorphization
> and per-instance ownership verdicts landed with unit and e2e tests; G-T12
> confirmed mono instances resolve through lower's `func_ids` with no new
> MIR instructions; G-T13 pinned the zero-change bytecode/verify/VM gate;
> G-T14 landed the invalid fixture matrix; G-T15 landed the valid e2e
> fixtures with the D9 curried limitation recorded; G-T16 verified the full
> 0.0.7 / 0.1.0 regression net);
> E-T05 synced the EBNF grammar header and checked PLAN §2 examples;
> E-T06 opened `CHANGELOG.md [0.1.1]` and created `lang_docs/0.1.1/{en,zh}/`);
> **2 cards open** (R-T01–R-T02 release/CI).
>
> **Posture reminder**: zero new opcodes, zero `FieldTypeTag` changes, zero
> table changes, zero `fleen-verify` / `fleen-vm` changes; bytecode stays
> content-driven v10 (PLAN §4). Every generic instance is a concrete `Func`
> emitted by a new compile-time monomorphization pass between typeck and
> lower. The hard invariant is that `Type::Param` / `Type::Var` never reach
> `lower`, `codegen`, `verify` or `vm` (`FieldTypeTag::of` maps `Param` to
> `Unit` as a declaration-site placeholder, so a leak would emit a wrong
> shape tag silently). Every card touching a shared path keeps non-generic
> behavior byte-identical; the full 0.1.0 e2e suite is the standing
> regression net and must stay green with unchanged `.expected` output.
>
> **Regression-test-first rule** (SPEC §7): D12's pins (comparison,
> indexing, the previously-invalid `func f<T>` / `struct S<A>` /
> `f[int](...)` shapes, and the `arr()[0]` bracket-after-call shape added
> in the G-T03 review fold — see the header count above) are written at the
> merge-base before the parser change, then flipped in the same commit as
> the parser change.
>
> **Note 段 append-only**: once a card has a `> **Note` / `> **As-built` /
> `> **Recap audit` block, that block is appended to and never rewritten or
> deleted; corrections go into a new appended block (0.1.0 TICKETS H-T01
> precedent).
>
> **Board order**: cards are ordered by dependency within board G; boards E
> and R may run in parallel with G where they only touch docs/CI, except
> E-T03–E-T06 which claim the Generics ✅ matrix row only after G-T16 is
> green.

---

## Board G — Generics (16 cards)

### G-T01 — Decision recap + PLAN.md landing (D1–D12)

- [x] Verify the 12 decisions in PLAN §1 are complete and non-overlapping:
      D1/D2/D9 are form rules, D3/D4/D6/D7 are type/ownership rules, D5/D8
      are the monomorphization architecture, D10–D12 are module/std/break
      rules.
- [x] Confirm the maintainer-approved syntax package (2026-12-26): explicit
      call-site type args `[...]`, declaration heads `<...>`.
- [x] Confirm PLAN §0.1 leaves every other 0.1.1 abstraction-machinery item
      (traits / bounds / closures / recursive types / deep `==` / …) on the
      0.1.x backlog with its own future board. Audit cross-checked all 21
      historical "0.1.1" rows in `docs/0.1.0/PLAN.md §0.1`; none beyond the
      two generics rows is claimed by this board, and the seven not named
      individually in PLAN §0.1/§8 are now listed in PLAN §0.1.1 "Backlog
      coverage".
- [x] Land `docs/0.1.1/PLAN.md` (drafted at planning time — closes when
      committed).

> **Note (planning)**: D5's monomorphization choice is forced by 0.0.7 D7's
> "no runtime type tags on non-enum values" posture; the reverse choice
> (type erasure) would break `Value`, `FieldTypeTag`, `struct_defs` /
> `enum_defs`, bytecode version and `fleen-verify` together. L2 requires
> that cost to stay visible in D5, not be hand-waved as "replaceable later".

> **Recap audit (2026-12-26)**: the 12 decisions are **complete and
> non-overlapping** — D1/D2/D9 own the form surface, D3/D4/D6/D7 own the
> type/ownership rules, D5/D8 own the monomorphization architecture, and
> D10–D12 own module/std/break policy. Every check below is against the
> 0.1.0 release tree (`3c0c69b`) with `fleen-vm --no-color` probes under
> `/tmp/gt01/` (throwaway files, not committed fixtures); this card adds no
> compiler source and no test.
>
> - **D1 / D9 (declaration heads) — confirmed; shared `type_params`.**
>   `docs/SYNTAX.ebnf:170` already defines `type_params = "<" , ident ,
>   { "," , ident } , [ "," ] , ">" ;` for `enum_decl` (0.0.7 T01), and
>   `ast::TypeParam` at `fleen-compiler/src/parser/ast.rs:162` carries
>   `name` + `span`; `EnumDecl` (`ast.rs:151`) already has
>   `type_params: Vec<TypeParam>`, while `FuncDecl` (`:193`), `StructDecl`
>   (`:175`) and `CurriedSignature` (`:247`) do not yet. Probes: `func id<T>(x: T): T
>   = x` → `parse: parse error: expected '(' after function name, found <
>   at 7..8`; `struct S<A> { x: A }` → `parse: parse error: expected '{'
>   after struct name, found < at 8..9`. D9 specializes D1 for the
>   `#feature curry` signature line and leaves the body line unchanged;
>   `SignatureTypeParamMismatch` is a new resolver diagnostic (G-T06), not
>   an overlap with D1.
> - **D2 / D12 (explicit `[...]` and regression baseline) — confirmed.**
>   Merge-base probes: `a < b`, `xs[1]`, `f(1) < g(2)` print `true`, `20`,
>   `true` (exit 0); `id[int](42)` → `parse: parse error: expected
>   expression, found int at 48..51`. Type-position `named_type` already
>   accepts both `<...>` and `[...]` (`docs/SYNTAX.ebnf:291-294`, 0.0.7 D9)
>   and `channel<T>(capacity)` is a reserved-word constructor, so D2's
>   expression-position rule leaves both untouched.
> - **D3 (inference) — confirmed; the machinery to generalize has a real
>   gap.** `collect_bindings` (`fleen-compiler/src/typeck/builtins.rs:739`)
>   and `resolve_schematic_call` / `resolve_schematic_partial` (`:628` /
>   `:678`) provide the `VarConflict` and unbound-variable pattern, but
>   `collect_bindings` currently covers only `Var`, `Array`, `Map`, `Result`,
>   `Func`, and `contains_unbound_var` (`:717`) does not descend into
>   `Tuple` or `Map`. G-T08's all-variant unification is therefore required,
>   not cosmetic.
> - **D4 (fully-applied constructors) — confirmed.** The enum half is
>   already `Type::App(Box<EnumInfo>, Vec<Type>)` at
>   `fleen-compiler/src/typeck/typed_hir.rs:93`; `StructInfo` (`:51`) has
>   no `type_param_count` yet, so D4's `StructApp` + arity diagnostics
>   extend the same rule to structs.
> - **D5 / D8 (monomorphization, termination) — confirmed.**
>   `typeck::typed_hir::rewrite_type` (`:544`) already walks every composite
>   variant, so `substitute_params` (`:432`) is reusable as planned.
>   `codegen/bytecode.rs:181` `FieldTypeTag::of` maps `Type::Param` to
>   `Unit` (`:205`) and already has a `debug_assert!` for `Var` (`:232`)
>   but not `Param` (G-T13's pin); `lower` mentions neither `Param` nor
>   `Var`. `ModuleDef::mangled_name` (`resolver/modules.rs:141`) is the
>   existing module-qualification helper, not an instance mangler — D5's
>   `id<int>` names a *rendered*, safe constant-pool identifier, not a
>   source spelling (D2 still governs source).
> - **D6 (ownership) — confirmed in rule content; the stage boundary is
>   the cross-stage seam already assigned to G-T10/G-T11.**
>   `app_is_copy` (`typeck/typed_hir.rs:446`, the line G-T09 cites as
>   `typed_hir.rs:446`) and `contains_in_value_position` (`:467`) are the
>   argument-dependent predicates to extend; `reject_bare_owned_arg` lives
>   in `typeck/infer.rs` and `typeck/ownership.rs` runs a second pass over
>   `TypedHir`. Because D5 places monomorphization after typeck while D6
>   forbids any ownership verdict on a `Type` still containing `Param`, the
>   ownership check must see the *instantiated* body; G-T10's planning Note
>   and G-T11's worklist card own that wiring.
> - **D7 (bare generic values) — confirmed.** Distinct from D2/D4: D2
>   defines the `[...]` spelling, D7 forbids the uninstantiated base as a
>   value while allowing `id[int]` in `LoadFunc` / `PartialApply` (G-T06,
>   G-T12).
> - **D10 / D11 / D12 (integration) — confirmed.** `ExportDef` carries
>   `pub` arity today; no change to `build_module_table` / import cycles.
>   Schematic std builtins stay in `builtins.rs`. D12's three pins above
>   are all confirmed at `3c0c69b` — probe-confirmed here, but this recap
>   commit is docs-only, so the committed pin fixtures land with G-T03 /
>   G-T05 (G-T03 bullet 1), not at the merge-base.
>
> **Maintainer syntax package (2026-12-26)**: PLAN §0.4 records the approved
> `[...]` call-site / `<...>` declaration-head split; no drift found in
> D1–D12 or in the card text above.
>
> **Backlog coverage (G-T01 bullet 3)**: all 21 rows destined "0.1.1" in
> `docs/0.1.0/PLAN.md §0.1` were cross-checked against PLAN §0.1's split
> table and §8's out-of-scope table. Two land on this board (function-level
> generics, struct parameterization); the other 19 stay on later 0.1.x
> boards. The full 21-row inventory is that §0.1 table — this section is the
> audit record of the check, and PLAN §0.1.1 points here rather than
> duplicating the list. `website/scripts/roadmap.js:120` `POST_011` still
> lists Generics + Operator overloading + FFI; R-T02 removes Generics.

### G-T02 — EBNF: `type_params` on func/struct/curried_sig, `generic_args`

- [x] Add `docs/SYNTAX.ebnf` header block for 0.1.1 (generics, no bytecode
      change).
- [x] Extend `func_decl`, `struct_decl` and `curried_sig` with `[ type_params ]`
      (reusing the 0.0.7 production).
- [x] Add `generic_args` postfix and its type-list / resolver disambiguation
      note (PLAN §2.1).
- [x] Unit-test the EBNF file's syntax if the repo has a grammar check; at
      minimum verify no existing production is renamed or removed.
      No EBNF grammar-check script exists (`scripts/` / `website/scripts/`
      checked; `website/scripts/fleen-grammar.js` is generated from the lexer
      keyword table, not from `SYNTAX.ebnf`). Verified by production-name
      diff: 98 productions before/after = 99 total, only `generic_args` added,
      none removed or renamed.

### G-T03 — Lexer: no new tokens, regression pins first — **DONE**

- [x] Pin (as committed fixtures, since the G-T01 recap commit is docs-only and
      the pins cannot land at the merge-base; the G-T05 commit is the parser
      change): `a < b`, `x[0]`, `f(1) < g(2)`
      compile and run with unchanged output; `func f<T>(...)` and `f[int](...)`
      are currently rejected.
- [x] Confirm the lexer needs no new keyword or token kind (`<`, `>`, `[`,
      `]` already exist) and add a comment/regression test saying so.
- [x] Flip the newly-valid shape pins in the same commit as G-T05. —
      **deferred to G-T05**, which owns the parser change; this card's record
      and G-T05's last box point there.

> **As-built (G-T03)**: zero source changes in `fleen-compiler/src/lexer/`;
> the only code edit is the regression test
> `lexer::lexer_impl::tests::generics_need_no_new_tokens`, which asserts an
> exact token-kind vector for `id<T>(x) id[int](42) a < b` and that the only
> keyword token present is the pre-existing `IntType` — the lexer is
> context-free, so the `<` / `[` disambiguation stays in the parser (G-T05,
> PLAN D2).
>
> Committed pin fixtures:
>
> - `tests/e2e/valid/generic_pins_merge_base.fln` + `.expected` — the three
>   merge-base pins (`a < b` / `a > b`, `xs[1]`, `f(1) < g(2)`), exit 0 with
>   unchanged output. This one must stay green through every later 0.1.1
>   card.
> - `tests/e2e/invalid/generic_pin_func_decl_angle.fln` — `func id<T>(x: T)`
>   rejected (`expected `(` after function name`); flips to valid in G-T05.
> - `tests/e2e/invalid/generic_pin_struct_decl_angle.fln` — `struct S<A> { … }`
>   rejected (`expected `{` after struct name`); flips in G-T05.
> - `tests/e2e/invalid/generic_pin_call_square.fln` — `id[int](42)` rejected
>   as an `Index` whose bracket is a type keyword (`expected expression, found
>   int`); flips in G-T05.
> - `tests/e2e/invalid/generic_pin_call_angle.fln` — `id<int>(42)` rejected at
>   the merge-base. It stays rejected after G-T05, but as the dedicated
>   `GenericCallAngleRejected` diagnostic, so G-T05 **updates** this fixture
>   rather than removing it (D2).
> - `tests/parser/invalid/generic_pin_func_decl_angle.fln` /
>   `generic_pin_struct_decl_angle.fln` /
>   `generic_pin_call_square.fln` (+ `.err` companions) — the same three
>   shapes at the parser level, pinning the error text so a future parser
>   change cannot silently start accepting a different error.
> - `tests/lexer/valid/generics_tokens.fln` — the full generics surface
>   tokenizes (the fixture the G-T03 lexer claim is tested by).
>
> Note the pin file's expected output is newline-free within a line:
> `print` does not separate its arguments, so the pin prints one value per
> statement (an earlier two-argument draft produced concatenated output).
>
> **Review fold (0.1.1 G-T03, 2026-12-27)**: both axes reviewed against the
> 109c58a diff. Three findings folded:
>
> - **Spec — the as-built note overstated the change.** It said "zero source
>   changes in `fleen-compiler/src/lexer/`; the only code edit is the
>   regression test". The diff adds 45 lines to `lexer/lexer_impl.rs`, and
>   they *are* the `#[cfg(test)]` test — no non-test lexer source changed.
>   The claim is right in substance but worded as if no file in the lexer was
>   touched; corrected by the fold block below rather than by rewriting the
>   note (note blocks are append-only).
> - **Spec — D12's regression net had a hole.** D12/PLAN §0.3 pin `a < b`,
>   `x[0]` and `f(1) < g(2)`, but D2 only words the `[...]` disambiguation for
>   "a `[...]` postfix after an identifier". A bracket after a call's `)`
>   (`arr()[0]`) is the same surface shape and is *not* covered by "after an
>   identifier"; nothing in the suite pinned it. Added as **pin 4** to
>   `generic_pins_merge_base.fln` (+2 lines in `.expected`): `arr()[0]` /
>   `arr()[1]` where `arr(): [int]`. Verified green at the merge-base, exit 0,
>   output `true false 20 true 7 8`.
> - **Standards — the flip hand-off contradicted itself.** The `tests/parser/`
>   and `tests/e2e/` halves of the same pin family gave different instructions
>   for `generic_pin_call_angle` / `call_square`: the parser `.err` companions
>   say "flips (removed from invalid)", the e2e `.stderr` ones say G-T05
>   *updates* the fixture in place (D2: `id<int>(42)` stays rejected, but as
>   `GenericCallAngleRejected`). G-T05 now owns the decision explicitly — see
>   the G-T05 card, which lists both spellings.
>
> The 45 added lines are `#[cfg(test)]` only; `cargo test -p fleen-compiler
> --test lexer_integration --test parser_integration` passes, and the e2e
> harness passes all 15 tests with the extended pin.
>
> **Follow-up (0.1.1 G-T03 review fold, second pass)**: the header
> `Regression-test-first rule` line still said "D12's **three** pins" while
> the Status block above already said "now four" — the fourth pin
> (`arr()[0]`) was added by the first fold and the header line was missed.
> Corrected there. Note the G-T01 recap block further down still reads
> "D12's three pins above are all confirmed at `3c0c69b`": that is a
> historical record of what the recap confirmed at that commit, left
> untouched per the append-only rule. `PLAN.md` D12's numbered list (1–3)
> is likewise the planning-time pin set, not a count of the fixtures that
> exist today — `generic_pins_merge_base.fln` holds four.

### G-T04 — AST: type parameters and generic call suffix — **DONE**

- [x] Add `type_params: Vec<TypeParam>` to `ast::FuncDecl` and
      `ast::StructDecl` (reusing the 0.0.7 `TypeParam` at
      `parser/ast.rs:162`), and to `ast::CurriedSignature`.
- [x] Add a `generic_args` `Expr` variant carrying base + type args (the
      bare value `f[int]` must keep its base, and a lone `Vec<Type>` would
      lose it) to represent `f[int]` / `f[int](...)` distinctly from `Index`
      until the resolver disambiguates (D2/D7).
- [x] Keep `Display` / `Debug` output for all existing nodes byte-identical.

> **As-built (G-T04)**: commit `762687b`, three files
> (`fleen-compiler/src/parser/{ast.rs,mod.rs}`, `resolver/mod.rs`), +104/−3.
> `type_params` added to `StructDecl`, `FuncDecl`, `CurriedSignature` with
> hand-written `Debug` impls that print the field only when non-empty, so
> monomorphic `Debug` bytes stay identical; parser construction sites fill
> `Vec::new()`, and the curried resolver carries `sig.type_params` onto the
> synthesized `FuncDecl`. `Expr::GenericArgs(ExprGenericArgs { base,
> type_args, span })` carries the base expression plus type list, handles
> `span()`, and prints `base[args]` in `Display`; `resolve_expr` has an
> `unreachable!` arm until G-T05 emits the variant and G-T06 replaces it with
> the D2 disambiguation walk. Verified: `cargo test --workspace`,
> `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`
> all green; four D12 pins unchanged.

### G-T05 — Parser: declarations, calls, instantiated values — **DONE**

- [x] Parse `func ident<T>(...)` / `func ident<A, B>(...)` with trailing
      comma and empty-`<>` rejection (D1).
- [x] Parse `struct ident<A, B> { ... }` (D1) and `ident<T> : type` under
      `#feature curry` (D9).
- [x] Parse `f[int](...)` and `f[int]` as `generic_args` when the bracket
      contents parse as a type list (D2/D7); keep `x[0]` as `Index`.
- [x] Keep the bracket-after-call shape `arr()[0]` an `Index` (D12 pin 4,
      added in the G-T03 review fold) — D2 only words the disambiguation for a
      postfix after an identifier, so this case is G-T05's to preserve.
- [x] Parser errors: `GenericParamsEmpty`, `GenericCallArgsEmpty`,
      `GenericCallAngleRejected` (a diagnostic for `id<int>(42)` naming
      the `[...]` spelling, per SPEC §4 actionable errors).
- [x] Flip the regression pins from G-T03 in the same commit.
- [x] Resolve the flip hand-off for `generic_pin_call_angle` and
      `generic_pin_call_square` (the two halves of the pin family disagree:
      the parser `.err` companions say "removed from invalid", the e2e
      `.stderr` companions say the fixture is *updated* in place — D2 says
      `id<int>(42)` stays rejected as `GenericCallAngleRejected`). Either
      spelling is fine; pick one and make both halves match.

> **As-built (G-T05)**: commit `5330979`, 19 files. `parse_enum_type_params`
> generalized to `parse_type_params` (empty `<>` → `GenericParamsEmpty`) and
> wired into `func`, `struct`, and both curried-signature entry points (D1/D9).
> `parse_postfix_suffixes` emits `Expr::GenericArgs` for a type-list bracket
> after an identifier, gated by unambiguous type-start tokens so `x[name]`
> stays `Index`; `arr()[0]` (a `Call` base) stays `Index` (D12 pin 4).
> Empty `[]` → `GenericCallArgsEmpty`; `id<int>(42)` →
> `GenericCallAngleRejected` naming the `[...]` spelling (D2). The three
> parser/invalid `generic_pin_*` fixtures were removed from invalid ("removed
> from invalid" half of the hand-off), and the four e2e/invalid `.stderr`
> needles were updated in place to the post-G-T05 diagnostics (`unknown type
> T`/`A`, `GenericArgsNotResolvedYet`, and `GenericCallAngleRejected`) — both
> halves now agree. `resolve_expr`'s `GenericArgs` arm reports
> `ResolveErrorKind::GenericArgsNotResolvedYet` (`Err(())`, no panic) until
> G-T06 owns the disambiguation walk. `lexer/token.rs` gained a doc-comment
> token-kind helper (+21 lines, zero token/behavior change). Verified:
> `cargo test --workspace`, `cargo fmt --all -- --check`, `cargo clippy
> --workspace --all-targets -- -D warnings` all green; `cargo fln
> generic_pins_merge_base.fln` still exits 0 with `true/false/20/true/7/8`.
>
> **Follow-up (post-pause)**: commit `f1b7c37`. Restores the 77 parser unit
> tests that were truncated during G-T05 test authoring and adds 14 G-T05
> assertions (func/struct/curried type params, generic call suffixes, bare
> generic values, and the D12 `arr()[0]` pin). Two parser gaps it exposed
> are also fixed in the same commit:
> - `ident<T> : type` under `#feature curry` now dispatches to the curried
>   signature parser (previously only `ident :` did, so `id<T> : type` fell
>   through to the binding path).
> - `id[](42)` now reports `GenericCallArgsEmpty` instead of the legacy
>   `b[]`-style empty-index error; `b[]` keeps its own error.
> Verified: `cargo test --workspace` (1073 fleen-compiler unit tests, all
> green), `cargo fmt --all -- --check`, `cargo clippy --workspace
> --all-targets -- -D warnings` clean; D12 pin output unchanged.

### G-T06 — Resolver: type-param scope, export/import, bare-value rejection

- [x] Register `func` / `struct` type parameters in a declaration-local
      scope (mirroring the 0.0.7 enum parameter registration, T03);
      `DuplicateTypeParam` on repeats.
- [x] Carry type-parameter arity through `ExportDef` for `pub func` /
      `pub struct` (D10); no change to `build_module_table` or import cycles.
      > **Note**: reuse the 0.0.7 `ExportDef::type_param_count: usize`
      > shape — arity-only, no names; the resolver re-reads names from the
      > source AST. Upgrade to a small `TypeParams` type only if a later
      > card needs the parameter *names* across the module table.
- [x] Disambiguate `GenericArgs` vs `Index`: `GenericArgs` only when the
      base resolves to a generic function/struct (D2).
- [x] Reject a bare generic function name used as a value
      (`GenericFunctionValueNeedsArgs`, D7); allow `id[int]` as a value.
- [x] Pair `#feature curry` signature and body by name, value-param arity
      **and** type-param count (`SignatureTypeParamMismatch`, D9).

> **As-built (G-T06, 2026-07-16):** the `GenericArgs`-vs-`Index` verdict
> (D2) is resolved in typeck (G-T07), not in the resolver — the resolver
> keeps the node shape and lets typeck decide. `ExprGenericArgsHir`
> stores `ast::Type` arguments (typeck converts via `convert_type`).
> `generic_pin_call_square` moved from `invalid/` to `valid/` because
> G-T06 makes `f[int](…)` parseable and resolvable; G-T07 will land the
> concrete monomorphization. `GenericArgsNotResolvedYet` was the G-T05
> placeholder error; it is now removed.

### G-T07 — Typeck: scheme signatures, `Param` conversion, explicit args

> **Done (as-built notes):**
> - `func_schemes: HashMap<String, (usize, Vec<Type>, Type)>` records
>   `(type_param_count, scheme_params, scheme_ret)` alongside
>   `func_signatures`; the concrete table keeps the scheme's parameter/return
>   types so a call-site arity/shape check sees the right count before
>   monomorphization (G-T11 substitutes).
> - `convert_type` resolves a bare `Named` name against the current
>   `param_scope` to `Type::Param(i)` (declaration order); out-of-range is
>   impossible because the scope is set from the declaration's own
>   `type_params`, and an applied parameter (`T<int>`) is rejected with
>   `TypeParameterTakesNoArgs`.
> - Explicit `[...]` arity is checked in `typeck_generic_args` against the
>   scheme (`GenericArgArityMismatch`); the substituted result is stored on
>   `TypedExprGenericArgsHir.ty`.
> - `Type::StructApp(StructInfo, Vec<Type>)` (D4) carries the applied field
>   types; `build_struct_app` re-runs storable seals on the substituted
>   fields. `StructInfo` gained `type_param_count` and `field_skeleton`.
> - The resolver's `resolve_func_decl` now resolves `ret_type` inside the
>   `type_param_scope` block so a bare `T` in the return position stays
>   declaration-local (the body/params were already scoped; the return type
>   was the gap).
> - `typeck_func_decl` reuses the already-converted `ret_ty` for
>   `TypedFuncDeclHir.ret_type` instead of re-converting after the scope
>   is cleared (the old second conversion ran with an empty scope).
> - The D12 pins `generic_pin_func_decl_angle` / `generic_pin_struct_decl_angle`
>   now pass typeck and fail at codegen (no `main`); their `.stderr`
>   fixtures are updated in place.

> **Review fold (G-T07/G-T08 two-axis review, 2026-12-26):**
> - Erratum to the note above: `func_schemes` is
>   `HashMap<String, FuncScheme>`, where `FuncScheme` holds
>   `type_param_names: Vec<String>`, `params: Vec<Type>`, `ret: Type` plus
>   `instantiate(&[Type])`; the earlier `(usize, Vec<Type>, Type)` sketch
>   was never landed.
> - `check_type_app_arity` shares the arity check between `build_enum_app`
>   and `build_struct_app`; `build_struct_app` reuses
>   `check_payload_storable`.
> - `typeck_generic_args` returns `Err` on `GenericArgArityMismatch`, and
>   `typeck_call` checks the explicit argument list length before
>   `FuncScheme::instantiate`, so no `Param` / `Unsupported` leaks into
>   TypedHir on the error path (SPEC §7; probed by
>   `gt07_explicit_type_arg_arity_mismatch_is_the_only_error`).
> - D12 pins `generic_pin_func_decl_angle` / `generic_pin_struct_decl_angle`
>   report `no \`main\` function found` at codegen — the advanced failure
>   confirms typeck accepted the generic declarations; their `.fln`
>   comments record the stage.

### G-T08 — Typeck: call-site inference and instantiation recording

> **Done (as-built notes):**
> - `collect_bindings` (`builtins.rs`) is now `pub(crate)` and walks every
>   `Type` variant: placeholders `Var(n)` / `Param(i)`, `Tuple`, `App`,
>   `StructApp`, `Map`, `Result`, `Func`, `Array`, `Box`, `Ref`, `Future`,
>   `Channel`, `Ptr`; `contains_unbound_placeholder` mirrors the same
>   descent (closing the `Tuple` / `Map` gap noted in the D3 survey).
>   `VarConflict` derives `Debug, Clone, PartialEq` for tests.
> - `func_schemes` now carries `(type_param_names, scheme_params, scheme_ret)`
>   so an unbound parameter diagnostic names the offending declarations.
> - `typeck_call` resolves a direct generic callee (bare `id` or `id[...]`)
>   before unification: inferred calls bind `Param(i)` through
>   `collect_bindings`, report `GenericArgInferenceFailed` for unbound
>   parameters and `TypeMismatch` (`VarConflict`) for conflicting ones;
>   explicit `[...]` calls use the typed `GenericArgs` node's converted
>   args and let argument unification report conflicts.
> - Resolver `resolve_ident_with(..., allow_generic_callee)` permits a bare
>   generic name in direct call callee and `GenericArgs` base positions;
>   D7 still rejects every other value position.
> - `TypedExprGenericArgsHir.ty` is the instantiated *function* type
>   `Func(concrete_params, concrete_ret)` (not the bare return type), and
>   `TypedExprHir::Call.type_args: Option<Vec<Type>>` records the instance
>   tuple for G-T11. Every generic callee's `Type::Func` is rewritten to
>   concrete types, so no `Type::Var` / `Type::Param` survives in TypedHir.
> - `visit_params` (`typed_hir.rs`) now descends into `Type::Tuple` as well.

> **Review fold (G-T08 two-axis review, 2026-12-26):**
> - Erratum to "no `Type::Var` / `Type::Param` survives in TypedHir": that
>   holds at every generic *call site* (callee `Type::Func` and
>   `TypedExprHir::Call.type_args`); declaration-side `Param(i)` stays in
>   `TypedFuncDeclHir` until G-T11's monomorphization pass (DESIGN §9.8).
> - Resolver `resolve_ident_with` and typeck `generic_name` now ignore a
>   generic function name when a local binding shadows it: D7's value
>   rejection matches the declaration span, and the scheme rewrite is
>   skipped when the name is in typeck's scope. Probed by
>   `func id<T>(x: T): T = x; func g(id: (string) -> bool): bool = id("hi");`
>   and `func g(id: (string) -> bool): (string) -> bool = id` (unit test
>   `gt08_local_binding_shadows_generic_scheme`).
> - Inferred calls unwrap `Type::Ref` on the schema side and strip `Ref`
>   from the argument side like `unify_arg_ref_aware`, so
>   `func f<T>(x: ref T): int = 1; func main(): int { v = 1; f(v) }`
>   binds `T = int` (`gt08_infers_type_param_from_ref_arg`).
> - `collect_bindings` intentionally zips composite variants without
>   constructor-identity / arity checks so a shape mismatch reaches
>   `unify_arg_ref_aware` and reports `ArgTypeMismatch` rather than a
>   misleading `GenericArgInferenceFailed` (probed by
>   `f(B.MkB(1))` over `A<T>` and `f((1, 2, 3))` over `(T, U)`; unit test
>   `collect_bindings_zips_mismatched_constructors_without_bogus_conflict`).
> - `unreachable!` sites now carry SPEC §4 comments; the placeholder arm
>   uses a total `placeholder_id` helper instead.

### G-T09 — Typeck: parameterized struct literals and `is_copy`

> **Done (as-built notes):**
> - Parser: `ast::ExprStructLit` / `ExprHir::StructLit` carry `type_args:
>   Vec<ast::Type>`; `parse_postfix_suffixes` speculatively parses
>   `Pair[int, string] { … }` (including named args `BoxS[Point] { … }`)
>   before the `GenericArgs` / `Index` reading, leaving `x[0]` and
>   `f[int](…)` unchanged. `SYNTAX.ebnf` `struct_literal` updated.
> - Typeck: `typeck_struct_lit` checks `[...]` against `type_params` via
>   `check_type_app_arity` (bare `Pair { … }` → `TypeConstructorNeedsArgs`,
>   too many → `ArityMismatch`), converts the args under the active
>   `param_scope`, substitutes them into field skeletons, re-runs
>   `check_payload_storable` on every substituted field, and records
>   `Type::StructApp` on the typed literal. `typeck_field` reads a
>   `StructApp` field through the same substitution.
> - `is_copy` / `is_owned` on `StructApp` (`struct_app_is_copy`, landed in
>   G-T07) and the storable seals on `build_struct_app` / `build_enum_app`
>   / `typeck_struct_lit` cover D4/D6: `Pair[int, bool]` copies without
>   `move`, `Pair[string, int]` requires `move`, and `Pair[channel<int>,
>   string] { … }` reports `ChannelNotStorable`.
> - Probes: `tests/e2e/valid/generic_struct_lit.fln` (stdout `43 / age / 7 /
>   hi`), `generic_struct_lit_{bare,too_many,storable}.fln` (invalid),
>   `parse_parameterized_struct_literal`, and the five `gt09_*` unit tests
>   in `fleen-compiler/src/typeck/tests.rs`.

> **Review fold (G-T09 two-axis review, 2026-12-26):**
> - `typeck_assign_field` now accepts `Type::StructApp` and substitutes the
>   use-site arguments into the field type, matching `typeck_field` and
>   SPEC §14 / DESIGN §9.4 (`p.first = 43` works, `p.first = "hi"` reports
>   `AssignTypeMismatch`; `gt09_struct_app_field_write_uses_substituted_type`).
> - `typeck_struct_lit` calls `build_struct_app` instead of duplicating arity,
>   conversion, storable seals and `StructInfo` construction.
> - Doc fixes: `resolver/hir.rs` now says type args resolve under the active
>   use-site type-parameter scope; `parser/expr.rs` `unreachable!` carries a
>   SPEC §4 comment.
> - Known board-wide gap, not a G-T09 regression: `Pair[T, int]` inside a
>   generic definition body still carries `Param` into TypedHir. D5's hard
>   invariant (no `Param` / `Var` after monomorphization) is enforced in
>   G-T11.

### G-T10 — Typeck: ownership verdicts on monomorphized instances — **DONE**

- [x] Define the exact pass boundary with G-T11: bare `T` in a generic
      definition body is opaque (no Copy/owned assumption); the ownership
      check (`typeck/ownership.rs`) runs over each instantiated body with
      concrete field/param types (D6).
- [x] Ensure `reject_bare_owned_arg` and `move` / `clone` checks see the
      instantiated parameter types (`id(42)` ok, `id(move s)` required for
      `T = string`).
- [x] Verify no ownership decision is made from a `Type` still containing
      `Param` (assert in the ownership pass).

> **Note (planning)**: this is the main cross-stage seam. If the definition
> body is checked with `T` conservatively owned, `id(x)`-shaped calls on
> owned instantiations would wrongly require `move` / reject legal copies;
> deferring the verdict to the instance is the decision recorded in D6.

> **As-built (G-T10/G-T11, 2026-12-26)**: `typeck_with_features` runs
> `mono::monomorphize` → `ownership::check_instantiated_owned_args` →
> `ownership::check_ownership`. Typeck guards every `is_copy` / `is_owned`
> query with `!mono::contains_placeholder(ty)`; the instantiated-body pass
> re-evaluates `reject_bare_owned_arg`'s consuming positions and
> `MoveOfCopyType` with concrete types, and `check_ownership` calls
> `mono::assert_no_placeholders` before any verdict. Call-site `id(s)` vs
> `id(move s)` and body `y = x` on `T = string` are probed by
> `gt10_call_site_owned_arg_requires_move_for_string_instance` and
> `gt10_instantiated_body_ownership_verdict_is_per_instance`.

### G-T11 — Monomorphization pass (new, typeck → lower) — **DONE**

- [x] Implement the worklist over `(scheme id, canonical concrete type-arg
      tuple)` with a deterministic mangled name per instance (D5).
- [x] Clone each referenced generic `TypedHir` body with `substitute_params`
      rewritten for function type parameters; emit concrete `Func` entries
      into `TypedHirItem` / `lower`'s `func_ids` table.
- [x] Deduplicate recursive instantiations of the same key; reject unbounded
      instance growth with `MonomorphizationLimit` at the planning caps
      (256/scheme, 1024/module, D8).
- [x] Assert no `Type::Param` or `Type::Var` survives the pass; emit
      instantiated `Func`s for imported `pub` generic schemes (D10).
- [x] Keep schematic std builtins (`builtins.rs`) untouched (D11).

> **As-built (G-T11, 2026-12-26)**: `fleen-compiler/src/typeck/mono.rs`
> implements a deterministic FIFO worklist keyed by `(scheme, canonical
> type-arg tuple)` with mangled names `scheme<arg1, arg2>` (no lexer collision
> with user identifiers). `TypedFuncDeclHir` gained `type_params` so the pass
> knows every scheme template; templates are removed and one concrete
> `TypedFuncDeclHir` per instance is appended, with every `Call` / `GenericArgs`
> reference rewritten to a concrete `Ident` (which also feeds `LowerCtx::func_ids`
> with no lower changes). Declaration-site skeletons (`EnumInfo.payloads`,
> `StructInfo.field_skeleton`, `TypedEnumDef`, `TypedStructDef`) legitimately
> keep `Param`; `assert_no_placeholders` checks every consumed item type.
> Verified by `gt11_emits_distinct_concrete_funcs_and_no_placeholders`,
> `gt11_recursive_generic_reuses_one_instance_per_type_arg`,
> `gt11_unbounded_growth_reports_monomorphization_limit`,
> `gt11_generic_value_form_points_to_concrete_instance`,
> `dependency_pub_generic_scheme_is_monomorphized`,
> `tests/e2e/valid/generic_mono.fln` and
> `tests/e2e/invalid/generic_monomorphization_limit.fln`. `contains_unbound_var`
> in `builtins.rs` separates schematic `Var` (typeck error) from an enclosing
> scheme's `Param` in nested generic calls (substituted here).

> **Review fold (G-T10/G-T11 two-axis review, 2026-12-26):**
> - Standards (SPEC §11/§12): removed the two `.expect(...)` calls in
>   non-test `mono.rs`; malformed `GenericArgs` now falls back totally.
> - D8 per-module cap now counts `total_instances` rather than pending queue
>   length (`MonomorphizationLimitScope::{PerScheme, PerModule}`), and
>   `report_limit` emits at most one diagnostic per cap scope. Probed with a
>   5-scheme × 210-shallow-type program (1050 instances): before the fix no
>   module cap fired and 1045 errors flooded; after the fix exactly one
>   per-module `MonomorphizationLimit` (`gt11_per_module_cap_reports_monomorphization_limit`,
>   `/tmp/gt10probe/modulecap.fln`).
> - D6 deferred ownership verdicts now also cover channel sends and map-value
>   tuple Copy checks: `infer.rs` guards both `Param`-carrying queries and
>   `InstantiatedArgChecker` re-evaluates them on concrete instances. Probes:
>   `send_it<T>(ch: channel<T>, x: T)` with `ch.send(x)` on `T = string`
>   reported `OwnedChannelArgRequiresMove(x)` where the monomorphic equivalent
>   errors (`gt10_channel_send_owned_arg_requires_move_for_string_instance`);
>   `f<T>(x: T)` with `map[int, (T, int)]` compiles for `T = int` and reports
>   `MapValueNotOwned((string, int))` for `T = string`
>   (`gt10_map_value_tuple_copy_verdict_is_per_instance`).
> - `InstantiatedArgChecker::call_args` consults concrete `user_param_types`
>   so builtin arguments and `ref` parameters are not treated as consuming.
> - Smell cleanup: `GenericRef`, `canonical_args`, `Monomorphizer`,
>   `NoPlaceholders`, and `Span` on `Visit::ty`. Known baseline smell retained:
>   the parallel `Walker` / `RewriteCtx` traversals remain arm-for-arm mirrors.

### G-T12 — Lower: mangled `func_ids`, `LoadFunc`, `PartialApply` — **DONE**

- [x] Register monomorphized `Func` names in `LowerCtx::func_ids`
      (`lower/mod.rs:175`); no new MIR instructions.
- [x] Resolve `LoadFunc` / `Call` / `PartialApply` for instantiated function
      values (`let g = id[int];`) through the concrete `FuncId` (D7, D9).
- [x] Confirm `lower_global_init` resolves instantiated generic calls
      (`lower/mod.rs:392`) without introducing control flow in global inits.

> **As-built (G-T12, 2026-12-26)**: no lower code changes were needed:
> G-T11 already removes generic scheme templates and appends concrete
> `TypedFuncDeclHir` instances to `TypedHir`, so `LowerCtx::new`
> (`lower/mod.rs:275`) registers every mangled name (`id<int>`, `id<string>`)
> in the ordinary `func_ids` table. `LoadFunc` (function-body and global-init
> paths), direct `Call`, and `lower_partial_call` all look up that same table,
> so no new MIR instruction or opcode appears. Verified by
> `gt12_monomorphized_func_ids_resolve_load_func_call_and_global_init`
> (asserts `MirFunc` names, `LoadFunc(fid_string)`, global-init `Call(fid_int)`
> and `LoadFunc(fid_int)`, `CallValue(1)`, stack depth consistency and
> codegen) and `tests/e2e/valid/generic_lower.fln` (`42 / 7 / hi`).
> Known 0.1.1 scope limit (settled by **D13** in `PLAN.md`): `#feature curry`
> files cannot declare generic two-part functions (`id<T> : T -> T` →
> `curried signature `id` declares 1 type parameter — curried body lines
> cannot write type parameters (0.1.1 limitation); drop the `<...>` list or
> write the function as a single-line `func` instead`, probe
> `/tmp/gt12probe/curry.fln`), and a partial call on a generic
> scheme reports `expected 2 arguments, found 1` (probe
> `/tmp/gt12probe/partial.fln`). Qualified generic args (`m.id[int]`) were
> added in the full 0.1.1 review (D10, `dependency_pub_generic_scheme_explicit_type_args`).
> So `PartialApply` on a mangled instance is
> not reachable from source syntax in 0.1.1; the shared `func_ids` lookup
> covers it when that surface lands later.

### G-T13 — Bytecode / verify / VM: zero-change assertion — **DONE**

- [x] Assert `MODULE_VERSION` and the content-driven v10 trigger set are
      unchanged (`codegen/mod.rs:21-66`, `fleen-verify/src/verify.rs`).
- [x] Assert no new opcode, no `FieldTypeTag` change, no `struct_defs` /
      `enum_defs` layout change; `fleen-vm` / `fleen-verify` diff is empty
      on this board.
- [x] Add a unit test that `FieldTypeTag::of` is never called with
      `Type::Param` or `Type::Var` on a monomorphized module (D5).
- [x] Add a codegen test that a generics-free module is byte-identical to
      0.1.0 output.

> **As-built (G-T13, 2026-12-26)**: `git diff 3c0c69b..HEAD -- fleen-vm
> fleen-verify` is empty, and `fleen-compiler/src/codegen/bytecode.rs` only
> gained the `Type::StructApp(_, _) => FieldTypeTag::Struct` arm (same tag as
> bare `Struct`) plus a stale-comment removal — no opcode, `FieldTypeTag`
> number, or `struct_defs` / `enum_defs` layout change.
> `gt13_version_constants_opcodes_tags_and_v10_triggers_are_unchanged` pins
> `MODULE_VERSION` 8, `MODULE_VERSION_V10` 10, every `V*_OPCODE_BASE`, the 8
> v10-trigger opcode bytes and the exact 8 MIR kinds mirroring
> `fleen-verify`'s `V10_OPCODES`.
> `gt13_no_placeholders_reach_field_type_tag_of_on_monomorphized_module`
> compiles a monomorphized module with `Pair[int, string]` and `id<T>`,
> asserts `assert_no_placeholders` on TypedHir, walks every consumed MIR type
> (non-builtin func returns, channel instrs, globals, concrete struct/enum
> fields) with `contains_unbound_placeholder` and `FieldTypeTag::of`, and
> pins `Holder`'s `[Int, Str]` tags and `Pair<A, B>`'s declared `[Unit, Unit]`
> skeleton tags. Declaration-site skeletons (`Param`) and schematic builtin
> stubs (`Var`, D11) are explicitly exempt, matching 0.0.7 parameterized
> enums; `Type::Var` reaching `FieldTypeTag::of` panics via `debug_assert!`.
> Generics-free byte identity with 0.1.0 output is pinned by
> `fleen-vm/tests/std_byte_identity.rs:47` (`STD_PROBE_EXPECTED` for
> `import std.io\nfunc main(): int = 0\n`, last updated in `6cc4e43` during
> 0.1.0 D-T05 and unchanged on this board).

### G-T14 — Invalid fixtures (parser / resolver / typeck / e2e) — **DONE**

- [x] Parser: `generic_call_angle.fln` (`id<int>(42)` rejected with the
      `[...]` help), `generic_func_empty_params.fln`, `generic_call_empty.fln`.
- [x] Resolver: `generic_dup_param.fln`, `generic_bare_value.fln`,
      `generic_curried_mismatch.fln`.
- [x] Typeck: `generic_arg_arity.fln`, `generic_infer_failed.fln`,
      `generic_arg_conflict.fln`, `generic_bare_struct.fln`,
      `generic_partial_explicit.fln`.
- [x] E2E invalid: `generic_monomorphization_limit.fln` (`.fln` + `.exit`
      + `.stderr` naming `MonomorphizationLimit`).

> **As-built (G-T14, 2026-12-26)**: 11 new invalid fixtures landed with
> pinned diagnostics (parser `.err` companions, typeck
> `// expect-typeck:` directives); the 12th checklist fixture,
> `generic_monomorphization_limit.fln`, predated this card. Probed via
> `fleen-vm --no-color`, printing:
> - `generic_call_angle.fln`: `generic type arguments in expression position
>   use `[...]`, not `<...>` (write `id[int](42)` instead of `id<int>(42)`)`
> - `generic_func_empty_params.fln`: `type parameter list `<>` needs at least
>   one parameter (write `func id<T>` or `struct Pair<A, B>`)`
> - `generic_call_empty.fln`: `type argument list `[]` needs at least one type
>   (write `id[int](42)`)`
> - `generic_dup_param.fln`: `duplicate type parameter `T` — each type
>   parameter must have a distinct name within one declaration`
> - `generic_bare_value.fln`: `` `id` is a generic function — pass its type
>   arguments to use it as a value (e.g. `id[int]`); a bare generic function
>   name is not a value ``
> - `generic_curried_mismatch.fln`: `curried signature `id` declares 1 type
>   parameter — curried body lines cannot write type parameters (0.1.1
>   limitation); drop the `<...>` list or write the function as a single-line
>   `func` instead`
> - `generic_arg_arity.fln` / `generic_partial_explicit.fln`: `generic `id`
>   declares 1 type parameter(s), found 2` / `generic `pair` declares 2 type
>   parameter(s), found 1`
> - `generic_infer_failed.fln`: `cannot infer type parameter(s) `T` in call to
>   `phantom``; `generic_arg_conflict.fln`: `type mismatch: expected `int`,
>   found `string``
> - `generic_bare_struct.fln`: `type constructor `Pair` needs 2 type
>   argument(s), found 0 — help: every use of a parameterized enum must be
>   fully applied, e.g. `Pair<int>` (0.0.7 D1)`
> - `generic_monomorphization_limit.fln`: `MonomorphizationLimit: per-scheme
>   cap of 256 instance(s) reached while instantiating `grow``

### G-T15 — Valid e2e fixtures with `.expected` pins — **DONE**

- [x] `generic_demo.fln` — `id` inferred + explicit `[...]`, Copy and owned
      instantiations (`move` split from D6).
- [x] `generic_option.fln` — generic function over the 0.0.7 `Option[T]`
      (`unwrap_or`, `has_value`).
- [x] `generic_pair.fln` — `struct Pair<A, B>`, `Pair[int, string] { ... }`,
      Copy vs owned `is_copy`.
- [x] `generic_recursive_call.fln` — recursive generic function reusing one
      monomorphized instance (D8).
- [x] `generic_content_version.fln` — module version assertion for a
      generics-only module (no new opcode ⇒ stays content-driven).

> **Not landed (decision D13 in `PLAN.md`)**: `e2e/valid/generic_curried.fln`
> (`#feature curry` `id<T> : T -> T` + instantiated partial application) is
> deferred past 0.1.1; D13 supersedes D9's §2.3 example and §6 fixture row
> without editing them. G-T06's `SignatureTypeParamMismatch` is pinned by
> `tests/resolver/invalid/generic_curried_mismatch.fln`, and the signature
> parses in `tests/parser/valid/generic_curried.fln`.

> **As-built (G-T15, 2026-12-26)**: five new valid fixtures with `.expected`
> pins, all probed via `fleen-vm --no-color` and driven by the e2e harness:
> `generic_demo.fln` (`42 / 7 / hi / ok`), `generic_option.fln`
> (`5 / 42 / true / false / hello`, `choose clone o` makes `unwrap_or` /
> `has_value` work for both Copy `Option<int>` and owned `Option<string>`),
> `generic_pair.fln` (`1 / true / 43 / age / key / 7`),
> `generic_recursive_call.fln` (`3 / 4`), and
> `generic_content_version.fln` (`42`) plus
> `gt15_generics_only_module_stays_at_content_driven_version` asserting
> `module.version == MODULE_VERSION` (v8). Alongside the earlier
> `generic_mono.fln`, `generic_lower.fln`, `generic_struct_lit.fln` and
> `generic_pins_merge_base.fln`, the valid generics e2e matrix is covered.
> The card's example `map_opt` is implemented as `has_value` (a boolean
> predicate over `Option[T]`), because a payload-transforming generic
> higher-order function is beyond 0.1.1's D6/D11 ownership and schematic
> builtin boundary. The remaining PLAN §6 valid fixtures landed in the
> review fold: `tests/parser/valid/generic_{func,struct,call,curried}.fln`,
> `tests/resolver/valid/generic_{params,pub_import}.fln`,
> `tests/typeck/valid/generic_{infer,explicit,struct_copy,nested}.fln`, and
> `tests/e2e/valid/generic_move_split.fln` (`42 / 7 / hi`).

### G-T16 — Regression net: 0.0.7 enums + 0.1.0 full suite — **DONE**

- [x] Run the full `cargo test --workspace` and `fleen-vm` e2e suite; every
      0.1.0 `.expected` file is byte-identical.
- [x] Run the existing parameterized-enum fixtures
      (`tests/typeck/invalid/enum_param_*`, `tests/e2e/valid/*enum*`) and
      confirm identical diagnostics / output.
- [x] Confirm `cargo fmt -- --check`, `cargo clippy --workspace --all-targets
      -- -D warnings`, `cargo doc --no-deps` are green ("the build is the
      check").

> **As-built (G-T16, 2026-12-26)**: `cargo fmt --all -- --check`,
> `cargo clippy --workspace --all-targets -- -D warnings`,
> `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps` (fixed one private
> intra-doc link in `typeck/mono.rs:15`) and `cargo test --workspace`
> (`1853 passed; 0 failed`; e2e suite `15 passed; 0 failed`) are green.
> `git diff --name-only 3c0c69b..HEAD -- 'tests/e2e/valid/*.expected'` shows
> only new generics fixtures plus `close_drain.expected` (refreshed together
> with its `.fln` in G-T03's D12 lexer-pin work, before any generics
> behavior change) — no 0.1.0 `.expected` output changed. All 5
> `tests/typeck/invalid/enum_param_*` fixtures still report their pinned
> `// expect-typeck:` kinds (`TypeParameterAmbiguous`,
> `TypeConstructorNeedsArgs`, `PtrNotStorable`, `RecursiveEnum`,
> `ArityMismatch`), and all 3 `tests/e2e/valid/*enum*` outputs match their
> `.expected` files byte-for-byte. Probes (`fleen-vm --no-color`):
> `enum_param_ambiguous.fln` → `cannot infer type parameter `T` — help:
> annotate the binding with the full type, e.g. `x: Option<int> =
> Option.None;`; `enum_param_bare_use.fln` → `type constructor `Option`
> needs 1 type argument(s), found 0 — help: every use of a parameterized enum
> must be fully applied, e.g. `Option<int>` (0.0.7 D1)`;
> `enum_param_ptr_payload.fln` → `pointers cannot be stored in structs,
> arrays, boxes, globals, or map values`; `enum_param_recursive.fln` →
> `recursive enum is not allowed: List → List`;
> `enum_param_too_many_args.fln` → `expected 2 arguments, found 3`.
> Diagnostic wording is unchanged from 0.1.0 (the G-T14 help-text edit was
> reverted in the review fold below).

> **Review fold (G-T12–G-T16 two-axis review, 2026-12-26, fixed point
> `3b4cfd2`):**
> - **Spec / PLAN §7**: added decision **D13** to `PLAN.md` deferring
>   curried generic declarations and `PartialApply` on mangled instances past
>   0.1.1, superseding D9's §2.3 example and §6's `generic_curried.fln` row
>   without editing them. Probes: `/tmp/gt12probe/curry.fln` → `curried
>   signature `id` declares 1 type parameter — curried body lines cannot
>   write type parameters (0.1.1 limitation)…`;
>   `/tmp/gt12probe/qualified.fln` → `parse: parse error: expected
>   expression, found int at 35..38`; `/tmp/gt12probe/partial.fln` →
>   `expected 2 arguments, found 1`.
> - **Spec / PLAN §6**: landed the 11 remaining valid fixtures
>   (`parser/valid/generic_{func,struct,call,curried}`,
>   `resolver/valid/generic_{params,pub_import}`,
>   `typeck/valid/generic_{infer,explicit,struct_copy,nested}`,
>   `e2e/valid/generic_move_split` + `.expected`); corrected the G-T14
>   "11 planned" miscount to 11 new + 1 pre-existing fixture.
> - **Spec / G-T16 diagnostic identity**: reverted the G-T14
>   `TypeConstructorNeedsArgs` help-text change
>   ("parameterized type" → "parameterized enum"), so 0.0.7 enum diagnostics
>   are byte-identical to 0.1.0 (`generic_bare_struct.fln` still pins its
>   `TypeConstructorNeedsArgs` kind).
> - **Spec / G-T13 D5 test**: strengthened
>   `gt13_no_placeholders_reach_field_type_tag_of_on_monomorphized_module`
>   to assert `module.struct_defs` tags for both concrete `Holder`
>   (`[Int, Str]`) and the declaration-site `Pair<A, B>` skeleton
>   (`[Unit, Unit]`), and documented the 0.0.7 skeleton / D11 builtin
>   exemptions; recorded the 0.1.0 byte-identity provenance of
>   `fleen-vm/tests/std_byte_identity.rs:47` (`6cc4e43`).
> - **Standards / LESSON L14/L15**: quoted actual printed messages for the
>   G-T12, G-T14 and G-T16 probes in the as-built records above; fixed the
>   G-T15 `has_value` vs `map_opt` deviation note.
> - **Standards / Duplicated Code**: `gt12_monomorphized_func_ids…` now reads
>   `tests/e2e/valid/generic_lower.fln` from disk instead of duplicating its
>   source. Known baseline smell retained: `CHANGELOG.md` summarizes the
>   TICKETS as-built records (established board convention).

---

## Board E — Documentation (6 cards)

### E-T01 — `docs/0.1.1/PLAN.md` (done at planning time)

- [x] Landed `docs/0.1.1/PLAN.md` with D1–D12, bytecode/verify/VM impact,
      test matrix and out-of-scope table.

### E-T02 — `docs/0.1.1/TICKETS.md` (this file)

- [x] Landed the 24-card ticket file.
- [ ] Keep every card's `Note` / `As-built` block append-only as work lands.

### E-T03 — `docs/DESIGN.md` §17 Feature Matrix + §18 Roadmap — **DONE**

- [x] Mark `Generics` ✅ in the `0.1.1` column; explicitly restrict this row
      to **unconstrained** function-level generics + parameterized structs
      (bounds / traits / closures stay ❌).
- [x] Update the §18 0.1.1 roadmap paragraph to describe the generics board
      and point remaining abstraction-machinery items to later 0.1.x boards.
- [x] Add a short section on monomorphization and the `Param`/`Var` invariant
      alongside the 0.0.7 parameterized-types section.

> **As-built (E-T03)**: commit `af68746`, `docs/DESIGN.md` only. §17 gained a
> `0.1.1` column; 16 pre-existing rows that were one cell short (missing
> `0.1.0`) were padded with `—` in that slot without changing any prior
> verdict, and a status note marks the `Generics` ✅ as **planned, in
> progress**, gated on G-T16 (board header rule), with the released language
> still 0.1.0. §18 describes the generics board and moves 19 of 21 deferred
> abstraction items to later 0.1.x / post-0.1.x boards. New §9.8 subsection
> `Monomorphization and the Param / Var invariant (0.1.1, D5/D8)` covers
> `Param(usize)` vs `Var(u32)`, monomorphization timing and mangled names,
> the never-reach-lower/codegen/verify/vm invariant, `MonomorphizationLimit`,
> per-instance ownership (D6), and `<...>` declaration / `[...]` call /
> `id<int>(42)` rejection (D2).

### E-T04 — `SPEC.md` §13 Versioning + §14 quick reference + §15 matrix — **DONE**

- [x] Update the §13 0.1.1 goal paragraph from "Planning not started" to the
      settled generics board, listing what remains on the 0.1.x backlog.
- [x] Add a "Generic Functions and Structs (0.1.1)" subsection to §14 with
      `func id<T>`, `id[int](42)`, `struct Pair<A, B>`, and the `[...]` /
      `<...>` rule (D1/D2/D4).
- [x] Mark `Generics` ✅ in §15's `0.1.1` column; leave Operator overloading,
      Closures, bounds, HKT unchanged.

> **As-built (E-T04)**: commit `9a28f1d`, `SPEC.md` only. §15 had no `0.1.1`
> column, so a `0.1.1` column was added across all 61 rows (14 cells each,
> matching DESIGN §17) before marking `Generics` ✅; that ✅ is explicitly
> **planned, in progress**, gated on G-T16, with the released language still
> 0.1.0. §14's new subsection spells out `<...>` declaration / type positions
> vs `[...]` expression call sites, `id<int>(42)` → `GenericCallAngleRejected`,
> `GenericFunctionValueNeedsArgs`, `TypeConstructorNeedsArgs`, and
> `GenericArgArityMismatch`. §13 lists the 19 deferred abstraction items by
> later 0.1.x board (2 of 21 stay on this board), HKT not planned, FFI
> post-0.1.x.

### E-T05 — `docs/SYNTAX.ebnf` (linked to G-T02) — **DONE**

- [x] Confirm G-T02's EBNF additions are consistent with `SPEC.md §14` and
      every example in `docs/0.1.1/PLAN.md §2` parses against the grammar.
- [x] Bump the grammar header comment from `v0.0.9` to `v0.1.1` and note the
      0.1.0 additions already present in the body.

> **As-built (E-T05, 2026-12-26)**: header bumped to `v0.1.1` with a note
> pointing to the 0.1.0 block already in the body (tuples, map writes,
> escapes, close/select). Production check: `func_decl`, `struct_decl`,
> `curried_sig` carry `[ type_params ]` (`:167`, `:213`, `:243`),
> `generic_args` / `postfix` use `[...]` only (`:600-603`), `named_type`
> keeps both `<...>` and `[...]` (`:316-319`), and `struct_literal` carries
> the optional `[ type, … ]` (`:681`, G-T09). Probe:
> `/tmp/et05_plan_examples.fln` (every PLAN §2.2 example, including
> `func id<T>`, `func swap<A, B>`, `Pair[int, string] { … }`,
> `id[string]("hi")`, `unwrap_or<T>` over `Option[T]`, and `f = id[int]`)
> reaches `codegen: codegen error: no `main` function found`, i.e. parse,
> resolve, typeck and lower all succeed. D13's curried generic deferral is
> consistent with `curried_sig` being parse-only.

### E-T06 — `CHANGELOG.md [0.1.1]` + version bump + `lang_docs/0.1.1/`

- [x] Open `## [0.1.1]` at the top of `CHANGELOG.md` with the generics
      summary, the "0.1.x is not a semver stability promise" note, and no
      breaking set.
- [x] Create `lang_docs/0.1.1/{en,zh}/` with the generics chapter(s) and
      `README.md` index (0.1.0 layout).
- [ ] Bump `Cargo.toml [workspace.package] version` and `std/VERSION` to
      `0.1.1` **only** after R-T01's tag-first release sequence (see the
      0.1.0 release-flow memory / `docs/0.1.0/TICKETS.md` R-T01).

> **As-built (E-T06, 2026-12-26)**: `CHANGELOG.md` header opens with the
> 0.1.1 generics summary, content-driven v10 / zero-opcode note, "0.1.x is
> not a semver stability promise; 1.0.0 is", and an explicit empty breaking
> set. `lang_docs/0.1.1/{en,zh}/` holds the full 0.1.0 chapters 01–16
> (unchanged) plus `17-generics.md` covering declaration `<...>` / call
> `[...]` syntax, inference, explicit arity, parameterized struct literals,
> per-instance ownership, monomorphization and D8 caps, zero bytecode change,
> and D13's curried-generics deferral; `README.md` indexes add the 0.1.1
> summary and the chapter-17 row while keeping the quickstart heading.
> `website/scripts/build-docs.js` was made version-aware (17 chapters for
> 0.1.1+, 16 for earlier versions) during R-T01 so `npm run build` renders
> the new chapter. The version bump stays unchecked until R-T01's tag-first
> release sequence.

---

## Board R — Release / CI (2 cards)

### R-T01 — Website grammar + roadmap + release pipeline

- [x] Update `website/scripts/fleen-grammar.js` so `<T>` declaration heads
      and `[...]` generic calls highlight correctly (0.1.0's `select` gap
      broke `site.yml` — do not repeat).
- [x] Update `website/scripts/roadmap.js` `POST_011`: remove `Generics`,
      keep `Operator overloading` and `FFI`; update the adjacent comment.
- [x] Run `npm test` and `npm run build` in `website/`; update any
      hard-coded version facts in `website/tests/std.mjs` / `std.js` to read
      from the repo instead of pinning `0.1.0`.
- [x] Cut `release/0.1.1/` with the proven 0.1.0 sequence: push annotated
      tag `v0.1.1` alone first, wait for `release.yml` to publish the six
      archives, then push the master version bump with the six committed
      `.sha256` sidecars and `meta.json` (`status: released`,
      `artifact_count: 6`). **Cut (2026-12-29): the `v0.1.1` tag and
      release exist; the six archives, `.sha256` sidecars, `meta.json` and
      `RELEASE_NOTES.md` are now in `release/0.1.1/` in the repo.**

> **As-built (R-T01 local, 2026-12-26)**: `fleen-grammar.js` now highlights
> optional `<T, U>` heads on `func` / `struct` / `enum` and `[Type, ...]`
> call/literal type arguments before keyword/comparison rules, while leaving
> `arr[i]` indexing untouched; `website/tests/fleen-grammar.mjs` pins both.
> `POST_011` is now `['Operator overloading', 'FFI']`, with the comment and
> `RoadmapContent.astro` copy synced and `website/tests/roadmap.mjs` updated.
> `website/scripts/build-docs.js` takes a version-aware chapter count (17 for
> 0.1.1+, 16 for earlier versions) so `lang_docs/0.1.1/17-generics.md`
> renders; `website/tests/build-docs.mjs` pins the 0.1.1 branch.
> `npm test` 97/97 green, `npm run build` 499 pages green. `website/tests/std.mjs`
> reads the version from `Cargo.toml` via `readVersionFacts` (its `0.1.0`
> `added_in` pins are historical changelog facts, not release-version pins).
> `npm run test-static` has 3 expected pre-release failures until
> `release/0.1.1/` exists and workspace version facts are bumped to 0.1.1
> (`LATEST_DOCS_VERSION=0.1.1` vs `DOWNLOAD.version=0.1.0`, and two homepage
> install-command version-band checks).

### R-T02 — Version-consistency gate + known CI smoke gaps

- [x] `bash scripts/check-versions.sh` and `bash scripts/validate-meta.sh`
      agree across `Cargo.toml`, `std/VERSION`, `CHANGELOG.md`, `release/`,
      `lang_docs/`. **Green as of 0.1.1 (the `v0.1.1` tag-first bump); re-run
      at every release cut.**
- [x] Audit the two pre-existing `fleenup-smoke` failures (aarch64-linux qemu
      `ld-linux-aarch64.so.1` sysroot; x86_64-windows `.ps1 -Encoding`) and
      decide whether to fix them in this release or record them as
      non-blocking again.

> **As-built (R-T02, 2026-12-26)**: `bash scripts/validate-meta.sh` passes
> (9 `meta.json` files under `release/`). `bash scripts/check-versions.sh`
> currently reports the expected in-progress drift
> (`lang_docs/` and `CHANGELOG.md` at 0.1.1, `Cargo.toml` / `std/VERSION` at
> 0.1.0) and will go green as part of R-T01's tag-first version bump — no
> premature bump was made. Smoke audit: the aarch64-linux qemu failure was
> fixed in `scripts/smoke-six-targets.sh` by exporting
> `QEMU_LD_PREFIX=/usr/aarch64-linux-gnu` for `aarch64-*-gnu`; probed locally
> via `aarch64-linux-gnu-gcc` + `qemu-aarch64-static` (`Could not open
> '/lib/ld-linux-aarch64.so.1'` → `aarch64-ok`). The x86_64-windows
> `.ps1 -Encoding` failure is not reproducible on this Linux host and no
> Windows runner is available; rather than making an unverified CI edit, it
> is recorded as a non-blocking pre-existing CI smoke gap (likely PowerShell
> 5.1 UTF-8 BOM vs `fleenup/src/install.rs:82` `parse_releases_json`, which
> strips `//` but not a BOM).

---

## Review fold — E-T05 / E-T06 / Board R (2026-12-26)

Two-axis review of `git diff 9e58194...HEAD` (Standards + Spec), with each
behavioural claim checked against a probe or fixture (LESSON L14/L15):

- **Grammar highlighting gaps (fixed)**: `fleen-grammar.js` now shares
  `IDENT` / `TYPE_PARAM_LIST` / `GENERIC_DECL_HEAD` / `TYPE_HEAD` /
  `TYPE_ATOM` / `TYPE_ARG_LIST` fragments, accepts D1 trailing commas in
  `<...>` heads and `[...]` type-arg lists, and matches tuple / nested type
  arguments. Probes: `/tmp/gt12probe/tuple_typearg.fln` (`show[(int, string)]`
  → `1`), `/tmp/gt12probe/trailing_decl.fln` (`func f<A,>` + `Pair[int,
  string,]` → `7`, `1`). `arr[i]` still stays indexing; pinned in
  `website/tests/fleen-grammar.mjs`.
- **Stale wording / line pointers (fixed)**: `website/scripts/roadmap.js`,
  `website/tests/roadmap.mjs`, `website/scripts/build-docs.js`, and
  `docs/SYNTAX.ebnf:4` (0.1.0 block pointer corrected `84` → `87`).
- **Pre-release honesty (fixed)**: roadmap prose now says Generics
  implementation is complete pending the 0.1.1 release, not "landed in
  0.1.1", so it does not contradict SPEC §13's "released language is still
  0.1.0" while `check-versions.sh` reports the deliberate pre-tag drift.
- **Recorded, not changed**: E-T05's "every PLAN §2 example parses" excludes
  the D13-deferred curried generic `id<T> : T -> T`
  (`SignatureTypeParamMismatch`, pinned by
  `tests/resolver/invalid/generic_curried_mismatch.fln`); PLAN §0.1 assigns
  the `POST_011` Generics removal to R-T02 while TICKETS tracks it in R-T01.
- **Verification**: `npm test` 97/97, `npm run build` 499 pages, and
  `npm run test-static` with only the 3 expected pre-release version-drift
  failures (resolved by R-T01's tag-first release bump).

---

## Full 0.1.1 review fold (2026-12-26, pre-push)

Two-axis review of `git diff 3c0c69b...HEAD` (0.1.0 release close → 0.1.1
HEAD, 190 files / 54 commits) plus the release-readiness gate. Every
behavioural claim below names a probe or fixture (LESSON L14/L15).

### Standards axis
- **Fixed stale doc/comment facts** (LESSON L3/L4/SPEC §8): `SPEC.md` and
  `docs/DESIGN.md` no longer say G-T04/G-T05 are open or generics are
  "planned, not implemented"; `docs/SYNTAX.ebnf` now records
  `GenericCallAngleRejected` instead of "comparison-chain parse error";
  `docs/0.1.1/PLAN.md` D5 matches the 0.0.7 declaration-site `Param`
  skeleton exemption (`FieldTypeTag::of`, `bytecode.rs:206-234`); fixed
  stale in-code comments in `infer.rs`, `ast.rs`, `builtins.rs`,
  `lower/mod.rs`, `lower/slots.rs`.
- **Documented, not rewritten**: four local commits (`b9c180f`, `ace7b77`,
  `3238b2e`, `8c767be`) omit SPEC §10's `<type>:` prefix; history is not
  rewritten without explicit consent. Fowler smells (parallel `Walker` /
  `RewriteCtx` traversals in `mono.rs`, `is_type_start` /
  `starts_type_arg_list` overlap, speculative `SigMatch::TypeParams`) stay
  judgement calls, not release blockers.

### Spec axis
- **D2 named-type explicit arguments (fixed)**: `id[Point](p)`,
  `id[Opt[int]](o)` and bare `id[Point]` now parse as `GenericArgs`
  candidates and the resolver disambiguates `[Ident]` by generic-function
  identity, so `arr[i]` / `arr[i + 1]` / `obj.field[i]` stay `Index`.
  Probe `/tmp/gt12probe/named_arg.fln` → `2 / 3 / 7 / 9 / 7`; unit tests
  `parse_named_type_arg_is_candidate_and_index_exprs_stay_index` and
  `gt05_named_type_explicit_arg_disambiguates_from_array_index`.
- **D10 qualified explicit arguments (fixed)**: `jsonlite.util.id[int](42)`
  now compiles through parser + resolver + typeck + mono (pure export-table
  check, no side effects), pinned by
  `dependency_pub_generic_scheme_explicit_type_args`.
- **Honest release claims (fixed)**: `CHANGELOG.md [0.1.1]` header now names
  `close_drain.expected` as the single refreshed 0.1.0 `.expected` fixture
  (G-T03 D12 lexer-pin work, same channel-close/EOF semantics); the
  contradictory `TypeConstructorNeedsArgs` help-text entry is annotated as
  reverted in the G-T12–G-T16 review fold.
- **D13 / D9 limits remain settled**: curried generics
  (`id<T> : T -> T`) and `PartialApply` on a mangled instance stay deferred
  past 0.1.1 (`SignatureTypeParamMismatch`, pinned by
  `tests/resolver/invalid/generic_curried_mismatch.fln`).

### Gate
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets
  -- -D warnings`, `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps`,
  `cargo test --workspace` (**1855 passed; 0 failed**; e2e 15/15), and
  `git diff --stat 3c0c69b..HEAD -- fleen-vm fleen-verify` (empty) are green.
- `bash scripts/validate-meta.sh` passes (9 `meta.json`); `bash
  scripts/check-versions.sh` and 3 `npm run test-static` checks still report
  the deliberate pre-tag `0.1.1` docs vs `0.1.0` released-version drift,
  resolved by R-T01's tag-first release bump. **Nothing pushed.**
