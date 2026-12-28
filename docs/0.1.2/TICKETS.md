# 0.1.2 — The Shape & Standalone Release (Tickets)

> Companion to `docs/0.1.2/PLAN.md`. One card = one unit of work, closed with
> tests. Decisions D1–D5 are **settled at planning level** (PLAN §1); a card
> may reopen one only by adding a new decision entry to `PLAN.md`, not by
> editing it silently.
>
> **Status**: S-T01–S-T03 implemented and green (commits `a8a2f3b`, `d24530e`); **S-T04**
> fixtures verified on master (2026-12-27, `cargo test --workspace` green); **S-T05**
> implemented (2026-12-27); **S-T06** implemented (2026-12-27); **S-T07** implemented
> (2026-12-28); S-T08 open (standalone e2e + docs).
>
> **Posture reminder**: zero new opcodes, zero `FieldTypeTag` changes, zero
> table changes, zero `fleen-verify` / `fleen-vm` changes; bytecode stays
> content-driven v10 (PLAN §4). Standalone is a new `fleen-run` crate that
> packages existing compiler + VM output.

---

## Shape system (S-T01–S-T04)

### S-T01 — Shape parser
Parse `shape Show { func show(self): string; }` declarations and
`conform int Show { ... }` implementations. Add `shape` and `conform` as
reserved keywords. Extend EBNF in `docs/SYNTAX.ebnf`.

**Acceptance**: `cargo test -p fleen-compiler` parser tests pass; `shape`/`conform` lex as keywords; invalid shape syntax reports clean parse errors.

### S-T02 — Shape resolver
Register shape names in a declaration-local scope; reject duplicate shape
names (`DuplicateShape`); resolve `conform` targets and shape references at
call sites.

**Acceptance**: resolver unit tests for duplicate-shape and unresolved-conform errors pass.

### S-T03 — Shape typeck
Check `[T: Show]` bounds on generic declarations; resolve `x.show()` method
calls through `conform` implementations; bind `self` correctly; report
`ShapeBoundNotSatisfied` / `ShapeMethodNotFound`.

**Acceptance**: typeck unit tests for bound satisfaction, method-call resolution, and missing-conform errors pass.

### S-T04 — Shape e2e fixtures (done, 2026-12-27)
Add valid e2e fixtures (`shape_eq.fln`, `shape_show.fln`, `generic_bound.fln`) and invalid fixtures (`shape_dup.fln`, `shape_missing_conform.fln`, `shape_unknown_method.fln`).

**Acceptance**: e2e matrix green for all shape fixtures; `cargo test --workspace` green.

> **Closure record (2026-12-27)**: all six fixtures were committed with the test-card
> commit `3cb8f62`; re-verified on master after S-T03 (`d24530e`) — `fleen-vm` exits 0 on
> `shape_show` / `shape_eq` / `generic_bound` with exact expected stdout, exits 1 on the
> three invalid fixtures with the `DuplicateShape` / `ShapeBoundNotSatisfied` /
> `ShapeMethodNotFound` needles; `cargo test --workspace` green (0 failures) alongside
> `cargo fmt` / `clippy --all-targets`.

---

## Standalone executable (S-T05–S-T08)

### S-T05 — `fleen-run` crate skeleton (done, 2026-12-27)
New workspace member `fleen-run` depending on `fleen-compiler`, `fleen-vm` and `fleen-verify` (static verification before execution). CLI: `fleen-run <file.fln>` compiles, verifies and executes in one step; `--quiet`, `--no-color`, `-- <program_args>`, `.fln`-only input and the `fleen-vm` exit-code contract (0 / 1 / 2 + `std.os.exit` pass-through).

**Acceptance**: `cargo build -p fleen-run` compiles; `fleen-run examples/0.1.2/hello.fln` prints `Hello, world!`.

> **Closure record (2026-12-27)**: workspace member `fleen-run` added with package
> and binary name `fleen-run`, depending on `fleen-compiler` + `fleen-vm` (+ `fleen-verify`
> so bytecode is statically verified before execution, matching the `fleen-vm` driver).
> CLI: `fleen-run <file.fln>` (`--quiet`, `--no-color`, `-- <program_args>`; `.fln` only)
> runs compile → verify → `Vm::with_args(...).run()` with exit codes 0 / 1 / 2 (and
> `std.os.exit` pass-through) identical to `fleen-vm`. `cargo build -p fleen-run` succeeds;
> `fleen-run examples/0.0.1/hello.fln` exits 0 with empty stderr — note the existing
> `examples/0.0.1/hello.fln` computes and returns 0 without printing, so the `Hello, world!`
> output expectation is pinned by a dedicated CLI test and a direct run of a
> `std.io.println("Hello, world!")` source file (printing `Hello, world!`, exit 0).
> `tests/cli.rs` (11 tests) covers `examples/0.1.2/hello.fln` (`Hello, world!`),
> `examples/0.0.1/hello.fln`, a self-contained loop + shape-call source (`15`),
> `--quiet`, `--no-color` (ANSI absence), `-- <program_args>` pass-through
> (`std.os.args()`), `std.os.exit(3)` code pass-through, compile/runtime exit 1,
> and missing-file / non-`.fln` exit 2 as separate tests. `cargo test --workspace`,
> `cargo clippy --workspace --all-targets -- -D warnings` and `cargo fmt` green.
> Zero changes to `fleen-compiler`, `fleen-vm`, `fleen-verify` or bytecode.
>
> **Review follow-up (2026-12-27)**: `examples/0.1.2/hello.fln` added so the
> acceptance command prints `Hello, world!` literally; S-T05 tests no longer
> depend on the S-T08 fixture `standalone_run.fln`; the combined missing/non-`.fln`
> test was split into two behavior-named tests; `SPEC.md` §1 now lists `fleen-run`;
> PLAN D5 records the `fleen-verify` + CLI-flag as-built addendum. The duplicated
> `.fln` driver code and test helpers shared with `fleen-vm` are a deliberate
> skeleton decision, re-evaluated at S-T06/S-T07.

