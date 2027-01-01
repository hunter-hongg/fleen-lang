# 0.1.3 — The Closures & Standard-Library Completion Release (Tickets)

> Companion to `docs/0.1.3/PLAN.md`. One card = one unit of work, closed with
> tests. Decisions D1–D7 are **drafted at planning level** (PLAN §1); a card
> may reopen one only by adding a new decision entry to `PLAN.md`, not by
> editing it silently.
>
> **Status**: C-T03 landed; C-T01–C-T02 landed in code (C-T02's resolver
> unit-test boxes remain open); C-T04–C-T13 not started.
>
> **Posture reminder**: shape (`shape`/`conform`) remains the interface
> mechanism — no separate trait layer. Card B (deep `==`, map-key expansion,
> file I/O) is zero-opcode work. Card A (closures) prefers desugaring to
> struct + top-level function (D1, bytecode stays v10); a new closure opcode
> family is allowed only if desugaring cannot express recursive/mutual
> closure cases, and must be content-driven (v11 only when a closure is
> encoded). Every card touching a shared path keeps non-closure / non-`==`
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
- [ ] Add `Expr::Closure` (params, optional type anns, body, span) to AST/HIR.
- [ ] Resolver: collect free variables referenced by the closure body;
      classify each capture as `Copy`-capture or move-capture; reject
      capture of `ref` bindings across the closure boundary.
- [ ] Error diagnostics: `UnknownCapture`, `RefCapturedByClosure` (name TBD).

**Acceptance**: resolver unit tests pin free-variable set and capture kind;
existing resolver tests green.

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
closure that froze the binding. Lowering still rejects the typed closure
node with `UnsupportedFeature` until C-T04 (no slot reservation is emitted
yet — that lands with the C-T04 desugaring).

### C-T04 — Lower/codegen path (per D1)
- [ ] If D1=desugar: lower closure to anonymous struct (capture fields) +
      synthesized top-level function taking captures as leading arg / `self`.
- [ ] If D1=opcodes: add MIR nodes + codegen for `ClosureNew`/call/upvalue
      ops and bump content-driven bytecode version (v11 gate).
- [ ] Ensure closure values are first-class (`Func`-like) and callable.

**Acceptance**: a simple capturing closure compiles and runs end-to-end;
`cargo test -p fleen-compiler` green.

### C-T05 — VM/runtime support (only if D1=opcodes)
- [ ] Add closure value representation to `fleen-vm` (env + func ref).
- [ ] Implement call/dispatch for closure values; keep existing function
      calls unchanged.
- [ ] Verify/bytecode reader accept v11 only when closure opcodes present.

**Acceptance**: VM unit tests for closure call + captured value; verify
rejects malformed closure payloads. (No-op/closed-as-N/A if D1=desugar.)

### C-T06 — Recursive generic types (D3)
- [ ] Lift `RecursiveEnum` / recursive-struct rejection when recursion is
      behind finite indirection permitted by D3 (`box`/pointer/type-param
      indirection as specified).
- [ ] Keep direct unbounded recursion rejected (`RecursiveType`).
- [ ] Ensure monomorphization fixpoint terminates (reuse 0.1.1 D8 caps).

**Acceptance**: e2e fixtures for `enum List<T> { Cons(T, List<T>), Nil }`
and a recursive struct case pass; direct-recursion invalid fixture fails
with `RecursiveType`.

### C-T07 — std.arr higher-order helpers (D7)
- [ ] Add/adjust std.arr helpers to accept closure/function values (`map`,
      `filter`, `foldl`/`foldr` as decided).
- [ ] Update `std/arr.fln` docs/signatures and compiler builtin/stdlib wiring.
- [ ] Pin behavior with e2e fixtures (numeric and string element cases).

**Acceptance**: `std.arr.map/filter/foldl` e2e fixtures green; existing
`foldl`/`foldr` behavior unchanged (or migrated per D7 decision, recorded).

### C-T08 — Closure e2e fixtures + regression
- [ ] Valid: capture copy, capture move, nested closure, closure as arg,
      closure returning closure (if supported), recursive generic list.
- [ ] Invalid: use-after-capture-move, mutate-captured, unknown capture,
      type mismatch, direct recursive type.
- [ ] `cargo test --workspace` + `cargo clippy --workspace --all-targets -- -D warnings` green.

**Acceptance**: fixtures under `tests/e2e/valid/closure_*.fln` and
`tests/e2e/invalid/closure_*.fln` pinned; full workspace green.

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
- [ ] Add closure syntax/semantics to `docs/DESIGN.md` (new § or extend
      functions/ownership) and feature-matrix rows.
- [ ] Update `docs/SYNTAX.ebnf` for closure expr and any new forms.
- [ ] Update `SPEC.md §13` status line from "planned, not started" as
      tickets land; keep versioning rules unchanged.

**Acceptance**: docs consistent with implemented behavior; no stale "TBD" left
for landed features.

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
