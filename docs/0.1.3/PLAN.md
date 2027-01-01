# 0.1.3 — The Closures & Standard-Library Completion Release

> **Codename**: TBD (settled at the release gate).
>
> **Goal**: two independent capabilities in one board — **(A) closures with
> free-variable capture** (function values that close over their environment,
> including recursive generic types and std higher-order helpers consuming
> them) and **(B) standard-library completion** (`deep ==` on aggregates and
> the expanded map-key set it unlocks, plus file I/O in `std.io`). No
> bytecode version bump unless the closure machinery forces one (decided in
> D1); deep `==` and file I/O are std/compiler-semantic work with zero opcode
> changes.
>
> **Theme**: close the abstraction-machinery era's last large gap (closures)
> and finish the std surface that 0.1.0–0.1.2 left partial (`==` on
> aggregates, map keys, file I/O). 0.1.2 already closed bounded polymorphism
> (`shape`/`conform`); this board does not add a trait layer on top of it —
> shape is the interface, and closures are the missing function-value story.

---

## 0. Relationship to adjacent versions

| Version | Scope |
|---------|-------|
| 0.1.0 | complete — tuples, map mutable write + `entries`, string escapes + intrinsics, channel `close` + `select`; bytecode v10 (content-driven) |
| 0.1.1 | complete — generics, monomorphization, explicit `[...]` type args; bytecode v10 |
| 0.1.2 | complete — shape system + standalone executables; bytecode v10 |
| **0.1.3** | **closures + deep `==` + file I/O** — free-variable capture, recursive generic types, std higher-order helpers over closures, aggregate equality, expanded map keys, `std.io` file read/write |
| later 0.1.x boards | async fan-out (`async {}`/`select!`/`join!`), iterator protocol / `for` over user types, method-call sugar polish, FFI (post-0.1.x) |

### 0.1 Scope of this cut

Two cards, each independent:

- **Card A — Closures** (`func` values that capture free variables; recursive generic types; std higher-order helpers `std.arr.map`/`filter`/`foldl`/`foldr` taking a closure; bytecode decision in D1).
- **Card B — Standard-library completion** (deep `==` on tuple/struct/array/enum/`Result`/`map`; non-whitelist map keys unlocked by deep `==`; `for x in m` and `for x in string` via the iterator protocol already sketched in 0.1.1; `std.io.read_file`/`write_file`/`append_file`).

Each card is closed with unit and e2e tests.

### 0.2 Version-semantics note

0.1.x is not a semver stability promise; 1.0.0 is (PLAN 0.1.0 §0.2). Syntax
settled here is intended to survive into 1.0.0; see each decision's **Locks**
line.

### 0.3 Breaking set

**None expected.** Closures are a new expression form (`|x| x + 1` or
`func (x) { ... }` capturing, depending on D2); no existing valid program
changes meaning. Deep `==` makes `==` defined on aggregates where it was
previously a type error — a strict superset, not a break. File I/O adds
intrinsics. The regression-first rule (SPEC §7) pins the scalar `==`,
indexing, and partial-application paths.

### 0.4 Settled by the maintainer (2026-12-30)

The following were approved in conversation before this PLAN was written:

- Closures and standard-library completion are merged into **one** 0.1.3 board
  (rather than splitting into 0.1.3 closures + 0.1.4 std completion).
- Shape (`shape`/`conform`) is the interface mechanism; **no separate trait
  layer** is introduced. Closures do not require traits.
- Recursive generic types are a sub-task of the closures card, not a
  separate board.
- File I/O lives in `std.io` (existing module), not a new `std.fs`.

---

## 1. Decisions

### D1 — Bytecode strategy for closures

Closures need a runtime representation (function pointer + captured
environment). Two options:

- (a) **New opcode family** `ClosureNew`/`ClosureCall`/`UpvalueLoad`/`UpvalueStore`
  + a closure object in the VM value enum; bump bytecode to v11 (content-driven:
  a module is v11 iff it encodes a closure).
- (b) **Desugar to structs + monomorphization**: a closure becomes an anonymous
  struct holding captures plus a top-level function taking `self` as first
  parameter; reuse existing `Call`/field access. Zero new opcodes, zero VM
  value changes, but recursive closures and higher-order generic helpers need
  careful instance naming.

**Decision (locked by C-T01)**: prefer (b) first — desugar closures to
anonymous structs + monomorphized top-level functions. Fall back to (a) (new
opcode family) only if (b) cannot express recursive closures or mutual
recursion through closures. For C-T01 (syntax spike) only the AST shape is
added; lowering is not required yet. Bytecode stays v10 until a later card
forces (a).

**Locks**: if (a) is taken, bytecode becomes v11 (content-driven); if (b),
bytecode stays v10.

### D1 — As built (C-T01)

