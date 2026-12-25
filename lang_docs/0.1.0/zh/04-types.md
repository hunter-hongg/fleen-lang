# 04 — 类型

每个值都有静态确定的类型。类型在程序运行前检查；类型之间没有隐式转换。

## 4.1 基本类型

| 类型 | 取值 | 示例 |
|------|------|------|
| `int` | 64 位有符号整数 | `42`、`0 - 7` |
| `float` | 64 位浮点数 | `3.14` |
| `bool` | `true`、`false` | `true` |
| `string` | UTF-8 文本 | `"hello"` |
| `unit` | 唯一的空值 | `print(...)` 的结果 |

```fleen
i: int = 42
f: float = 3.14
b: bool = true
s: string = "hello"
```

`unit` 是表达式不携带信息时的类型，例如无返回值函数的返回值：

```fleen
func greet(name: string) {
    print("Hello, ", name);       // greet 返回 unit
}
u: unit = greet("ada");
```

## 4.2 函数类型

函数类型有两种拼写。传统拼写写作 `(T1, T2) -> R`——参数列表加返回类型。自
0.1.0 起，不带 `->` 的 `(T1, …, Tn)` 在**所有类型位置**都是元组类型（第 04 章
§4.15）；当它作为函数类型位置中 `->` 的左侧出现时，仍保留 0.0.8 D4 的旧含义，
即参数列表（0.1.0 D2）：

```fleen
func add(a: int, b: int): int = a + b

func apply(f: (int, int) -> int, a: int, b: int): int = f(a, b)

r = apply(add, 1, 2);      // r = 3
```

**柯里化箭头拼写（0.0.8）**：开启 `#feature curry` 的文件中，函数类型写作
`T1 -> T2 -> R`——`->` **右结合**，`int -> int -> int` 是一个有两个参数的函数的
类型，与 `(int, int) -> int` 完全等价；传统拼写在标志开启的文件中依然合法，
两者规范化为同一个函数类型。参数一侧的括号保留分组：`(int -> int) -> int`
接收一个函数，`((int, int) -> int) -> int` 接收一个两参数函数。`() -> T` 是
**零参数**函数类型，`unit -> T` 是**一个**类型为 `unit` 的参数——两者不同。

```fleen
#feature curry

add: int -> int -> int
add(a, b) = a + b

inc: int -> int
inc(n) = n + 1

// 参数一侧的括号保留分组：(int -> int) -> int 接收一个函数
apply_twice: (int -> int) -> int -> int
apply_twice(f, x) = f(f(x))

t = apply_twice(inc, 1);    // t = 3
```

`() -> T` 是**零参数**函数类型，`unit -> T` 是**一个**类型为 `unit` 的参数——
两者是不同的类型。函数是一等值，可以绑定、作为参数传递、作为返回值。函数值是
Copy 类型。

> **标志门控（D16）**：箭头拼写**只在 `#feature curry` 开启的文件中是类型语法**。
> 标志关闭的文件保持 0.0.7 的类型语法原样，`int -> int` 在那里仍是旧的解析错误；
> 标志开启但从未使用箭头类型的文件不受影响。诊断信息按所在文件的标志渲染——
> 标志开启的文件报 `int -> int -> int`，标志关闭的文件报 `(int, int) -> int`。

## 4.3 数组 `[T]`

`[T]` 是元素类型为 `T` 的数组：

```fleen
a = [1, 2, 3];              // a: [int]
names = ["ada", "bob"];     // names: [string]
empty: [int] = [];          // 空字面量必须标注类型
```

用 `[i]` 读写元素，所有索引在运行时都有边界检查：

```fleen
x = a[0];        // x = 1
a[1] = 10;       // a 变为 [1, 10, 3]
```

读取元素会产生元素的 **拷贝**。越界（包括负数）是运行时错误 `IndexOutOfRange`，而不是环绕访问。

数组即使元素是 Copy 类型也始终是 **owned** 值：整体会被 move 或深拷贝（第 08 章）：

