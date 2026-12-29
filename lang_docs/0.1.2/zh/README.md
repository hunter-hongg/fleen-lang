# Fleen 0.1.2 · Shape 与独立可执行语言参考文档

本文档是 Fleen 编程语言 0.1.2 的完整参考，覆盖当前工具链已实现的全部语法与特性，按语法类别组织，每条语法均附示例。保留字总表、运算符优先级和运行时错误列表见[附录](15-appendix.md)。

> **状态：已随 0.1.2 发布（`v0.1.2` tag）。** 0.1.x 不是 semver 稳定性承诺，1.0.0 才是。

相对 0.1.1 的新增特性是 **shape 系统与独立可执行**（完整规则见[第 18 章](18-shapes.md)与[第 19 章](19-standalone.md)）：`shape` 声明、`conform <Target> <Shape>[<Args>]` 实现、类型参数约束 `[T: Show]` 与点调用方法 `x.show()`（D1–D4）；新增的 `fleen-run` crate 可一步运行 `.fln` 源码（`fleen-run <file.fln>`），也可在构建期嵌入编译后的字节码，运行时解包到私有临时目录并执行（`fleen-run --embedded [--temp-dir DIR]`，D5）。**字节码零改动**：不新增操作码、`FieldTypeTag` 值或表，也不提升字节码版本——基线保持内容驱动的 v10。

破坏性变更集：**`shape` 和 `conform` 成为保留字**——把绑定、函数、struct、枚举或模块内条目命名为 `shape` 或 `conform` 的程序必须改名。`x.show()` 是此前会解析失败的新表达式形式。

相对 0.1.0，**泛型**（完整规则见[第 17 章](17-generics.md)）是 0.1.1 的新增特性：无约束泛型函数 `func id<T>(x: T): T` 与参数化结构体 `struct Pair<A, B>`；调用点方括号类型实参 `id[int](42)` / `id[int]`、按实参推断，以及 `Pair[int, string] { … }` 字面量；逐实例所有权判定（D6）与编译期单态化，每个方案最多 256 个实例、每个模块最多 1024 个（D8）。**字节码零改动**；0.1.1 不新增保留字。

历史重点：0.1.0 的四个板块（元组、map 可变写与 `std.map.entries`、字符串转义与 `std.str` 内建、通道 `close` 与 `select`、字节码 v10）；**`map[K, V]` 类型与 `std.map` 八辅助函数批量**（0.0.11）；**字符串插值 `"${expr}"` 与 `\$` 转义**、`Result` 移入 std 声明（预导入三元组不可遮蔽）（0.0.10）；**`break` / `continue`**、零载荷变体模式与联合覆盖、Result-`choose` 的 `otherwise`、std.str 批量内建（0.0.9）；**逐文件特性标志 `#feature curry`**、两段式柯里化声明、柯里化箭头函数类型、隐式部分应用（0.0.8）；**参数化枚举 `enum Option<T>`** 与递归模式（0.0.7）；**枚举 `enum`**（0.0.6）；**`unsafe`/`trusted` 与指针 `ptr<T>`/`addr`/`deref_ptr`**（0.0.5）；数组库 `std.arr.concat`/`flatten` 与迭代 `foldl`/`foldr`（第 13 章）。

## 目录

| 章节 | 主题 |
|------|------|
| [01 词法结构](01-lexical-structure.md) | 注释、标识符、保留字（**`shape`、`conform`，0.1.2**；`map`，0.0.11；`select`，0.1.0）、字面量、字符串插值 `"${expr}"` 与 `\$` 转义（0.0.10）、`#feature` 头部指令（0.0.8） |
| [02 语句与分号](02-statements-and-semicolons.md) | 语句形式（`break` / `continue`，0.0.9；解构，0.1.0）、分号规则、自动分号插入 |
| [03 变量与赋值](03-variables-and-assignment.md) | 绑定、`const`、类型标注、赋值、遮蔽 |
| [04 类型](04-types.md) | 全部类型：基本类型、数组、struct、enum 与类型参数（0.0.7）、`map[K, V]`（0.0.11）、元组 `(T₁, …, Tₙ)`（0.1.0）、Range、box、ref、Result（移入 std 声明，0.0.10）、Future、channel、ptr、函数类型（柯里化箭头拼写，0.0.8） |
| [05 运算符](05-operators.md) | 算术、比较、逻辑、`as`、一元与后缀运算符（map 键查找 `m[k]`，0.0.11；元组字段 `t.i` 与 map 写 `m[k] = v`，0.1.0）、指针运算符 |
| [06 控制流](06-control-flow.md) | `if`/`elif`/`else`、`while`、`for`（`(k, v)` 循环模式迭代 `std.map.entries`，0.1.0；没有对 map 的 `for`）、`break` / `continue`（0.0.9）、`choose`（含 `Result`/`enum` 穷尽匹配与元组模式，0.1.0）、解构绑定与赋值 |
| [07 函数](07-functions.md) | 函数声明、两段式柯里化声明（0.0.8）、参数、返回值、隐式部分应用（0.0.8）、函数值 |
| [08 所有权](08-ownership.md) | Copy 与 owned 值（map 始终 owned，0.0.11；元组按元素判定，0.1.0）、偏应用的捕获语义（0.0.8）、`move`、`clone`、`box`/`deref`、`ref` 参数、异步/指针边界 |
| [09 错误处理](09-error-handling.md) | `Result`（移入 std 声明；预导入三元组不可遮蔽，0.0.10）、`Ok`/`Err`、`?` 运算符、map 查找返回 `Result[V, string]`（0.0.11）、用 `choose` 处理 `Result`（`otherwise` 与一般分支，0.0.9） |
| [10 异步与 await](10-async-await.md) | `async func`、`Future<T>`、`await`、`await?`、执行器、定时器 |
| [11 通道](11-channels.md) | `channel<T>`、`send`、`recv`、`split`、`std.concurrent.close` + `unit` EOF 哨兵 + `select`（0.1.0） |
| [12 模块](12-modules.md) | `import`、`pub`、可见性、模块解析 |
| [13 标准库](13-standard-library.md) | 每个 std 模块与函数（`std.map.entries`、`std.str.substring`/`slice`/`chars`、`std.concurrent.close`，0.1.0；`std.map` 八辅助函数批量，0.0.11；`std.result` 与预导入三元组，0.0.10；0.0.9 std.str 批量内建） |
| [14 工程与 flint](14-projects-and-flint.md) | 工程布局、`flint.toml`、`flint` 命令、测试 |
| [15 附录](15-appendix.md) | 保留字、运算符优先级、错误、版本备注 |
| [16 不安全与指针](16-unsafe-and-pointers.md) | `unsafe`/`trusted`、`ptr<T>`、`addr`、`deref_ptr`（0.0.5） |
| [17 泛型](17-generics.md) | **0.1.1**：`func f<T>` / `struct S<A, B>`、`[...]` 调用与字面量类型实参、推断、逐实例所有权、单态化与 D8 上限、零字节码改动、D13 柯里化泛型限制 |
| [18 Shapes](18-shapes.md) | **0.1.2**：`shape` 声明、`conform` 实现、类型参数约束 `[T: Show]`、点调用方法 `x.show()`、无 `impl` 关键字的有界多态 |
| [19 Standalone](19-standalone.md) | **0.1.2**：`fleen-run` 一步 `.fln` 运行器与 `--embedded [--temp-dir DIR]` 解包执行路径、`0700` 临时目录、退出码 |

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

最小示例：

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
