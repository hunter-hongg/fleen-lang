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
- Captured variables are **frozen** for the closure's lifetime: the enclosing
  function may not mutate a captured mutable binding after the closure is
  created (mirrors Rust's borrow checker at the single point of capture).
- **Locks**: `|...|` becomes a new expression form. No new reserved word.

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
  partial applications, and (once C-T03/C-T04 land) closure values all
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
- **Dependency**: closure *literals* (`|x| x + 1`) still fail in typeck
  until C-T03/C-T04 land; C-T07 delivers the std surface and wiring they
  will consume.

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
