# 15 — Appendix

## 15.1 Reserved words

<!-- decision: 0.0.6 D6 -->

```
func  const  struct  enum  if  elif  else  while  for  in  choose
when  otherwise  return  import  pub  unsafe  trusted
break  continue
box  ref  deref  move  clone  as  true  false
async  await  channel
ptr  addr  deref_ptr
map  select  shape  conform
```

- `return` is reserved but there is no `return` statement.
- `break` and `continue` are reserved since 0.0.9 (chapter 06 §6.5).
- `map` is reserved since 0.0.11 — the `map { k -> v }` literal (chapter 04 §4.13).
- `select` is reserved since 0.1.0 — the `select { when … }` expression (chapter 11 §11.6); programs using it as an identifier must rename. `close` is **not** reserved (`std.concurrent.close`).
- `shape` and `conform` are reserved since 0.1.2 — the shape declaration and implementation forms (chapter 18).
- 0.0.10 added **no reserved words** — its breaking change is lexical: a string literal containing `${` becomes an interpolating string (chapter 01 §1.4).
- `unsafe` and `trusted` are reserved for a future version.
- `Future` is not reserved; only `Future<T>` is recognized in type position.
- Reserved words are legal as module path segments and member names
  (`import std.async;`).

## 15.2 Operator precedence

Lowest to highest:

```
or
and
== !=   < > <= >=
+ - * / %
as
?
box deref move clone  -  !       (unary prefixes)
() [i] .f .i  await  ?           (postfix suffixes; .i = tuple field, 0.1.0)
```

## 15.3 Compile-time error summary

The most common compile errors, with their fixes:

