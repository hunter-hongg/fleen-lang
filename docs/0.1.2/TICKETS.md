# 0.1.2 — The Shape & Standalone Release (Tickets)

> Companion to `docs/0.1.2/PLAN.md`. One card = one unit of work, closed with
> tests. Decisions D1–D5 are **settled at planning level** (PLAN §1); a card
> may reopen one only by adding a new decision entry to `PLAN.md`, not by
> editing it silently.
>
> **Status**: S-T01–S-T03 implemented and green (commits `a8a2f3b`, `d24530e`); **S-T04**
> fixtures verified on master (2026-12-27, `cargo test --workspace` green); **S-T05**
> implemented (2026-12-27); **S-T06** implemented (2026-12-27); **S-T07** implemented
> (2026-12-28); **S-T08** implemented (2026-12-28, standalone e2e + docs). All
> S-T01–S-T08 cards are closed.
>
> **Posture reminder**: zero new opcodes, zero `FieldTypeTag` changes, zero
> table changes, zero `fleen-verify` / `fleen-vm` changes; bytecode stays
> content-driven v10 (PLAN D5 **Locks**). Standalone is a new `fleen-run` crate that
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

> **Closure record (2026-12-28, updated after S-T07 review)**: binary-internal
> `fleen-run/src/unpack.rs` adds `unpack_embedded_to(base_dir)` writing `EMBEDDED_FLNC`
> to `<base>/fleen-run-<pid>-<nanos>-<seq>/program.flnc` inside a `0700` subdirectory and
> returning a `pub(crate)` `UnpackedBytecode` RAII guard (`Drop` removes only that
> subdirectory via `symlink_metadata`-guarded removal; never `base_dir`). Embedded
> mode is invoked explicitly via `fleen-run --embedded [--temp-dir <DIR>]`; bare
> `fleen-run` (no `<file.fln>`) still exits 2 per S-T05, and `--temp-dir` without
> `--embedded` or together with `<file.fln>` exits 2. Embedded mode unpacks, reads
> back, decodes (`from_bytes`), verifies (`fleen-verify`) and executes via the shared
> crate-internal `verify_and_run` (`Vm::with_args`), then explicitly cleans up before
> `process::exit`. Exit codes (`0` / `1` / `2` + `std.os.exit` pass-through) are
> preserved on success, runtime error and `std.os.exit` paths; cleanup IO failure
> prints an actionable stderr warning (with manual-removal path) and retries once via
> `Drop` (`cleaned` set only on success) without overriding the program exit code.
> Embedded mode runs the non-trivial loop + shape fixture (`standalone_run.fln`,
> stdout `15\n`). Tests cover: unpack bytes / `0700` mode / drop + explicit cleanup /
> symlink-safe removal / cleanup-failure `Drop` retry (unit); executing from the
> unpacked file under a custom base, exit-code preservation `[0, 1, 3, 42]` on
> cleanup, cleanup-failure exit-code preservation, and bad `.flnc` read/decode exit
> codes, and disk-backed `run_unpacked` + cleanup on real VM runtime error (exit 1)
> and `std.os.exit(3)` modules (unit); isolated copied binary with cleared env in an empty cwd + `TMPDIR`
> cleanup, `--temp-dir` override + cleanliness, `--temp-dir` + `--quiet`, unusable
> `--temp-dir` exiting 2, and invalid/missing CLI mode combinations exiting 2 (CLI
> integration). PLAN D5 as-built note and SPEC §1 synced; `lang_docs/0.1.2` chapter
> updates deferred to S-T08. Zero changes to compiler, VM, verifier or bytecode.
>
> **Review follow-up (2026-12-28)**:
> - S-T05 "re-evaluate duplicated driver code at S-T06/S-T07": re-evaluated and
>   **deliberately kept in `fleen-run`**. The `verify` + `Vm::run` block inside
>   `fleen-run` is factored into one crate-internal `verify_and_run` used by both
>   `.fln` and `--embedded` paths; cross-crate extraction with `fleen-vm` is not done
>   here because 0.1.2's posture lock forbids changes to `fleen-vm`. Revisit only if a
>   future board lifts that lock and adds a shared driver crate.
> - Removed premature public library unpack API (`lib.rs` exports unchanged from S-T06),
>   reverted early `lang_docs` edits (owned by S-T08), and synced `Cargo.toml` /
>   `tests/cli.rs` descriptions with the two-mode CLI.

