# 19 · Standalone Executable (0.1.2, planned)

0.1.2 adds a standalone execution path so a Fleen program can be packaged and run without invoking the compiler/VM commands separately.

> **Status: in progress.** The packaging shape below is settled at planning level (PLAN D5) but the implementation is landing card by card.

## 19.1 `fleen-run`

The `fleen-run` workspace crate depends on `fleen-compiler`, `fleen-vm` and `fleen-verify`. It compiles, verifies and executes a `.fln` source in one step:

```bash
cargo run -p fleen-run -- path/to/program.fln
```

The command compiles the source, statically verifies the resulting bytecode, and runs it through the Fleen VM. The CLI mirrors the `fleen-vm` `.fln` driver: `--quiet`, `--no-color`, `-- <program_args>`, `.fln`-only input, and the 0/1/2 exit-code contract plus `std.os.exit` pass-through.

## 19.2 Embedded-bytecode mode

For a standalone binary, the compiled `.fln` bytecode is embedded at build time (via `include_bytes!` or an equivalent build script). At runtime the binary unpacks or loads the embedded bytecode and executes it via `fleen-vm`.

This is a packaging/deployment concern, not a language change: no new opcodes, no `FieldTypeTag` changes, no table changes, and no bytecode version bump.

## 19.3 Runtime notes

- The VM runs the embedded bytecode the same way it runs a normal `.flnc` module.
- Temporary extraction (when used) should support a `--temp-dir` override and clean up after execution.
- The standalone path does not require source files to be present on disk at runtime.
