# 13 — Standard Library

The standard library ships with the compiler and is imported by leaf module:
`import std.io;` brings in `std.io`. The prelude names (usable without any
import) are `print` and, since 0.0.10, the **Result trio** `Result` / `Ok` /
`Err` (§13.11). There is no re-export mechanism: import each module you use.

## 13.1 std.io — console and input

<!-- decision: 0.0.3 D8 -->

```fleen
import std.io;
```

| Function | Signature | Description |
|----------|-----------|-------------|
| `print` | `(string, ...) -> unit` | prints every argument, no trailing newline |
| `std.io.println` | `(string, ...) -> unit` | prints every argument, then a newline |
| `std.io.read_line` | `() -> string` | reads one line from standard input, without the trailing newline; returns `""` at end of input |
| `std.io.sleep` | `(int) -> unit` | timer, in milliseconds — see chapter 10 §10.6 |

- Arguments to `print`/`println` must be strings; convert scalars with
  `as string` (chapter 05 §5.5).
- `print` is the prelude name: `print(...)` and `std.io.print(...)` are the
  same function, but `print` needs no import.

```fleen
import std.io;

print("a", "b");            // ab (no newline)
std.io.println("c");        // c\n

name = std.io.read_line();
std.io.println("hello ", name);
```

```fleen
import std.io;

n = 42;
std.io.println("n = ", n as string);
```

## 13.2 std.str — text

```fleen
import std.str;
```

| Function | Signature | Description |
|----------|-----------|-------------|
| `from_int` | `(int) -> string` | decimal string of an integer |
| `from_float` | `(float) -> string` | string form of a float |
| `from_bool` | `(bool) -> string` | `"true"` / `"false"` |
| `len` | `(string) -> int` | number of characters (Unicode scalar values, not bytes) |
| `concat` | `(string, string) -> string` | the two strings joined |
| `split` | `(string, string) -> [string]` | substrings between every occurrence of the separator, empty parts kept |
| `parse_int` | `(string) -> Result<int, string>` | parses a decimal integer (0.0.9) |
| `parse_float` | `(string) -> Result<float, string>` | parses a decimal float (0.0.9) |
| `trim` | `(string) -> string` | removes leading and trailing Unicode whitespace (0.0.9) |
| `contains` | `(string, string) -> bool` | whether the needle occurs in the string (0.0.9) |
| `starts_with` | `(string, string) -> bool` | prefix membership (0.0.9) |
| `ends_with` | `(string, string) -> bool` | suffix membership (0.0.9) |
| `index_of` | `(string, string) -> Result<int, string>` | first occurrence of the needle (0.0.9) |
| `replace` | `(string, string, string) -> string` | every occurrence of `from` replaced by `to` (0.0.9) |
| `substring` | `(string, int, int) -> Result[string, string]` | scalars in `[start, end)` (0.1.0) |
| `slice` | `(string, int, int) -> Result[string, string]` | `len` scalars starting at `start` (0.1.0) |
| `chars` | `(string) -> [string]` | one single-scalar string per Unicode scalar (0.1.0) |

```fleen
import std.str;

s = std.str.from_int(42);          // "42"
n = std.str.len("héllo");          // 5
t = std.str.concat("foo", "bar");  // "foobar"
parts = std.str.split("a,,b", ",");// ["a", "", "b"]
```

`from_int` / `from_float` / `from_bool` are the typed entry points for
`as string`; prefer `as string` in everyday code.

### The 0.0.9 batch: parsing, searching, replacing

All position indices count **Unicode scalar values** — the same unit `len`
counts, never a byte offset. Where failure is possible the failure is a
value (`Err`), never a crash: extract it with `choose` or `?`.

```fleen
import std.str;
import std.io;

// parse_int / parse_float: decimal only, optional leading `-` or `+` for
// ints. The empty string, surrounding whitespace, non-numeric input, and
// i64 overflow are Err values — trim first if whitespace is possible.
r = std.str.parse_int("42");            // Ok(42)
bad = std.str.parse_int("4x2");         // Err("invalid int: 4x2")
big = std.str.parse_int("9223372036854775808");  // Err: overflow
f = std.str.parse_float("-2e3");        // Ok(-2000.0)

s = std.str.trim("  hi  ");             // "hi"

has = std.str.contains("hello", "ell"); // true
pfx = std.str.starts_with("hello", "he"); // true
sfx = std.str.ends_with("hello", "lo");   // true

ix = std.str.index_of("héllo", "l");    // Ok(2) — scalar index
nf = std.str.index_of("hello", "z");    // Err("substring not found: z")
e0 = std.str.index_of("abc", "");       // Ok(0) — the empty needle is found at 0

rep = std.str.replace("aaa", "a", "b"); // "bbb"
noop = std.str.replace("abc", "", "X"); // "abc" — an empty `from` is a no-op
```