### S-T08 — Standalone e2e + docs (done, 2026-12-28)
Add e2e fixtures for standalone execution; update `CHANGELOG.md [0.1.2]` and `lang_docs/0.1.2/{en,zh}/`.

**Acceptance**: e2e standalone fixtures pass; docs and changelog in place; `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check` all green.

> **Closure record (2026-12-28)**: added `standalone_shape_bounds.fln` and
> `standalone_os_args.fln` with `.expected` pins under `tests/e2e/valid/` (joining
> the existing embedded `standalone_run.fln`), so the shared `fleen-vm` e2e
> matrix and the new `fleen-run/tests/standalone_e2e.rs` both execute them.
> `standalone_e2e.rs` (5 binary-driven integration tests) checks all
> `standalone_*.fln` fixtures against `.expected` via `fleen-run`, runs a copied
> binary with `--embedded` in an isolated env/cwd and compares stdout to the
> `.expected` pin of `EMBEDDED_SOURCE` (no hardcoded stdout), checks
> `standalone_os_args.fln` with `-- alpha beta gamma`, runs the three `shape_*`
> invalid fixtures expecting `.exit` codes and `.stderr` needles, and verifies
> `--temp-dir` cleanup leaves pre-existing files/subdirectories and the base
> directory untouched. Updated `CHANGELOG.md [0.1.2]` to `Implemented so far`
> covering S-T01–S-T08 as built; rewrote `lang_docs/0.1.2/{en,zh}/19-standalone.md`
> for the as-built two-mode CLI (`<file.fln>` and `--embedded [--temp-dir DIR]`),
> `EMBEDDED_SOURCE` build-time embedding, `0700` per-run unpack + `symlink_metadata`
> cleanup semantics, exit-code table and cleanup-failure behavior; refreshed
> `README.md` and `18-shapes.md` status/planned markers and documented as-built
> bound delimiter/one-bound-per-param rules and same-scope conform symbol
> collision. Synced PLAN D5 (`As built (S-T08)`) and SPEC §1 tree. Zero changes
> to `fleen-compiler`, `fleen-vm`, `fleen-verify`, `fleen-run` runtime code or
> bytecode. `cargo test --workspace`, `cargo clippy --workspace --all-targets
> -- -D warnings` and `cargo fmt --all -- --check` green.
>
> **Review follow-up (2026-12-29)**:
> - Fixed `EMBEDDED_SOURCE` path description: it is relative to the `fleen-run`
>   crate root (`CARGO_MANIFEST_DIR`), not the repo root — corrected in
>   `19-standalone.md` (`en`/`zh`), `fleen-run/src/lib.rs` and `fleen-run/build.rs`
>   doc comments (doc comments only; runtime code unchanged).
> - Corrected `18-shapes.md` (`en`/`zh`) conform-collision note: same shape +
>   same target type hits `DuplicateConform` (``shape `Show` is already
>   implemented for `int` — one `conform` per shape and target type``); same
>   shape + different target types in one scope hits `DuplicateBinding`
>   (``duplicate declaration of `Show.show` in same scope``). Both verified
>   against the resolver and empirically.
> - Scoped `19-standalone.md` / PLAN D5 "compiler unchanged" claims to the
>   standalone work S-T05–S-T08 (`fleen-compiler` was extended by shape S-T01–S-T04).
> - Extracted shared `fleen-run` test helpers into `fleen-run/tests/common/mod.rs`
>   (`run_cli`, `repo_path`, `unique_dir`, `run_embedded_isolated`), removing the
>   duplicated harness between `cli.rs` and `standalone_e2e.rs` (and the
>   `run_run` name); unified `.expected` reading via `read_expected`; fixed
>   `standalone_e2e.rs` header to call `cli.rs` integration-level tests.
> - Fixed stale status/cross-reference rot: `PLAN §4` → `PLAN D5 Locks`, PLAN §2
>   heading `(planned, not started)` updated, and footer changed to `0 cards
>   open in this file` (the release-board card is not in this file).

---

**0 cards open in this file** (release/CI: tag, six archives, version bump — deferred to the 0.1.2 release board and tracked there, not as a card in this file).
