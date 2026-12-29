# 0.1.2 — The Shape & Standalone Release

> **Codename**: **Kiln Kestrel** 🪶 — settled at the 0.1.2 release gate
> (2026-12-29): the shape system is kiln-work (a shape is the mold a type
> is cast against; `conform` is the casting itself), and the standalone
> executable is the finished vessel — a single self-contained binary that
> carries its own runtime. A kestrel holds still while it hunts: the shape
> system holds the signature still while any conforming type is cast to it.
>
> **Goal**: two independent capabilities — a **shape system** for bounded
> polymorphism (`shape Show { ... }`, `conform int Show`, `func f[T: Show]`)
> and **standalone executables** (compile `.fln` to bytecode, embed it in a
> single binary, unpack and run via the Fleen VM at runtime). No new LLVM
> backend; the VM ships inside the executable.
>
> **Theme**: extend the abstraction machinery opened by 0.1.1 generics with
> bounded polymorphism, and give users a zero-dependency way to ship Fleen
> programs. Bytecode stays at content-driven v10; no new opcodes.

---

## 0. Relationship to adjacent versions

| Version | Scope |
|---------|-------|
| 0.1.0 | complete — tuples, map mutable write + `entries`, string escapes + intrinsics, channel `close` + `select`; bytecode v10 (content-driven) |
| 0.1.1 | complete — generics, monomorphization, explicit `[...]` type args; bytecode v10 |
| **0.1.2** | **shape system + standalone executables** — bounded polymorphism via `shape`/`conform`; single-file executables embedding the Fleen VM |
| later 0.1.x boards | closures, deep `==`, operator overloading, iterator protocol, file I/O, async/await, … — one board and one `PLAN.md` revision each |

### 0.1 Scope of this cut

Two cards, each independent:

- **Shape system** (`shape Show { ... }`, `conform int Show`, `[T: Show]` bounds, `x.show()` method calls) — parser/resolver/typeck changes in `fleen-compiler`; no bytecode change.
- **Standalone executable** (new crate `fleen-run`: compile to bytecode, `include_bytes!`, unpack to temp dir at runtime, execute via `fleen-vm`) — new crate + CLI; no compiler or VM changes required.

Each card is closed with unit and e2e tests.

### 0.2 Version-semantics note

0.1.x is not a semver stability promise; 1.0.0 is (PLAN 0.1.0 §0.2). Syntax settled here is intended to survive into 1.0.0; each decision's **Locks** line states what becomes a breaking change to reverse.

### 0.3 Breaking set

**None.** No new reserved word beyond `shape` and `conform`; no existing valid program changes meaning. `shape`, `conform` are added as reserved keywords. `x.show()` method-call syntax is a new expression shape previously a parse error. The regression-first rule (SPEC §7) keeps `a < b`, `x[0]`, `f(1) < g(2)` green.

### 0.4 Settled by the maintainer (2026-12-27)

The following were approved in conversation before this PLAN was written:

- Shape keyword: **`shape`**; conform keyword: **`conform`**; conform form: **`conform int Show`** (shape name first, target type second).
- Bounds on type parameters use **colon**: `func f[T: Show](x: T): string`.
- Method-call syntax: **`x.show()`** (postfix dot-call on a value).
- No `impl` keyword; `conform` is the only implementation form.
- Standalone crate name: **`fleen-run`** (tentative); bytecode embedded at build time; VM unpacked to a temp directory at runtime; no LLVM backend.

---

## 1. Decisions

### D1 — Shape declaration

A `shape` declaration introduces a named set of function signatures (a "shape", aka type class):

```fleen
shape Show {
    func show(self): string;
}

shape Eq[T] {
    func eq(self, other: T): bool;
}
```

Shape names live in a declaration-local scope; `DuplicateShape` on repeats, mirroring the 0.1.1 `DuplicateTypeParam` rule. Shapes may carry their own type parameters (`Eq[T]`).

**Locks**: `shape` becomes a reserved keyword.

### D2 — Conform implementation

A `conform` declaration implements a shape for a concrete type:

```fleen
conform int Show {
    func show(self): string { ... }
}

conform string Eq[string] {
    func eq(self, other: string): bool { ... }
}
```

Form: `conform <TargetType> <ShapeName>[<TypeArgs>]`. The target type must be a concrete (non-generic) type or a type applied to concrete args.

**Locks**: `conform` becomes a reserved keyword; argument order `<target> <shape>` is fixed.

### D3 — Type-parameter bounds

Generic declarations may constrain type parameters with shape bounds:

```fleen
func f[T: Show](x: T): string { x.show() }
func first[A: Eq[A], B](p: (A, B)): A = p.0
```

`[T: Show]` means `T` must have a `conform` for `Show` in scope. Multiple bounds: `[T: Show, U: Eq[T]]`.

**Locks**: bounds syntax `:` after the type parameter name; no where-clauses in this cut.

### D4 — Method-call syntax

A value of a conforming type may call its shape's functions with dot syntax:

```fleen
x = 42;
print(x.show());   // resolves through `conform int Show`
```

`x.show()` desugars to `Show.show(x)` (shape function with `self` first). Requires the shape to be in scope at the call site.