| Error | Cause | Fix |
|-------|-------|-----|
| cannot assign to immutable variable | writing a `const` | declare without `const` if mutability is needed |
| owned value must be transferred explicitly | bare owned variable in a consumption position | write `move x` or `clone x` |
| use of moved value | using a variable after `move` | clone instead of move, or reorder |
| move out of box / array / struct / global | `move deref b`, `move a[i]`, `move p.f`, `move g` | use the copy/clone form |
| type annotation not allowed on assignment | `x: int = v` where `x` exists | remove the annotation |
| shadowing must preserve mutability | inner/outer mutability differs | match the outer mutability or rename |
| unhandled Result | an expression statement discards a `Result` | bind it, use `?`, or `choose` over it |
| `await` applies to a Future | `await` on a non-future | await only `async func` call results |
| ref in async function | `ref` parameter on an `async func` | use an owned or Copy parameter |
| writing a global from async | field/index/qualified write to a global in async code | send the value through a channel |
| channel cannot be cloned | `clone ch` | use `std.concurrent.split(ch)` |
| channel send requires move | owned variable sent bare | write `c.send(move x)` / `c.send(clone x)` |
| UnsupportedCast | an `as` outside the three conversions | convert manually |
| ArgTypeMismatch | non-string `print` argument | add `as string` |
| PrivateAccess | private item reached cross-module | mark the declaration `pub` |
| ModuleNotFound / CircularImport | bad import path / import cycle | fix the path / break the cycle |
| ArrayTypeMismatch / CannotInferArrayType | mixed elements / empty literal | uniform elements / add a type annotation |
| `TypeConstructorNeedsArgs` (0.0.7) | a bare parameterized enum name in type position (bare `Option`) | apply the arguments: `Option<int>` |
| `ArityMismatch` / `ArityMismatchInPattern` (0.0.7) | too many type arguments / pattern payload count mismatch | match the declared parameter/payload count |
| `RecursiveEnum` (0.0.6; 0.0.7 covers parameterized payloads) | an enum (including via type arguments) references itself | break the size cycle with `box` |
| `OrPatternBindingMismatch` (0.0.7) | or-pattern alternatives bind different names/types | bind the same names with the same types |
| `DuplicateBinding` | the same bare *binding* name appears twice in one pattern (`when P(Some(x), Some(x))`) | rename one of the bindings; zero-payload variant references may repeat freely (0.0.9) |
| `BreakOutsideLoop` (0.0.9) | `break` outside a loop body: top level, a loop-free function, or a `choose` arm | move it into the innermost `while`/`for` body of the current function (chapter 06 §6.5) |
| `ContinueOutsideLoop` (0.0.9) | `continue` outside a loop body (same reach as `BreakOutsideLoop`) | same as above |
| `FeatureDirectiveMisplaced` (0.0.8) | a `#feature` directive appears after the first declaration | move `#feature` into the file's header region (chapter 01 §1.5) |
| `UnknownFeature` (0.0.8) | the feature name in `#feature` is not recognized | use only implemented features, e.g. `#feature curry` |
| `DuplicateFeature` (0.0.8) | the same feature is enabled twice in one file | remove the extra `#feature` line |
| `FuncFormForbiddenInCurryFile` (0.0.8) | `func` is used to declare a function in a `#feature curry` file | use a two-part declaration (chapter 07 §7.1.1) |
| `SignatureNeedsFunctionType` (0.0.8) | the signature line does not hold a function type | write an arrow function type, e.g. `add: int -> int -> int` |
| `SignatureWithoutBody` (0.0.8) | a signature line has no matching function body | add a body with the same name and arity |
| `BodyWithoutSignature` (0.0.8) | a body in a flag-on file has no signature line | add the matching signature line |
| `SignatureArityMismatch` (0.0.8) | the signature type's parameter count does not match the body's | align the signature and the body's parameter count |
| `DuplicateParam` (0.0.8) | a parameter name is repeated in the body | rename the duplicate parameter |
| `PubOnCurriedBody` (0.0.8) | `pub` is written on the body of a two-part declaration | move `pub` to the signature line |
| `ModifierOnCurriedBody` (0.0.8) | `async`/`unsafe`/`trusted` is written on the body | move the modifier to the signature line |
| `PartialApplicationDiscarded` (0.0.8) | a partial application appears only as a discarded expression statement | bind it to a name or use its return value (chapter 07 §7.4.1) |
| `ReservedBuiltinName` (0.0.10) | a binding, `const`, parameter, function, struct, or enum is named `Ok`, `Err`, or `Result` | rename it — the prelude trio cannot be shadowed (chapter 09 §9.1) |
| `InterpUnsupportedType` (0.0.10) | a `${expr}` embedded value is not `int` / `float` / `bool` / `string` | stringify explicitly (e.g. a field-wise `as string`) or embed only convertible types (chapter 01 §1.4) |
| `UnclosedInterpolation` (0.0.10) | EOF inside `${…}` — no matching `}` | close the embedded expression before the closing quote |
| `InvalidEscape` (0.0.10; 0.1.0 escapes) | a `\` escape other than the eleven valid ones (chapter 01 §1.4) | use a valid escape; write `\\` for a backslash, `\$` for a dollar, `\uXXXX` with exactly four hex digits |
| `ComplexGlobalInit` | a global initializer is not a simple expression — including an interpolating string (0.0.10) | move the computation into a function body |
| `MapKeyNotComparable` (0.0.11; 0.1.0 tuples) | a `map[K, V]` key type is not in the whitelist `{int, bool, string}` (tuples included) | use a whitelisted key type (deep `==` for other keys arrives with 0.1.1) |
| `EqNotComparable` (0.1.0) | `==` on a tuple — deep equality waits for 0.1.1 | compare fields individually (chapter 04 §4.15) |
| `ToStrUnsupported` (0.1.0) | `as string` on a tuple (tuples do not stringify) | convert the fields individually; `${…}` on a tuple is `InterpUnsupportedType` |
| `TupleIndexOutOfRange` (0.1.0) | a positional tuple index outside `0..n` | use a valid numeric index `t.0`..`t.(n-1)` (chapter 04 §4.15) |
| `TupleFieldNotFound` (0.1.0) | a named field on a tuple, e.g. `t.x` | tuples are positional: use `t.0`, `t.1`, … |
| `TupleNeedsAtLeastTwoElements` (0.1.0) | `(e,)`, `()` in expression position, or a one-element tuple pattern | write at least two comma-separated elements; `(e)` is grouping, `()` is `unit` only in type position |
| `MapValueNotOwned` (0.1.0) | a tuple in a `map` value slot has a non-Copy element | use a tuple whose every element is Copy (chapter 04 §4.13 / §4.15) |
| `DestructureMixedNewExisting` (0.1.0) | a destructuring pattern mixes new and already-bound names | split into a binding statement and an assignment statement (chapter 06 §6.8) |
| `NonExhaustiveDestructure` (0.1.0) | a refutable pattern in a destructuring statement or `for` loop-variable slot | use `choose` for refutable patterns (chapter 06 §6.4 / §6.8) |
| `MapIndexAssignNonPlace` (0.1.0) | `m[k] = v` with a non-bare receiver (`foo()[k]`, `p.m[k]`, `m[k][k2]`) | target a bare local or global binding (chapter 05 §5.9) |
| `MapWriteConsumed` (0.1.0) | a map write's value is consumed (`x = m[k] = v;`) | use the write as its own block tail |
| `MapWriteDiscarded` (0.1.0) | a map write is an unobserved `;` statement (`m[k] = v;`) | make the write the last statement of its block: `{ m[k] = v };` (chapter 05 §5.9) |
| `SelectNonChannelPlace` (0.1.0) | a `select` arm condition is not a bare channel binding | name a local or parameter of type `channel<T>` in `when ch` (chapter 11 §11.6) |
| `SelectArmTypeMismatch` (0.1.0) | a `select` arm body (including `otherwise`) is not `unit`-typed | make the arm body a statement block (chapter 11 §11.6) |
| `V10OpcodeInV1V2V3V4V5V6V7V8V9Module` (0.1.0) | a v10 opcode (`MapSet` / `MapSetGlobal` / tuple / `ChanClose` / `Select` group) appears in a v1–v9 module (verify) | recompile with the 0.1.0 toolchain (bytecode v10, content-driven) |

## 15.4 Runtime error summary

| Error | Cause |
|-------|-------|
| `IndexOutOfRange` | array index outside `0..len` |
| `ChannelDeadlock` | all remaining tasks are blocked on channel operations or a `select` with no `otherwise` that cannot proceed |
| `SendOnClosedChannel` (0.1.0) | `send` attempted on a closed channel (chapter 11 §11.5) |
| `RecvOnClosedChannelTypeMismatch` (0.1.0) | `recv` on a closed-and-drained non-unit `channel<T>` (or a receiver parked at `close`), where `recv` would yield `unit` instead of `T` (chapter 11 §11.5) |
| arithmetic error | e.g. division by zero, `abs` of the minimum `int` |
| awaited future failure | a future that failed re-raises its error at the `await` |

Runtime errors end the program with a non-zero exit code and a message
giving the source location. There is no recovery mechanism.

## 15.5 Version notes

The current toolchain implements all features described in this reference.
For programs written against earlier releases, the reserved-word changes are
the ones to watch:

| Version | New reserved words | Note |
|---------|--------------------|------|
| 0.0.2 | `deref`, `as` | |
| 0.0.3 | `struct`, `for`, `in`, `pub` | |
| 0.0.4 | `async`, `await`, `channel` | programs using these as identifiers need renaming |
| 0.0.6 | `enum` | programs using it as an identifier need renaming |
| 0.0.7 | none (additive) | non-breaking update (D10) |
| 0.0.8 | none (`feature` is not a reserved word) | non-breaking update (D16); `#feature curry` is a header directive recognized by `#` |
| 0.0.9 | `break`, `continue` | programs using them as identifiers need renaming (D4) |
| 0.0.10 | none | the breaking change is lexical, not a reserved word: a string literal containing `${` becomes interpolation (D4) |
| 0.0.11 | `map` | programs using it as an identifier need renaming (D1) |
| 0.1.0 | `select` | programs using it as an identifier need renaming (D29); `close` is not reserved |