Design notes (D3):

- `index_of` returns a `Result` rather than a `-1` sentinel: the failure is a
  value, the same posture as `std.arr.get`. `contains` / `starts_with` /
  `ends_with` return `bool` because a question has a total answer.
- The empty needle is contained in every string, matches as a prefix/suffix
  of every string, and is found at `Ok(0)`.
- `replace` never splits a scalar value and an empty `from` is a no-op —
  deliberately not Rust's insert-at-every-boundary behavior.
- The 0.1.0 string intrinsics are here (`substring` / `slice` / `chars`, below);
  the `for`-over-`string` decision is 0.1.1 — iterate `std.str.chars(s)` instead.

### The 0.1.0 batch: slicing and `chars`

<!-- decision: 0.1.0 D21 D22 D23 D24 D25 D35 -->

All indices are Unicode scalar indices (the same unit `len` counts), never
byte offsets. `substring` and `slice` return `Result` — never panic and never
truncate silently; `chars` cannot fail. All three are VM intrinsics (zero new
opcodes).

```fleen
import std.str;

sub = std.str.substring("héllo", 1, 3);   // Ok("él") — end-exclusive [1, 3)
sl  = std.str.slice("héllo", 1, 3);       // Ok("éll") — start 1, len 3
all = std.str.slice("héllo", 1, std.str.len("héllo") - 1); // Ok("éllo")
cs  = std.str.chars("héllo");             // ["h", "é", "l", "l", "o"]
```

- `substring(s, start, end)`: end-exclusive `[start, end)`. Checks run in
  order (D35): `end < start` → `Err("invalid range: <start>..<end>")`; then
  `start` outside `[0, len(s)]` → `Err("index out of range: <start>")`; then
  `end` outside `[0, len(s)]` → `Err("index out of range: <end>")`.
  `start == end` is `Ok("")` (so `substring("abc", 5, 3)` reports
  `invalid range: 5..3`, not an out-of-range index).
- `slice(s, start, len)`: `len < 0` → `Err("negative length: <len>")`; then
  `start < 0` → `Err("index out of range: <start>")`; then `start + len >
  std.str.len(s)` → `Err("index out of range: <start + len>")` (the addition
  saturates). `slice(s, start, std.str.len(s) - start)` is the "to the end"
  spelling.
- `chars(s)`: splits `s` into `[string]` of single-scalar strings in order;
  `chars("") == []`. Grapheme clusters spanning several scalars (e.g. a ZWJ
  emoji sequence) are **not** kept together — each scalar is its own element.

## 13.3 std.num — numbers

```fleen
import std.num;
```

| Function | Signature | Description |
|----------|-----------|-------------|
| `abs` | `(int) -> int` | absolute value |
| `min` | `(int, int) -> int` | the smaller argument |
| `max` | `(int, int) -> int` | the larger argument |
| `sqrt` | `(float) -> float` | non-negative square root |
| `floor` | `(float) -> int` | rounds down to the nearest integer |

```fleen
import std.num;

a = std.num.abs(0 - 5);        // 5
b = std.num.min(3, 7);         // 3
c = std.num.max(3, 7);         // 7
d = std.num.sqrt(2.0);         // 1.4142…
e = std.num.floor(3.9);        // 3
```

`std.num.abs` of the minimum `int` overflows and is a runtime arithmetic
error.

## 13.4 std.arr — arrays

All four functions work on `[T]` for any element type; the element type is
inferred per call. Arrays are owned, so `set` and `push` return a **new**
array and do not modify their argument.

```fleen
import std.arr;
```

| Function | Signature | Description |
|----------|-----------|-------------|
| `len` | `([T]) -> int` | number of elements |
| `get` | `([T], int) -> Result<T, string>` | element at the index; `Ok` in bounds, `Err` otherwise |
| `set` | `([T], int, T) -> [T]` | a new array with element `i` replaced |
| `push` | `([T], T) -> [T]` | a new array with the value appended |

```fleen
import std.arr;

a = [1, 2, 3];
n = std.arr.len(a);                     // 3
r = std.arr.get(a, 1);                  // Ok(2)
b = std.arr.set(a, 0, 9);               // [9, 2, 3]; a is still [1, 2, 3]
c = std.arr.push(b, 4);                 // [9, 2, 3, 4]
bad = std.arr.get(a, 99);               // Err(...)
```

