# Fleen 0.1.1 · 泛型语言参考文档

本文档是 Fleen 编程语言 0.1.1 的完整参考，覆盖当前工具链已实现的全部语法与特性，
按语法类别组织，每条语法均附示例。保留字总表、运算符优先级和运行时错误
列表见[附录](15-appendix.md)。

> **状态：开发中。** 0.1.x 不是 semver 稳定性承诺，1.0.0 才是。在 `v0.1.1`
> 发布流水线完成前，已发布语言仍是 0.1.0。

相对 0.1.0 的新增特性是**泛型**（完整规则见[第 17 章](17-generics.md)）：
无约束泛型函数 `func id<T>(x: T): T` 与参数化结构体 `struct Pair<A, B>`；
调用点方括号类型实参 `id[int](42)` / `id[int]`、按实参推断，以及
`Pair[int, string] { … }` 字面量；逐实例所有权判定（D6）与编译期单态化，
每个方案最多 256 个实例、每个模块最多 1024 个（D8）。**字节码零改动**：
不新增操作码、`FieldTypeTag` 值或表，也不提升字节码版本；相对 0.1.0
不新增保留字，breaking 集合为空。

相对 0.0.11，0.1.0 新增/变更重点是四个板块：**元组** `(T₁, …, Tₙ)`——位置字段
访问 `t.i`、元组模式与 `(a, b) = expr;` 解构语句（第 01 章 §1.4、第 04 章
§4.15、第 06 章 §6.3/§6.4/§6.8）；**map 可变写与迭代**——`m[k] = v` 原地 upsert
语句与 `std.map.entries(m)` 供 `for (k, v) in std.map.entries(m)` 使用
（第 05 章 §5.9、第 13 章 §13.11）；**字符串转义与内建**——`\0` / `\b` / `\f` /
`\uXXXX` 与 `std.str.substring` / `slice` / `chars`（第 01 章 §1.4、第 13 章
§13.2）；**通道 `close` 与 `select`**——`std.concurrent.close(ch)`、
`channel<unit>` 的 `unit` EOF 哨兵与 `select { when … [otherwise] }`
（第 11 章 §11.5/§11.6）。**字节码 v10，内容驱动**——八条新操作码
（`MapSet` 0xA6、`TupleNew` 0xA7、`TupleGet` 0xA8、`TupleIs` 0xA9、
`TuplePayload` 0xAA、`MapSetGlobal` 0xAB、`ChanClose` 0xCF、`Select` 0xD0）
与 `FieldTypeTag::Tuple = 14`；只有真正编码了 v10 触发集中操作码的模块才是
v10，其余模块保持 0.0.11 版本。

破坏性变更集：**`select` 成为保留字**——把绑定、函数、struct、枚举或模块内条目
命名为 `select` 的程序必须改名。四个转义（`\0` `\b` `\f` `\uXXXX`）从
`InvalidEscape` 变为合法；不提供 `\xHH`。`close` 仍是普通标识符
（`std.concurrent.close`）。0.1.x 不是 semver 稳定性承诺，1.0.0 才是。

历史重点：**`map[K, V]` 类型、`map { k -> v }` 字面量、`m[k]` 访问与 `std.map`
八辅助函数批量**（0.0.11，第 01/04/05/13 章）、**字符串插值 `"${expr}"` 与 `\$` 转义**、`Result` 移入 std 声明
（预导入三元组不可遮蔽）（0.0.10，第 01/05/09/13 章）、
**`break` / `continue`**、零载荷变体模式与联合覆盖、
Result-`choose` 的 `otherwise`、std.str 批量内建（0.0.9，第 02/06/09/13 章）、
**逐文件特性标志 `#feature curry`**、两段式柯里化声明、柯里化箭头
函数类型、隐式部分应用（0.0.8，第 01/04/07/08 章）、
**参数化枚举 `enum Option<T>`** 与递归模式（0.0.7，第 04/06 章）、
**枚举 `enum`**（0.0.6，第 04/06 章）、
**`unsafe`/`trusted` 与指针 `ptr<T>`/`addr`/`deref_ptr`**（0.0.5，第 16 章）、
数组库 `std.arr.concat`/`flatten` 与迭代 `foldl`/`foldr`（第 13 章）。

## 目录

