# 17 · 泛型（0.1.1）

0.1.1 增加**无约束、编译期单态化**的函数与结构体泛型。没有 trait 约束、
闭包、高阶类型或泛型方法。[0.1.0 参考](../0.1.0/zh/README.md) 的第 01–16 章
继续适用，保持不变。

## 17.1 声明头部使用 `<...>`

函数或结构体声明在名称后带一小组声明局部的类型参数，沿用 0.0.7 参数化
枚举的尖括号语法：

```fleen
func id<T>(x: T): T = x
func swap<A, B>(p: (A, B)): (B, A) = (p.1, p.0)
struct Pair<A, B> { first: A, second: B }
enum Option<T> { Some(T), None }        // 0.0.7 形态，不变
```

类型参数名局限于所在声明；重名报错 `DuplicateTypeParam`。空的 `<>`
报错 `GenericParamsEmpty`。

## 17.2 调用点使用 `[...]`

表达式位置的类型实参**只能用方括号**：

```fleen
func id<T>(x: T): T = x

func main() {
    a = id(42);                // 由实参推断：id<int>
    b = id[string]("hi");      // 显式 T = string
    f = id[int];               // 具体函数值
    print(f(9) as string);
}
```

- 推断按参数结构绑定 `T`。缺少绑定报 `GenericArgInferenceFailed`，
  绑定冲突报 `TypeMismatch`。
- 显式类型实参必须**全量给出**：数量与声明一致（否则
  `GenericArgArityMismatch`），`id[int]` 这类函数值形式也是如此。
- `id<int>(42)` 被拒绝（`GenericCallAngleRejected`），提示改写为
  `id[int](42)`；`<...>` 只用于声明与类型位置。
- 裸泛型函数名不是值（`GenericFunctionValueNeedsArgs`）。
- 方括号后缀只有在内容可解析为类型列表且基项解析为泛型函数时才视作
  类型实参；`x[0]` 与 `arr()[0]` 仍是索引。

参数化结构体在类型位置和字面量中都必须完整应用（结构体字面量不推断
类型实参）：

```fleen
struct Pair<A, B> { first: A, second: B }

func main() {
    q = Pair[int, string] { first: 42, second: "age" };
    q.first = 43;
    print(q.first as string);
    print(q.second);
}
```

类型位置或字面量中的裸 `Pair` 报 `TypeConstructorNeedsArgs`。类型位置
兼容 0.0.7 的 `Pair[int, string]` 与 `Pair<int, string>` 两种写法；
表达式位置只接受 `[...]`。

## 17.3 所有权按具体实例判定

Copy / owned 判定针对**具体实例化后的类型**（D6），而非定义体的 `T`。
`Pair[int, bool]` 可 Copy，`Pair[int, string]` 是 owned，需要 `move`。
同一泛型函数用 Copy 类型实例化时不需要 `move`，用 owned 类型实例化时
则需要：

```fleen
func id<T>(x: T): T = x

func main() {
    print(id(42) as string);          // Copy 实例
    s = "hi";
    print(id(move s));                // owned 实例
}
```

在泛型函数体内，对 `Option[T]` 使用 `choose clone o` 可同时兼容
`Option<int>`（Copy）与 `Option<string>`（owned），move/clone 均按实例判定。

## 17.4 单态化、上限与模块版本

typeck 与 ownership/lower 之间有一个确定性的单态化阶段：对每组不同的
具体类型实参组合，各克隆一次泛型函数体，生成名为 `scheme<arg1, arg2>`
（`id<int>`、`id<string>`）的普通具体函数。复用同一键的递归调用共享
同一个实例。任何 `Type::Param` / `Type::Var` 都不得进入 ownership、
lower、codegen、verify 或 VM（声明骨架与 std 内建签名例外）；
`assert_no_placeholders` 在所有权判定前强制该不变量。

实例增长受 **每scheme 256、每模块 1024** 的上限约束（D8），超限报
`MonomorphizationLimit`。`pub` 泛型在导入模块编译时实例化（D10）；
std 的签名内建保持不变（D11）。

由于单态化只输出普通具体函数，**不新增操作码、不改动 `FieldTypeTag`、
不改动字节码表，也不提升字节码版本**；只含泛型的模块仍处于内容驱动的
`MODULE_VERSION`（v8）。

## 17.5 已定案限制：柯里化泛型（D13）

`#feature curry` 文件仍使用 0.0.8 的两段式声明
（`name: type` + `name(params)`）。柯里化函数体行不能写类型参数
（`SignatureTypeParamMismatch`），因此 `id<T> : T -> T` 形式的柯里化
泛型声明，以及对单态化实例名的 `PartialApply`，**推迟到 0.1.1 之后**
（见 `docs/0.1.1/PLAN.md` 决策 D13）。请使用普通 `func id<T>(...)` 与
`[...]` 具体函数值。