```fleen
t = clone a;     // 深拷贝：新数组和新元素
u = move a;      // 转移：a 随后不可用
```

元素类型必须一致：

```fleen
bad = [1, "a"];        // 错误：ArrayTypeMismatch
```

## 4.4 `enum` 与类型参数（0.0.6 / 0.0.7）

<!-- decision: 0.0.7 D1 -->

`enum` 声明一个标签联合类型：一组有序变体，每个变体可选地携带带类型的载荷。
0.0.7 起，`enum` 头部还可以声明**类型参数**，成为类型构造器：

```fleen
enum Shape {
    Point,
    Circle(float),
    Rect(float, float),
}

enum Option<T> {
    Some(T),
    None,
}

enum Pair<A, B> {
    P(A, B),
}
```

- `enum` 是保留字（0.0.6）。
- 变体名是构造器：`Shape.Circle(2.0)`（点号形式）或 `Circle(2.0)`（无歧义时可裸写）。有载荷的变体省略括号时不是构造器。
- **类型参数**（0.0.7，D1）只存在于声明内部：它们不是值，只在载荷类型中被引用，并遮蔽同名的外层项。每个使用点都必须**完整应用**类型实参——裸写 `Option` 出现在类型位置是 `TypeConstructorNeedsArgs`，实参过多是 `ArityMismatch`。
- **两种使用点拼写**（0.0.7，D9）等价：尖括号 `Option<int>` 与方括号 `Pair[int, string]`（内建 `Result[T, E]` 的风格）；构造器位置由实参类型推断参数。
- **`is_copy` 按类型实参判定**（0.0.7，D2）：`Option<int>` 是 Copy（实参 Copy），`Option<string>` 是 owned；`Pair[int, int]` 是 Copy，`Pair[int, string]` 是 owned。非参数化枚举沿用 0.0.6 规则（所有载荷 Copy → Copy）。
- **递归枚举在编译期被拒绝**（`RecursiveEnum`），对参数化载荷同样生效：`enum List<T> { Cons(T, List<T>) }` 是编译错误（0.0.7，D3）。
- 枚举不支持 `==`/`!=`，也不能 `as string`。
- 匹配：当每个变体都有分支时 `choose` 穷尽（不需要 `otherwise`，D3）。0.0.7 的模式支持**完整多载荷解构** `when Rect(w, h)`、**嵌套模式** `when Ok(Some(x))`、**或模式** `when 1 | 2` 与**类型守卫** `when v: int`（第 06 章 §6.4）。
- 在 `choose` 中消费 owned 枚举应使用 `choose move <expr>`；`Option<int>` 这类 Copy 枚举不需要。

```fleen
func area(s: Shape): float {
    choose move s {
        when Point { 0.0 }
        when Circle(r) { 3.14159 * r * r }
        when Rect(w, h) { w * h }
    }
}

func get(o: Option<int>): int {
    choose o {          // Option<int> 是 Copy，无需 move
        when Some(v) { v }
        when None { 0 - 1 }
    }
}
```

## 4.5 Range

`Range` 是表示整数区间（右端开）的内建类型。通过 `std.collection.range` 中的构造函数创建（导入后可裸用，第 13 章）：

```fleen
import std.collection.range;

r = range(3);          // 区间 0..3（0, 1, 2）
r2 = range_from(2, 5); // 区间 2..5（2, 3, 4）
```

没有 `..` 运算符语法。`Range` 用于 `for`（第 06 章 §6.3），且是 Copy 类型：

```fleen
for i in range(3) {
    print(i as string);      // 0 1 2
};
```

当 start == end 时区间为空。

## 4.6 struct

`struct` 是用户定义的聚合类型。字段用逗号分隔，字面量必须初始化全部字段：

```fleen
struct Point {
    x: int,
    y: int,
}

p = Point { x: 1, y: 2 };
n = p.x;        // 字段读取（Copy 字段复制值；owned 字段复制/转移遵循所有权）
p.y = 3;        // 字段写入（仅限局部/全局变量的直接字段）
```

