# 18 · Shape（0.1.2）

0.1.2 新增 **shape 系统**，用于有界多态。shape 命名一组函数签名；`conform` 为具体类型实现某个 shape；泛型函数可以对类型参数声明 shape 约束。本次不包含 `impl` 关键字、where 子句或运算符重载。

> **状态：已在 master 实现（S-T01–S-T04）。** 语法在 PLAN D1–D4 定稿。0.1.x 不是 semver 稳定性承诺，1.0.0 才是。

## 18.1 Shape 声明

`shape` 声明引入一组具名函数签名。第一个参数是 `self`（不写显式类型注解；它代表实现该 shape 的目标类型）。

```fleen
shape Show {
    func show(self): string;
}

shape Eq[T] {
    func eq(self, other: T): bool;
}
```

shape 名称位于声明局部作用域。重复的 shape 名称报 `DuplicateShape`。shape 可以带自己的类型参数（如 `Eq[T]`）。

## 18.2 Conform 实现

`conform` 为具体类型实现某个 shape。形式为 `conform <目标类型> <Shape名>[<类型实参>] { ... }`。

```fleen
import std.str;

shape Show {
    func show(self): string;
}

conform int Show {
    func show(self): string = std.str.from_int(self);
}
```

目标类型必须是具体（非泛型）类型，或已应用具体实参的类型。参数顺序固定：先写目标类型，再写 shape 名称。

## 18.3 类型参数约束

泛型声明可以用 `:` 为类型参数添加 shape 约束：

```fleen
func render[T: Show](x: T): string = x.show()
```

多个带约束的类型参数用逗号分隔（每个类型参数在 `:` 后最多写一个约束；本阶段没有 `+` 多约束语法）：

```fleen
func both[T: Show, U: Double](a: T, b: U): string = a.show();
```

函数与 shape 的类型参数列表同时接受 `[...]` 和 `<...>` 分隔符（`func f[T: Show]` 与 `func f<T: Show>`、`shape Eq[T]` 与 `shape Eq<T>` 都能解析）。表达式位置的显式调用类型实参使用 `[...]`（如 `is_same[int](a, b)`）；在那里写 `<...>` 会被拒绝（`GenericCallAngleRejected`）。

`[T: Show]` 表示 `T` 必须在作用域内存在对 `Show` 的 `conform`。如果调用或实例化时提供的类型没有满足要求的 conform，报 `ShapeBoundNotSatisfied`。

## 18.4 方法调用语法

实现了 shape 的值可以用点语法调用 shape 函数：

```fleen
x = 42;
print(x.show());
```

`x.show()` 会解析到匹配的 `conform` 实现（把 `self` 绑定到 `x`）。如果调用的方法名不在任何作用域内 shape 中，报 `ShapeMethodNotFound`。

## 18.5 说明与限制

- 不新增操作码、`FieldTypeTag` 值、表结构，也不提升字节码版本。
- `shape` 与 `conform` 是 0.1.2 的保留字。
- 本次不包含 `impl` 关键字、where 子句或运算符重载。
- `conform` 不会在同一作用域按目标类型重载：同一 shape 加同一目标类型重复实现会报 `DuplicateConform`（``shape `Show` is already implemented for `int` — one `conform` per shape and target type``）；在同一作用域为不同目标类型实现同一 shape，则两个方法体都会注册为 `<Shape>.<method>`，报 `DuplicateBinding`（``duplicate declaration of `Show.show` in same scope``）。每个 shape 在同一作用域只声明一个 `conform`。
