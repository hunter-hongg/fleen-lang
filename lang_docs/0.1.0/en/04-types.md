# 04 — Types

Every value has a statically known type. Types are checked before the program runs; there are no implicit conversions between types.

## 4.1 Primitive types

| Type | Values | Example |
|------|--------|---------|
| `int` | 64-bit signed integers | `42`, `0 - 7` |
| `float` | 64-bit floats | `3.14` |
| `bool` | `true`, `false` | `true` |
| `string` | UTF-8 text | `"hello"` |
| `unit` | the single empty value | the result of `print(...)` |

```fleen
i: int = 42
f: float = 3.14
b: bool = true
s: string = "hello"
```

`unit` is the type of an expression that carries no information, such as a call to a function without a return value:

```fleen
func greet(name: string) {
    print("Hello, ", name);       // greet returns unit
}
u: unit = greet("ada");
```

## 4.2 Function types

There are two spellings of a function type. The traditional one is `(T1, T2) -> R` — a parameter list and a return type. From 0.1.0, `(T1, …, Tn)` **without** `->` is a tuple type in every type position (chapter 04 §4.15); when it appears as the LHS of `->` in a function-type position it keeps its legacy meaning as a parameter list (0.0.8 D4 / 0.1.0 D2):

```fleen
func add(a: int, b: int): int = a + b

func apply(f: (int, int) -> int, a: int, b: int): int = f(a, b)

r = apply(add, 1, 2);      // r = 3
```

**Curried arrow spelling (0.0.8)**: in a file with `#feature curry`, a function type is written `T1 -> T2 -> R` — `->` is **right-associative**, so `int -> int -> int` is the type of a function with two parameters and is exactly equivalent to `(int, int) -> int`; the traditional spelling stays legal in a flag-on file and both normalize to the same function type. Parentheses on the parameter side preserve grouping: `(int -> int) -> int` takes a function, `((int, int) -> int) -> int` takes a two-parameter function. `() -> T` is the **zero-parameter** function type, while `unit -> T` is **one** parameter of type `unit` — they are different types.

```fleen
#feature curry

add: int -> int -> int
add(a, b) = a + b

inc: int -> int
inc(n) = n + 1

// parentheses on the parameter side keep their grouping: (int -> int) -> int takes a function
apply_twice: (int -> int) -> int -> int
apply_twice(f, x) = f(f(x))

t = apply_twice(inc, 1);    // t = 3
```

Functions are first-class values: they can be bound, passed as arguments, and returned. A function value is a Copy type.

> **Flag gating (D16)**: the arrow spelling is **type syntax only in files with `#feature curry`**. Flag-off files keep the 0.0.7 type syntax unchanged — `int -> int` there is still the old parse error; a flag-on file that never uses arrow types is unaffected. Diagnostics render according to the current file's flag — a flag-on file reports `int -> int -> int`, a flag-off file reports `(int, int) -> int`.

## 4.3 Arrays `[T]`

`[T]` is an array with elements of type `T`:

```fleen
a = [1, 2, 3];              // a: [int]
names = ["ada", "bob"];     // names: [string]
empty: [int] = [];          // empty literals need an annotation
```

Reading and writing elements uses `[i]`; all indexing is bounds-checked at runtime:

```fleen
x = a[0];        // x = 1
a[1] = 10;       // a is now [1, 10, 3]
```

Reading an element produces a **copy** of the element. An out-of-range index (including a negative one) is a runtime error (`IndexOutOfRange`), not a wrapped access.

Arrays are always **owned** values, even when the element type is Copy: the whole array is moved or deep-copied (chapter 08):

```fleen
t = clone a;     // deep copy: a new array with new elements
u = move a;      // transfer: a is unusable afterwards
```

Element types must be uniform:

```fleen
bad = [1, "a"];        // error: ArrayTypeMismatch
```

## 4.4 Range

`Range` is a builtin type representing an integer interval with an exclusive end. A `Range` value is created with the two constructor functions from `std.collection.range` (usable bare after import, chapter 13):

```fleen
import std.collection.range;

r = range(3);          // the interval 0..3 (0, 1, 2)
r2 = range_from(2, 5); // the interval 2..5 (2, 3, 4)
```

There is no `..` operator syntax. A `Range` is used with `for` (chapter 06 §6.3) and is a Copy type:

```fleen
for i in range(3) {
    print(i as string);      // 0 1 2
};
```

The range is empty when its start equals its end.

## 4.5 Struct