`struct` 的复制性由字段决定：如果所有字段都是 Copy 类型，则 `struct` 是 Copy 类型；只要有任何 owned 字段，`struct` 就是 owned 类型。

```fleen
struct Pair { a: int, b: int }           // Copy
struct Wrap { s: string }               // owned
```

跨模块使用需 `pub`（第 12 章）。


## 4.7 box\<T\>

`box<T>` 是堆分配的单一所有者单元格：

```fleen
b = box 42;             // b: box<int>
n = deref b;            // 读取：42（拷贝）
deref b = n + 1;        // 写入：单元格变为 43
c = clone b;            // 新 box，内层值也被拷贝
```

`deref b` 产生内层值的拷贝。允许的内层类型：`int`、`float`、`bool`、`string`、`box<U>`、`Result<T, E>`。不允许从 box 中 `move deref b` 取出值（使用 `clone deref b` 获取 owned 拷贝）。详见第 08 章 §8.4。

## 4.8 ref T

`ref T` 是只读借用，**仅**允许用作函数参数类型（第 08 章 §8.5）：

```fleen
func shout(s: ref string): int {
    print(s);           // 只读使用借用的字符串
    42
}

name = "fleen";
r = shout(name);        // 隐式借用，不转移所有权
```

## 4.9 Result\<T, E\>

`Result<T, E>` 表示成功 `Ok(value)` 或失败 `Err(error)`：

```fleen
func div(a: int, b: int): Result<int, string> {
    if b == 0 { Err("division by zero") } else { Ok(a / b) }
}

q = div(10, 2)?;        // 在 Result 返回函数中传播错误（第 09 章）
```

**移入 std 声明（0.0.10，D1）**：`Result` 现在是一个真实声明的参数化枚举——
`std/result.fln` 声明 `pub enum Result<T, E> { Ok(T), Err(E) }`，是语言层的
事实来源。它的行为与 0.0.7 的参数化枚举（第 04 章 §4.4）一致，但无需导入：
`Result`、`Ok`、`Err` 是每个文件都可用的预导入名（第 09 章 §9.1、第 13 章
§13.10）。编译器把 `std.result.Result` 按规范路径映射到内部表示，运行时
编码不变——该声明不产生 `enum_defs` 表项。

`Result` 是 owned 类型（除非 `T` 和 `E` 都是 Copy 且不持有 owned 成分的特例）。构造器 `Ok` 和 `Err` 是保留形式（且不可遮蔽，第 09 章 §9.1）。用 `?` 运算符传播，用 `choose` 匹配（第 09 章）。它的类型实参同样接受两种拼写：`Result<int, string>` 与 `Result[int, string]`。

## 4.10 Future\<T\>

`async func` 返回 `Future<T>`。只能用 `await`（后缀运算符）驱动，驱动后得到 `T`：

```fleen
async func half(n: int): int { n / 2 }

r = half(10) await;     // r: int
```

`Future<T>` 是 owned、非 Copy 类型，且不可跨 `await`/任务/通道边界存储或转移到 async 世界之外（第 10 章）。

## 4.11 channel\<T\>

`channel<T>` 是并发任务间的通信端点：

```fleen
ch = channel<int>(4);        // 容量为 4 的 int 通道
```

`channel<T>` 由保留构造器 `channel<T>(cap)` 创建，只能 move（不能 `clone`），是 owned、非 Copy 类型（第 11 章）。

## 4.12 ptr\<T\>（0.0.5，unsafe）

`ptr<T>` 是原始指针，仅用于 `unsafe`/`trusted` 函数体内。相关操作：`addr x`（取地址）、`deref_ptr p`（解引用读写）。

规则（第 16 章）：
- `ptr<T>` 是非 Copy、只能 move 的类型，且 **不可存储**（不能放在 struct 字段、数组元素、`box` 单元格或全局变量中）。
- `ptr<T>` **不可跨越** `await`/任务/通道边界。
- 只能对可取地址的左值使用 `addr`；参数是不可变的（`AddrOfImmutable`）、`ref` 参数（`AddrOfRefParam`）等情况被拒绝。
- 每次使用指针都是 unsafe 操作，必须在 `unsafe` 或 `trusted` 函数体内。