| 章节 | 主题 |
|------|------|
| [01 词法结构](01-lexical-structure.md) | 注释、标识符、保留字（**`map`，0.0.11；`select`，0.1.0**）、字面量（**元组字面量与四个新转义，0.1.0**；含 map 字面量，0.0.11）、字符串插值 `"${expr}"` 与 `\$` 转义（0.0.10）、`#feature` 头部指令（0.0.8） |
| [02 语句与分号](02-statements-and-semicolons.md) | 语句形式（`break` / `continue`，0.0.9；**解构，0.1.0**）、分号规则、自动分号插入 |
| [03 变量与赋值](03-variables-and-assignment.md) | 绑定、`const`、类型标注、赋值、遮蔽 |
| [04 类型](04-types.md) | 全部类型：基本类型、数组、struct、enum 与类型参数（0.0.7）、**元组 `(T₁, …, Tₙ)`（0.1.0）**、Range、box、ref、Result（移入 std 声明，0.0.10）、**`map[K, V]`（0.0.11）**、Future、channel、ptr、函数类型（柯里化箭头拼写，0.0.8） |
| [05 运算符](05-operators.md) | 算术、比较（**map 与元组不支持 `==`**）、逻辑、`as`、一元与后缀运算符（**map 键查找 `m[k]`，0.0.11；元组字段 `t.i` 与 map 写 `m[k] = v`，0.1.0**）、指针运算符 |
| [06 控制流](06-control-flow.md) | `if`/`elif`/`else`、`while`、`for`（**`(k, v)` 循环模式迭代 `std.map.entries`，0.1.0**；没有对 map 的 `for`）、`break` / `continue`（0.0.9）、`choose`（含 `Result`/`enum` 穷尽匹配与**元组模式**，0.1.0）、**解构绑定与赋值** |
| [07 函数](07-functions.md) | 函数声明、两段式柯里化声明（0.0.8）、参数、返回值、隐式部分应用（0.0.8）、函数值 |
| [08 所有权](08-ownership.md) | Copy 与 owned 值（**map 始终 owned，0.0.11；元组按元素判定，0.1.0**）、偏应用的捕获语义（0.0.8）、`move`、`clone`、`box`/`deref`、`ref` 参数、异步/指针边界 |
| [09 错误处理](09-error-handling.md) | `Result`（移入 std 声明；预导入三元组不可遮蔽，0.0.10）、`Ok`/`Err`、`?` 运算符、**map 查找返回 `Result[V, string]`（0.0.11）**、用 `choose` 处理 `Result`（`otherwise` 与一般分支，0.0.9） |
| [10 异步与 await](10-async-await.md) | `async func`、`Future<T>`、`await`、`await?`、执行器、定时器 |
| [11 通道](11-channels.md) | `channel<T>`、`send`、`recv`、`split`、**`std.concurrent.close` + `unit` EOF 哨兵 + `select`（0.1.0）** |
| [12 模块](12-modules.md) | `import`、`pub`、可见性、模块解析 |
| [13 标准库](13-standard-library.md) | 每个 std 模块与函数，含签名和示例（**`std.map.entries`、`std.str.substring`/`slice`/`chars`、`std.concurrent.close`，0.1.0**；`std.map` 八辅助函数批量，0.0.11；`std.result` 与预导入三元组，0.0.10；0.0.9 std.str 批量内建） |
| [14 工程与 flint](14-projects-and-flint.md) | 工程布局、`flint.toml`、`flint` 命令、测试 |
| [15 附录](15-appendix.md) | 保留字、运算符优先级、运行时/编译期错误（**0.1.0 元组 / map 写 / select 诊断与 v10 校验错误**）、版本备注 |
| [16 不安全与指针](16-unsafe-and-pointers.md) | `unsafe`/`trusted`、`ptr<T>`、`addr`、`deref_ptr`（0.0.5） |
| [17 泛型](17-generics.md) | **0.1.1**：`func f<T>` / `struct S<A, B>`、`[...]` 调用与字面量类型实参、推断、逐实例所有权、单态化与 D8 上限、零字节码改动、D13 柯里化泛型限制 |

## 运行 Fleen 程序

源文件使用扩展名 `.fln`。

```bash
# 编译并运行单个文件
cargo fln hello.fln

# 编译并运行工程（一个模块目录树）
cargo fln --project myproj

# 通过 flint 包管理器运行
cd myproj
flint run
```

一个最小的程序：

```fleen
// hello.fln
import std.io;

func main() {
    std.io.println("Hello, Fleen");
}
```

```text
$ cargo fln hello.fln
Hello, Fleen
```