Feature availability by release:

| Feature | Since |
|---------|-------|
| core expressions, `func`, `if`/`while`/`choose`, `Result` type | 0.0.1 |
| `move`/`clone`, `box`/`deref`, `ref` parameters, `?`, `Ok`/`Err`, optional semicolons, `as string` | 0.0.2 |
| `struct`, arrays, `for` + Range, modules (`import`/`pub`), the std library, `flint` | 0.0.3 |
| `async`/`await`/`Future<T>`, the executor, `channel<T>` | 0.0.4 |
| `unsafe`/`trusted`, `ptr<T>`/`addr`/`deref_ptr` | 0.0.5 |
| `enum`, `foldl`/`foldr`, `std.arr.concat`/`flatten` | 0.0.6 |
| parameterized `enum Option<T>`, full multi-payload/nested/or patterns, type guards | 0.0.7 |
| `#feature curry`, two-part declarations, curried arrow types, implicit partial application | 0.0.8 |
| `break`/`continue`, zero-payload variant patterns + joint coverage, Result-`choose` `otherwise`, the std.str batch | 0.0.9 |
| string interpolation `"${expr}"`, the `\$` escape, `Result` declared in std (prelude trio, non-shadowable) | 0.0.10 |
| the `map[K, V]` type, `map { k -> v }` literals, `m[k]` access, the `std.map` eight-helper batch | 0.0.11 |
| tuples `(T₁, …, Tₙ)`, tuple patterns, destructuring statements, `m[k] = v` writes, `std.map.entries`, `\0` `\b` `\f` `\uXXXX`, `std.str.substring`/`slice`/`chars`, `std.concurrent.close`, `select` | 0.1.0 |