C-T01 locked D1 to option (b) first (desugar-to-struct) and landed only the
syntax spike:

- `Expr::Closure(ExprClosure)` added to the AST (params, optional type
  annotations, body, span).
- `parse_closure` accepts `|params| expr` and `|params| { ... }` (no
  semantic lowering yet; resolver reports `ClosureNotYetSupported`).
- Bytecode stays v10; no new opcodes, no `fleen-verify` / `fleen-vm` change.
- Option (a) remains the fallback only if (b) cannot express recursive or
  mutually recursive closures.

### D1 — As built (C-T04): capture carrier and closure ABI addendum

C-T04 landed D1's desugar path (option (b)) with one explicit refinement of
the original sketch's runtime carrier. Original D1 text above is unchanged;
this entry records the locked implementation per `TICKETS.md`'s rule that a
card refines a decision only by adding a decision entry here.

- **Synthesized top-level function**: each `TypedExprHir::Closure` lowers to a
  new top-level `MirFunc` named `__closure_<FuncId>` (`is_builtin: false`,
  appended to `Mir::funcs` during `lower` on the post-monomorphization
  `TypedHir`, so nested closures and each monomorphized instance of a generic
  function body synthesize their own function with a stable `FuncId`).
  Its parameter list is the variable captures (local and global) in
  capture-list order as **leading parameters** (`slots 0..k`), followed by
  the closure's parameters (`slots k..k+n`). Its return type is the closure
  `Func` type's return type.
- **Capture environment carrier**: instead of registering a `struct_defs`
  anonymous-struct type and passing a `Value::Struct` for field access, the
  capture record is carried by the existing `Value::Func` `captures` list
  (`Box<[Value]>`, already the runtime record of capture values), populated
  at the closure site by `LoadFunc` + the capture values + `PartialApply(k)`
  for `k > 0` leading capture parameters. Calls go through the existing
  `CallValue`: the VM already pushes `captures` ahead of the stack arguments
  and calls with `k + argc` arguments, which matches the synthesized
  function's `params = k + n` exactly. A pure `Value::Struct` closure value
  would *not* be callable by a non-inlined higher-order function whose
  parameter type is `Func` (its indirect call emits `CallValue`), so
  `Value::Func` is what makes "first-class (`Func`-like) and callable"
  (C-T04 checkbox 3) hold everywhere without closure-specific trampolines.
- **Which captures are stored in env (updated by C-T04 review fix)**: all
  *variable* captures — local variable captures (holding a slot in the
  enclosing `SlotAlloc`) and global variable captures. Local Copy captures
  load with `LoadLocal`; owned non-Copy local captures move with `MoveLocal`
  (matching ownership's `register_moved`). Global captures are **snapshotted
  at closure creation** (`LoadGlobal` for Copy types, `CloneGlobal` deep-copy
  for non-Copy types) and bound via `PartialApply` into leading slots — this
  matches typeck's `TypedCaptureHir::is_copy_capture` rule (`is_global` sets
  `copy = true`) and C-T03's "a captured global is a snapshot" contract.
  Preloading global capture `binding_id`s into the synthesized frame's
  `SlotAlloc` makes body identifiers resolve to the snapshot slot
  (`Location::Local`) rather than `LoadGlobal`/`CloneGlobal` live reads.
  Function/builtin-name captures are **not** stored in env: function names
  resolve via `LoadFunc` / direct `Call(fid)` and builtins (`print`, `Ok`,
  `Err`, `range`, …) resolve by name through typeck's builtin/ctor paths (and
  `BindingKind::Builtin` bindings are skipped during capture classification).
  A closure with no variable captures emits a bare `LoadFunc` and no
  `PartialApply`. Global-initializer closures lower through
  `lower_global_init` in the `__init__` frame using the same env snapshot
  sequence (a global-init closure with no variable captures likewise emits a
  bare `LoadFunc`).
- **Body slot isolation**: `allocate_closure_slots` preloads capture slots
  `0..k` and parameter slots `k..k+n` in a fresh `SlotAlloc` (via `slot_for`),
  then runs the ordinary body slot collector on the closure body only.
  Nested closure bodies reserve no slots in the enclosing frame
  (`collect_expr`'s `Closure` arm is `{}` in enclosing functions and nested
  closures).
- **Bytecode version lock**: no new opcode family, no v11, no new table or
  layout change, no `fleen-vm` or `fleen-verify` code change. `PartialApply`
  (`0xCE`) is the existing v8 opcode already accepted by `fleen-verify` and
  executed by `fleen-vm`. "Bytecode stays v10" locks the *ceiling* at v10:
  a module with capturing closures and no v9/v10 trigger emits version `8`
  (`MODULE_VERSION`/`MODULE_VERSION_V8`), one with v9/v10 triggers still
  lifts content-driven to `9`/`10`, and a closure-free module is
  byte-identical to before (verified by the full workspace suite, including
  `std_byte_identity` and the 0.1.2 e2e suite). C-T05 is closed as N/A; the
  D1 recursive-closure fallback condition is explicitly revised below.

