# 0.1.3 — The Closures & Standard-Library Completion Release (Tickets)

> Companion to `docs/0.1.3/PLAN.md`. One card = one unit of work, closed with
> tests. Decisions D1–D7 are **drafted at planning level** (PLAN §1); a card
> may reopen one only by adding a new decision entry to `PLAN.md`, not by
> editing it silently.
>
> **Status**: C-T01–C-T04, C-T06–C-T08 landed (C-T07 std.arr higher-order
> helpers included with review findings folded); C-T05 closed as N/A
> (D1=desugar); C-T02's resolver unit-test boxes remain open;
> D-T01 landed (DESIGN.md / SYNTAX.ebnf / SPEC.md sync); C-T09–C-T13
> (Board L) not started; D-T02 and R-T01–R-T02 not started.
>
> **Posture reminder**: shape (`shape`/`conform`) remains the interface
> mechanism — no separate trait layer. Card B (deep `==`, map-key expansion,
> file I/O) is zero-opcode work. Card A (closures) prefers desugaring to
> struct + top-level function (D1, bytecode stays v10); a new closure opcode
> family was originally allowed if desugaring could not express recursive/
> mutual closure cases (narrowed by the C-T04 D1 fallback revision in
> `PLAN.md`: recursive/mutual local call patterns use named `func` functions;
> fallback (a) is retired for 0.1.3, keeping zero new opcodes and v10 ceiling). Every card touching a shared path keeps non-closure / non-`==`
> behavior byte-identical; the full 0.1.2 e2e suite is the standing
> regression net.

---

## Board C — Closures (Card A)

### C-T01 — D1 lock + closure syntax spike
- [x] Lock D1 (desugar-to-struct vs closure opcodes) with a written
      decision record in `PLAN.md` (append "As built / Decision" note).
- [x] Add lexer/parser acceptance for `|params| expr` and `|params| { ... }`
      (no semantic lowering yet beyond AST shape).
- [x] Add parse-error fixtures for malformed closures (`||`, missing body,
      bad param annotation).

**Acceptance**: parser unit tests cover `|x| x + 1`, `|a, b| a + b`,
`|x: int| x`, `|x| { x }`; non-closure parse fixtures unchanged.

### C-T02 — Closure AST + resolver capture collection
- [x] Add `Expr::Closure` (params, optional type anns, body, span) to AST/HIR.
- [x] Resolver: collect free variables referenced by the closure body;
      classify each capture as `Copy`-capture or move-capture; reject
      capture of `ref` bindings across the closure boundary.
- [ ] Error diagnostics: `UnknownCapture` (removed by C-T04, superseded by
      `UndeclaredVariable` — see Diagnostic note below), `RefCapturedByClosure`
      (landed by C-T04; see `docs/DESIGN.md` §5/§10.9 and `SPEC.md` §13).

**Acceptance**: resolver unit tests pin free-variable set and capture kind;
existing resolver tests green. *(Outstanding: no resolver unit test yet pins
the free-variable set or the capture kind — `resolver_integration.rs` and
`tests/resolver/` carry no closure test.)*

> **As built (C-T02)**: `Expr::Closure` / `ExprHir::Closure { params, captures,
> body, span }` + `Capture { name, binding_id, copy }` landed; the resolver
> collects free variables (`collect_free_vars_expr`), classifies `copy` by
> binding kind (`Function`/`Builtin`, `Int`/`Float`/`Bool`/`Unit` are Copy),
> and rejects `ref` captures with `RefCapturedByClosure` (unknown names with
> `UnknownCapture`). The acceptance resolver unit tests are still to be
> written.

> Diagnostic note (updated by C-T04, PLAN D2 C-T04 addendum): `RefCapturedByClosure`
> is landed as listed; `UnknownCapture` was superseded by the
> resolver's existing `UndeclaredVariable` and removed — `resolve_expr` fails
> on undeclared value identifiers before capture classification, and
> non-value module/enum path roots are skipped from `captures` (pinned by
> `closure_module_path_root_is_not_a_free_variable_capture` in
> `fleen-compiler/tests/resolver_integration.rs`).

### C-T03 — Typeck: closure typing + frozen-capture check
- [x] Infer closure param/return types from expected function type context;
      require annotations when not inferable (`ClosureParamTypeUnknown`).
- [x] Enforce frozen-capture rule (D2): no mutation/move of a captured
      mutable binding after closure creation.
- [x] Enforce move-capture ownership (captured owned value becomes
      unavailable in the enclosing scope).

**Acceptance**: typeck unit tests for inferred/annotated closure types,
use-after-move of captured value, and mutation-after-capture errors.

