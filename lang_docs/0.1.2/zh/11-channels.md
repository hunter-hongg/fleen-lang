# 11 — 通道

## 11.1 创建通道

<!-- decision: 0.0.4 D3 -->

`channel<T>(cap)` 创建一个携带 `T` 类型值、缓冲容量为 `cap` 的通道：

```fleen
ch = channel<int>(16);       // 有缓冲：最多 16 个值，满之前 send 不挂起
ch = channel<string>(4);     // 携带字符串的通道
ch = channel<int>(0);        // 会合（rendezvous）：无缓冲；send 直接交付值
```

- `channel` 是保留字，有两种形式：类型位置的 `channel<T>` 和表达式位置
  的构造器 `channel<T>(cap)`。
- `cap = 0` 是**会合**通道：不缓冲任何值，`send` 挂起直到接收者取走值。
- `cap < 0` 是运行时错误。

## 11.2 发送与接收

`c.send(v)` 把值放入通道；`c.recv()` 取出一个值。

```fleen
import std.async;
import std.concurrent;
import std.io;

async func producer(c: channel<int>) {
    c.send(1);
    c.send(2);
}

async func consumer(c: channel<int>) {
    a = c.recv();            // a = 1
    b = c.recv();            // b = 2
    std.io.println(a as string, b as string);
}
```

阻塞行为：

| 操作 | 挂起时机 |
|------|----------|
| `c.send(v)` | 缓冲已满——或容量为 0 时，直到接收者取走值；向已关闭通道发送是运行时错误 `SendOnClosedChannel` |
| `c.recv()` | 缓冲为空且通道未关闭（§11.5） |

在异步函数体内这两个操作都不写 `await`；任务自动挂起，在操作可以进行时
被唤醒。值按发送顺序被接收（FIFO）。

## 11.3 载荷所有权

- **Copy** 载荷（`int`、`float`、`bool`、`unit`、函数值）经通道拷贝。
- **owned** 载荷（例如 `string`）转移所有权：`s = c.recv()` 之后，接收
  侧任务拥有该值。
- owned **变量**在发送处必须显式 move 或 clone；**新值**天然转移：

  ```fleen
  async func send_things(c: channel<string>) {
      a = "hello";
      c.send(move a);        // owned 变量：必须显式 move
      c.send("world");       // 新值：不需要关键字
  }
  ```

  对 owned 变量 `a` 写 `c.send(a)` 是编译错误；错误信息会建议
  `move a` 或 `clone a`。
- `ref` 载荷在编译期被拒绝：借用永不穿过通道。

## 11.4 `split` —— 第二个句柄

通道值只有一个所有者。`std.concurrent.split(ch)` 返回**指向同一缓冲区的
第二个句柄**；两个句柄是相互独立的值，寻址同一个通道：

```fleen
ch = channel<int>(0);
peer = std.concurrent.split(ch);

std.async.run([sender(move ch), receiver(move peer)]);
```

- `split` 是让一个通道获得两个句柄的唯一途径。
- `clone ch` 是编译错误——通道不能 clone；请用 `split`。
- 通道不能存入 struct 字段或数组元素；句柄保存在局部变量中并用
  `move` 传递。

## 11.5 `std.concurrent.close` 与 `unit` EOF 哨兵（0.1.0）

<!-- decision: 0.1.0 D26 D27 D28 D36 -->

`std.concurrent.close(ch) -> unit` 关闭通道。`close` 是模块路径内建函数，
**不是**保留字（`close` 仍可作标识符）；它不消费句柄，且是**幂等**的——设置
一个被所有 `std.concurrent.split` 句柄共享的关闭标记。

关闭后：

- 关闭之后尝试 `send` → 运行时错误 `SendOnClosedChannel`。关闭前已经挂起的
  发送（会合交付或已满缓冲区的挂起发送者）仍可交付，由 `recv` 排空。
