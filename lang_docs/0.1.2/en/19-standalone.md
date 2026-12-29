# 19 · Standalone Executable (0.1.2)

0.1.2 adds a standalone execution path through the `fleen-run` crate. It has two modes: a one-step source runner (`fleen-run <file.fln>`) and an embedded-bytecode mode (`fleen-run --embedded`) that runs bytecode compiled and embedded at build time via a Fleen VM linked into the binary.

This is a packaging/deployment layer over the existing compiler, verifier and VM, not a language change: no new opcodes, no `FieldTypeTag` changes, no table changes, and bytecode stays at the content-driven **v10** baseline. The standalone work (S-T05–S-T08) leaves `fleen-compiler`, `fleen-vm` and `fleen-verify` unchanged (the shape work in S-T01–S-T04 extended `fleen-compiler`).

> **Status: implemented on master (S-T05–S-T08).** Release packaging (version bump, tag, archives) is handled separately by the 0.1.2 release board. 0.1.x is not a semver stability promise — 1.0.0 is.

## 19.1 `fleen-run` CLI and source mode

`fleen-run` depends on `fleen-compiler`, `fleen-vm` and `fleen-verify`. In source mode it compiles a `.fln` file, statically verifies the resulting bytecode with `fleen-verify` (bytecode is never executed before passing verification), and runs it through the Fleen VM in one step:

```bash
cargo run -p fleen-run -- path/to/program.fln
# or after `cargo build -p fleen-run`:
target/debug/fleen-run path/to/program.fln
```

CLI flags and arguments:

- `--quiet` — suppress program stdout (diagnostics still go to stderr).
- `--no-color` — disable ANSI color in diagnostics.
- `-- <program_args>` — trailing arguments after `--` are passed to the program and returned by `std.os.args()` (without `argv[0]`). Without `--`, extra positional arguments are rejected with exit 2.

Source mode only accepts files with the `.fln` extension; it does not take `.flnc` files on the CLI. Flags such as `--quiet` may appear before or after `<file.fln>`. Running bare `fleen-run` with neither `<file.fln>` nor `--embedded` is a usage error (exit 2).

## 19.2 Embedded-bytecode mode

### Build-time embedding (as built in S-T06)

- `fleen-run/build.rs` compiles the source file named by `EMBEDDED_SOURCE` with `fleen_compiler::compile` and writes `codegen::to_bytes` output to `$OUT_DIR/embedded.flnc`. In this repo `EMBEDDED_SOURCE` is `../tests/e2e/valid/standalone_run.fln` (a non-trivial loop + shape program), so `cargo build` emits `cargo:rerun-if-changed` for that source.
- `fleen-run/src/lib.rs` embeds the serialized bytecode into the crate and binary via `include_bytes!` as `pub const EMBEDDED_FLNC: &[u8]`, and exposes `EMBEDDED_SOURCE` (the source path relative to the `fleen-run` crate root / `CARGO_MANIFEST_DIR`, e.g. `../tests/e2e/valid/standalone_run.fln` — not relative to the repository root). Unpacking is internal to the binary (`src/unpack.rs`); there is no public unpack library API.

To package a different program with the stock crate today, point `EMBEDDED_SOURCE` in `fleen-run/build.rs` at your `.fln` file and run `cargo build --release -p fleen-run`. The resulting `target/release/fleen-run` binary carries your compiled bytecode and the Fleen VM, and can be copied to another machine and run without a Fleen source file or toolchain. `--embedded` never reads a source path from the command line. (A general `fleen-run build app.fln -o app` packager CLI is not part of this cut.)

### Runtime execution (as built in S-T07)

Run embedded mode with:

```bash
fleen-run --embedded [--temp-dir DIR] [--quiet] [--no-color] [-- <program_args>]
```

At runtime, `--embedded`:

1. Unpacks `EMBEDDED_FLNC` to `<base>/fleen-run-<pid>-<nanos>-<seq>/program.flnc`, where `<base>` is the `--temp-dir` override if given and otherwise `std::env::temp_dir()` (respecting `TMPDIR` on Unix). The per-run subdirectory is created with mode `0700` on Unix and a unique name so concurrent runs do not collide.
2. Reads the unpacked `.flnc` back from disk, decodes it with `from_bytes`, runs `fleen_verify::verify`, and executes it with `Vm::with_args(...).with_quiet(...)`. No `.fln` source file is needed on disk, and the working directory does not need to contain source files.
3. Explicitly cleans up the per-run subdirectory before exiting. Removal uses `symlink_metadata` (never follows symlinks) and removes only that subdirectory — never `<base>` itself or pre-existing entries inside `<base>`. A RAII guard (`Drop`) also retries cleanup if it has not yet succeeded.

`--temp-dir DIR` selects the **base** directory for per-run unpack subdirectories; it may be an existing directory (its pre-existing contents are preserved and the directory itself is never deleted) or a path `fleen-run` can create. If `--temp-dir` points at a regular file or otherwise cannot hold the unpack directory, `fleen-run` reports an actionable IO error on stderr and exits 2.

## 19.3 Mode combinations and exit codes

| Invocation | Result |
|------------|--------|
| `fleen-run <file.fln>` | Source mode: compile → verify → run |
| `fleen-run --embedded [--temp-dir DIR]` | Embedded mode: unpack → decode → verify → run → clean up |
| bare `fleen-run` | Usage error, exit 2 |
| `--embedded` together with `<file.fln>` | Usage error (flag conflict), exit 2 |
| `--temp-dir` without `--embedded`, or with `<file.fln>` | Usage error, exit 2 (the base directory is not created) |

Exit-code contract (matching `fleen-vm`):

- **0** — program ran to completion without error.
- **1** — compile error, `.flnc` decode error, static verification failure, or runtime failure (with a diagnostic on stderr).
- **2** — usage / IO error (missing or non-`.fln` input file, invalid CLI mode/flag combination, failed temp-dir unpack or read of the unpacked `.flnc`).
- **`std.os.exit(code)`** — passes `code` straight through as the process exit code with no runtime diagnostic (for example `std.os.exit(3)` exits 3).

If cleanup of the unpack directory fails after execution (for example because the base directory became read-only), `fleen-run` prints a warning on stderr naming the leftover directory for manual removal (and `Drop` retries once), without overriding the program's exit code.

## 19.4 Fixtures and coverage

- `tests/e2e/valid/standalone_run.fln` — loop + `Show` shape dot call (stdout `15`); this is the crate's embedded payload.
- `tests/e2e/valid/standalone_shape_bounds.fln` — bounded generics `[T: Show]` / `[T: Double]`, parameterized shape `Eq[T]`, and range loop.
- `tests/e2e/valid/standalone_os_args.fln` — `std.os.args()` iteration; works with zero trailing args (`argc=0` in the shared matrix) and with `-- <program_args>`.
- `fleen-run/tests/standalone_e2e.rs` runs all `tests/e2e/valid/standalone_*.fln` fixtures through `fleen-run` against `.expected`, checks `--embedded` stdout against the `EMBEDDED_SOURCE` `.expected` pin in an isolated environment, and covers invalid shape errors and `--temp-dir` pre-existing entry safety. `fleen-run/tests/cli.rs` pins the flag, mode, cleanup-failure and exit-code contracts, and `fleen-vm/tests/e2e.rs` runs the same `valid/` fixtures on `fleen-vm`.
