# Fleen 0.1.1 · Generics Language Reference

This is the complete reference for the Fleen programming language 0.1.1, covering all syntax and features implemented by the current toolchain. It is organized by syntax category, with examples for each construct. See the [Appendix](15-appendix.md) for the reserved-word table, operator precedence, and runtime errors.

> **Status: in progress.** 0.1.x is not a semver stability promise — 1.0.0 is. The released language is still 0.1.0 until the `v0.1.1` release pipeline completes.

Key addition since 0.1.0 — **generics** (complete rules in [17 Generics](17-generics.md)): unconstrained generic functions `func id<T>(x: T): T` and parameterized structs `struct Pair<A, B>`; call-site type arguments in square brackets `id[int](42)` / `id[int]`, argument-driven inference, and `Pair[int, string] { … }` literals; per-instance ownership verdicts (D6) and compile-time monomorphization capped at 256 instances per scheme and 1024 per module (D8). **Zero bytecode change**: no new opcodes, `FieldTypeTag` values, or tables, and no bytecode version bump; 0.1.1 adds no reserved words and has an empty breaking set relative to 0.1.0.

Key additions/changes since 0.0.11 — the four 0.1.0 boards: **tuples** `(T₁, …, Tₙ)` with positional field access `t.i`, tuple patterns, and `(a, b) = expr;` destructuring statements (ch. 01 §1.4, ch. 04 §4.15, ch. 06 §6.3/§6.4/§6.8); **map mutable writes and iteration** — `m[k] = v` in-place upsert statements and `std.map.entries(m)` for `for (k, v) in std.map.entries(m)` (ch. 05 §5.9, ch. 13 §13.12); **string escapes and intrinsics** — `\0` / `\b` / `\f` / `\uXXXX` and `std.str.substring` / `slice` / `chars` (ch. 01 §1.4, ch. 13 §13.2); **channel `close` and `select`** — `std.concurrent.close(ch)`, the `unit` EOF sentinel on `channel<unit>`, and `select { when … [otherwise] }` (ch. 11 §11.5/§11.6). **Bytecode v10, content-driven** — eight new opcodes (`MapSet` 0xA6, `TupleNew` 0xA7, `TupleGet` 0xA8, `TupleIs` 0xA9, `TuplePayload` 0xAA, `MapSetGlobal` 0xAB, `ChanClose` 0xCF, `Select` 0xD0) and `FieldTypeTag::Tuple = 14`; a module is v10 only when it encodes an opcode of the v10 trigger set, so every other module keeps its 0.0.11 version.

Breaking set: **`select` becomes a reserved word** — a program with a binding, function, struct, enum, or module-local item named `select` must rename it. Four escapes (`\0` `\b` `\f` `\uXXXX`) become valid instead of `InvalidEscape`; `\xHH` is not added. `close` remains an ordinary identifier (`std.concurrent.close`). 0.1.x is not a semver stability promise; 1.0.0 is.

Historical additions: **the `map[K, V]` type, `map { k -> v }` literals, `m[k]` access and the `std.map` eight-helper batch** (0.0.11, ch. 01/04/05/13), **string interpolation `"${expr}"` + the `\$` escape**, `Result` declared in std with the non-shadowable prelude trio (0.0.10, ch. 01/05/09/13), **`break` / `continue`**, zero-payload variant patterns + joint coverage, Result-`choose` `otherwise`, the std.str batch (0.0.9, ch. 02/06/09/13), **per-file feature flags `#feature curry`**, two-part curried declarations, curried arrow types, implicit partial application (0.0.8, ch. 01/04/07/08), **parameterized enums `enum Option<T>`** and recursive patterns (0.0.7, ch. 04/06), **`enum` tagged unions** (0.0.6, ch. 04/06), **`unsafe`/`trusted` and pointers `ptr<T>`/`addr`/`deref_ptr`** (0.0.5, ch. 16), and array library `std.arr.concat`/`flatten` plus `foldl`/`foldr` (ch. 13).

