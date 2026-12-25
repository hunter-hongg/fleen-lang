# Fleen

**Fleen** is an expression-oriented small programming language with a complete toolchain from
source to bytecode to execution: a five-stage compiler (lexing → parsing → name resolution →
type checking → lowering and bytecode generation), a static bytecode verifier, and a
stack-based virtual machine.

> Current version **0.1.0 · Capstone Crane 🏗️ · feature completion** —
> tuples `(T₁, …, Tₙ)` with destructuring binding `(a, b) = expr;`, mutable map write
> `m[k] = v` + `std.map.entries` (`for (k, v)`), the four string escapes
> `\0`/`\b`/`\f`/`\uXXXX` + `std.str.substring`/`slice`/`chars`, and channel `close` +
> `select`; bytecode v10 by the generalized content-driven rule (eight new opcodes;
> non-v10 modules stay at their 0.0.11 version and byte-identical)
> (59 cards; built on **0.0.11 · Cartographer Ant 🗺️ · the `map` type**,
> **0.0.10 · Loom Spider 🕸️ · `Result` in std + string interpolation**,
> **0.0.9 · Mending Weaverbird 🪡 · small repairs**,
> **0.0.8 · Cheeky Hamster 🐹 · per-file feature flags + function currying**,
> **0.0.7 · parameterized types + pattern matching**,
> **0.0.6 · tagged unions**, **0.0.5 · Careful Hedgehog 🦔**,
> **0.0.4 · Patient Ants 🐜**, **0.0.3 · Busy Beaver 🦫**, **0.0.2 · Hermit Crab 🐚**
> and **0.0.1 · Swift Fox 🦊**). **Released** — the `v0.1.0` tag and the six target
> archives are cut; `release/0.1.0/` mirrors the 0.0.11 layout.

## Language at a Glance

```fleen
func fib(n: int): int {
    if n < 2 { n }
    elif n == 2 { 1 }
    else { fib(n - 1) + fib(n - 2) }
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
```

Feature overview: mutable bindings with `=` and immutable `const`; `int` / `float` / `bool` / `string` / `unit`;
`map[K, V]` (`map { k -> v }` literals, `m[k]` access → `Result[V, string]`, the `std.map` helper batch;
keys are `{int, bool, string}` and `map` is a reserved word); `Result<T, U>` (`Ok` / `Err` constructors,
`choose` patterns, `?` propagation); first-class functions
and function types; `if` / `elif` / `else` expressions; `while`; `choose` pattern matching
(with guards); optional semicolons (ASI; explicit semicolons remain legal).

**0.0.2 · Ownership begins**: `string` / `box<T>` have a single owner — `move` transfers explicitly,
`clone` deep-copies, `box expr` heap-allocates and `deref b` reads/writes the value inside the box
(deterministic deallocation, no GC); `ref T` provides read-only borrowing (parameter position only);
`as string` converts scalars (a temporary feature); runtime errors carry source line/column.
See [docs/0.0.2/PLAN.md](docs/0.0.2/PLAN.md) for planning and implementation decisions.

**0.0.3 · Aggregation and organization**: user `struct` declarations/literals/field access;
`[T]` arrays with written elements (both bounds-checked at runtime); `for x in iterable { … }`
over arrays and `Range` (the loop variable is a fresh immutable binding; the iterable is
evaluated once); a module system (`import` / `pub`, qualified paths, cycle detection,
`--project` whole-tree compilation); the `std` library (`io` / `str` / `num` / `arr` /
`collection` / `os` / `time`, the prelude stays `print` only) with eager iterator helpers in
`std.collection.iter`; and the `flint` package manager (git dependencies, `Flint.lock`,
`new` / `build` / `run` / `test` / `check`). `struct` / `for` / `in` / `pub` are now reserved
words (the only source breaking change of 0.0.3).
See [docs/0.0.3/PLAN.md](docs/0.0.3/PLAN.md) and [docs/0.0.3/TICKETS.md](docs/0.0.3/TICKETS.md).

