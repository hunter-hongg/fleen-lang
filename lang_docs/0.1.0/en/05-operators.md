# 05 — Operators

## 5.1 Precedence

From lowest precedence (binds loosest) to highest (binds tightest):

```
or
and
== !=   < > <= >=
+ - * / %
as
?                                            (0.0.2; postfix)
box deref move clone  -  !                   (unary prefixes)
() [i] .f .i  await  ?                       (postfix suffixes)
```

Postfix suffixes — call `()`, index `[i]`, field access `.f` / `.i`, `await`,
and `?` — bind tightest and chain left-to-right. Parentheses override everything.

```fleen
1 + 2 * 3          // 7
(1 + 2) * 3        // 9
1 + 2 as string    // parsed as 1 + (2 as string): int + string — a type error
```

## 5.2 Arithmetic operators

`+ - * / %` work on `int` and on `float`. Both operands must have the same
type; there is no implicit conversion between `int` and `float`.

```fleen
a = 7 + 2;        // 9
b = 7 - 2;        // 5
c = 7 * 2;        // 14
d = 7 / 2;        // 3   (int division truncates)
e = 7 % 2;        // 1   (remainder)

f = 7.0 / 2.0;    // 3.5
```

There is no `+` for strings; use `std.str.concat` (chapter 13).

## 5.3 Comparison operators

`== != < > <= >=` produce a `bool`. They work on `int`, `float`, `bool`, and
`string`; both operands must have the same type.

```fleen
1 == 1            // true
1 != 2            // true
2 < 3             // true
3.0 >= 3.0        // true
"a" < "b"         // true (lexicographic)
```

Comparison operators are read-only uses: they never transfer ownership of an
owned operand (chapter 08).

Structs, arrays, maps (0.0.11), tuples (0.1.0, `EqNotComparable`), and `Result` values do not support `==`.

## 5.4 Logical operators and negation

`and` / `or` combine `bool` values; `!` negates a `bool`.

```fleen
t = true and false;     // false
u = true or false;      // true
v = !true;              // false
w = 1 < 2 and 2 < 3;    // true
```

Unary `-` negates a number:

```fleen
n = -5;
m = -(3 + 4);           // -7
```

## 5.5 `as` — type conversion

<!-- decision: 0.0.2 D4 -->

`e as string` converts a scalar to its string form. The supported
conversions are exactly:

| Expression | Result |
|------------|--------|
| `int as string` | decimal digits, including a leading `-` for negatives |
| `float as string` | the same form `print` uses |
| `bool as string` | `"true"` or `"false"` |

```fleen
x = 42 as string;         // "42"
y = (0 - 7) as string;    // "-7"
z = 1.5 as string;        // "1.5"
w = true as string;       // "true"
```

`print` and `println` accept only strings; use `as string` to print other
scalar values:

```fleen
n = 42;
print(n as string);
```

Since 0.0.10, string interpolation `${expr}` stringifies `int` / `float` /
`bool` through **exactly these conversions** (same formatting, same lowering)
and embeds `string` verbatim — chapter 01 §1.4. That is the only implicit
stringification in the language: everywhere else, scalars still need an
explicit `as string`.

Any other conversion (`string as string`, `int as float`, casts of `box`,
`ref`, arrays, structs, tuples, identity casts) is a compile error
(`UnsupportedCast` for the general case; `ToStrUnsupported` for `as string`
on a tuple, 0.1.0). There are no implicit numeric conversions: `int` and
`float` never mix.

`as` binds tighter than the binary operators and looser than the unary
prefixes:

```fleen
deref b as string       // (deref b) as string
box 1 as string         // box (1 as string)
1 + 2 as string         // 1 + (2 as string)
```

The result of `as string` is a fresh owned string; it needs no `move`/`clone`
when bound or passed.

## 5.6 Unary prefix operators

| Operator | Operand | Effect |
|----------|---------|--------|
| `-` | `int` / `float` | arithmetic negation |
| `!` | `bool` | logical negation |
| `box` | any allowed inner type | heap-allocate a `box<T>` |
| `deref` | `box<T>` | read the inner value (or be the target of an assignment) |
| `move` | an owned local | transfer ownership (chapter 08 §8.2) |
| `clone` | an owned value | deep copy (chapter 08 §8.3) |

