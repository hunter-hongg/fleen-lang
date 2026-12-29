# 18 · Shapes (0.1.2)

0.1.2 adds a **shape system** for bounded polymorphism. A shape names a set of function signatures; a `conform` declaration implements a shape for a concrete type; generic functions may require shape bounds on type parameters. There is no `impl` keyword, no where-clause, and no operator overloading in this cut.

> **Status: released in 0.1.2 (the `v0.1.2` tag).** Syntax settled in PLAN D1–D4. 0.1.x is not a semver stability promise — 1.0.0 is.

## 18.1 Shape declaration

A `shape` declaration introduces a named set of function signatures. The first parameter is `self` (no explicit type annotation; it stands for the conforming target type).

```fleen
shape Show {
    func show(self): string;
}

shape Eq[T] {
    func eq(self, other: T): bool;
}
```

Shape names live in a declaration-local scope. Repeating a shape name is a `DuplicateShape` error. A shape may carry its own type parameters (`Eq[T]`).

## 18.2 Conform implementation

A `conform` declaration implements a shape for a concrete type. The form is `conform <TargetType> <ShapeName>[<TypeArgs>] { ... }`.

```fleen
import std.str;

shape Show {
    func show(self): string;
}

conform int Show {
    func show(self): string = std.str.from_int(self);
}
```

The target type must be a concrete (non-generic) type or a type applied to concrete arguments. The argument order is fixed: target type first, shape name second.

## 18.3 Type-parameter bounds

Generic declarations may constrain type parameters with shape bounds using `:` after the type-parameter name:

```fleen
func render[T: Show](x: T): string = x.show()
```

Multiple bounded type parameters are comma-separated (each type parameter takes at most one bound after `:`; there is no `+` multi-bound syntax in this cut):

```fleen
func both[T: Show, U: Double](a: T, b: U): string = a.show();
```

Function type-parameter lists and shape type-parameter lists accept both `[...]` and `<...>` delimiters (`func f[T: Show]` and `func f<T: Show>` both parse, as do `shape Eq[T]` and `shape Eq<T>`). Call-site type arguments in expression position use `[...]` (`is_same[int](a, b)`); `<...>` there is rejected (`GenericCallAngleRejected`).

`[T: Show]` means `T` must have a `conform` for `Show` in scope. A call or instantiation that supplies a type without the required conform is a `ShapeBoundNotSatisfied` error.

## 18.4 Method-call syntax

A value of a conforming type may call a shape function with dot syntax:

```fleen
x = 42;
print(x.show());
```

`x.show()` resolves through the matching `conform` implementation (the shape function with `self` bound to `x`). Calling a method name that is not provided by any in-scope shape is a `ShapeMethodNotFound` error.

## 18.5 Notes and limits

- No new opcodes, `FieldTypeTag` values, table changes, or bytecode version bump.
- `shape` and `conform` are reserved keywords in 0.1.2.
- No `impl` keyword, no where-clauses, and no operator overloading in this cut.
- `conform` declarations never overload by target type in the same scope: repeating the same shape and target type is rejected with `DuplicateConform` (``shape `Show` is already implemented for `int` — one `conform` per shape and target type``), while implementing the same shape for different target types in the same scope registers both method bodies under `<Shape>.<method>` and is rejected with `DuplicateBinding` (``duplicate declaration of `Show.show` in same scope``). Declare one `conform` per shape per scope.