## 0.12. 0.1.0 notes

- **Tuples** (0.1.0 board A, D1–D12/D34): `(e₁, …, eₙ)` with `n ≥ 2` and
  `(T₁, …, Tₙ)`; `()` is `unit` in type position, `(e)` is grouping. Positional
  access `t.0`, `t.1`, …; `is_copy` is the conjunction of the elements; `==`
  and `as string` are rejected (`EqNotComparable` / `ToStrUnsupported`);
  tuples as map **keys** are rejected, and a tuple as a map **value** requires
  every element to be Copy (`MapValueNotOwned`). Tuples join `choose` patterns
  and the `(a, b) = expr;` destructuring statement.
- **Map writes and iteration** (board B, D13–D17): `m[k] = v` is an in-place
  block-tail upsert statement (no `Result`, no value); `std.map.entries(m)`
  returns `[(K, V)]` for `for (k, v) in std.map.entries(m)`. There is still no
  `for` over a `map` itself.
- **String escapes and intrinsics** (board C, D18–D25/D35): four new escapes
  `\0` `\b` `\f` `\uXXXX` (exactly four hex digits, no `\xHH`), plus
  `std.str.substring` / `slice` / `chars` (scalar-indexed, `Result`-valued
  where failure is possible). `for` over `string` remains 0.1.1.
- **Channel `close` and `select`** (board D, D26–D32/D36):
  `std.concurrent.close(ch) -> unit` is idempotent across split handles;
  `recv` drains residuals and then yields `unit` EOF on `channel<unit>`
  (`RecvOnClosedChannelTypeMismatch` on a non-unit channel). `select` is a
  reserved word polling recv-readiness, yielding the `int` arm tag (or `-1`
  for `otherwise`). `close` is not a reserved word.
- **Bytecode v10, content-driven** (§2): eight new opcodes (`MapSet` 0xA6,
  `TupleNew` 0xA7, `TupleGet` 0xA8, `TupleIs` 0xA9, `TuplePayload` 0xAA,
  `MapSetGlobal` 0xAB, `ChanClose` 0xCF, `Select` 0xD0) and one new
  `FieldTypeTag` (`Tuple = 14`). A module is v10 only if it encodes an opcode
  of the v10 trigger set; every other module keeps its 0.0.11 version.

## 0.11. 0.0.11 notes