```fleen
unsafe func raw_op(x: int): int {
    p = addr x;            // p: ptr<int>
    n = deref_ptr p;
    deref_ptr p = n + 1;
    n
}
```

## 4.13 map\[K, V\]（0.0.11；0.1.0 元组进入 V 槽）

<!-- decision: 0.1.0 D9 D16 -->

`map[K, V]` 是键→值结构——数组、struct、枚举之后的第四种复合类型。键类型被
限制在白名单 `{int, bool, string}` 内（**0.1.0 不变**：元组键被拒绝，因为需要
深度 `==`，而它要等 0.1.1）；值类型 `V` 可以是任何可存储类型（`V` 中不允许出现
`Future`、`channel`、`ptr`）；0.1.0 起，**每个元素都是 Copy** 的元组也可作为
`V`（§4.15），含非 Copy 元素的元组在 `V` 槽报 `MapValueNotOwned`。

map 字面量用保留字 `map` 书写：

```fleen
ages = map { "alice" -> 30, "bob" -> 25 };   // map[string, int]
counts = map { 1 -> "one", 2 -> "two" };     // map[int, string]
flags = map { true -> 1, false -> 0 };       // map[bool, int]

empty: map[string, int] = map {};            // 空字面量必须标注类型
```

规则：

- `map` 是**保留字**（0.0.11）——把变量 / 函数 / struct / 枚举命名为 `map`
  是编译错误。
- 键必须是 `int`、`bool` 或 `string`；其他键类型都是 `MapKeyNotComparable`。
  `float`、`unit`、`Range`、枚举、struct、数组、元组、`Result` 键全部被拒绝
  （其他键类型的深度 `==` 要等 0.1.1）。
- 值槽遵循普通可存储纪律：`V` 中不允许出现 `Future`、`channel`、`ptr`
  （与数组元素、struct 字段同一规则）。元组在 `V` 槽还要求每个元素都是 Copy，
  否则 `MapValueNotOwned`。
- 字面量中重复的键原地覆盖：`map { 1 -> "a", 1 -> "b" }` 只有一条记录，
  值为 `"b"`。
- 保留插入顺序：`std.map.keys` / `std.map.values` 按源码插入顺序返回。

读取使用与数组相同的索引后缀（第 05 章 §5.8），返回 `Result[V, string]`——
缺失的键是 `Err` **值**，而不是崩溃：

```fleen
m = map { "a" -> 1, "b" -> 2 };
r = m["a"];               // Ok(1)
miss = m["z"];            // Err("key not found")

func lookup(m: map[string, int], k: string): Result<int, string> {
    v = m[k]?;            // `?` 与索引组合
    Ok(v)
}

nested = map { "row" -> map { "x" -> 7 } };
x = nested["row"]["x"];   // 链式查找骑在 Ok 载荷上：Ok(7)
```

用错误类型的键索引 map 是编译错误（`ArgTypeMismatch`）。map 不支持 `==`、
`as string`，也**没有对 map 本身的 `for` 迭代**——可用解构循环头迭代
`std.map.entries(m)`（`for (k, v) in std.map.entries(m)`），或迭代
`std.map.keys(m)` / `std.map.values(m)`（第 06 章 §6.3、第 13 章 §13.11）。

`m[k] = v` 是原地 upsert 语句（第 05 章 §5.9）。map 与 `K`、`V` 无关地
**始终是 owned**（数组的姿态——第 08 章）。辅助函数位于 `std.map`
（第 13 章 §13.11）。

## 4.14 Copy 与 owned 类型（总结）

每个类型要么是 **Copy**，要么是 **owned**。这决定赋值、传参行为（第 08 章）：

