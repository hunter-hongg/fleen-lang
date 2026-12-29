# Fleen 0.1.2 · Kiln Kestrel 🪶

The shape & standalone release: two independent capabilities — a **shape
system** for bounded polymorphism (`shape` declarations, `conform`
implementations, type-parameter bounds `[T: Show]`, and dot method calls
`x.show()`), and a **standalone executable** path (the `fleen-run` crate
runs a `.fln` source in one step, embeds compiled bytecode via `build.rs` +
`include_bytes!`, and unpacks and executes it from a private `0700` temp
directory at runtime). Bytecode stays at the content-driven **v10**
baseline with zero new opcodes, zero `FieldTypeTag` / table changes, and
zero `fleen-verify` / `fleen-vm` changes.

Decisions: `docs/0.1.2/PLAN.md` (D1–D5). Tickets: `docs/0.1.2/TICKETS.md`
(8 cards, S-T01–S-T08, all closed). Declared breaking set: **`shape` and
`conform` become reserved words**; `x.show()` is a new expression form
previously a parse error.

**Version semantics**: 0.1.x is not a semver stability promise — 1.0.0
is. Syntax settled here is intended to survive into 1.0.0.

## Highlights

- **Shape declarations (D1)** — `shape Show { func show(self): string; }`
  names a set of function signatures; the first parameter is `self` (no
  explicit type annotation; it stands for the conforming target type).
- **Conform implementations (D2)** — `conform <Target> <Shape>[<Args>]`
  implements a shape for a concrete type; there is no `impl` keyword, no
  where-clause, and no operator overloading.
- **Type-parameter bounds (D3)** — `func f[T: Show](x: T): string`
  requires `T` to conform to `Show`; both `<T: Show>` and `[T: Show]`
  delimiters are accepted, one bound per type parameter.
- **Dot method calls (D4)** — `x.show()` resolves through the bounds in
  scope; `DuplicateShape`, `ShapeBoundNotSatisfied`, and
  `ShapeMethodNotFound` are the pinned diagnostics.
- **Standalone executable (D5)** — `fleen-run <file.fln>` compiles,
  verifies and executes in one step; `fleen-run --embedded [--temp-dir DIR]`
  unpacks the build-time embedded `.flnc` to a private `0700` per-run
  subdirectory, verifies and executes it, then cleans up before exiting.
  Exit codes follow the `fleen-vm` 0/1/2 contract plus `std.os.exit`
  pass-through; cleanup IO failure warns on stderr without overriding the
  program exit code.
- **Bytecode v10, unchanged** — zero new opcodes, no `FieldTypeTag`
  change, no new table, no verifier/VM change; the standalone work
  (S-T05–S-T08) leaves `fleen-run` outside the compiler and VM.

## E2E / examples

- Shape fixtures under `tests/e2e/valid/` (`shape_eq`, `shape_show`,
  `generic_bound`) and invalid fixtures (`shape_dup`,
  `shape_missing_conform`, `shape_unknown_method`) with `.exit` / `.stderr`
  pins.
- Standalone fixtures (`standalone_run.fln`, `standalone_shape_bounds.fln`,
  `standalone_os_args.fln`) with `.expected` pins, run by both the
  `fleen-vm` e2e matrix and `fleen-run/tests/standalone_e2e.rs`.
- `examples/0.1.2/hello.fln` — the board demo, run by the `cargo test`
  examples sweep.

## Breaking changes

`shape` and `conform` become reserved words (D1/D2) — programs using them
as identifiers must rename. `x.show()` is a new expression form previously
a parse error.

## Assets

The release workflow (`.github/workflows/release.yml`, triggered by
pushing the `v0.1.2` tag) builds and publishes these assets:

| Asset | Platform |
|---|---|
| `fleen-0.1.2-x86_64-linux-gnu.tar.gz` | Linux x86_64 (glibc) |
| `fleen-0.1.2-x86_64-linux-musl.tar.gz` | Linux x86_64 (musl) |
| `fleen-0.1.2-aarch64-linux.tar.gz` | Linux aarch64 (glibc) |
| `fleen-0.1.2-x86_64-macos.tar.gz` | macOS Intel |
| `fleen-0.1.2-aarch64-macos.tar.gz` | macOS Apple Silicon |
| `fleen-0.1.2-x86_64-windows.zip` | Windows x86_64 |

Each archive ships `bin/` (`fleen-vm`, `fleen-compiler`, `fleen-verify`,
`flint-cli`) and the version-pinned `std/` tree, with a `.sha256`
sidecar. (`tar.gz`/`zip` binaries are gitignored under `release/`; the
`.sha256` sidecars are tracked.)

## Docs

- `docs/0.1.2/PLAN.md` — decisions D1–D5
- `docs/0.1.2/TICKETS.md` — 8 cards
- `docs/DESIGN.md` — §17 matrix / §18 roadmap
- `lang_docs/0.1.2/` — the 0.1.2 language reference (English + Chinese)
- `CHANGELOG.md` `[0.1.2]` — the full entry