**0.0.4 · Cooperative concurrency**: `async func` returns `Future<T>` (a heap coroutine frame)
while the body still returns `T`; the postfix operator `e await` drives it (composing with `?`
as `e await?`); a single-threaded cooperative executor runs tasks round-robin
(`std.async.run` / `std.async.yield_now` / `std.io.sleep` timers, top-level await just works);
`channel<T>(cap)` gives message-passing concurrency — rendezvous (`cap = 0`) or bounded
buffer, payloads travel by ownership `move`, `std.concurrent.split` is the one explicit fork
point. The async world is borrow-free: no `ref` crosses an await/task/channel boundary and
async bodies cannot write globals, so no borrow checker and no shared memory.
`async` / `await` / `channel` are now reserved words (the only source breaking change of 0.0.4).
See [docs/0.0.4/PLAN.md](docs/0.0.4/PLAN.md) and [docs/0.0.4/TICKETS.md](docs/0.0.4/TICKETS.md).

**0.0.5 · The pointer/unsafe layer + toolchain maturity**: with no borrow checker, Fleen makes
pointers explicit — `unsafe func` / `trusted func` modifiers gate every pointer use
(`unsafe`/`trusted` are author-attestations, `trusted` is callable anywhere); `ptr<T>`
(non-Copy, move-only, never storable), `addr x`, and `deref_ptr p` (read/write share the
spelling) are all unsafe operations (D2); a pointer never crosses an await/task/channel
boundary (`PtrAcrossBoundary`, D4); bytecode v5 adds `AddrOf` / `LoadPtr` / `StorePtr`
(0xC8–0xCA). The toolchain side: a clap-based CLI standard across `fleen-vm` / `flint` /
`fleen-verify` (uniform flags, formal exit codes, rustc-style colored span diagnostics),
a six-target tag-triggered release pipeline (flat archives carrying the binaries, `std/`,
and a README; musl static build included), and std distribution with strict version
pinning (`FLINT_STD_PATH` → `$FLINT_HOME/std/<version>/` → embedded, a mismatch is a hard
error, D8). `ptr` / `addr` / `deref_ptr` / `unsafe` / `trusted` are now reserved words
(the only source breaking change of 0.0.5).
See [docs/0.0.5/PLAN.md](docs/0.0.5/PLAN.md) and [docs/0.0.5/TICKETS.md](docs/0.0.5/TICKETS.md).

**0.0.11 · The `map` type**: `map { k -> v }` literals over the always-owned `map[K, V]`
(the array posture — assignment and argument passing deep-copy; `move` transfers);
`m[k]` access rides the existing index suffix and returns `Result[V, string]`
(a missing key is an `Err` value, not a crash); the eight-helper `std.map` batch
(`get` / `insert` / `remove` / `contains` / `keys` / `values` / `len` / `clone`) with
zero new opcodes — `insert` / `remove` are functional and consuming; keys are
`{int, bool, string}` (`MapKeyNotComparable` otherwise); no `Future` / `channel` / `ptr`
in the value slot; insertion order is preserved (`std.map.keys` / `values`). Bytecode v9
by the content-driven rule: one new opcode (`NewMap`, 0xAF), one new field tag
(`Map = 13`); every map-free module stays v8 and byte-identical to 0.0.10 output.
`map` is now a reserved word (the only source breaking change of 0.0.11).
See [docs/0.0.11/PLAN.md](docs/0.0.11/PLAN.md) and [docs/0.0.11/TICKETS.md](docs/0.0.11/TICKETS.md).

**0.1.0 · Feature completion (Capstone Crane 🏗️)**: tuples `(e₁, …, eₙ)` / `(T₁, …, Tₙ)`
with positional field access `t.i`, tuple patterns, and destructuring binding
`(a, b) = expr;` (also `for (k, v)` loop patterns); statement-only in-place map write
`m[k] = v` plus `std.map.entries(m)` for insertion-order iteration; string escapes
`\0` / `\b` / `\f` / `\uXXXX` (`\xHH` dropped) plus `std.str.substring` / `slice` / `chars`;
`std.concurrent.close` (idempotent, wakes receivers/select waiters) and
`select { when ch { … } [otherwise { … }] }` over channel recv-readiness. Bytecode v10
by the generalized content-driven rule (eight new opcodes, `FieldTypeTag::Tuple = 14`).
Breaking set: `select` becomes a reserved word, and the four escapes become valid.
**0.1.x is not a semver stability promise — 1.0.0 is**; abstraction machinery moves to 0.1.1.
See [docs/0.1.0/PLAN.md](docs/0.1.0/PLAN.md) and [docs/0.1.0/TICKETS.md](docs/0.1.0/TICKETS.md).

## Quick Start

Requires Rust 1.85+ (2024 edition).