A `struct` is a user-defined aggregate. All fields must be initialized in a struct literal:

```fleen
struct Point {
    x: int,
    y: int,
}

p = Point { x: 1, y: 2 };
n = p.x;        // field read (Copy field copies; owned fields follow ownership)
p.y = 3;        // field write (direct field of a local/global only)
```

Copy-ness is derived from fields: a `struct` is Copy if every field is Copy; if any field is owned, the `struct` is owned.

```fleen
struct Pair { a: int, b: int }           // Copy
struct Wrap { s: string }               // owned
```

Use `pub` for cross-module visibility (chapter 12).

## 4.6 Enum and type parameters (`enum`, 0.0.6 / 0.0.7)

<!-- decision: 0.0.7 D1 -->

An `enum` is a tagged union with ordered variants and typed payloads (zero or more). From 0.0.7 the enum head may also declare **type parameters**, making it a type constructor:

```fleen
enum Shape {
    Point,
    Circle(float),
    Rect(float, float),
}

enum Option<T> {
    Some(T),
    None,
}

enum Pair<A, B> {
    P(A, B),
}

s = Shape.Circle(2.0);    // variant constructor (dotted form EnumName.Variant)
```

- `enum` is reserved from 0.0.6 onward.
- Variant names are constructors; both the bare name and `EnumName.Variant` forms are available in the appropriate contexts.
- **Type parameters** (0.0.7, D1) live only inside the declaration: they are not values, they are referenced in payload types (shadowing any outer item of the same name), and every use site must be **fully applied** — a bare `Option` in type position is `TypeConstructorNeedsArgs`, too many arguments is `ArityMismatch`.
- **Both use-site spellings** (0.0.7, D9) are equivalent: angle `Option<int>` and bracket `Pair[int, string]` (the `Result[T, E]` style); constructor sites infer the parameters from the argument types.
- **Copy-ness is argument-dependent** (0.0.7, D2): `Option<int>` is Copy (its argument is Copy), `Option<string>` is owned; `Pair[int, int]` is Copy, `Pair[int, string]` is owned. Non-parameterized enums keep the 0.0.6 rule (all payloads Copy → Copy).
- **No recursive enums** (0.0.6, carried through parameterized payloads in 0.0.7, D3): `enum List<T> { Cons(T, List<T>) }` is rejected at typeck (`RecursiveEnum`).
- **Not comparable**: enum values do not support `==` (type error); `as string` is not supported for enums.
- **Patterns (0.0.7)**: `choose` patterns are recursive — full multi-payload destructuring `when Rect(w, h)`, nested patterns `when Ok(Some(x))`, or-patterns `when 1 | 2`, and type guards `when v: int` (chapter 06 §6.4).

`choose` over an enum is exhaustively checked: every variant must have an arm, or an `otherwise` arm must be present (chapter 06 §6.7):

```fleen
func area(s: Shape): float {
    choose move s {
        when Point { 0.0 }
        when Circle(r) { 3.14159 * r * r }
        when Rect(w, h) { w * h }  // full destructuring (0.0.7)
    }
}

func get(o: Option<int>): int {
    choose o {          // Option<int> is Copy, no move needed
        when Some(v) { v }
        when None { 0 - 1 }
    }
}
```

## 4.7 box\<T\>

`box<T>` is a heap-allocated cell with a single owner:

```fleen
b = box 42;             // b: box<int>
n = deref b;            // read: 42 (a copy)
deref b = n + 1;        // write: the cell now holds 43
c = clone b;            // a new box with a new inner value
```

`deref b` produces a copy of the inner value. Allowed inner types: `int`, `float`, `bool`, `string`, `box<U>`, `Result<T, E>`. Moving the value out of a box (`move deref b`) is rejected — use `clone deref b`. See chapter 08 §8.4.

## 4.8 ref T

`ref T` is a read-only borrow, allowed **only** as a function parameter type (chapter 08 §8.5):

```fleen
func shout(s: ref string): int {
    print(s);
    42
}

name = "fleen";
r = shout(name);
```

## 4.9 Result\<T, E\>

`Result<T, E>` is `Ok(value)` or `Err(error)`:

```fleen
func div(a: int, b: int): Result<int, string> {
    if b == 0 { Err("division by zero") } else { Ok(a / b) }
}

q = div(10, 2)?;        // propagate errors in a Result-returning function (chapter 09)
```