**As built (C-T03)**: `Expr::Closure` now carries the resolver's parameter
binding IDs (`ClosureParamHir`), and `TypedExprHir::Closure` carries the
typed parameters, the typed capture list, the body, and the `Func` type.
Parameter types come from the annotation, else from an expected `Func` type
flowing from a binding/const annotation, a function return type, a
branch/literal tail, a struct field, or a call argument whose parameter is a
concrete function type (including a placeholder-free `Func` scheme
parameter). A generic callee whose
function parameter still mentions declaration type parameters
(`func apply<A, B>(f: (A) -> B, x: A)`) is **not** a hint source yet, and
the schematic `std.arr` higher-order helpers land with C-T07; both leave the
closure parameter to an explicit annotation (`ClosureParamTypeUnknown`
otherwise). When an expected function type exists but its arity differs
from the closure's, the diagnostic is `ArityMismatch` (not a misleading
`ClosureParamTypeUnknown`). Capture copy/move is re-decided in typeck from
the concrete binding type (the resolver's annotation-based flag is
tentative) and again after monomorphization, through the shared
`TypedCaptureHir::is_copy_capture` rule; an owned local capture becomes
moved in the enclosing scope (`UseAfterMove`). The frozen-capture rule
lives in the ownership sub-pass as `MutationOfCaptured`: the frozen set is
unioned at `if`, `choose`, and `select` joins (sibling branches do not
leak freezes into each other) *and across the back edge of `while` / `for`*
(a closure created in a loop body freezes its captures from the next
iteration onward, so an in-body mutation of a capture that runs before the
closure-creating statement is rejected), and a mutation of a captured
`Copy` binding after closure creation is rejected. D2 freezes captures for
the **enclosing scope only**: inside the closure body a capture is the
closure's own local value (moved in or a copy snapshot), so re-binding it
there is legal; nested closures re-freeze at their own level.
`MutationOfCaptured` surfaces `captured_span` as a `note:` pointing at the
closure that froze the binding. (At C-T03 landing, lowering rejected the
typed closure node with `UnsupportedFeature` and emitted no slot
reservation; C-T04 below replaced that rejection with the desugaring.)

### C-T04 — Lower/codegen path (per D1)
- [x] If D1=desugar: lower closure to anonymous struct (capture fields) +
      synthesized top-level function taking captures as leading arg / `self`
      (capture-field record carried in `Value::Func`'s capture list — see
      As built and PLAN `D1 — As built (C-T04)` addendum).
- [x] If D1=opcodes: add MIR nodes + codegen for `ClosureNew`/call/upvalue
      ops and bump content-driven bytecode version (v11 gate) — N/A,
      D1=desugar landed (no new MIR node, no new opcode, never v11).
- [x] Ensure closure values are first-class (`Func`-like) and callable.

**Acceptance**: a simple capturing closure compiles and runs end-to-end;
`cargo test -p fleen-compiler` green.

**As built (C-T04)**:
- **Where lowering happens**: entirely in `lower`
  (`LowerCtx::synthesize_closure_fn` and `FnBodyCx::lower_closure` in
  `fleen-compiler/src/lower/mod.rs`, plus `allocate_closure_slots` in
  `fleen-compiler/src/lower/slots.rs`). Because `lower` runs on the
  post-monomorphization `TypedHir`, generic bodies containing closures
  synthesize one function per instantiated use with concrete parameter,
  capture, and return types and no `binding_id` collisions across frames.
  Codegen and `MirInstrKind` are unchanged: lowering emits existing
  `LoadFunc`, `LoadLocal`/`MoveLocal`, `LoadGlobal`/`CloneGlobal` (for global
  env snapshots), `PartialApply(k)` (`k` in leading capture order), and
  existing `CallValue` at call sites. Synthesized `MirFunc`s take variable
  captures as leading parameters (`slots 0..k`), then closure parameters
  (`slots k..k+n`), with body locals starting at `k+n`.