- `recv` 先排空缓冲残值与关闭前挂起的发送者；排空后，对 **`channel<unit>`**
  返回 **`unit`** 作为 EOF 哨兵——不是 `Result`。`recv` 的返回类型仍是 `T`，
  typeck 不要求调用方处理 EOF。对**非 unit** 通道，关闭后排空再 `recv` 会抛
  `RecvOnClosedChannelTypeMismatch`（在 recv 处；若接收者已在 close 前挂起，则
  在 close 处），因此 `unit` EOF 只有在 `channel<unit>` 上才是类型正确的可观察值。
- `close` 还会唤醒挂起的接收者（`channel<unit>` 上投递 `unit` EOF）以及在该
  通道上等待的 `select` 等待者（已关闭通道处于 recv-ready 状态）。

```fleen
import std.concurrent;
import std.io;

func main() {
    c = channel<unit>(0);
    std.concurrent.close(c);
    eof: unit = c.recv();   // unit EOF 哨兵——不会死锁
    std.io.println("done");
}
```

对非 unit 通道，发送方用自己选定的协议值（例如 `Result` 或哨兵载荷）表示
"发送完毕"，关闭通道只用于唤醒等待者。

## 11.6 `select`（0.1.0）

<!-- decision: 0.1.0 D29 D30 D31 D32 D36 -->

`select` 同时等待多个通道：

```fleen
tag = select {
    when ch1 { v = ch1.recv(); std.io.println("ch1 ", v as string); }
    when ch2 { v = ch2.recv(); std.io.println("ch2 ", v as string); }
    otherwise { std.io.println("nothing ready"); }
};
```

- `select` 是**保留字**。至少要有一个 `when` 分支；`otherwise` 可选。
- 每个 `when` 条件必须是**通道位置**：裸的 `Ident`，命名一个类型为
  `channel<T>` 的局部变量或参数（只读；可变性无关）。其他表达式或非通道
  标识符都是 `SelectNonChannelPlace`。
- 各分支体（含 `otherwise`）是语句块，其自身值被丢弃且必须为 `unit` 类型，
  否则 `SelectArmTypeMismatch`。具体 `recv` 由分支体负责调用，`select` 不
  绑定值。
- **就绪性即 recv 就绪**：缓冲区非空、存在挂起的发送者（会合或缓冲已满），
  或通道已关闭（残值/挂起发送者先排空，然后 EOF）。挂起的接收者不是就绪
  条件。声明顺序中第一个就绪的分支获胜。
- 若无分支就绪：有 `otherwise` 时立即执行它（tag `-1`）；无 `otherwise` 时
  挂起直到任一分支通道变为 recv-ready。若无 `otherwise` 且没有任何任务可运行，
  则是 `ChannelDeadlock`。
- 整个 `select` 是返回 `int` **标签**的表达式：第一个就绪分支的 0 基下标，
  或执行 `otherwise` 时的 `-1`。语句位置按普通语句丢弃规则丢弃标签。

## 11.7 死锁

`for` 不能遍历通道。当一次 `run` 的任务集无法再取得进展——每个剩余任务都
挂在某个通道 send/recv 或无 `otherwise` 的 `select` 上，而没有任何任务会满足
它——运行时**立即**抛出 `ChannelDeadlock` 错误，而不是一直等待：

```fleen
async func lonely(c: channel<int>) {
    v = c.recv();            // 没有人会发送
}

func main() {
    ch = channel<int>(0);
    std.async.run([lonely(move ch)]);    // 运行时错误：ChannelDeadlock
}
```

对非 unit 通道，发送方用自己选定的协议值表示"发送完毕"——例如一个
`Result` 或哨兵载荷——由接收方用 `choose` 匹配（§11.5）。

## 11.8 完整示例

```fleen
import std.async;
import std.concurrent;
import std.io;

async func ping(ch: channel<int>) {
    n = 0;
    while n < 3 {
        ch.send(n);
        n = n + 1;
    }
}

async func pong(peer: channel<int>) {
    got = 0;
    while got < 3 {
        v = peer.recv();
        std.io.println("got ", v as string);
        got = got + 1;
    }
}

func main() {
    ch = channel<int>(0);              // 会合通道
    peer = std.concurrent.split(ch);
    std.async.run([ping(move ch), pong(move peer)]);
}
```

```text
$ cargo fln pingpong.fln
got 0
got 1
got 2
```