- **The `map` type** (0.0.11, D1/D2): `map { k -> v }` literals over the
  always-owned `map[K, V]` (the array posture — binding/assignment/argument
  passing deep-copies, `move` transfers, `clone` deep-copies). Keys are
  whitelisted to `{int, bool, string}` (`MapKeyNotComparable` otherwise, D5);
  no `Future` / `channel` / `ptr` in the value slot (D6); duplicate literal
  keys overwrite in place; insertion order is preserved (D8).
- **`map` is a reserved word** (0.0.11, D1): the only source breaking change
  — programs that named a binding or type `map` must rename.
- **`m[k]` access** (0.0.11, D3/D4): rides the existing index suffix (zero
  parser change) and returns `Result[V, string]`; a missing key is
  `Err("key not found")`, never a crash. `m[k]?` composes with `?`; chained
  `m["row"]["x"]` rides the `Ok` payload. `m[k]` and `std.map.get(m, k)` are
  the same operation.
- **The `std.map` batch** (0.0.11, D3): `get` / `insert` / `remove` /
  `contains` / `keys` / `values` / `len` / `clone` — eight VM intrinsics,
  zero new opcodes. `insert` / `remove` are functional and consuming: the
  input map is moved into the call and a fresh map comes back
  (`std.map.insert(clone m, …)` keeps the original alive). `for` over a map
  is not provided — iterate `std.map.keys` / `std.map.values` (chapter 13
  §13.12).
- **Bytecode v9, content-driven** (0.0.11, D7): one new opcode (`NewMap`,
  0xAF) and one new `FieldTypeTag` (`Map = 13`); a module is v9 only when a
  `NewMap` was actually encoded — every map-free module (including every
  `std` module) stays v8 and byte-identical to 0.0.10 output.
- 0.0.10: string interpolation, `\$` escape, `Result` declared in std — see
  §0.10 below.

## 0.10. 0.0.10 notes