```bash
git clone https://github.com/hunter-hongg/fleen-lang.git
cd fleen-lang

# Build
cargo build --release

# Single command: compile + verify + execute (a cargo alias available in the repo)
cargo fln tests/e2e/valid/fib.fln

# Or run the binary directly
./target/release/fleen-vm tests/e2e/valid/fib.fln
```

Three toolchain executables plus the package manager:

| Command | Usage |
|------|------|
| `fleen-vm` | `fleen-vm [--project <dir>] <file.fln \| file.flnc>`: one-stop compile→verify→execute (or a whole project tree), or run bytecode directly |
| `fleen-compiler` | `fleen-compiler <file.fln> [-o <out.flnc>]`: compile to bytecode only |
| `fleen-verify` | `fleen-verify <file.flnc>`: statically verify bytecode |
| `flint-cli` (as `flint`) | `flint <new <name> \| build \| run \| test \| check>`: the 0.0.3 package manager |

Exit code contract: `0` success / `1` compile·verify·runtime error / `2` usage·IO error.

### fleenup quick start (toolchain manager)

Instead of building from source, install a released toolchain with fleenup:

```bash
# Bootstrap fleenup (Linux / macOS)
curl -fsSL https://fleen-lang.github.io/fleenup-init.sh | sh

# Or on Windows (PowerShell)
# https://fleen-lang.github.io/fleenup-init.ps1

# Install the latest toolchain
fleenup install

# Select it as the default
fleenup use

# Run a Fleen program through the version-selected shim
fleen-vm tests/e2e/valid/fib.fln

# Pin a project to a specific version
fleenup pin 0.0.11
```

The `fleenup`/`fleenup-shim` entry points dispatch `fleen-vm`, `fleen-compiler`,
`fleen-verify`, and `flint-cli` per the selected version. The original
`cargo build --release` path remains the developer entry point.

### flint quick start (0.0.3)

`flint` builds whole projects: a `flint.toml` manifest, optional git-only dependencies pinned
by a committed `Flint.lock` (cached under `$FLINT_HOME`, default `~/.flint`), and std modules
imported by name.

```bash
# Scaffold a hello-world project (a git repo is initialized for the lockfile)
cargo run -q -p flint-cli -- new hello

cd hello
cargo run -q -p flint-cli -- run     # → Hello, World!

# Adding a dependency is one line in flint.toml:
#   [dependencies]
#   jsonlite = { git = "https://github.com/user/jsonlite" }
# then: flint build / flint run / flint test / flint check
```

## Testing

```bash
cargo test          # unit + integration + end-to-end (including real-binary E2E,
                    # std e2e, project-mode e2e, flint fixtures and the v1/v2/v3
                    # bytecode compatibility fixtures)
cargo clippy --workspace --all-targets -- -D warnings
cargo doc --no-deps
```

## Documentation

- **Official website: <https://fleen-lang.github.io>** — versioned language reference
  (English / Chinese), downloads, examples, roadmap, and an in-browser playground
- [SPEC.md](SPEC.md) — project and code standards, language quick reference
- [docs/DESIGN.md](docs/DESIGN.md) — language design draft
- [docs/SYNTAX.ebnf](docs/SYNTAX.ebnf) — EBNF grammar
- [docs/BYTECODE.md](docs/BYTECODE.md) — bytecode format specification
- [docs/0.0.2/PLAN.md](docs/0.0.2/PLAN.md) — 0.0.2 feature plan (the beginning of ownership)
- [docs/0.0.3/PLAN.md](docs/0.0.3/PLAN.md) — 0.0.3 feature plan · [docs/0.0.3/TICKETS.md](docs/0.0.3/TICKETS.md) — implementation tickets (V01–V10)
- [docs/0.0.11/PLAN.md](docs/0.0.11/PLAN.md) — 0.0.11 feature plan (the `map` type) · [docs/0.0.11/TICKETS.md](docs/0.0.11/TICKETS.md) — implementation tickets (T01–T08)
- [docs/0.1.0/PLAN.md](docs/0.1.0/PLAN.md) — 0.1.0 feature-completion plan (D1–D36) · [docs/0.1.0/TICKETS.md](docs/0.1.0/TICKETS.md) — implementation tickets (59 cards)
- [lang_docs/0.1.0/](lang_docs/0.1.0/) — the 0.1.0 language reference (English + Chinese)
- [CHANGELOG.md](CHANGELOG.md) — version history

## License

[MIT](LICENSE-MIT) OR [Apache-2.0](LICENSE-APACHE)