**Declared in std (0.0.10, D1)**: `Result` is a real declared parameterized
enum — `std/result.fln` declares `pub enum Result<T, E> { Ok(T), Err(E) }` and
is the language-level source of truth. It behaves like a 0.0.7 parameterized
enum (chapter 04 §4.6) but needs no import: `Result`, `Ok`, and `Err` are
prelude names available in every file (chapter 09 §9.1, chapter 13 §13.11).
The compiler maps `std.result.Result` onto its internal representation, so
the runtime encoding is unchanged — no `enum_defs` entry is emitted for the
declaration.

`Result` is owned. `Ok` and `Err` are constructors (and are non-shadowable,
chapter 09 §9.1). Use `?` to propagate, `choose` to match (chapter 09). Its
type arguments accept both spellings — `Result<int, string>` and
`Result[int, string]`.

## 4.10 Future\<T\>

`async func` returns `Future<T>`. Drive it with postfix `await` to get `T`:

```fleen
async func half(n: int): int { n / 2 }

r = half(10) await;     // r: int
```

`Future<T>` is owned, non-Copy, and cannot cross the async boundary (await/task/channel) (chapter 10).

## 4.11 channel\<T\>

`channel<T>` is a communication endpoint between concurrent tasks:

```fleen
ch = channel<int>(4);        // capacity 4
```

Created by `channel<T>(cap)`, move-only, owned, non-Copy (chapter 11).

## 4.12 ptr\<T\> (0.0.5, unsafe)

`ptr<T>` is a raw pointer used only inside `unsafe`/`trusted` function bodies. Operations: `addr x` (take address), `deref_ptr p` (dereference).

Rules (chapter 16):
- `ptr<T>` is non-Copy, move-only, and **non-storable** (no struct fields, array elements, box cells, or globals).
- `ptr<T>` never crosses `await`/task/channel boundaries.
- `addr` rejects immutable bases (`AddrOfImmutable`) and `ref`-parameter bases (`AddrOfRefParam`).
- Every pointer use is an unsafe operation and must be in `unsafe` or `trusted` context.

```fleen
unsafe func raw_op(x: int): int {
    p = addr x;            // p: ptr<int>
    n = deref_ptr p;
    deref_ptr p = n + 1;
    n
}
```

## 4.13 map\[K, V\] (0.0.11; 0.1.0 tuples in V)

<!-- decision: 0.1.0 D9 D16 -->

`map[K, V]` is a key→value structure — the fourth composite type, after arrays, structs, and enums. Keys are restricted to the whitelist `{int, bool, string}` (**unchanged in 0.1.0**: tuple keys are rejected, since they would need deep `==`, which waits for 0.1.1). The value type `V` is any storable type (no `Future`, `channel`, or `ptr` inside); from 0.1.0 a tuple whose **every element is Copy** is also accepted in `V` (§4.15), while a tuple with any non-Copy element is `MapValueNotOwned`.

A map literal is written with the reserved word `map`:

```fleen
ages = map { "alice" -> 30, "bob" -> 25 };   // map[string, int]
counts = map { 1 -> "one", 2 -> "two" };     // map[int, string]
flags = map { true -> 1, false -> 0 };       // map[bool, int]

empty: map[string, int] = map {};            // empty literals need an annotation
```

Rules:

- `map` is a **reserved word** (0.0.11) — a user identifier named `map` (variable / function / struct / enum) is a compile error.
- Keys must be `int`, `bool`, or `string`; any other key type is `MapKeyNotComparable`. `float`, `unit`, `Range`, enums, structs, arrays, tuples, and `Result` keys are all rejected (deep `==` arrives with 0.1.1).
- The value slot follows the ordinary storable discipline: no `Future`, `channel`, or `ptr` inside `V` (the same rule as array elements and struct fields). A tuple in `V` additionally requires every element to be Copy (`MapValueNotOwned` otherwise).
- Duplicate literal keys overwrite in place: `map { 1 -> "a", 1 -> "b" }` has one entry, `"b"`.
- Insertion order is preserved: `std.map.keys` / `std.map.values` return entries in source insertion order.

Reading uses the same index suffix as arrays (chapter 05 §5.7) and returns `Result[V, string]` — a missing key is an `Err` **value**, not a crash:

```fleen
m = map { "a" -> 1, "b" -> 2 };
r = m["a"];               // Ok(1)
miss = m["z"];            // Err("key not found")

func lookup(m: map[string, int], k: string): Result<int, string> {
    v = m[k]?;            // `?` composes with indexing
    Ok(v)
}

nested = map { "row" -> map { "x" -> 7 } };
x = nested["row"]["x"];   // chained lookup rides the Ok payload: Ok(7)
```