**Locks**: `x.show()` is a new expression form; previously `x[...]` or `x.f(...)` only. No operator overloading in this cut.

### D5 — Standalone executable

A new crate `fleen-run` depends on `fleen-compiler` and `fleen-vm`. It compiles a `.fln` source to bytecode at build time, embeds the bytecode via `include_bytes!`, and at runtime unpacks it to a temporary directory (or loads it directly in memory) and executes it via `fleen-vm`.

No changes to `fleen-compiler`, `fleen-vm`, or `fleen-verify`. No new opcodes. No LLVM backend.

**Locks**: bytecode stays v10; the standalone binary is a packaging/deployment concern, not a language change.

**As built (S-T05)**: `fleen-run` additionally depends on `fleen-verify` and verifies the compiled module before execution, matching the `fleen-vm` driver. Its CLI surface mirrors `fleen-vm`'s `.fln` path: `--quiet`, `--no-color`, `-- <program_args>`, `.fln`-only input, and the 0/1/2 exit-code contract plus `std.os.exit` pass-through. The S-T05 skeleton deliberately duplicates the `.fln` driver code from `fleen-vm/src/main.rs`; extraction is re-evaluated when S-T06/S-T07 add the diverging embed/unpack behavior.

**As built (S-T06)**: `fleen-run/build.rs` (a `build-dependencies` consumer of `fleen-compiler`) compiles `tests/e2e/valid/standalone_run.fln` to `$OUT_DIR/embedded.flnc`; `fleen-run/src/lib.rs` exposes the `include_bytes!` payload as `EMBEDDED_FLNC` and the binary references it. Unit tests compare the embedded bytes with both a direct `fleen-compiler` serialization and the on-disk `.flnc` output, and confirm decode + `fleen-verify` pass. The runtime unpack/execute mode remains S-T07.

**As built (S-T07, post-review)**: embedded unpacking lives in the binary-internal module `fleen-run/src/unpack.rs` (`unpack_embedded_to(base_dir)` returning an internal `UnpackedBytecode` RAII guard; no new public library API beyond S-T06's `EMBEDDED_FLNC` / `EMBEDDED_SOURCE`). Embedded mode is entered explicitly with `fleen-run --embedded [--temp-dir <DIR>]`; `--temp-dir` overrides the unpack base directory (default `std::env::temp_dir()`). Bare `fleen-run` without `<file.fln>` or `--embedded` still exits 2 as in S-T05, and `--temp-dir` with `<file.fln>` (or without `--embedded`) exits 2 instead of being silently ignored. Embedded mode writes `EMBEDDED_FLNC` to `<base>/fleen-run-<pid>-<nanos>-<seq>/program.flnc` in a `0700` subdirectory (`DirBuilderExt::mode` on Unix), reads it back, decodes via `from_bytes`, runs `fleen-verify` and the shared crate-internal `verify_and_run` (`Vm::with_args(...).run()`), and explicitly cleans up before exiting. Removal uses `symlink_metadata` (never follows symlinks) and removes only that subdirectory, never `base_dir`. Program exit codes (`0` / `1` / `2` + `std.os.exit` pass-through) are preserved on all paths: a cleanup IO failure prints a stderr warning with the manual-removal path (and `Drop` retries once because `cleaned` stays false on failure) without overriding the program exit code. S-T05 `.fln` CLI flags and exit-code contract are unchanged; `lang_docs/0.1.2` updates are deferred to S-T08.

**As built (S-T08)**: standalone e2e fixtures live alongside `standalone_run.fln` in `tests/e2e/valid/` with `.expected` pins — `standalone_shape_bounds.fln` (bounded generics `[T: Show]` / `[T: Double]`, parameterized `Eq[int]` shape and range loop) and `standalone_os_args.fln` (`std.os.args()` iteration, deterministic `argc=0` output without trailing args so the shared `fleen-vm` `tests/e2e/valid` matrix runs it too). `fleen-run/tests/standalone_e2e.rs` drives the real binary over all `tests/e2e/valid/standalone_*.fln` against `.expected`, ties isolated `--embedded` execution to the `.expected` pin of `EMBEDDED_SOURCE`, and covers `-- <program_args>` pass-through, `shape_*` invalid fixtures via `fleen-run`, and `--temp-dir` preservation of pre-existing base entries. `CHANGELOG.md [0.1.2]` and `lang_docs/0.1.2/{en,zh}/` (including `19-standalone.md` two-mode CLI, embed/unpack as-built behavior and exit codes, and `18-shapes.md` as-built status/limits) are synced. Zero compiler/VM/verifier changes across the standalone work (S-T05–S-T08) and zero runtime-code or bytecode changes in S-T08.

---

## 2. Work items (implemented in S-T01–S-T08; release packaging tracked by the release board)

- Shape parser (`shape`/`conform` keywords, declaration grammar)
- Shape resolver (scope, duplicate checks, conform lookup)
- Shape typeck (bounds checking `[T: Show]`, method-call resolution, `self` binding)
- Standalone crate skeleton (`fleen-run` CLI one-step compile → verify → execute; `include_bytes!` embed and temp-dir unpack land in S-T06/S-T07)
- Unit tests + e2e fixtures for shape + standalone
- PLAN/TICKETS landing (this file), CHANGELOG + lang_docs updates
