# Fleen 0.1.2 · Shape & Standalone Reference

This document covers the 0.1.2 additions to the Fleen programming language on top of 0.1.1. For the full language reference, see [0.1.1](../../0.1.1/en/README.md) and the chapters it links.

> **Status: in progress.** 0.1.x is not a semver stability promise — 1.0.0 is. The released language is still 0.1.0 until the `v0.1.2` release pipeline completes.

Key additions planned for 0.1.2:

- **Shape system** (bounded polymorphism): `shape` declarations, `conform` implementations, type-parameter bounds `[T: Show]`, and dot method calls `x.show()`. See [18 Shapes](18-shapes.md).
- **Standalone executable** (`fleen-run`): compile a `.fln` file to bytecode, embed it into a single binary, and execute it via the Fleen VM at runtime. See [19 Standalone](19-standalone.md).

**Bytecode stays at the content-driven v10 baseline** — zero new opcodes, zero `FieldTypeTag` changes, zero table changes, zero `fleen-verify` / `fleen-vm` changes. No breaking set: `shape` and `conform` are new reserved keywords; `x.show()` is a new expression form that was previously a parse error.