`std.arr.get` returns a `Result`, so a possible out-of-range read can be
handled with `choose` or `?` instead of crashing.

## 13.5 std.collection.range — Range constructors

```fleen
import std.collection.range;
```

| Function | Signature | Description |
|----------|-----------|-------------|
| `range` | `(int) -> Range` | the interval `0..n` |
| `range_from` | `(int, int) -> Range` | the interval `a..b` |

Both ends are exclusive; the range is empty when start equals end. After the
import, the names are also reachable without the `std.collection.range.`
prefix.

```fleen
import std.collection.range;
import std.io;

for i in range(3) {
    std.io.println(i as string);        // 0 1 2
};
for i in range_from(2, 5) {
    std.io.println(i as string);        // 2 3 4
};
```

## 13.6 std.collection.iter — eager iteration helpers

```fleen
import std.collection.iter;
```

| Function | Signature | Description |
|----------|-----------|-------------|
| `map` | `([T], (T) -> U) -> [U]` | applies `f` to every element |
| `filter` | `([T], (T) -> bool) -> [T]` | keeps the elements where `f` is true |
| `foldl` | `([T], A, (A, T) -> A) -> A` | folds left with the accumulator: `f(acc, elem)` left to right (renamed from `fold` in 0.0.6) |
| `foldr` | `([T], A, (T, A) -> A) -> A` | folds right: `f(elem, acc)` right to left (0.0.6) |
| `take` | `([T], int) -> [T]` | the first `n` elements |

All helpers are **eager** (arrays in, arrays out) and read elements as
copies: the source array is never consumed, and the function you pass never
receives the original elements.

```fleen
import std.collection.iter;

func twice(n: int): int = n * 2
func is_even(n: int): bool { n % 2 == 0 }
func add(a: int, b: int): int = a + b

xs = [1, 2, 3, 4];
doubled = std.collection.iter.map(xs, twice);       // [2, 4, 6, 8]
evens   = std.collection.iter.filter(xs, is_even);  // [2, 4]
total   = std.collection.iter.foldl(xs, 0, add);    // 10
head    = std.collection.iter.take(xs, 2);          // [1, 2]
```

Fold directions (0.0.6, D5): `foldl([1,2,3], 0, sub)` is `(0-1)-2-3`;
`foldr([1,2,3], 0, sub)` is `1-(2-(3-0))` (the array is walked backward by
index, no reverse copy).

## 13.7 std.async — the executor

```fleen
import std.async;
```

| Function | Signature | Description |
|----------|-----------|-------------|
| `run` | `([Future<unit>]) -> unit` | runs every future to completion (chapter 10 §10.5) |
| `yield_now` | `() -> unit` | parks the current task for one scheduling turn; no-op in sync code |

```fleen
import std.async;

async func work() { /* … */ }

func main() {
    std.async.run([work()]);
}
```

## 13.8 std.concurrent — channels

```fleen
import std.concurrent;
```

| Function | Signature | Description |
|----------|-----------|-------------|
| `split` | `(channel<T>) -> channel<T>` | a second handle to the same buffer (chapter 11 §11.4) |
| `close` | `(channel<T>) -> unit` | closes the shared channel; idempotent, wakes waiters (0.1.0, chapter 11 §11.5) |

The channel **constructor** is the reserved word `channel<T>(cap)`, not a
function of this module. `close` is likewise a builtin, not a reserved word.

```fleen
import std.concurrent;

ch = channel<int>(2);
peer = std.concurrent.split(ch);
```

## 13.9 std.os — process

```fleen
import std.os;
```

| Function | Signature | Description |
|----------|-----------|-------------|
| `args` | `() -> [string]` | the program arguments, without the program name |
| `exit` | `(int) -> unit` | terminates the process with the given exit code; never returns |

```fleen
import std.os;

args = std.os.args();
if std.arr.len(args) == 0 {
    std.os.exit(1);        // stop immediately with exit code 1
};
```

## 13.10 std.time — clock

```fleen
import std.time;
```

| Function | Signature | Description |
|----------|-----------|-------------|
| `now_millis` | `() -> int` | wall-clock time in milliseconds |

```fleen
import std.time;

start = std.time.now_millis();
/* … work … */
elapsed = std.time.now_millis() - start;
```

## 13.11 std.result — the `Result` declaration (0.0.10)

```fleen
import std.result;    // optional — the trio is prelude
```

`std/result.fln` holds the declaration of `Result` (0.0.10, D1) — the
language-level source of truth:

```fleen
pub enum Result<T, E> {
    Ok(T),
    Err(E),
}
```

