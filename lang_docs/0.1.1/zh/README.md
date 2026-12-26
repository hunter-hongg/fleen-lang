# Fleen 0.1.1 · 泛型语言参考

本参考覆盖 0.1.0 完整语言参考之上的 **0.1.1 泛型新增特性**。
[0.1.0 参考](../0.1.0/zh/README.md) 的第 01–16 章保持不变；不新增保留字、
词法 token、操作码、`FieldTypeTag` 值或字节码表，也不提升字节码版本。

> **状态：开发中。** 0.1.x 不是 semver 稳定性承诺，1.0.0 才是。
> 在 `v0.1.1` 发布流水线完成前，已发布语言仍是 0.1.0。

## 目录

| 章节 | 主题 |
|------|------|
| [17 泛型](17-generics.md) | 无约束函数级泛型 `func id<T>`、参数化结构体 `struct Pair<A, B>`、调用点与结构体字面量的 `[...]` 类型实参、调用点推断、逐实例所有权、编译期单态化、D8 上限，以及已定案的 D13 柯里化泛型限制 |

## 速览

```fleen
func id<T>(x: T): T = x
struct Pair<A, B> { first: A, second: B }

func main() {
    print(id(42) as string);            // 推断：id<int>
    print(id[string]("hi"));            // 显式：id<string>
    g = id[int];                        // 具体函数值
    print(g(9) as string);
    p = Pair[int, string] { first: 42, second: "age" };
    print(p.first as string);
    print(p.second);
}
```

可运行示例见 `tests/e2e/valid/generic_demo.fln`、`generic_option.fln`、
`generic_pair.fln`、`generic_recursive_call.fln`、`generic_lower.fln` 与
`generic_content_version.fln`。