## Contents

| Chapter | Topic |
|---------|-------|
| [01 Lexical Structure](01-lexical-structure.md) | Comments, identifiers, reserved words (**`map`, 0.0.11; `select`, 0.1.0**), literals (**tuple literals and four new escapes, 0.1.0**), string interpolation `"${expr}"` + the `\$` escape (0.0.10), the `#feature` header directive (0.0.8) |
| [02 Statements and Semicolons](02-statements-and-semicolons.md) | Statement forms (`break` / `continue`, 0.0.9; **destructuring, 0.1.0**), semicolon rules, ASI |
| [03 Variables and Assignment](03-variables-and-assignment.md) | Bindings, `const`, type annotations, assignment, shadowing |
| [04 Types](04-types.md) | All types: primitives, arrays, structs, enums and type parameters (0.0.7), **`map[K, V]` (0.0.11)**, **tuples `(T₁, …, Tₙ)` (0.1.0)**, Range, box, ref, Result (declared in std, 0.0.10), Future, channel, ptr, function types (curried arrow spelling, 0.0.8) |
| [05 Operators](05-operators.md) | Arithmetic, comparison, logic, `as`, unary/suffix operators (**map lookup `m[k]`, 0.0.11; tuple field `t.i` and map write `m[k] = v`, 0.1.0**), pointer operators |
| [06 Control Flow](06-control-flow.md) | `if`/`elif`/`else`, `while`, `for` (**`(k, v)` loop patterns over `std.map.entries`, 0.1.0**; no `for` over a map), `break` / `continue` (0.0.9), `choose` (exhaustive `Result` and `enum`, recursive patterns incl. **tuples**, 0.1.0), **destructuring binding/assignment** |
| [07 Functions](07-functions.md) | Declarations, two-part curried declarations (0.0.8), parameters, return values, implicit partial application (0.0.8), function values |
| [08 Ownership](08-ownership.md) | Copy vs owned (**maps are always owned, 0.0.11; tuples by element, 0.1.0**), partial-application capture semantics (0.0.8), `move`, `clone`, `box`/`deref`, `ref`, async/pointer boundaries |
| [09 Error Handling](09-error-handling.md) | `Result` (declared in std; the prelude trio `Ok`/`Err`/`Result` non-shadowable, 0.0.10), `Ok`/`Err`, `?`, **map lookups are `Result[V, string]` (0.0.11)**, handling `Result` with `choose` (`otherwise` and general arms, 0.0.9) |
| [10 Async and Await](10-async-await.md) | `async func`, `Future<T>`, `await`, `await?`, executor, timers |
| [11 Channels](11-channels.md) | `channel<T>`, `send`, `recv`, `split`, **`std.concurrent.close` + `unit` EOF sentinel + `select` (0.1.0)** |
| [12 Modules](12-modules.md) | `import`, `pub`, visibility, resolution |
| [13 Standard Library](13-standard-library.md) | Every std module and function (**`std.map.entries`, `std.str.substring`/`slice`/`chars`, `std.concurrent.close`, 0.1.0**; `std.map` eight-helper batch, 0.0.11; `std.result` and the prelude trio, 0.0.10; the 0.0.9 std.str batch) |
| [14 Projects and flint](14-projects-and-flint.md) | Project layout, `flint.toml`, `flint` commands, tests |
| [15 Appendix](15-appendix.md) | Reserved words, operator precedence, errors (**0.1.0 tuple / map write / select diagnostics, v10 verify error**), version notes |
| [16 Unsafe and Pointers](16-unsafe-and-pointers.md) | `unsafe`/`trusted`, `ptr<T>`, `addr`, `deref_ptr` (0.0.5) |
| [17 Generics](17-generics.md) | **0.1.1**: `func f<T>` / `struct S<A, B>`, `[...]` call and literal type arguments, inference, per-instance ownership, monomorphization and D8 caps, zero bytecode change, D13 curried-generics deferral |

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
