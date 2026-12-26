# Fleen 0.1.1 · Generics Language Reference

This reference covers the **0.1.1 generics additions** on top of the complete
[Fleen 0.1.0 reference](../0.1.0/en/README.md). Chapters 01–16 of 0.1.0 remain
unchanged; no reserved words, tokens, opcodes, `FieldTypeTag` values, tables,
or bytecode version bumps are introduced.

> **Status: in progress.** 0.1.1 is not a semver stability promise — 1.0.0 is.
> The released language is still 0.1.0 until the `v0.1.1` release pipeline
> completes.

## Contents

| Chapter | Topic |
|---------|-------|
| [17 Generics](17-generics.md) | Unconstrained function-level generics (`func id<T>`), parameterized structs (`struct Pair<A, B>`), `[...]` call-site / struct-literal type arguments, call-site inference, per-instance ownership, compile-time monomorphization, D8 caps, and the settled D13 curried-generics limitation |

## At a glance

```fleen
func id<T>(x: T): T = x
struct Pair<A, B> { first: A, second: B }

func main() {
    print(id(42) as string);            // inferred: id<int>
    print(id[string]("hi"));            // explicit: id<string>
    g = id[int];                        // concrete function value
    print(g(9) as string);
    p = Pair[int, string] { first: 42, second: "age" };
    print(p.first as string);
    print(p.second);
}
```

See `tests/e2e/valid/generic_demo.fln`, `generic_option.fln`,
`generic_pair.fln`, `generic_recursive_call.fln`, `generic_lower.fln`, and
`generic_content_version.fln` for runnable examples.