- **String interpolation** (0.0.10, D4–D6): `${expr}` embeds a full
  expression; `int` / `float` / `bool` stringify via exactly the `as string`
  path, `string` embeds verbatim (deep-copied — a read context never moves);
  any other type is `InterpUnsupportedType`; no format specifiers. Lowering
  desugars to a `std.str.concat` chain, so a literal without `${` compiles
  byte-identically to 0.0.9. A global initializer cannot interpolate yet
  (`ComplexGlobalInit`). Lexer errors: `UnclosedInterpolation` (EOF inside
  `${…}`), `InvalidEscape` (a stray `\`).
- **`\$` escape** (0.0.10, D4): the one new escape, producing a literal `$`.
  `$` is special only immediately before `{` — `"cost: $5"` is unchanged.
  Escaping is needed only to put a literal `$` directly before a `{`:
  `"a\${b}c"` is the literal `a${b}c`.
- **`Result` declared in std** (0.0.10, D1/D2): `std/result.fln` declares
  `pub enum Result<T, E> { Ok(T), Err(E) }` as the language-level source of
  truth; the compiler maps `std.result.Result` onto its internal
  representation (backend untouched, declaration-only module — no
  `enum_defs` entry). `Ok` / `Err` / `Result` are prelude names available in
  every file without an import and are non-shadowable
  (`ReservedBuiltinName`) — a behavior change from ≤0.0.9, where they could
  be overwritten. `import std.result;` imports the same names (chapter 13
  §13.11).
- **`?` and choose-on-Result unchanged** (0.0.10, D3): the exact 0.0.2/0.0.9
  semantics and lowering.
- **No bytecode change** (0.0.10, D7): the version stays v8, no new opcodes,
  no table changes, `BYTECODE.md` untouched. A `${}`-free literal is
  byte-identical to 0.0.9 output.
- 0.0.9: `break`/`continue`, zero-payload variant patterns, Result-`choose`
  completion, the std.str batch — see §0.9 below.

## 0.9. 0.0.9 notes

- **`break` / `continue`** (0.0.9, D4): reserved-word statements, legal only
  inside the innermost `while`/`for` of the current function; not
  expressions, no labels, no break-with-value. Compile errors outside a loop
  body and in `choose` arm bodies (`BreakOutsideLoop` /
  `ContinueOutsideLoop`). No new bytecode — both lower to a `Jump` (D6).
- **Zero-payload variant patterns** (0.0.9, D1/D7): a bare identifier naming
  a zero-payload variant is a variant reference, not a binding —
  `when P(None, None)` compiles and matches. Repeated **binding** names are
  still `DuplicateBinding`. Exhaustiveness also accepts guard-free arms
  covering one variant **jointly** (constructor splitting over the coverage
  matrix); cross-position coverage holes stay rejected (`P(Some, None)` +
  `P(None, Some)` is not exhaustive).
- **Result-`choose` completion** (0.0.9, D2): `otherwise` and general arms
  are legal on a `Result` scrutinee; `ChooseResultNeedsOkErrArms` is retired
  (the exhaustiveness gate is typeck's `ChooseNotExhaustive`, as for every
  other scrutinee type). Guard arms were already functional; the guard +
  `otherwise` recipe is the documented standard shape.
- **std.str batch** (0.0.9, D3): `parse_int`, `parse_float`, `trim`,
  `contains`, `starts_with`, `ends_with`, `index_of`, `replace` —
  `Result`-valued where failure is possible; indices are Unicode scalar
  values (chapter 13 §13.2).
- **No bytecode change** (0.0.9, D6): the version stays v8, no new opcodes,
  no table changes. The content-driven version rule is unchanged; the
  compiled module stream grows only because every module's leading builtin
  table carries the eight new builtin names.
- 0.0.8: per-file feature flags, currying — see §0.8 below.

## 0.8. 0.0.8 notes

- **Per-file feature flags** (0.0.8): `#feature curry` is written in the file's header region and affects only that file (D6). `feature` is not a reserved word.
- **Two-part declarations** (0.0.8): in a flag-on file `func` is forbidden; use a signature line + a body (chapter 07 §7.1.1).
- **Curried arrow types** (0.0.8): `int -> int -> int` is right-associative and equivalent to `(int, int) -> int`; `() -> T` is the zero-parameter function type (chapter 04 §4.2).
- **Implicit partial application** (0.0.8): a call with fewer arguments than the callee's arity yields a function over the remaining ones; partials are Copy and their captures are deep-copied (D11). A flag-off file keeps the 0.0.7 `ArityMismatch` (D16).
- Bytecode v8 adds one `PartialApply` (0xCE) and is **content-driven**: only a module that actually encodes a partial is v8; a flag-on file without partials stays v7 (D13/D14). Non-breaking additive (D16). (0.0.8 as released pinned flag-off/std modules byte-identical to 0.0.7; from 0.0.9 every module stream grows by the eight new builtin names, so 0.0.9 re-captured those pins from its own output — cross-version byte identity no longer holds, the content-driven rule does.)
- 0.0.7: parameterized enums, recursive patterns — see §0.7. 0.0.7 notes below.

## 0.7. 0.0.7 notes

- **Parameterized enums** (0.0.7): an `enum` head may declare type parameters; every use site is fully applied; the angle and bracket spellings are equivalent (D9). `is_copy` is argument-dependent (D2).
- **Recursive patterns** (0.0.7): full multi-payload destructuring, nested patterns, or-patterns, type guards (chapter 06 §6.4). Note: within one pattern a bare **binding** name may appear at most once — and in 0.0.7 even a zero-payload variant name occupied the binding namespace (`when P(None, None)` was a duplicate-declaration error); 0.0.9 fixes that (chapter 06 §6.7).
- No new reserved words; `Result[T, E]` stays builtin (D9). Non-breaking additive (D10).
- 0.0.6: `enum` reserved; tagged unions with exhaustive `choose`.
- See chapter 16 for 0.0.5 `unsafe`/`trusted`/`ptr<T>`/`addr`/`deref_ptr`.

### Historical notes

| Version | New features |
|---------|--------------|
| 0.0.6 | `enum` (patterns bound the first payload only), `fold` → `foldl` + `foldr`, `std.arr.concat`/`flatten` |
| 0.0.5 | `unsafe`/`trusted`, `ptr<T>`/`addr`/`deref_ptr`, CLI standard, release pipeline, std distribution |