- **D1 fallback revision (C-T04 review decision entry — narrows D1's
  planning-level fallback rule)**: D1's original decision text above
  ("Fall back to (a) … only if (b) cannot express recursive closures or
  mutual recursion through closures") and `TICKETS.md`'s posture reminder
  are **revised** by this entry rather than silently bypassed. By-value /
  move capture binds env values at closure creation time, while a local
  binding in Fleen is not in scope inside its own initializer (the same
  three-way binding rule as `x = x + 1`), so a local closure value cannot
  capture *itself* by value (`f = |n| ... f(n-1)`), nor mutually capture a
  sibling local closure that is declared later, without mutable reference
  cells or a new recursive closure ABI. Switching to fallback (a) (a new
  opcode family, VM value/upvalue representation, verifier rules, and
  content-driven v11) solely for self/mutually-recursive *local closure
  values* would discard C-T04's zero-opcode v10 carrier for cases Fleen can
  already express without new opcodes. **Decision**: recursive and mutually
  recursive call patterns use named `func` declarations / top-level
  functions (which support recursion natively in v8/v10 bytecode). Recursive
  local closures do **not** trigger D1 fallback (a) in 0.1.3; fallback (a)
  is retired for this release unless a future board reopens D1 with a new
  decision entry. Self-reference to the local name inside the assigned
  closure initializer fails cleanly at resolve with `UndeclaredVariable`
  (pinned by `closure_self_reference_in_own_initializer_is_undeclared_variable`
  in `fleen-compiler/tests/resolver_integration.rs`); C-T08's invalid
  fixture for recursive self-capture should pin `undeclared variable`.

### D2 — Closure syntax

A closure is written with a leading `|` parameter list and a body expression or
block:

```fleen
inc = |x| x + 1;
add = |a, b| a + b;
greet = |name| { std.io.println(name); };
```

- Parameters are untyped when inferable from context (the enclosing
  `func`/`let` annotation or the callee's expected function type); otherwise
  a type annotation `|x: int| ...` is required.
- A closure captures by **move** any free variable it references that is not
  `Copy`; `Copy` free variables are captured by copy. This matches 0.0.4's
  ownership boundary (no borrow crosses a closure boundary).

> Boundary note (C-T04 D2 addendum): `ref` captures and fork-handle captures
> (types containing `channel` / `Future` / `ptr`) are statically rejected
> (`RefCapturedByClosure` / `ForkHandleCapturedByClosure`) rather than moved;
> other owned non-Copy values move-capture as stated above.
- Captured variables are **frozen** for the closure's lifetime: the enclosing
  function may not mutate a captured mutable binding after the closure is
  created (mirrors Rust's borrow checker at the single point of capture).
- **Locks**: `|...|` becomes a new expression form. No new reserved word.

### D2 — Addendum (C-T04): capture boundaries, diagnostics, and frame rules

Boundary clarifications from C-T04 implementation and its reviews:

- **Fork-handle captures are rejected statically**: `ref` captures were
  already rejected by C-T02 (`RefCapturedByClosure`). C-T04 adds typeck
  (`ownership` sub-pass, after monomorphization so concrete capture types are
  known) rejection `ForkHandleCapturedByClosure` for any capture whose type
  `contains_future()`, `contains_channel()`, or `contains_ptr()` — bare or
  inside a value container. Reason: D2 types closures as `Func`, and
  `Type::Func::is_copy()` is `true`; a closure value's `Value::Func` capture
  list is deep-copied on every closure copy, so a channel/ptr/Future inside
  it would alias or fork on copy (`PartialApply` and `LoadLocal` enforce
  `reject_deep_fork*` backstops at runtime). Before this rejection, a moved
  `channel<int>` capture passed typeck and then failed at closure creation
  with a misleading "channel cannot be copied" runtime error. Other owned
  non-Copy values (`string`, `[T]`, structs, enums, maps, `box`) move-capture
  per D2 unchanged. This mirrors partial application D9's ban on `ref`/`ptr`
  partial parameters.
- **Unknown capture diagnostic**: `resolve_expr` resolves and checks the
  closure body *before* the capture-classification loop, so an undeclared
  value identifier (`|x: int| x + nope`) already fails there with
  `ResolveErrorKind::UndeclaredVariable` and never reaches capture
  classification. The remaining `scopes.get(name) == None` names are
  non-value path roots that `resolve_expr` resolved through module/variant
  tables (e.g. `std` in `std.str.concat(s, x)`, an enum type segment in
  `Color.Red`); they are skipped from `captures` rather than reported as
  captures. C-T02's tentative `UnknownCapture` variant had no reachable
  construction site once this module-path false positive was fixed and was
  removed (`UnknownCapture` in C-T02's "name TBD" diagnostic line is
  superseded by `UndeclaredVariable`; C-T08's "unknown capture" invalid
  fixture should pin `undeclared variable` stderr).
- **Free-variable collection soundness (C-T04 review fixes)**: free-variable
  collection mirrors lexical scopes exactly so `captures` matches what
  `resolve_expr` binds in the body:
  - `bound` inserts inside a block are removed on block exit (tracking only
    names absent on entry), so inner-block / `if`-branch shadowing never
    hides an outer variable referenced after the block. Pattern bindings in
    `choose` arms are added to the arm's `bound` *before* walking the guard
    (guards can reference pattern bindings, as `resolve_choose_expr` binds).
  - `Expr::Select` walks each arm's channel expression and body plus the
    `otherwise` block (previously `{}`), so `select` bodies cannot hide
    captures from the `ForkHandleCapturedByClosure` check or slot table.
  - `BindingKind::Builtin` bindings (`print`, `range`, `range_from`, and the
    prelude `Ok`/`Err` builtins seeded in the resolver's global scope) are
    skipped from `captures` like function/module names: typeck resolves
    builtins and prelude constructors by name and has no value binding for
    the resolver's builtin IDs (previously `|v: int| Ok(v)` produced a
    phantom `Ok` capture and failed typeck with `undefined variable Ok`).
  - Closure parameter type annotations run `resolve_type` in the resolver
    (like `func` parameters) so `|o: Result<int, string>|` maps onto internal
    `Type::Result` before typeck's `convert_type`.
- **C-T08 e2e fixture fixes (index candidates and generic function names)**:
  - `Resolver::generic_args_as_index` shares the `[Ident]` index-candidate
    predicate between `resolve_expr` and `collect_free_vars_expr`; previously
    a free variable used only as an array subscript (`xs[i]`) was dropped
    from `captures` and failed lowering with `undeclared binding: i`
    (pinned by `tests/e2e/valid/closure_capture_move.fln`).
  - `typeck_closure` omits function-name captures of generic functions (no
    `binding_types` entry, name in `func_schemes`) called inside a closure
    body. They resolve by name at each call site and never enter the closure
    env, so keeping their scheme-typed captures would trip D5's
    `assert_no_placeholders` during monomorphization (pinned by
    `tests/e2e/valid/closure_recursive_generic_list.fln`). Local/global
    captures whose *type* mentions a declaration type parameter are still
    kept and substituted by monomorphization (pinned by
    `tests/e2e/valid/closure_generic_local_capture.fln`).
- **Closure function-frame context (C-T04 review fixes)**: `typeck_closure`
  types its body as its own function frame — `with_loop_depth(0, …)` (loops
  do not cross closure boundaries) plus push/pop around body typeck (popped
  before any early return, matching `typeck_func_decl`) of:
  - `fn_ret_stack`: closure's expected `Func` return type (`Some(ret)` when
    an expected `Func` context supplies one, `None` otherwise). Since
    `lower_question` emits `Terminator::Return` in the *synthesized* function,
    `?` checks that return type against D6's declared-`Result` rule: `?` is
    legal when the closure has an expected `Result` return context (e.g.
    annotated `f: (T) -> Result<U, E>` binding or typed `Func` parameter/
    return position) and propagates `Err` out of the closure, never out of
    the outer function. In a closure without an expected `Result` return
    context `?` is rejected with `QuestionOutsideResultFn` (matching an
    unannotated `func` declaration under D6). Previously `?` borrowed the
    outer function's return type and could emit `Return(Err)` inside an
    `int`-returning closure.
  - `fn_unsafe_stack` / `fn_trusted_stack`: pushed `false` — closures do not
    inherit an enclosing `unsafe`/`trusted` declaration's capability flags
    (same lexical rule as nested `func` declarations; SPEC §14).
  (`fn_async_stack` intentionally stays outer-inheriting per D4's
  `ref`/pointer-in-async rule, and `typeck_await` is legal in sync frames.)

### D3 — Recursive generic types

`enum List<T> { Cons(T, List<T>), Nil }` and `struct Tree<T> { left: Tree<T>, right: Tree<T>, value: T }`
become legal. The `RecursiveEnum`/recursive-struct ban is lifted **only** when
the recursion goes through a type parameter or a box/pointer (i.e. the
recursive occurrence is behind an indirection that makes the size finite).

- `enum Bad { A(Bad) }` (direct recursion with no indirection) stays rejected
  (`RecursiveType`).
- Monomorphization terminates via the existing instance cap (D8 of 0.1.1);
  recursive types add a type-level fixpoint that stops when the concrete
  argument is fully applied.

### D3 — As built (C-T06): indirection rule, finite `Type` carrier, and `RecursiveType`

C-T06 landed D3 with the clarifications below (original D3 text above
unchanged; per `TICKETS.md` rule refinements are recorded as an addendum):

- **What counts as permitted indirection**:
  - `box<T>` stops the inline cycle walk (a genuine heap indirection).
    `ptr<T>` is also skipped as a cycle edge, but the 0.0.5 storage seal is
    unchanged: `ptr` struct fields and enum payloads still fail with
    `PtrNotStorable` (pinned by
    `c_t06_ptr_and_array_unindirected_cycles_stay_rejected`).
  - Type references emit **labelled edges** (`CycleEdgeKind`, refined in
    review round 2 below): a type application `N<...>` whose arguments are
    **all bare type parameters of the enclosing declaration** (`List<T>`,
    `Pair<T, U>`) emits a `ParamIndirection` edge; bare monomorphic `N` or an
    application with concrete/composite arguments (`B<int>`, `Foo<List<T>>`)
    emits an `Inline` edge. A cycle is rejected (`RecursiveType`) iff it
    contains **at least one `Inline` edge** (`find_unindirected_cycles` runs
    BFS reachability from `v` to `u` over all edges for each `Inline` edge
    `u → v`). Pure `ParamIndirection` cycles (`List<T>` self-reference, or
    mutual `MA<T> { b: MB<T> }` / `MB<T> { a: MA<T> }`) are permitted;
    `A { b: B<int> }` / `B<T> { a: A, tag: T }` and growing self-applications
    like `Foo<List<T>>` fail with `RecursiveType`. Type-parameter
    identifiers themselves (`T`) never match an unrelated struct/enum of
    the same name. (Cycles expressible only after substituting a type
    argument into a generic wrapper's `Param` field, such as
    `struct W<T> { v: T } struct S<T> { w: W<S<T>> }`, emit one `Inline` edge
    `S → W` with no return path and are finite `Type` trees via back-edge
    placeholders, conservatively non-Copy; Fleen runtime `Value` storage is
    heap-vectored as noted below. Nested type arguments do not emit separate
    edges.)
  - Containers (`[...]`, `Result`, tuple, `map`, `ref`, `Func`) do not create
    their own edges — the walk recurses through them and emits the inner
    reference's edge kind. So a bare monomorphic `[E]` (`enum E { A, B([E]) }`)
    still emits an `Inline` edge and is rejected, while `[E<T>]` (and
    `[Forest<T>]` as in `tests/e2e/valid/recursive_struct.fln`) emits the same
    `ParamIndirection` edge as `E<T>` itself; `[E<int>]` with a concrete arg
    emits `Inline` and is rejected. Bare struct cycles (`Node { next: Node }`,
    `A ↔ B`) remain rejected.
- **Diagnostic**: disallowed unindirected cycles now report
  `TypeckErrorKind::RecursiveType { path }` (e.g. `Bad → Bad`,
  `A → B → A`), superseding and removing `RecursiveStruct` and
  `RecursiveEnum`. Message: `recursive type is not allowed: <path>` with a
  `box` indirection help line (replacing the stale 0.0.6 "syntax once it
  exists" help text).
- **Why inline `List<T>` needs no VM or bytecode change**: Fleen values are
  `Value::Enum { payload: Box<[Value]> }` / `Value::Struct(Box<[Value]>)`
  (fixed-size `Value` handles with heap payload buffers) and
  `struct_defs`/`enum_defs` store coarse `FieldTypeTag` tags and slot
  counts. Parameterized types are not monomorphized into new declaration
  entries — only generic *functions* are monomorphized — so inline
  `Cons(T, List<T>)` never creates an infinite C-style byte layout.
  Recursive declarations and their `Type::App`/`Type::StructApp` instances
  are conservatively **owned (non-Copy)** (`is_copy == false`,
  `is_owned == true`); non-recursive `Option<int>` Copy behavior is
  unchanged. `fleen-vm`, `fleen-verify`, `encoder.rs` and `bytecode.rs`
  are untouched and the bytecode ceiling stays v10.
- **Finite `Type` trees (`back_edge` + identity `PartialEq`)**: building a
  skeleton like `Cons(T, List<T>)` cannot embed `List`'s full skeleton
  inside its own nested `Type::App` infinitely. `EnumInfo`/`StructInfo`
  therefore carry `back_edge: bool`: a genuine cycle back-edge built while
  its target declaration is still mid-conversion has `back_edge: true` and
  empty `payloads`/`field_skeleton`, and `app_is_copy` /
  `struct_app_is_copy` return `false` immediately on `back_edge` (which
  both terminates `is_copy` and marks recursive instances owned).
  `EnumInfo` and `StructInfo` now implement `PartialEq` by declaration `id`
  (with `Type::App`/`StructApp` comparing `args` as before), so a type's
  equality never depends on whether its embedded snapshot is canonical or
  a back-edge placeholder.
- **Skeleton consumers read the declaration table**: typeck pattern typing
  already read `self.enums.entries[id].variants`; exhaustiveness
  (`patterns_are_total`, `enum_group_covers`, `pattern_covers_variant`,
  `variant_arms_jointly_total`, `pattern_rows_cover`) and lowering's
  `enum_payload_ty` now also look skeletons up by `EnumId` in the
  declaration table (`self.enums.entries` and `LowerCtx.enum_payloads`
  from `TypedEnumDef.payloads`) instead of `info.payloads`. Missing
  `EnumId`/variant-index invariant breaches hit commented `unreachable!`
  (never a vacuous `0` variant count). `pattern_rows_cover` returns `false`
  immediately for an empty surviving row set and short-circuits an
  all-wildcard column without constructor splitting, so matrix recursion
  consumes source pattern depth rather than unbounded recursive payload
  types (pinned by
  `c_t06_non_exhaustive_recursive_tree_choose_reports_not_exhaustive`).
- **Re-entrant field/payload conversion**: `convert_enum_payloads` now
  saves and restores `param_scope` around nested conversions (instead of
  asserting it is empty), and struct phase 3 was extracted into
  `convert_struct_fields` with the same save/restore plus on-demand
  conversion of referenced structs. Only genuine cycle back-edges keep
  `back_edge: true`; non-recursive forward references get the full
  converted `info` snapshot.
- **Enabling boundary fixes (intrinsic to the finite-`Type` design; both
  reproduced on pre-C-T06 binary before editing)**: these are not standalone
  cleanups — recursive skeletons require `EnumInfo`/`StructInfo` equality to
  ignore embedded snapshot depth and require re-entrant payload conversion
  to preserve `param_scope`. They only turn previously failing/crashing
  inputs into compiling ones; already-compiling non-recursive output is
  unchanged (the full workspace suite incl. `std_byte_identity` is green).
  1. Forward `box<C>` enum field embedded an empty `payloads` snapshot,
     causing `expected box<C>, found box<C>` on `A.B(box C.X(5))` and a
     false `choose is not exhaustive for type C: missing X` on
     `choose clone deref b` (`c_t06_box_forward_enum_reference_has_canonical_payloads`
     pins the fix).
  2. `enum A<T> { V(Later<T>) } enum Later<T> { L(T) }` panicked on
     `debug_assert!(param_scope.is_empty())` (exit 101); fixed by the
     save/restore scope discipline.
- **Review round 1 fixes (two-axis review probes, all reproduced pre-fix)**:
  - `pattern_rows_cover` on `Tree<T>` with non-exhaustive `choose move t
    { when Leaf(x) { x } }` stack-overflowed (SIGABRT, exit 134): an
    unmatched variant produced empty `spec` rows which kept splitting
    `Tree` payloads. Fixed by the empty-rows `false` base case; also added
    commented `unreachable!` for missing `EnumId`/variant lookups instead of
    `unwrap_or(0)`/`unwrap_or(&[])`.
  - `collect_inline_cycle_refs` dropped the edge for *any* non-empty `args`,
    letting concrete-arg cycles `struct A { b: B<int> } struct B<T> { a: A,
    tag: T }` (and the enum analogue) compile. Tightened to bare type-param
    args only (`c_t06_concrete_type_arg_cycles_are_not_type_param_indirection`).
  - Extended `c_t06_ptr_and_array_unindirected_cycles_stay_rejected` to also
    assert `ptr` enum payload `PtrNotStorable` (matching the PLAN bullet
    above).
- **Review round 2 fixes (second two-axis review, all reproduced pre-fix and
  re-run post-fix with project `CARGO_HOME` offline)**:
  - *Deliberate deviations from original D3 text reaffirmed*:
    (1) Original D3's `box/pointer` wording: `ptr` positions stay a cycle
    barrier only and remain sealed by `PtrNotStorable` per the 0.0.5 storage
    rule (pinned by `c_t06_ptr_and_array_unindirected_cycles_stay_rejected`);
    permitting `ptr` fields would weaken SPEC pointer safety, so D3 lifts
    recursion behind `box` and bare type-param applications only.
    (2) Original D3's "type-level fixpoint ... stops when the concrete
    argument is fully applied": implemented via finite `Type` trees
    (`back_edge` + `PartialEq` by declaration `id`) with conservative
    `RecursiveType` rejection of growing self-applications (`Foo<List<T>>`),
    rather than materializing infinitely nested type arguments; monomorphization
    keeps 0.1.1 D8 caps unchanged (`mono.rs` untouched).
  - *Back-edge storage-seal bypass* (`infer.rs`): pre-fix,
    `enum E<T> { V(T), R(box<E<ptr<int>>>), N }`, its struct analogue
    `struct S<T> { v: T, next: box<S<ptr<int>>> }`, `box<E<channel<int>>>`
    and `box<S<Future<int>>>` all compiled with **exit 0** — the back-edge
    `EnumInfo.payloads` / `StructInfo.field_skeleton` were empty placeholders,
    and outer `box<...>` stops `contains_*`. Now `build_enum_app` /
    `build_struct_app` queue back-edge use sites in
    `pending_enum_app_storable` / `pending_struct_app_storable` and
    `check_deferred_app_storable` (run after struct and enum phase 3 in
    `typeck`) substitutes `conv_args` into the final converted skeletons.
    Post-fix all four probes exit **1** with `PtrNotStorable` ("pointers
    cannot be stored..."), `ChannelNotStorable` ("channels cannot be stored...")
    and `FutureNotStorable` ("a Future cannot be stored...") respectively
    (pinned by `c_t06_back_edge_applications_rerun_storage_seals`,
    `recursive_back_edge_ptr_payload.fln`,
    `recursive_back_edge_channel_field.fln`). Non-back-edge non-recursive
    `E<ptr<int>>` already exited 1 before and after.
  - *Mixed bare-param / concrete cycle escape* (`collect_inline_cycle_refs`
    dropped `B<T>` edges): pre-fix `struct A<T> { b: B<T> }` with
    `struct B<T> { a: A<int>, tag: T }` and `func f(x: B<int>): B<int> { x.a.b }`
    compiled with **exit 0** (and `enum A<T>{V(B<T>)} enum B<T>{W(A<int>),U(T)}`
    ran and printed `99`), leaving `B<int>` inline-containing `B<int>` with no
    `box`. Post-fix both report **exit 1** `RecursiveType` ("recursive type is
    not allowed: B → A → B"); pinned by
    `c_t06_mixed_param_and_concrete_cycles_are_rejected`,
    `struct_recursive_mixed_param_args.fln`, and e2e
    `tests/e2e/invalid/recursive_type_mixed_args.{fln,exit,stderr}` (exit 1,
    stderr needle `recursive type is not allowed: B → A → B`).
  - *Container rule consistency*: pre-fix `enum E<T> { V(T), R([E<T>]), N }`
    compiled (exit 0) while `struct F<T> { children: [F<int>] }` was rejected
    and the old prose said "`[T]` never breaks inline cycles". Now the rule is
    one consistent sentence — containers recurse and inherit the inner
    reference's edge kind (`[E]` bare `Inline` rejected, `[E<T>]`
    `ParamIndirection` allowed like `Forest<T>`'s `[Forest<T>]` in
    `recursive_struct.fln`, `[E<int>]` concrete `Inline` rejected, and growing
    `Foo<List<T>>` rejected with `RecursiveType: Foo → Foo` exit 1) — pinned by
    `c_t06_container_wrapped_param_apps_and_growth_rule`,
    `struct_recursive_container_param_app.fln` (valid) and
    `array_concrete_param_cycle.fln` (invalid).
  - *Standards cleanups*: `convert_struct_fields` reuses
    `check_payload_storable` instead of inlining the three `contains_*` arms;
    `exhaustiveness_enum_entry` / `enum_variant_skeleton` centralize the
    repeated `enum_entries.get(...).and_then(...)` lookups; updated stale doc
    comments on `convert_enum_payloads` and `EnumTable::converting`.
  - *Non-recursive `PartialEq` / forward-reference scope note (Spec axis
    (b)1)*: comparing `EnumInfo`/`StructInfo` by declaration `id` (with
    `Type::App`/`StructApp` comparing `args`) and save/restore `param_scope`
    are intrinsic to finite skeleton trees, not accidental scope creep — they
    only turn pre-C-T06 crashes/mismatches (`box<C>` false type mismatch,
    `Later<T>` debug panic) into compiling code. Non-recursive bytecode and
    behavior remain pinned by `fleen-vm/tests/std_byte_identity.rs` and the
    full workspace test suite (all green).

### D4 — Deep `==`

`==` (and `!=`) become defined on:

- tuples `(T₁, …, Tₙ)` — element-wise, same arity.
- structs — field-wise, in declaration order.
- arrays `[T]` — element-wise, same length.
- enums — variant tag + payload-wise (a `Some(1)` equals `Some(1)`).
- `Result[T, E]` and `map[K, V]` — via their underlying representation.

`==` remains a type error for `float` (NaN), `Future`, `channel`, `ptr`,
function values, and `Range` (unchanged). Map equality requires both key and
value types to support `==`.

### D5 — Expanded map keys

With deep `==` available, the map-key whitelist (0.0.11 D5) extends from
`{int, bool, string}` to **any type that supports `==`** (i.e. the same set
as D4 minus `float`/`unit`/`Range`/`Future`/`channel`/`ptr`/functions). This
includes tuples, structs, enums, arrays, and `Result`.

- `Hash` is derived structurally from the same `==`-supporting set; a type
  that supports `==` but not `Hash` is still rejected (`MapKeyNotHashable`).
  In practice the two sets coincide for the types in scope.

### D6 — File I/O in `std.io`

`std.io` gains three intrinsics (VM-backed, like `read_line`):

```fleen
std.io.read_file(path: string): Result[string, string];   // Ok(contents) / Err(msg)
std.io.write_file(path: string, contents: string): Result[unit, string];
std.io.append_file(path: string, contents: string): Result[unit, string];
```

- All three return `Result` (no panics on missing file / permission error).
- Paths are UTF-8 strings; no path type in this board.
- `std.io` module file (`std/io.fln`) documents them; the VM implements them.

### D7 — Higher-order std helpers take closures

`std.arr` gains (or updates) helpers that accept a closure:

```fleen
std.arr.map(arr, |x| x + 1);          // [int] -> [int]
std.arr.filter(arr, |x| x > 0);       // [int] -> [int]
std.arr.foldl(arr, 0, |acc, x| acc + x);
```

- Existing `foldl`/`foldr` keep their current signature; the closure-taking
  variants are **new** overloads only if the arity differs, otherwise replace
  (decided in Card A).
- A closure passed where a function type is expected must match arity and
  (after inference) parameter/return types exactly.

### D7 — As built (C-T07)

- Added four schematic builtins `std.arr.map`, `std.arr.filter`,
  `std.arr.foldl`, `std.arr.foldr` with the same signatures as
  `std.collection.iter.*` and `InlineIter` lowering (no new opcode;
  bytecode stays v10 per D1). `std.collection.iter.foldl`/`foldr`
  behavior is **unchanged** — no migration, no breaking change.
- The function argument is an ordinary `Type::Func` slot. Named `func`s,
  partial applications, and (C-T03/C-T04) closure values all
  pass through it; D7's exact arity/parameter/return match is enforced by
  the existing schematic `collect_bindings` + `unify_arg_ref_aware` path.
  Each helper's schema is built once by a shared closure in
  `typeck::builtins::builtins()` and instantiated under both
  `std.arr.*` and `std.collection.iter.*`, so the two name families cannot
  drift; the table order is unchanged (constant-pool order is byte-pinned).
- A function-typed argument caught by a schematic type-variable conflict
  reports `ArgTypeMismatch` naming the substituted parameter type
  (`std.arr.map([1, 2], shout)` → expected `(int) -> string`, found
  `(string) -> string`); every other argument keeps the element-type
  `ArrayTypeMismatch` (`std.arr.push(["a"], 1)`).
- The builtin table is registered globally in `LowerCtx::new` for every
  module (pre-existing design; 0.0.9 T05 and 0.0.11 T05 precedent), so the
  four added builtins grow the pinned byte streams: the flag-off v7 pin
  2203 → 2350 bytes, the std probe 51 → 55 builtins (+147 bytes), and
  `tests/fixtures/v3/aggregate.flnc` 3648 → 3795. No new opcode is encoded
  and every module version stays at its baseline.
- `std/arr.fln` documents the four signatures, fold directions, and the
  ownership/copy contract. All four calls expand inline in `lower`, so no
  VM change is required; bytecode stays v10 (D1).
- **Dependency**: C-T07 delivers the std surface and `Type::Func` wiring
  consumed by closure *literals* (`|x| x + 1`) landed in C-T03/C-T04.

---

## 2. Work items (Card A — Closures)

- Closure parser (`|...|` expression form, optional type annotations)
- Resolver: closure scope, free-variable collection, capture classification
- Typeck: closure typing, capture-by-move/copy, frozen-capture check
- Lower: closure → (desugar struct + top-level fn) OR new upvalue IR (per D1)
- Codegen + VM: closure value representation + call (per D1)
- Recursive generic types (D3) + monomorphization fixpoint
- std.arr higher-order helpers (D7) + e2e fixtures
- Unit + e2e tests for closures (valid/invalid)

## 3. Work items (Card B — Standard-library completion)

- Deep `==` (D4): typeck + codegen for aggregate equality
- Expanded map keys (D5): key-type check update
- `for x in m` and `for x in string` (iterator protocol)
- File I/O intrinsics (D6): VM impl + std.io docs + compiler builtin table
- e2e fixtures for deep `==`, map-key expansion, file I/O

## 4. Tickets

Ticket IDs TBD; follow the `C-T01…` / `S-T01…` convention of prior boards.
Each ticket closes with unit + e2e tests and a CHANGELOG entry at the board's
end. Version bump to 0.1.3 lands in the final sync ticket (T0x) along with
`Cargo.toml` / `std/VERSION` / `lang_docs/0.1.3/` / website sync.