### S-T06 — Bytecode embed
Embed compiled `.fln` bytecode into the `fleen-run` binary via `include_bytes!` (build script or `build.rs`). Verify the embedded bytecode matches a direct `fleen-compiler` output.

**Acceptance**: unit test compares embedded bytes to on-disk `.flnc` output.

> **Closure record (2026-12-27)**: `fleen-run/build.rs` compiles
> `tests/e2e/valid/standalone_run.fln` (non-trivial loop + shape program) with the
> workspace `fleen-compiler` and writes the `.flnc` bytes to `$OUT_DIR/embedded.flnc`;
> `fleen-run/src/lib.rs` embeds them via `include_bytes!` as `EMBEDDED_FLNC` (referenced
> by the binary so the payload is linked). Unit tests in `lib.rs` assert (1) the
> embedded bytes equal a direct `fleen_compiler::compile` + `to_bytes` output, (2) they
> equal an independently produced on-disk `.flnc` output, and (3) the embedded bytes
> decode via `from_bytes` and pass `fleen_verify::verify`. `tests/cli.rs` remains green;
> zero changes to compiler, VM, verifier or bytecode. `cargo test -p fleen-run`, `cargo
> clippy --workspace --all-targets -- -D warnings` and `cargo fmt --all -- --check` green.
>
> **Review follow-up**: removed the premature S-T07 runtime FLNC-header guard from
> `main.rs` (kept a link-only reference to the embedded payload) and made the on-disk
> `.flnc` comparison test compile/write/read an independent `.flnc` file instead of
> comparing the build artifact to itself.

### S-T07 — Runtime unpack + execute (done, 2026-12-28)
At runtime, unpack embedded bytecode to a temporary directory (or load in memory) and execute via `fleen-vm`. Support `--temp-dir` override and cleanup.

**Acceptance**: `fleen-run` executes a non-trivial `.fln` (loops, shape calls) from a temp directory without source files on disk.

> **Closure record (2026-12-28)**: `fleen-run/src/lib.rs` adds `unpack_embedded_to(base_dir)`
> which writes `EMBEDDED_FLNC` to `<base>/fleen-run-<pid>-<seq>/program.flnc` and returns an
> `UnpackedBytecode` RAII guard (`Drop` removes only that subdirectory; `cleanup(self)`
> removes it immediately). CLI `<file.fln>` is now optional and `--temp-dir <DIR>` overrides
> the unpack base directory (default `std::env::temp_dir()`). No-arg `fleen-run` unpacks,
> reads back, decodes (`from_bytes`), verifies (`fleen-verify`) and executes via
> `Vm::with_args`, then explicitly cleans up before `process::exit` (instead of exiting
> inside the VM match, so cleanup also runs on error / `std.os.exit` codes; cleanup IO
> failure reports an actionable diagnostic and maps a 0 result to exit 2). Passing
> `<file.fln>` keeps the S-T05 compile → verify → execute path unchanged (`--temp-dir`
> is documented via `--help` as applying only to embedded unpacking). Embedded mode
> runs the non-trivial loop + shape fixture (`standalone_run.fln`, stdout `15\n`) with
> no `.fln` source on disk (verified from an empty cwd). Tests: 2 new lib unit tests +
> 4 new CLI integration tests covering empty-cwd execution + `TMPDIR` cleanup,
> `--temp-dir` override + post-run cleanliness, `--temp-dir` + `--quiet`, and unusable
> `--temp-dir` (a regular file) exiting 2 — the latter together with the lib unpack
> test proves `--temp-dir` is genuinely consulted. PLAN D5 as-built note, SPEC §1 and
> `lang_docs/0.1.2/{en,zh}/19-standalone.md` §19.2–19.3 synced. Zero changes to
> compiler, VM, verifier or bytecode.

### S-T08 — Standalone e2e + docs
Add e2e fixtures for standalone execution; update `CHANGELOG.md [0.1.2]` and `lang_docs/0.1.2/{en,zh}/`.

**Acceptance**: e2e standalone fixtures pass; docs and changelog in place; `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check` all green.

---

**1 card open** (release/CI: tag, six archives, version bump — deferred to the 0.1.2 release board).