| 类别 | 类型 | 语义 |
|------|------|------|
| Copy | `int`、`float`、`bool`、`unit`、函数值、`Range`、所有字段均为 Copy 的 `struct`、所有载荷均为 Copy 的 `enum`（参数化枚举按实参判定，0.0.7）、所有元素均为 Copy 的元组（0.1.0） | 隐式拷贝 |
| owned | `string`、`[T]`（始终）、`map[K, V]`（始终，0.0.11）、`box<T>`、含有任何 owned 字段的 `struct`、含有 owned 成分的 `Result<T,E>`、`Future<T>`、`channel<T>`、按载荷/实参含 owned 成分的 `enum`、含任何 owned 元素的元组（0.1.0）、`ptr<T>`（非 Copy，只能 move） | 单一所有者；`move` 转移，`clone` 深拷贝 |

`ref T` 既非 Copy 也非 owned，它是借用，只能用作参数类型。指针 `ptr<T>`（0.0.5）是 owned、move-only 的非 Copy 类型——见 §4.12 与[第 16 章](16-unsafe-and-pointers.md)。

## 4.15 元组 `(T₁, …, Tₙ)`（0.1.0）

<!-- decision: 0.1.0 D1 D2 D3 D4 D5 D6 D7 D8 D9 -->

元组是 `n ≥ 2` 个可能异构类型的定长聚合：

```fleen
pair: (int, string) = (1, "one");
triple = (true, 2.5, 42);
u: () = std.concurrent.close(c);   // 类型位置的 () 是 unit 的别名
```

- **拼写与分组**：`(T₁, …, Tₙ)`，`n ≥ 2`；`(T)` 是分组而非一元元组类型；
  `()` 是 `unit`（D3）；表达式位置的 `()` 会被 `TupleNeedsAtLeastTwoElements`
  拒绝。0.0.8 的旧函数类型 `(int, int) -> int` 在 `->` 左侧仍表示参数列表，
  不带 `->` 时 `(int, int)` 是元组类型（D2）。模式位置 `(p)` 是分组，
  不存在 `(p,)`（D34）。
- **位置字段访问**：`t.0`、`t.1`、…、`t.(n-1)`（D4）；没有命名字段，也没有
  一元元组。越界数字下标是 `TupleIndexOutOfRange`；`t.x` 这类命名字段是
  `TupleFieldNotFound`（元组只能按位置访问）。由于 `.0.1` 会被词法器读成
  浮点字面量，链式位置访问要加括号：`(nested.0).1`。
- **字段读取**：Copy 元组的 `t.i` 是拷贝；owned 元组的 `t.i` 是**深拷贝**
  （沿用 struct 字段读取规则，D6）。元组不会被部分 move——须对整个元组用
  `move` 或 `clone`。
- **`is_copy`**：`is_copy((T₁, …, Tₙ)) = is_copy(T₁) ∧ … ∧ is_copy(Tₙ)`
  （struct 规则，D5）。Copy 元组按值传递；owned 元组遵循 `move` / `clone`。
- **不支持 `==` / `as string`**：分别为 `EqNotComparable` 与
  `ToStrUnsupported`（D7/D8）。深度相等要等 0.1.1 的 traits 工作；元组不能用
  `as string` 转换，也不能嵌入 `${…}`（`InterpUnsupportedType`）。
- **map 槽位（D9）**：元组**不能作为 map 键**（`MapKeyNotComparable`；`K`
  白名单仍为 `{int, bool, string}`）。元组作为 map **值**时要求每个元素都是
  Copy，否则 `MapValueNotOwned`（§4.13）。
- **模式与解构**：`(p₁, …, pₙ)` 加入 `choose` 递归模式文法（D10），
  `(a, b) = expr;` 是解构语句（D11/D33，第 06 章 §6.3 / §6.8）。
- **字节码**：v10（内容驱动的一般化规则）——`TupleNew` 0xA7、
  `TupleGet` 0xA8、`TupleIs` 0xA9、`TuplePayload` 0xAA 与
  `FieldTypeTag::Tuple = 14`；只有编码了八个 v10 操作码之一的模块才是 v10。