- The module contains **no functions**: the compiler recognizes
  `std.result.Result` by canonical path, maps it onto its internal
  representation, and emits no `enum_defs` entry and no variant codegen — the
  module is declaration-only.
- `import std.result;` imports the `Result` name; the `Ok` / `Err` variants
  travel with the export. It imports the very same names that are already
  prelude, so the explicit import is a provenance nicety, not a requirement.
- The declaration cannot be shadowed or re-declared: an `enum Result` or any
  binding/parameter/function named `Ok`, `Err`, or `Result` is
  `ReservedBuiltinName` (chapter 09 §9.1).
- Error handling itself is chapter 09: `?` propagation and choose-on-Result
  keep their exact 0.0.2/0.0.9 semantics and lowering (0.0.10, D3).

## 13.12 std.map — key→value maps (0.0.11)

```fleen
import std.map;
```

The map type itself is a reserved-word literal (chapter 04 §4.13); this
module holds the nine helper functions (eight from 0.0.11 plus `entries` in
0.1.0). All of them are VM intrinsics — zero new opcodes (the 0.0.9 `std.str`
batch template).

| Function | Signature | Description |
|----------|-----------|-------------|
| `get` | `(map[K, V], K) -> Result<V, string>` | value at the key; `Err("key not found")` when absent |
| `insert` | `(map[K, V], K, V) -> map[K, V]` | a **new** map with the key added (an existing key is overwritten); **consumes** the input map |
| `remove` | `(map[K, V], K) -> map[K, V]` | a **new** map without the key; **consumes** the input map (removing an absent key returns an equal map) |
| `contains` | `(map[K, V], K) -> bool` | whether the key is present |
| `keys` | `(map[K, V]) -> [K]` | the keys in insertion order |
| `values` | `(map[K, V]) -> [V]` | the values in insertion order |
| `len` | `(map[K, V]) -> int` | number of entries |
| `clone` | `(map[K, V]) -> map[K, V]` | explicit deep copy (the `clone` keyword also works) |
| `entries` | `(map[K, V]) -> [(K, V)]` | key→value pairs as tuples in insertion order (0.1.0, D17) |

> **Note**: `clone` is a reserved word and is not among the keyword carve-outs
> for dotted-path member position (`async` / `await` / `channel` / `map`), so
> the explicit-call spelling `std.map.clone(m)` does not parse. Deep-copy a
> map with the `clone` keyword: `c = clone m;`.

```fleen
import std.map;
import std.io;

m = map { "a" -> 1, "b" -> 2 };

r = std.map.get(m, "a");            // Ok(1)
nf = std.map.get(m, "z");           // Err("key not found")
has = std.map.contains(m, "b");     // true
n = std.map.len(m);                 // 2

m2 = std.map.insert(m, "c", 3);     // {"a"->1, "b"->2, "c"->3}; m is consumed
m3 = std.map.remove(m2, "b");       // {"a"->1, "c"->3}; m2 is consumed
c = clone m3;                       // deep copy; m3 remains usable

for k in std.map.keys(m3) {         // iteration goes through keys/values
    std.io.println(k);              // a c
};
for (k, v) in std.map.entries(m3) { // 0.1.0: pairs + destructuring loop head
    std.io.println(k, "=", v as string);
};
```

Ownership notes:

- `insert` / `remove` are **functional and consuming** (D2): the input map is
  moved into the call and the result is a fresh map. Reusing the input
  afterwards is the ordinary `UseAfterMove` error;
  `std.map.insert(clone m, "c", 3)` keeps `m` alive.
- The read helpers (`get`, `contains`, `keys`, `values`, `len`, `entries`)
  never consume the map: `keys` / `values` deep-copy their entries into fresh
  arrays, and `entries` returns `[(K, V)]` in insertion order (chapter 06
  §6.3). The `clone` deep copy is spelled with the `clone` keyword (see the
  note above).
- Keys are whitelisted to `{int, bool, string}` (`MapKeyNotComparable`
  otherwise; tuples are **not** allowed as keys); no `Future` / `channel` /
  `ptr` may sit in the value slot, and a tuple in the value slot must have
  every element Copy (`MapValueNotOwned`, 0.1.0 D9).
- Insertion order is the only observable ordering (D8): `keys` / `values` /
  `entries` follow source insertion order, and a duplicate `insert` overwrites
  in place without reordering. `m[k] = v` upserts in place (chapter 05 §5.9).

`m[k]` and `std.map.get(m, k)` are the same operation: the index suffix is
the postfix spelling, `get` the explicit-call spelling (chapter 04 §4.13).