```fleen
b = box 42;
n = deref b;          // 42
s = box "heap";
t = clone deref s;    // an owned copy of the inner string; the box is untouched
```

## 5.7 Postfix operators

Postfix suffixes bind tightest and chain left-to-right:

| Suffix | Applies to | Effect |
|--------|------------|--------|
| `(args)` | a function value | call |
| `[i]` | an array | element read (element write is a statement form) |
| `[k]` | a `map[K, V]` (0.0.11) | lookup; yields `Result[V, string]` — `Ok(v)` on a hit, `Err("key not found")` on a miss |
| `.f` | a struct | field read |
| `.i` | a tuple `(T₁, …, Tₙ)` (0.1.0) | positional field read `t.i` (`0 ≤ i < n`); `TupleIndexOutOfRange` / `TupleFieldNotFound` |
| `await` | a `Future<T>` | drive to completion, yield `T` (chapter 10) |
| `?` | a `Result<T, E>` | unwrap, or propagate the error (chapter 09) |

```fleen
add(1, 2)              // call
a[0]                   // array element read
m["a"]                 // map lookup: Result[int, string]
m["row"]["x"]          // chains: the second [ ] rides the Ok payload
p.x                    // struct field read
t.0                    // tuple field 0 (0.1.0); (nested.0).1 for chained reads
half(n) await?         // ((half(n) await)?): await then ?
f(1)[2].x              // chains left-to-right: call, index, field
```

The index suffix dispatches on the base type: an array base reads an element,
a map base performs the key lookup (chapter 04 §4.13). Map lookup composes
with `?`: `v = m[k]?;` unwraps the `Ok` payload inside a `Result`-returning
function. On a tuple, `.i` is a positional read and returns a copy (Copy
tuple) or a deep copy (owned tuple) — the tuple itself is never partially
moved (chapter 04 §4.15). Because `nested.0.1` lexes as a float literal,
chain positional reads with grouping: `(nested.0).1`.

## 5.8 Assignment is not an operator with a value

`=` in expression position assigns to an existing variable and yields
`unit`; it never creates a binding (chapter 03 §3.4):

```fleen
b = 5
a = b = 3        // b becomes 3; a is bound to unit
```

There are no compound assignment operators (`+=`, `++`, …). Write
`x = x + 1`.

## 5.9 Map index assignment `m[k] = v` (0.1.0)

<!-- decision: 0.1.0 D13 D14 D15 D16 -->

For a `map[K, V]` binding, `m[k] = v` is an **in-place upsert**: an existing
key is overwritten in place (its insertion position is kept), and an absent
key is appended at the tail (chapter 04 §4.13). The write does not consume or
rebind `m`, so `const` maps and by-value map parameters can be written just
like array elements and struct fields.

```fleen
m = map { "a" -> 1, "b" -> 2 };
{ m["a"] = 20 };      // overwrite in place
{ m["c"] = 3 };       // append at the tail
```

The write is a **statement with no value** (D15): it must be the last
expression of a block, with no trailing semicolon inside that block. A
consumed write (`x = m[k] = v;`) is `MapWriteConsumed`, and an unobserved
write (`m[k] = v;` as a bare semicolon-terminated statement) is
`MapWriteDiscarded`. Wrapping it in a block (`{ m[k] = v };`) makes the outer
`;` terminate the block statement, not the write. Its left-hand receiver must
be a **place** — a bare local or global binding; non-bare receivers such as
`foo()[k] = v`, `p.m[k] = v`, or `m[k][k2] = v` are
`MapIndexAssignNonPlace` (D14). The value `v` follows the ordinary ownership
rules and the `V`-slot storable / all-Copy-tuple checks (D16).

## 5.10 Pointer operators (0.0.5)

| Operator | Meaning | See |
|----------|---------|-----|
| `addr` | take address, yields `ptr<T>` (only in `unsafe`/`trusted` body) | ch. 16 |
| `deref_ptr` | read/write through pointer (only in `unsafe`/`trusted` body) | ch. 16 |
