# Fleen 0.1.1 · Scaffold Sparrow 🐦

The generics board: Fleen's first abstraction machinery — unconstrained
function-level generics (`func id<T>(x: T): T`), parameterized structs
(`struct Pair<A, B>`), and call-site type arguments `[...]`
(`id[string]("hi")`). Compiled by compile-time **monomorphization**:
each `(declaration, concrete type arguments)` pair becomes one ordinary
concrete function or struct under a mangled name, so **zero new opcodes,
zero `FieldTypeTag` / table changes, no `fleen-verify` / `fleen-vm`
change** — the bytecode stays content-driven v10.

Decisions: `docs/0.1.1/PLAN.md` (D1–D13). Tickets:
`docs/0.1.1/TICKETS.md` (24 cards, G-T01–G-T16 + E-T01–E-T06, all
closed). Declared breaking set: **none** (G-T16 regression net: every
0.0.7 / 0.1.0 `.expected` output unchanged, except
`close_drain.expected` refreshed in G-T03's D12 lexer-pin work with the
same channel-close/EOF semantics).

**Version semantics**: 0.1.x is not a semver stability promise — 1.0.0
is. Syntax settled here is intended to survive into 1.0.0.

## Highlights

- **Function-level generics (D1)** — `func id<T>(x: T): T = x` and
  `struct Pair<A, B> { first: A, second: B }` share one declaration-local
  type-parameter layer. Type parameters are identifiers, not values;
  duplicates are `DuplicateTypeParam`. D13 defers curried generic
  declarations to a later board.
- **Call-site type arguments `[...]` (D2)** — the single
  expression-position spelling: `id[string]("hi")` (explicit),
  `id(42)` (inferred from the arguments), bare instance value
  `id[int]`. `id<int>(42)` stays rejected with `GenericCallAngleRejected`
  pointing at `[...]`. Explicit lists are all-or-nothing — exactly the
  declared arity (`GenericArgArityMismatch` otherwise).
- **Monomorphization (D5/D8)** — the compiler instantiates each concrete
  `(declaration, type args)` pair into an ordinary function/struct;
  ownership is decided per instance (a bare `T` in the body is opaque:
  `id(42)` needs no `move`, `id(move s)` does when `T = string`).
  Recursion reuses the instance already created; unbounded growth stops
  at `MonomorphizationLimit` (D8).
- **Parameterized struct literals (D4)** — `q: Pair[int, string] =
  Pair[int, string] { first: 42, second: "age" };` field values do not
  infer the type arguments; a bare `Pair` in type position is
  `TypeConstructorNeedsArgs`.
- **Bytecode v10, unchanged (G-T13 gate)** — zero new opcodes, no
  `FieldTypeTag` change, no new table, no verifier/VM change; the gate is
  pinned by a zero-change bytecode/verify/VM test.

## E2E / examples

- Valid e2e fixture matrix (G-T15): generics fixtures under
  `tests/e2e/valid/`, content-version assertion included.
- Invalid fixture matrix (G-T14): pinned diagnostics for the generic
  error paths.
- `examples/0.1.1/` — the board demo, run by the `cargo test` examples
  sweep.

## Breaking changes

None. No new reserved word; no removed syntax; every 0.1.0 `.expected`
output is unchanged (G-T16), except `close_drain.expected` refreshed in
G-T03's D12 lexer-pin work with the same channel-close/EOF semantics.

## Assets

The release workflow (`.github/workflows/release.yml`, triggered by
pushing the `v0.1.1` tag) builds and publishes these assets:

| Asset | Platform |
|---|---|
| `fleen-0.1.1-x86_64-linux-gnu.tar.gz` | Linux x86_64 (glibc) |
| `fleen-0.1.1-x86_64-linux-musl.tar.gz` | Linux x86_64 (musl) |
| `fleen-0.1.1-aarch64-linux.tar.gz` | Linux aarch64 (glibc) |
| `fleen-0.1.1-x86_64-macos.tar.gz` | macOS Intel |
| `fleen-0.1.1-aarch64-macos.tar.gz` | macOS Apple Silicon |
| `fleen-0.1.1-x86_64-windows.zip` | Windows x86_64 |

Each archive ships `bin/` (`fleen-vm`, `fleen-compiler`, `fleen-verify`,
`flint-cli`) and the version-pinned `std/` tree, with a `.sha256`
sidecar. (`tar.gz`/`zip` binaries are gitignored under `release/`; the
`.sha256` sidecars are tracked.)

## Docs

- `docs/0.1.1/PLAN.md` — decisions D1–D13
- `docs/0.1.1/TICKETS.md` — 24 cards
- `docs/DESIGN.md` — §9.8 *Monomorphization and the `Param` / `Var`
  invariant*, §17 matrix / §18 roadmap
- `lang_docs/0.1.1/` — the 0.1.1 language reference (English + Chinese)
- `CHANGELOG.md` `[0.1.1]` — the full entry
