# Fleen 0.1.2 · Shape & Standalone Language Reference

This is the complete reference for the Fleen programming language 0.1.2, covering all syntax and features implemented by the current toolchain. It is organized by syntax category, with examples for each construct. See the [Appendix](15-appendix.md) for the reserved-word table, operator precedence, and runtime errors.

> **Status: released in 0.1.2 (the `v0.1.2` tag).** 0.1.x is not a semver stability promise — 1.0.0 is.

Key additions since 0.1.1 — **the shape system and the standalone executable** (complete rules in [18 Shapes](18-shapes.md) and [19 Standalone](19-standalone.md)): `shape` declarations, `conform <Target> <Shape>[<Args>]` implementations, type-parameter bounds `[T: Show]`, and dot method calls `x.show()` (D1–D4); the new `fleen-run` crate runs a `.fln` source in one step (`fleen-run <file.fln>`), or embeds compiled bytecode at build time and unpacks and executes it from a private temporary directory (`fleen-run --embedded [--temp-dir DIR]`, D5). **Zero bytecode change**: no new opcodes, `FieldTypeTag` values, or tables, and no bytecode version bump — the baseline stays content-driven v10.

Breaking set: **`shape` and `conform` become reserved words** — a program with a binding, function, struct, enum, or module-local item named `shape` or `conform` must rename it. `x.show()` is a new expression form previously a parse error.

Key additions since 0.1.0 — **generics** (complete rules in [17 Generics](17-generics.md)): unconstrained generic functions `func id<T>(x: T): T` and parameterized structs `struct Pair<A, B>`; call-site type arguments in square brackets `id[int](42)` / `id[int]`, argument-driven inference, and `Pair[int, string] { … }` literals; per-instance ownership verdicts (D6) and compile-time monomorphization capped at 256 instances per scheme and 1024 per module (D8). **Zero bytecode change**; 0.1.1 adds no reserved words.

Historical additions: the four 0.1.0 boards (tuples, mutable map write + `std.map.entries`, string escapes + `std.str` intrinsics, channel `close` + `select`, bytecode v10); the `map[K, V]` type + `std.map` batch (0.0.11); string interpolation `"${expr}"` + `\$` and `Result` declared in std with the non-shadowable prelude trio (0.0.10); `break` / `continue`, zero-payload variant patterns + joint coverage, Result-`choose` `otherwise`, the std.str batch (0.0.9); per-file feature flags `#feature curry`, two-part curried declarations, curried arrow types, implicit partial application (0.0.8); parameterized enums `enum Option<T>` and recursive patterns (0.0.7); `enum` tagged unions (0.0.6); `unsafe`/`trusted` and pointers `ptr<T>`/`addr`/`deref_ptr` (0.0.5); array library `std.arr.concat`/`flatten` plus `foldl`/`foldr` (ch. 13).

## Contents

| Chapter | Topic |
|---------|-------|
| [01 Lexical Structure](01-lexical-structure.md) | Comments, identifiers, reserved words (**`shape`, `conform`, 0.1.2**; `map`, 0.0.11; `select`, 0.1.0), literals, string interpolation `"${expr}"` + the `\$` escape (0.0.10), the `#feature` header directive (0.0.8) |
| [02 Statements and Semicolons](02-statements-and-semicolons.md) | Statement forms (`break` / `continue`, 0.0.9; destructuring, 0.1.0), semicolon rules, ASI |
| [03 Variables and Assignment](03-variables-and-assignment.md) | Bindings, `const`, type annotations, assignment, shadowing |
| [04 Types](04-types.md) | All types: primitives, arrays, structs, enums and type parameters (0.0.7), `map[K, V]` (0.0.11), tuples `(T₁, …, Tₙ)` (0.1.0), Range, box, ref, Result (declared in std, 0.0.10), Future, channel, ptr, function types (curried arrow spelling, 0.0.8) |
| [05 Operators](05-operators.md) | Arithmetic, comparison, logic, `as`, unary/suffix operators (map lookup `m[k]`, 0.0.11; tuple field `t.i` and map write `m[k] = v`, 0.1.0), pointer operators |
| [06 Control Flow](06-control-flow.md) | `if`/`elif`/`else`, `while`, `for` (`(k, v)` loop patterns over `std.map.entries`, 0.1.0; no `for` over a map), `break` / `continue` (0.0.9), `choose` (exhaustive `Result` and `enum`, recursive patterns incl. tuples, 0.1.0), destructuring binding/assignment |
| [07 Functions](07-functions.md) | Declarations, two-part curried declarations (0.0.8), parameters, return values, implicit partial application (0.0.8), function values |
| [08 Ownership](08-ownership.md) | Copy vs owned (maps always owned, 0.0.11; tuples by element, 0.1.0), partial-application capture semantics (0.0.8), `move`, `clone`, `box`/`deref`, `ref`, async/pointer boundaries |
| [09 Error Handling](09-error-handling.md) | `Result` (declared in std; the prelude trio `Ok`/`Err`/`Result` non-shadowable, 0.0.10), `Ok`/`Err`, `?`, map lookups are `Result[V, string]` (0.0.11), handling `Result` with `choose` (`otherwise` and general arms, 0.0.9) |
| [10 Async and Await](10-async-await.md) | `async func`, `Future<T>`, `await`, `await?`, executor, timers |
| [11 Channels](11-channels.md) | `channel<T>`, `send`, `recv`, `split`, `std.concurrent.close` + `unit` EOF sentinel + `select` (0.1.0) |
| [12 Modules](12-modules.md) | `import`, `pub`, visibility, resolution |
| [13 Standard Library](13-standard-library.md) | Every std module and function (`std.map.entries`, `std.str.substring`/`slice`/`chars`, `std.concurrent.close`, 0.1.0; `std.map` eight-helper batch, 0.0.11; `std.result` and the prelude trio, 0.0.10; the 0.0.9 std.str batch) |
| [14 Projects and flint](14-projects-and-flint.md) | Project layout, `flint.toml`, `flint` commands, tests |
| [15 Appendix](15-appendix.md) | Reserved words, operator precedence, errors, version notes |
| [16 Unsafe and Pointers](16-unsafe-and-pointers.md) | `unsafe`/`trusted`, `ptr<T>`, `addr`, `deref_ptr` (0.0.5) |
| [17 Generics](17-generics.md) | **0.1.1**: `func f<T>` / `struct S<A, B>`, `[...]` call and literal type arguments, inference, per-instance ownership, monomorphization and D8 caps, zero bytecode change, D13 curried-generics deferral |
| [18 Shapes](18-shapes.md) | **0.1.2**: `shape` declarations, `conform` implementations, type-parameter bounds `[T: Show]`, dot method calls `x.show()`, bounded polymorphism without an `impl` keyword |
| [19 Standalone](19-standalone.md) | **0.1.2**: `fleen-run` one-step `.fln` runner and `--embedded [--temp-dir DIR]` unpack-and-execute path, `0700` temp directory, exit codes |

## Running a Fleen program

Source files use the `.fln` extension.

```bash
# Compile and run a single file
cargo fln hello.fln

# Compile and run a project (a module tree)
cargo fln --project myproj

# Run via the flint package manager
cd myproj
flint run
```

A minimal program:

```fleen
// hello.fln
import std.io;

func main() {
    std.io.println("Hello, Fleen");
}
```

```text
$ cargo fln hello.fln
Hello, Fleen
```
