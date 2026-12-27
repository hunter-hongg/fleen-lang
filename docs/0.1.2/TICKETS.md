# 0.1.2 — The Shape & Standalone Release (Tickets)

> Companion to `docs/0.1.2/PLAN.md`. One card = one unit of work, closed with
> tests. Decisions D1–D5 are **settled at planning level** (PLAN §1); a card
> may reopen one only by adding a new decision entry to `PLAN.md`, not by
> editing it silently.
>
> **Status**: S-T01–S-T03 implemented and green (commits `a8a2f3b`, `d24530e`); **S-T04**
> fixtures verified on master (2026-12-27, `cargo test --workspace` green); S-T05–S-T08 open
> (standalone executable).
>
> **Posture reminder**: zero new opcodes, zero `FieldTypeTag` changes, zero
> table changes, zero `fleet-verify` / `fleet-vm` changes; bytecode stays
> content-driven v10 (PLAN §4). Standalone is a new `fleet-run` crate that
> packages existing compiler + VM output.

---

## Shape system (S-T01–S-T04)

### S-T01 — Shape parser
Parse `shape Show { func show(self): string; }` declarations and
`conform int Show { ... }` implementations. Add `shape` and `conform` as
reserved keywords. Extend EBNF in `docs/SYNTAX.ebnf`.

**Acceptance**: `cargo test -p fleet-compiler` parser tests pass; `shape`/`conform` lex as keywords; invalid shape syntax reports clean parse errors.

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

### S-T05 — `fleet-run` crate skeleton
New workspace member `fleet-run` depending on `fleet-compiler` + `fleet-vm`. CLI: `fleet-run <file.fln>` compiles and executes in one step.

**Acceptance**: `cargo build -p fleet-run` compiles; `fleet-run examples/0.0.1/hello.fln` prints `Hello, world!`.

### S-T06 — Bytecode embed
Embed compiled `.fln` bytecode into the `fleet-run` binary via `include_bytes!` (build script or `build.rs`). Verify the embedded bytecode matches a direct `fleet-compiler` output.

**Acceptance**: unit test compares embedded bytes to on-disk `.flnc` output.

### S-T07 — Runtime unpack + execute
At runtime, unpack embedded bytecode to a temporary directory (or load in memory) and execute via `fleet-vm`. Support `--temp-dir` override and cleanup.

**Acceptance**: `fleet-run` executes a non-trivial `.fln` (loops, shape calls) from a temp directory without source files on disk.

### S-T08 — Standalone e2e + docs
Add e2e fixtures for standalone execution; update `CHANGELOG.md [0.1.2]` and `lang_docs/0.1.2/{en,zh}/`.

**Acceptance**: e2e standalone fixtures pass; docs and changelog in place; `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check` all green.

---

**2 cards open** (release/CI: tag, six archives, version bump — deferred to the 0.1.2 release board).