Indexing a map with a key of the wrong type is a compile error (`ArgTypeMismatch`). Maps do not support `==` or `as string`, and there is **no `for` over a `map` itself** — iterate `std.map.entries(m)` with a destructuring loop head (`for (k, v) in std.map.entries(m)`), or `std.map.keys(m)` / `std.map.values(m)` (chapter 06 §6.3, chapter 13 §13.12).

`m[k] = v` is an in-place upsert statement (chapter 05 §5.9). Maps are **always owned**, regardless of `K` and `V` (the array posture — chapter 08). The helper functions live in `std.map` (chapter 13 §13.12).

## 4.14 Copy and owned types (summary)

| Category | Types | Semantics |
|----------|-------|-----------|
| Copy | `int`, `float`, `bool`, `unit`, function values, `Range`, structs with all Copy fields, enums with all Copy payloads (parameterized enums: per type argument, 0.0.7), tuples with all Copy elements (0.1.0) | implicit copy |
| Owned | `string`, `[T]` (always), `map[K, V]` (always, 0.0.11), `box<T>`, structs with any owned field, `Result<T,E>` with owned components, `Future<T>`, `channel<T>`, enums with any owned payload, tuples with any owned element (0.1.0), `ptr<T>` (non-Copy, move-only) | single owner; `move` transfers, `clone` deep-copies |

`ref T` is a borrow (parameter only).

## 4.15 Tuple `(T₁, …, Tₙ)` (0.1.0)

<!-- decision: 0.1.0 D1 D2 D3 D4 D5 D6 D7 D8 D9 -->

A tuple is a fixed-size aggregate of `n ≥ 2` possibly heterogeneous types:

```fleen
pair: (int, string) = (1, "one");
triple = (true, 2.5, 42);
u: () = std.concurrent.close(c);   // () in type position is an alias for unit
```

- **Spelling and grouping**: `(T₁, …, Tₙ)` with `n ≥ 2`; `(T)` in type
  position is grouping, not a one-tuple type. `()` is `unit` (D3). The
  0.0.8 legacy `(int, int) -> int` function type keeps its meaning when it is
  the LHS of `->`; without `->`, `(int, int)` is a tuple type (D2). In pattern
  position `(p)` is the pattern `p` and `(p,)` does not exist (D34).
- **Positional field access**: `t.0`, `t.1`, …, `t.(n-1)` (D4); no named
  fields and no one-tuple. An out-of-range numeric index is
  `TupleIndexOutOfRange`; a named field such as `t.x` is
  `TupleFieldNotFound` (tuples are accessed positionally). Because `.0.1`
  lexes as a float literal, a chained positional read is grouped:
  `(nested.0).1`.
- **Field read**: a Copy tuple yields a copy of `t.i`; an owned tuple yields
  a **deep copy** of `t.i`, following the struct field-read rule (D6). The
  tuple is never partially moved — use `move` or `clone` on the whole tuple.
- **`is_copy`**: `is_copy((T₁, …, Tₙ)) = is_copy(T₁) ∧ … ∧ is_copy(Tₙ)`
  (the struct rule, D5). Copy tuples travel by value; owned tuples follow
  `move` / `clone` like any other owned value.
- **No `==` / `as string`**: `EqNotComparable` and `ToStrUnsupported` (D7/D8).
  Deep equality waits for the 0.1.1 traits work; a tuple cannot be converted
  with `as string` or embedded in `${…}` (`InterpUnsupportedType`).
- **Map slots (D9)**: tuples are **rejected as map keys** (`MapKeyNotComparable`;
  the `K` whitelist is still `{int, bool, string}`). A tuple **value** is
  accepted only if every element is Copy; otherwise `MapValueNotOwned`
  (§4.13).
- **Patterns and destructuring**: `(p₁, …, pₙ)` joins the recursive `choose`
  pattern grammar (D10, chapter 06 §6.4), and `(a, b) = expr;` is the
  destructuring statement (D11/D33, chapter 06 §6.8).
- **Bytecode**: v10 (the generalized content-driven rule) — `TupleNew` 0xA7,
  `TupleGet` 0xA8, `TupleIs` 0xA9, `TuplePayload` 0xAA and
  `FieldTypeTag::Tuple = 14`; a module is v10 only if it encodes one of the
  eight v10 opcodes.
