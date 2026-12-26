# 17 · Generics (0.1.1)

0.1.1 adds **unconstrained, compile-time monomorphized generics** for
functions and structs. There are no bounds, traits, closures, higher-kinded
types, or generic methods. Chapters 01–16 of the
[0.1.0 reference](../0.1.0/en/README.md) continue to apply unchanged.

## 17.1 Declaration heads use `<...>`

A function or struct declaration carries a comma-separated list of
declaration-local type parameters in angle brackets, reusing the 0.0.7
parameterized-enum syntax:

```fleen
func id<T>(x: T): T = x
func swap<A, B>(p: (A, B)): (B, A) = (p.1, p.0)
struct Pair<A, B> { first: A, second: B }
enum Option<T> { Some(T), None }        // 0.0.7 shape, unchanged
```

Type-parameter names are scoped to their declaration; repeating a name is
`DuplicateTypeParam`. `<>` with no parameter is `GenericParamsEmpty`.

## 17.2 Call sites use `[...]`

Expression-position type arguments use **square brackets only**:

```fleen
func id<T>(x: T): T = x

func main() {
    a = id(42);                // T inferred from the argument: id<int>
    b = id[string]("hi");      // explicit T = string
    f = id[int];               // concrete function value
    print(f(9) as string);
}
```

- Inference binds `T` structurally from the argument types. Missing bindings
  are `GenericArgInferenceFailed`; conflicting bindings are `TypeMismatch`.
- Explicit type arguments are **all-or-nothing**: supply exactly the declared
  count (`GenericArgArityMismatch` otherwise), including for a bare function
  value `id[int]`.
- `id<int>(42)` is rejected with `GenericCallAngleRejected` reminding you to
  write `id[int](42)`; `<...>` is reserved for declarations and type positions.
- A bare generic function name is not a value (`GenericFunctionValueNeedsArgs`).
- A bracket postfix is a type-argument list only when its contents parse as a
  type list and the base resolves to a generic function; `x[0]` and `arr()[0]`
  stay indexing.

Parameterized structs are fully applied both in type position and in literals
(type arguments are never inferred for a struct literal):

```fleen
struct Pair<A, B> { first: A, second: B }

func main() {
    q = Pair[int, string] { first: 42, second: "age" };
    q.first = 43;
    print(q.first as string);
    print(q.second);
}
```

A bare `Pair` in a type or literal position is `TypeConstructorNeedsArgs`.
In type position, 0.0.7's `Pair[int, string]` and `Pair<int, string>` both
work; expression position accepts only `[...]`.

## 17.3 Ownership is decided per instance

Copy / owned verdicts are made on the **concrete instantiated types** (D6),
not on `T` at definition time. `Pair[int, bool]` is Copy; `Pair[int, string]`
is owned and needs `move`. The same generic function instantiated with a Copy
type does not require `move`, while the owned instance does:

```fleen
func id<T>(x: T): T = x

func main() {
    print(id(42) as string);          // Copy instance
    s = "hi";
    print(id(move s));                // owned instance
}
```

Inside a generic body, `choose clone o` over `Option[T]` makes the body valid
for both `Option<int>` (Copy) and `Option<string>` (owned), and moves/clones
are judged per instance.

## 17.4 Monomorphization, caps, and module version

Between typeck and ownership/lower, a deterministic monomorphization pass
clones each referenced generic body once per distinct concrete type-argument
tuple, emitting an ordinary concrete function named `scheme<arg1, arg2>`
(`id<int>`, `id<string>`). Recursive calls that reuse the same key share one
instance. No `Type::Param` or `Type::Var` survives into ownership, lower,
codegen, verify, or the VM (declaration-site skeletons and schematic std
builtins are exempt); `assert_no_placeholders` enforces this before any
ownership verdict.

Instance growth is bounded at **256 per scheme** and **1024 per module**
(D8); exceeding either cap reports `MonomorphizationLimit`. `pub` generic
schemes are instantiated in the importing module's compilation (D10); std's
schematic builtin signatures are unchanged (D11).

Because monomorphization emits ordinary concrete functions, **no new opcode,
no `FieldTypeTag` change, no table change, and no bytecode version bump**
occur; a generics-only module stays at the content-driven `MODULE_VERSION`
(v8).

## 17.5 Settled limitation: curried generics (D13)

`#feature curry` files still use the 0.0.8 two-part declaration
(`name: type` + `name(params)`). Curried body lines cannot write type
parameters (`SignatureTypeParamMismatch`), so curried generic declarations
such as `id<T> : T -> T` and `PartialApply` on a mangled instance are
**deferred past 0.1.1** (decision D13 in `docs/0.1.1/PLAN.md`). Use the
ordinary `func id<T>(...)` form with `[...]` instantiated values instead.
