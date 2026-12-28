# 19 · Standalone Executable (0.1.2, planned)

0.1.2 adds a standalone execution path so a Fleen program can be packaged and run without invoking the compiler/VM commands separately.

> **Status: in progress.** The packaging shape below is settled at planning level (PLAN D5) but the implementation is landing card by card.

## 19.1 `fleen-run`

The `fleen-run` workspace crate depends on `fleen-compiler`, `fleen-vm` and `fleen-verify`. It compiles, verifies and executes a `.fln` source in one step:

```bash
cargo run -p fleen-run -- path/to/program.fln
```

The command compiles the source, statically verifies the resulting bytecode, and runs it through the Fleen VM. The `.fln` path mirrors the `fleen-vm` driver: `--quiet`, `--no-color`, `-- <program_args>`, `.fln`-only input, and the 0/1/2 exit-code contract plus `std.os.exit` pass-through.

## 19.2 Embedded-bytecode mode

`fleen-run` also embeds a compiled `.flnc` payload at build time (`build.rs` + `include_bytes!`). Running `fleen-run` with **no positional file** unpacks the embedded bytecode and executes it on the Fleen VM without invoking the compiler:

```bash
cargo run -p fleen-run
cargo run -p fleen-run -- --temp-dir /tmp/my-fleen-tmp
```

This is a packaging/deployment concern, not a language change: no new opcodes, no `FieldTypeTag` changes, no table changes, and no bytecode version bump.

## 19.3 Runtime notes

- The VM runs the embedded bytecode the same way it runs a normal `.flnc` module (decode → static verify → execute).
- Embedded mode unpacks the payload into a fresh `fleen-run-<pid>-<seq>` subdirectory under the system temp dir (or under `--temp-dir <DIR>` when given) and removes that subdirectory after execution.
- The standalone embedded path does not require `.fln` source files to be present on disk at runtime.