- **Capture record carrier (D1 refinement, added to `PLAN.md`)**: the
  capture-field record lives in the existing `Value::Func` `captures`
  `Box<[Value]>` rather than a new `struct_defs` anonymous-struct entry —
  documented in `PLAN.md` `D1 — As built (C-T04)`. Local Copy captures load
  via `LoadLocal`; owned local non-Copy captures move via `MoveLocal`
  (matching ownership's move verdict); global variable captures snapshot at
  creation (`LoadGlobal` for Copy, `CloneGlobal` deep-copy for non-Copy) into
  leading slots so the body reads the snapshot slot (matching C-T03's
  `is_copy_capture` global-snapshot rule); function/builtin names are skipped
  from env and called/resolved by name inside the body. Closures with no
  variable captures emit a bare `LoadFunc` (no `PartialApply`); global-init
  closures go through `lower_global_init` (now `&mut LowerCtx`) with the same
  env snapshot sequence.
- **First-class & callable**: closure values are `Type::Func` and
  `Value::Func`, so they work as local bindings called repeatedly, call
  arguments to user higher-order functions (indirect `CallValue`), return
  values of functions, struct fields of function type, arguments to the
  inline `std.collection.iter.map` loop expansion (one `CallValue` per
  element), and nested closures returning closures.
- **Enclosing-frame slot table**: `collect_expr`'s `Closure` arm stays `{}`
  — closure parameters and body locals live in the synthesized frame, not
  the enclosing frame. Enclosing locals that are captured already have
  their slots.
- **Enabling boundary fixes (all closure-only, non-closure paths
  byte-identical)**:
  1. `typeck/infer.rs` `typeck_closure` types the body inside
     `with_loop_depth(0, ...)` so `break`/`continue` inside a closure cannot
     bind to an enclosing loop and hit `lower_loop_jump`'s `unreachable!` in
     the synthesized function's empty `loop_edges` (outer loop depth is
     restored after the body).
  2. `resolver/mod.rs` capture classification skips `scopes.get(name) ==
     None` names (module-path roots like `std` in `std.str.concat`, enum
     variant path segments) instead of misreporting `UnknownCapture`;
     `UnknownCapture` in `resolver/error.rs` became unconstructible and was
     removed. Undeclared identifiers still fail earlier in `resolve_expr`
     with `UndeclaredVariable`.
  3. **Review round 2 fixes (C-T04 post-landing review, all in `PLAN.md`
     C-T04 addenda)**:
     - Resolver free-var collection: block-local `bound` inserts are removed
       on block exit (block/`if` shadowing no longer drops outer captures);
       `choose` pattern bindings apply in guards too; `Expr::Select` arm
       channels/bodies and `otherwise` are walked; `BindingKind::Builtin`
       bindings are skipped (fixes phantom `Ok`/`print` captures failing
       typeck with `undefined variable`); closure param annotations run
       `resolve_type` (fixes `Result<…>` param annotation). Self-capture in
       own initializer stays `UndeclaredVariable` (pinned by test).
     - Typeck closure function-frame context: `fn_ret_stack` pushed with the
       closure's expected return type (`?` returns from the closure and never
       borrows outer `Result` type; non-`Result`/unannotated-return closures
       reject `?` with `QuestionOutsideResultFn`); `fn_unsafe_stack` /
       `fn_trusted_stack` pushed `false` (closures inside `unsafe`/`trusted`
       functions cannot do pointer ops); all three popped before early
       return.
     - Lower invariants & cleanup: non-`Func` closure `ty` and non-`Closure`
       node hit `unreachable!` with why-comments per SPEC §4 (no silent
       fallback); placeholder `get_mut` skip replaced by indexed fill in
       shared `lower_fn_body_into`; `stub_mir_func` deduplicates stub bodies;
       `allocate_closure_slots` reuses `slot_for`; `lower_closure` and
       `synthesize_closure_fn` pass the `Closure` node instead of repacking
       five fields; unused closure `param_types` insertion and `ret_type`
       double-clone removed.
     - D1 fallback decision explicitly revised in `PLAN.md` (D1 C-T04
       addendum): recursive/mutually-recursive local closures use named
       `func` declarations; fallback (a) retired for 0.1.3, keeping C-T05
       closed as N/A and v10 ceiling intact. D2 and C-T02 texts cross-reference
       the fork-handle rejection and `UnknownCapture` removal.
     - New tests: lower unit tests (global Copy/owned snapshot env, global-init
       capture env, updated function-name direct call test), typeck unit tests
       (`?` rejection in non-`Result` closure, `?` acceptance + error-type
       check against closure's own `Result` return, unsafe non-inheritance,
       `Result` param annotation + `Ok` body without captures), resolver
       integration tests (block/branch shadowing, `choose` guard pattern,
       `select` free vars, builtin skip, self-capture `UndeclaredVariable`),
       and e2e fixture `tests/e2e/valid/closure_capture_edges.{fln,expected}`
       (verified + executed end-to-end on `fleen-vm`).
  4. **Review fix — fork-handle captures**: the two-axis Spec review probed
     `ch = channel<int>(2); f = |x: int| { ch.send(x); ch };` and found it
     passed typeck (channel moved) then failed at runtime on `PartialApply`
     with `a channel cannot be copied — split is the only fork point` (we
     reproduced this before the fix). Because `Type::Func` is `Copy` and
     closure copies deep-copy the capture list, channel/Future/ptr captures
     are now rejected statically in the ownership pass on concrete types
     with new `TypeckErrorKind::ForkHandleCapturedByClosure` (typeck
     `error.rs` variant + Display arm + `ownership.rs` check + unit test).
     After the fix the same probe prints `Compile error: typeck: 1 error(s)`
     with ``error: cannot capture `ch` (`channel<int>`) in a closure ...`` and
     exits 1 before codegen. Recorded in `PLAN.md` `D2 — Addendum (C-T04)`.
- **Bytecode / regression**: `MODULE_VERSION` (default, v8) and content-driven
  v8/v9/v10 rules are unchanged — `PartialApply` lifts a capture-bearing
  closure module to v8 when no v9/v10 trigger is present, never v11; no
  `fleen-vm`, `fleen-verify`, `encoder.rs`, or `bytecode.rs` changes.
- **Files touched**: `fleen-compiler/src/lower/{mod.rs,slots.rs,tests.rs}`,
  `fleen-compiler/src/typeck/{infer.rs,ownership.rs,error.rs,tests.rs,typed_hir.rs}`
  (`typed_hir.rs` doc comment only), `fleen-compiler/src/resolver/{mod.rs,hir.rs,error.rs}`
  (`hir.rs` doc comment only), `fleen-compiler/tests/resolver_integration.rs`,
  `tests/e2e/valid/closure_{capture,higher_order,nested}.{fln,expected}`,
  `docs/0.1.3/PLAN.md`, `docs/0.1.3/TICKETS.md`.
- **Probes run (LESSON L14/L15)**:
  - `cargo test --offline -p fleen-compiler`: all green (1172 lib tests +
    integration targets incl. 7 new lower unit tests, 3 new typeck boundary
    tests + 1 fork-capture typeck test, 1 new resolver integration test).
  - `cargo test --offline --workspace` and `cargo clippy --offline --workspace
    --all-targets -- -D warnings` and `cargo fmt -- --check`: green.
  - `./target/debug/fleen-vm tests/e2e/valid/closure_*.fln` (each compiles,
    verifies via `fleen-verify`, and executes): `closure_capture` prints
    `6, 25, ab1, ab2, 42, hi!`, `closure_higher_order` prints
    `12, 42, 11, 12, 13, 42`, `closure_nested` prints
    `35, 106, 10, 11, 12, 140, 21` (line-by-line, exit 0, empty stderr,
    matching the three `.expected` files; run by
    `fleen-vm/tests/e2e.rs::valid_programs_print_expected_output`).
  - Unknown-identifier probe `func main(): int { f = |x: int| x + nope; f(1) }`
    on `fleen-vm`: exit 1, `Compile error: resolve` printing
    ``error: undeclared variable `nope` `` (plus recovery's `f` note).

### C-T05 — VM/runtime support (only if D1=opcodes)
**Closed as N/A (C-T04, D1=desugar)**: closures lower to existing
`Value::Func` values (env = existing `captures` slice, function ref =
`FuncId` of the synthesized function), dispatched by existing `CallValue`,
and created with existing `LoadFunc`/`PartialApply` — no new VM value
representation, no new call/dispatch path, and no v11 or new opcode for
`fleen-verify`/bytecode reader to gate. Acceptance is discharged by the
end-to-end verified-and-executed C-T04 fixtures above.

### C-T06 — Recursive generic types (D3)
- [x] Lift `RecursiveEnum` / recursive-struct rejection when recursion is
      behind finite indirection permitted by D3 (`box`/pointer/type-param
      indirection as specified).
- [x] Keep direct unbounded recursion rejected (`RecursiveType`).
- [x] Ensure monomorphization fixpoint terminates (reuse 0.1.1 D8 caps).

**Acceptance**: e2e fixtures for `enum List<T> { Cons(T, List<T>), Nil }`
and a recursive struct case pass; direct-recursion invalid fixture fails
with `RecursiveType`.

**As built (C-T06)**:
- Full design refinement in `PLAN.md` `D3 — As built (C-T06)`: permitted
  indirection is `box<T>` (with `ptr` positions still sealed by
  `PtrNotStorable` in fields/payloads) and type-parameter applications
  `N<...>` such as `List<T>`; bare monomorphic cycles (`Bad → Bad`,
  `A ↔ B`) and non-D3 containers (`[E]`) report `RecursiveType` (which
  replaces `RecursiveEnum`/`RecursiveStruct`). Recursive declarations are
  owned (non-Copy). No VM, verifier, opcode, or bytecode-version changes.
- **Representation & consumers**: finite `Type` trees via `back_edge`
  placeholders (`is_copy` stops there as non-Copy). Cycle detection uses
  labelled edges (`CycleEdgeKind`): bare-param applications `N<T>` emit
  `ParamIndirection`, bare monomorphic / concrete-arg references emit
  `Inline` (`box`/`ptr` emit none, containers recurse); only cycles with at
  least one `Inline` edge fail with `RecursiveType`, so mixed `B<T>`/`A<int>`
  cycles are caught while pure param cycles and `Forest<T>`'s `[Forest<T>]`
  stay legal. Back-edge applications queue substituted storage-seal checks
  (`check_deferred_app_storable`) so `box<E<ptr<int>>>` cannot slip through
  an empty placeholder `payloads` vector.
  `EnumInfo`/`StructInfo` `PartialEq` by declaration `id`, skeleton lookup by `EnumId` in
  exhaustiveness (`infer.rs`) and pattern lowering (`LowerCtx.enum_payloads`),
  and all-wildcard column short-circuit in `pattern_rows_cover` for
  termination on recursive types. On-demand `convert_struct_fields` and
  re-entrant `convert_enum_payloads` use save/restore `param_scope` and emit
  `back_edge: true` only on genuine conversion-stack back-edges. This also
  fixed pre-existing forward-reference bugs (`box<C>` snapshot mismatch and
  `param_scope` debug panic — see PLAN addendum for exact probes).
- **Monomorphization**: unchanged D8 worklist and caps (256/scheme,
  1024/module); generic `len<T>` / `count<T>` over `List<T>` instantiate
  once per concrete type argument and terminate
  (`c_t06_param_recursive_list_and_monomorphization_fixpoint` asserts one
  `count<int>` instance and `assert_no_placeholders`).
- **Fixtures & tests run (all green on the committed tree)**:
  - `tests/e2e/valid/recursive_generic_list.{fln,expected}` (`List<T>`
    `Cons(T, List<T>)`, `sum`, generic `len<T>` over `List<string>`,
    nested pattern `Cons(a, Cons(b, _))` — prints `6`, `2`, `30`) and
    `tests/e2e/valid/recursive_struct.{fln,expected}` (D3 `Tree<T>` field
    reader plus `Forest<int>` recursive struct — prints `3`, `5`) executed
    and verified by `fleen-vm/tests/e2e.rs::valid_programs_print_expected_output`.
  - `tests/e2e/invalid/recursive_type_direct.{fln,exit,stderr}` (`enum Bad
    { A(Bad) }`, exit 1, stderr contains `recursive type is not allowed:
    Bad → Bad`) and updated `enum_recursive` stderr; review round 2 adds
    e2e invalid `recursive_type_mixed_args.{fln,exit,stderr}` (`B → A → B`,
    exit 1). Obsolete `recursive_param_enum.*` removed from invalid.
    `enum_param_recursive`, `enum_recursive_via_box`, `struct_recursive_via_box`
    moved to `tests/typeck/valid/` (plus round-2 valid
    `struct_recursive_container_param_app.fln`); four original invalid typeck
    fixtures plus round-2 `struct_recursive_mixed_param_args`,
    `array_concrete_param_cycle` carry `// expect-typeck: RecursiveType`, and
    round-2 `recursive_back_edge_ptr_payload` / `recursive_back_edge_channel_field`
    carry `// expect-typeck: PtrNotStorable` / `ChannelNotStorable`.
  - `cargo test --offline -p fleen-compiler --test typeck_integration`
    (37 tests incl. 11 `c_t06_*` tests — 8 from initial + review round 1 plus
    3 review round 2 regressions pinning mixed param/concrete cycles,
    back-edge storage seals, and container/growth rule consistency; PLAN
    `D3 — As built (C-T06)` review round 2) and `cargo test --offline -p
    fleen-compiler` all green.
  - Full gates with project `CARGO_HOME` offline: `cargo test --offline
    --workspace` all green, `cargo clippy --offline --workspace --all-targets
    -- -D warnings` clean, `cargo fmt --all -- --check` clean.

### C-T07 — std.arr higher-order helpers (D7)
- [x] Add/adjust std.arr helpers to accept closure/function values (`map`,
      `filter`, `foldl`/`foldr` as decided). *(Implemented with function
      values; closure literals consume the same `Type::Func` slots via
      C-T03/C-T04.)*
- [x] Update `std/arr.fln` docs/signatures and compiler builtin/stdlib wiring.
- [x] Pin behavior with e2e fixtures (numeric and string element cases).

**Acceptance**: `std.arr.map/filter/foldl` e2e fixtures green; existing
`foldl`/`foldr` behavior unchanged (or migrated per D7 decision, recorded).

> **As built (C-T07)**: added `std.arr.map/filter/foldl/foldr` as schematic
> builtins sharing `std.collection.iter.*` signatures and `InlineIter`
> lowering (one shared schema builder per helper in
> `typeck::builtins::builtins()`); `std.collection.iter.foldl/foldr`
> unchanged (D7 As built in `PLAN.md`). A mismatched function-typed argument
> now reports `ArgTypeMismatch` naming the substituted parameter type
> (non-function arguments keep `ArrayTypeMismatch`). Closure literals landed
> in C-T03/C-T04 on the same `Type::Func` slots.
> Pinned by `tests/e2e/valid/arr_helpers.fln`,
> `tests/e2e/invalid/arr_helpers_bad_fn.fln`, and
> `typeck::tests::arr_helpers_*`.

### C-T08 — Closure e2e fixtures + regression
- [x] Valid: capture copy, capture move, nested closure, closure as arg,
      closure returning closure (if supported), recursive generic list.
- [x] Invalid: use-after-capture-move, mutate-captured, unknown capture
      (pin `undeclared variable` — see C-T02 diagnostic note / PLAN D2
      C-T04 addendum), fork-handle capture (`ForkHandleCapturedByClosure`,
      C-T04), type mismatch, direct recursive type.
- [x] `cargo test --workspace` + `cargo clippy --workspace --all-targets -- -D warnings` green.

**Acceptance**: fixtures under `tests/e2e/valid/closure_*.fln` and
`tests/e2e/invalid/closure_*.fln` pinned; full workspace green.

**As built (C-T08)**:
- **Valid fixtures** (`tests/e2e/valid/closure_*.fln` + `.expected`, driven by
  `fleen-vm/tests/e2e.rs::valid_programs_print_expected_output`, which
  compiles, verifies via `fleen-verify` and executes each fixture):
  `closure_capture_copy` (int/bool/Copy struct snapshots),
  `closure_capture_move` (string/array/box move captures + nested closure),
  `closure_recursive_generic_list` (generic `fold<T, U>` over D3 `List<T>`
  with closure args and a closure returning a closure),
  `closure_generic_local_capture` (closure inside a generic function
  capturing locals whose type mentions a declaration type parameter),
  plus C-T04's `closure_capture`, `closure_capture_edges`,
  `closure_higher_order` (closure as arg) and `closure_nested`
  (nested closure / closure returning closure).
- **Invalid fixtures** (`tests/e2e/invalid/closure_*.fln` + `.exit` + `.stderr`,
  all exit 1, driven by
  `fleen-vm/tests/e2e.rs::invalid_programs_fail_with_expected_error`):
  `closure_use_after_capture_move` (`use of moved value \`s\``),
  `closure_mutate_captured` (`cannot mutate \`n\` after it is captured by a
  closure`), `closure_unknown_capture` (`undeclared variable \`nope\``),
  `closure_self_reference` (`undeclared variable \`f\`` — PLAN D1 C-T04
  revision), `closure_fork_handle_capture`
  (`cannot capture \`ch\` (\`channel<int>\`) in a closure`),
  `closure_type_mismatch` (`argument 1 type mismatch: expected \`string\`,
  found \`int\``), `closure_direct_recursive_type`
  (`recursive type is not allowed: Bad → Bad`).
- **Two closure soundness bugs surfaced by the new fixtures and fixed**:
  1. `resolver/mod.rs`: `[Ident]` index syntax (`xs[i]`) parses as a
     `GenericArgs` candidate and is reinterpreted as `Index` by
     `resolve_expr`, while `collect_free_vars_expr` walked only `g.base`;
     a free variable used solely as an array subscript was missed by capture
     collection and failed lowering with `undeclared binding: i`. Extracted
     `Resolver::generic_args_as_index` (shared by both walks) and made the
     collector call it so genuine generic type applications stay type-only.
     Pinned by resolver integration test
     `closure_captures_variable_used_as_array_index` and by
     `closure_capture_move` / `closure_recursive_generic_list`.
  2. `typeck/infer.rs` `typeck_closure`: a closure body calling a generic
     function by name (`fold(...)` / `id[int](x)`) produced a function-name
     capture typed with the scheme's `Param` placeholders, tripping the D5
     `assert_no_placeholders` panic during monomorphization. Such names are
     resolved by name at each call site and never stored in the closure env,
     so captures with no `binding_types` entry whose name is in
     `func_schemes` are omitted — local/global captures whose *type* mentions
     a type parameter are still kept for monomorphization. Pinned by typeck
     unit test `closure_can_call_generic_function`, e2e valid
     `closure_generic_local_capture`, and `closure_recursive_generic_list`.
- **Probes run (LESSON L14/L15)** (`CARGO_HOME=/home/hunter/projects/fleen/.cargo-home`):
  - `./target/debug/fleen-vm tests/e2e/valid/closure_capture_copy.fln` →
    stdout `14`, `15`, `3`, `30`; exit 0, empty stderr.
  - `./target/debug/fleen-vm tests/e2e/valid/closure_capture_move.fln` →
    stdout `val:102`, `val:106`, `val:6`; exit 0, empty stderr.
  - `./target/debug/fleen-vm tests/e2e/valid/closure_recursive_generic_list.fln`
    → stdout `6`, `123`, `13`; exit 0, empty stderr.
  - `./target/debug/fleen-vm tests/e2e/valid/closure_generic_local_capture.fln`
    → stdout `42`, `hi`; exit 0, empty stderr.
  - `./target/debug/fleen-vm tests/e2e/invalid/closure_*.fln` → each exit 1
    with stderr containing its `.stderr` needle (see list above).
  - Pre-fix probes: `func main(): int { xs = [2, 4, 6]; g = |i: int| |j: int| xs[i] + xs[j]; 0 }`
    printed `Compile error: lower: undeclared binding: i`; `func wrap<T>(x: T): T { y = x; f = |z: int| y; f(0) }`
    under the intermediate over-broad filter printed the same diagnostic
    (`y` capture dropped) and now compiles and runs.
- **Gates**: `cargo fmt --all -- --check`,
  `cargo clippy --offline --workspace --all-targets -- -D warnings`, and
  `cargo test --offline --workspace` (includes the full 0.1.2 e2e suite)
  all green with project `CARGO_HOME` offline.

---

## Board L — Standard-library completion (Card B)

### L-T01 — Deep `==` typeck/codegen (D4)
- [ ] Extend `==`/`!=` typing to tuple/struct/array/enum/Result/map when all
      components support equality.
- [ ] Reject `==` for float/Future/channel/ptr/function/Range (unchanged).
- [ ] Lower/codegen structural equality (no new opcode required).

**Acceptance**: typeck tests + e2e for tuple/struct/array/enum/map equality;
invalid `==` on function/channel remains a type error.

### L-T02 — Expanded map keys (D5)
- [ ] Extend map-key validation from `{int,bool,string}` whitelist to any
      `==`-supporting/hashable type per D5.
- [ ] Diagnostics for unsupported key types (`MapKeyNotHashable` / existing
      map-key error updated).

**Acceptance**: e2e `map { (1,2) -> "a" }` / struct-key case passes;
float/function key rejected.

### L-T03 — `for` over map and string
- [ ] Support `for (k, v) in m` / `for x in m` (per D2/D5 of PLAN, aligned
      with existing map iteration design) and `for ch in s` (string chars).
- [ ] Desugar in lower (no parser change beyond existing `for` form if
      possible).

**Acceptance**: e2e fixtures for map iteration and string iteration green.

### L-T04 — File I/O intrinsics (D6)
- [ ] Add VM intrinsics: `std.io.read_file`, `std.io.write_file`,
      `std.io.append_file` returning `Result[string|unit, string]`.
- [ ] Wire builtin names in compiler; document in `std/io.fln`.
- [ ] Handle UTF-8/permission/not-found errors as `Err(msg)`.

**Acceptance**: e2e fixture writes/reads/appends a temp file and checks
content; missing-file read returns `Err`.

### L-T05 — Stdlib completion e2e + regression
- [ ] Valid/invalid fixtures for deep `==`, expanded keys, map/string
      iteration, file I/O error paths.
- [ ] Full workspace green.

**Acceptance**: `tests/e2e/valid/{eq_*,map_key_*,for_map_*,for_string_*,io_file_*}.fln`
and matching invalid fixtures pinned.

---

## Board D — Docs / spec sync

### D-T01 — DESIGN.md / SYNTAX.ebnf / SPEC.md
- [x] Add closure syntax/semantics to `docs/DESIGN.md` (new § or extend
      functions/ownership) and feature-matrix rows; sync recursive-type
      ban text with C-T06 D3 (DESIGN §9 / `RecursiveEnum` references and
      feature-matrix row). (`lang_docs/0.1.3` rule rows are D-T02's.)
- [x] Update `docs/SYNTAX.ebnf` for closure expr and any new forms; update
      its stale "recursive enum is rejected" comment to D3's rule.
- [x] Update `SPEC.md §13` status line from "planned, not started" as
      tickets land; keep versioning rules unchanged. (The inline enum /
      parameterized-type `RecursiveEnum` mentions at SPEC §type lines
      ~929/~968 were updated by C-T06; D-T01 sweeps any remaining stale
      `RecursiveEnum` mentions outside historical release notes.)

**Acceptance**: docs consistent with implemented behavior; no stale "TBD" left
for landed features.

> **As built (D-T01)**: four files changed — `docs/DESIGN.md`, `docs/SYNTAX.ebnf`,
> `SPEC.md`, and this ticket file. `docs/DESIGN.md` — new §5 *Closures (0.1.3, D1/D2)*,
> §9.8 *Recursive generic types (0.1.3, D3)*, §10.9 *Closure captures (0.1.3, D2)*
> (ownership-model summary table; §5 is authoritative); §9.4 / §9.8
> `RecursiveEnum`/`RecursiveStruct` bullets replaced by the D3 rule; §17 Feature
> Matrix gains the `0.1.3` column (closure and recursive-type rows ✅; Board B rows
> stay ❌). `docs/SYNTAX.ebnf` — title v0.1.3; `New in 0.1.2` and `New in 0.1.3`
> header blocks; `shape_decl` / `shape_type_params` / `shape_method` / `shape_param`
> / `conform_decl` / `conform_method` productions and bounded `type_params`;
> `closure_expr` / `closure_param` productions and the `primary` alternative;
> `struct_decl` / `enum_decl` comments carry D3 (the stale "recursive enum is
> rejected (D2)" text is gone). `SPEC.md` — §13 0.1.3 status paragraph updated.
> **Scope notes**: `lang_docs/0.1.3` rule rows are D-T02's (`scripts/check-versions.sh`
> requires the max `lang_docs/` dir to equal the released version, currently 0.1.2);
> backfilling the pre-existing `0.1.2` column / status / roadmap rows in DESIGN
> §17–§18 is left for a separate docs ticket. **Intentionally left**: historical
> `RecursiveEnum` prose in SPEC.md §13 0.0.6/0.0.7/0.1.1 and DESIGN.md 0.0.5 notes.
> **Review (code-review, two axes, all findings fixed)**: Standards — L15
> verification claim lacked named probe input/output and overstated fragment
> snippets as directly runnable; stale "(name TBD)" for `RefCapturedByClosure`;
> capture rules duplicated across DESIGN §5 / §10.9 / SPEC §14; repeated
> zero-opcode / v10 prose and duplicated 0.1.3 status recaps omitting D-T01;
> L13 as-built note omitted this ticket file. Spec — `lang_docs/0.1.3` partial
> requirement moved to D-T02; out-of-scope DESIGN 0.1.2 matrix/status/roadmap
> additions and SPEC §14 *Closures* quick reference + §15 status paragraph removed;
> SYNTAX.ebnf v0.1.3 gap against `CHANGELOG.md`'s "EBNF updated" resolved by adding
> the 0.1.2 productions; DESIGN's misattributed "D1–D4" for shape+standalone
> removed with the 0.1.2 status/roadmap rows. Earlier as-built example fixes:
> `|a, b| { a + b }` bound to a bare local is `ClosureParamTypeUnknown` without an
> expected `Func` type (DESIGN §5 annotates the parameters), and `+` is numeric-only
> (DESIGN §5 uses `std.str.concat(p, s)`).
> **Verification (L15 — input and output named)**:
> - Probe built from the DESIGN §5 snippet wrapped as `import std.io; import std.str;
>   import std.arr; func main(): int { inc = |x: int| x + 1; n = 5; add = |x: int| x +
>   n; pair = |a: int, b: int| { a + b }; k = || 42; h: (int) -> int = |x| x * 2;
>   std.io.println(inc(41) as string); std.io.println(add(6) as string);
>   std.io.println(pair(4, 7) as string); std.io.println(k() as string);
>   std.io.println(h(11) as string); s = "hi"; shout = |p: string| std.str.concat(p, s);
>   std.io.println(shout("!")); nums = [1, 2, 3]; doubled = std.arr.map(nums, |x: int|
>   x * 2); std.io.println(doubled[0] as string); std.io.println(doubled[1] as string);
>   std.io.println(doubled[2] as string); 0 }` — `./target/debug/fleen-vm <probe>.fln`
>   exits 0 and prints `42`, `11`, `11`, `42`, `22`, `!hi`, `2`, `4`, `6` (one per line).
> - `./target/debug/fleen-vm tests/e2e/valid/shape_show.fln` → `42` (exit 0) and
>   `./target/debug/fleen-vm tests/e2e/valid/shape_eq.fln` → `true`, `false`
>   (exit 0), covering the added `shape_decl` / `conform_decl` / `shape_method` /
>   `shape_type_params` / bounded `type_params` productions and `x.show()`.
> - `bash scripts/check-versions.sh` → `OK: version 0.1.2 agrees across Cargo.toml,
>   std/VERSION, CHANGELOG.md, release/, lang_docs/` (exit 0).
> - `CARGO_HOME=/home/hunter/projects/fleen/.cargo-home cargo test --offline
>   --workspace --no-fail-fast` → exit 0, `0 failed` in every test target
>   (including `test result: ok. 1183 passed; 0 failed` in `fleen-compiler`).
> - Stale-reference grep (`RecursiveEnum|RecursiveStruct|recursive enum|recursive
>   struct|recursive type` over DESIGN.md / SYNTAX.ebnf / SPEC.md) → only historical
>   release notes and explicit D3 replacement notes remain (`SPEC.md:939`
>   `unindirected recursive types are rejected (RecursiveType...)`, `DESIGN.md:1306`
>   `RecursiveEnum ... are replaced by one rule and one diagnostic`).
> - Authoritative sources used for the doc claims: `fleen-compiler/src/parser/expr.rs`
>   (`parse_closure`), `fleen-compiler/src/parser/mod.rs` (`parse_shape_decl`,
>   `parse_conform_decl`, `parse_type_params`), `std/arr.fln` (C-T07 header),
>   `tests/e2e/{valid,invalid}/closure_*.fln` (8 valid / 7 invalid) and
>   `tests/e2e/{valid,invalid}/recursive_*.fln`.

### D-T02 — CHANGELOG + lang_docs 0.1.3
- [ ] Add `CHANGELOG.md` `[0.1.3]` section (codename TBD at release gate).
- [ ] Create `lang_docs/0.1.3/{en,zh}/` covering closures, deep `==`,
      map-key expansion, for-map/string, file I/O.
- [ ] Add `examples/0.1.3/` tour.

**Acceptance**: lang_docs build inputs present; examples run.

---

## Board R — Release / CI

### R-T01 — Version bump + release artifacts
- [ ] Bump `Cargo.toml` / `std/VERSION` to `0.1.3` (when board green).
- [ ] Update `website/` roadmap/scripts for 0.1.3 node.
- [ ] Cut `release/0.1.3/` metadata + archives per release checklist.

**Acceptance**: `scripts/check-versions.sh` passes; website build green.

### R-T02 — Full gate
- [ ] `cargo fmt -- --check`
- [ ] `cargo clippy --workspace --all-targets -- -D warnings`
- [ ] `cargo test --workspace`
- [ ] `cargo doc --no-deps`
- [ ] e2e + examples + std tests green

**Acceptance**: all CI gates green; release taggable.
