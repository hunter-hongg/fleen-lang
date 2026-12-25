# 11 — Channels

## 11.1 Creating a channel

<!-- decision: 0.0.4 D3 -->

`channel<T>(cap)` creates a channel carrying values of type `T` with a
buffer capacity of `cap`:

```fleen
ch = channel<int>(16);       // buffered: up to 16 values fit before send parks
ch = channel<string>(4);     // channel carrying strings
ch = channel<int>(0);        // rendezvous: no buffer; send hands the value over directly
```

- `channel` is a reserved word with two forms: the type `channel<T>` (in type
  position) and the constructor `channel<T>(cap)` (in expression position).
- `cap = 0` is a **rendezvous** channel: nothing is buffered, and a `send`
  parks until a receiver takes the value.
- `cap < 0` is a runtime error.

## 11.2 Sending and receiving

`c.send(v)` puts a value into the channel; `c.recv()` takes a value out.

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

Blocking behavior:

| Operation | Parks when |
|-----------|------------|
| `c.send(v)` | the buffer is full — or, at capacity 0, until a receiver takes the value; sending on a closed channel is a runtime error (`SendOnClosedChannel`) |
| `c.recv()` | the buffer is empty and the channel is not closed (§11.5) |

Both operations are written without `await` inside an async body; the task
parks automatically and is woken when the operation can proceed. Values are
received in the order they were sent (FIFO).

## 11.3 Payload ownership

- A **Copy** payload (`int`, `float`, `bool`, `unit`, function values) is
  copied through the channel.
- An **owned** payload (for example a `string`) transfers ownership: after
  `s = c.recv()`, the receiving task owns the value.
- An owned **variable** must be moved or cloned explicitly at the send; a
  **fresh** value transfers naturally:

  ```fleen
  async func send_things(c: channel<string>) {
      a = "hello";
      c.send(move a);        // owned variable: explicit move required
      c.send("world");       // fresh value: no keyword
  }
  ```

  Writing `c.send(a)` for an owned variable `a` is a compile error; the
  message suggests `move a` or `clone a`.
- A `ref` payload is rejected at compile time: borrows never cross a channel.

## 11.4 `split` — a second handle

A channel value has a single owner. `std.concurrent.split(ch)` returns a
**second handle to the same buffer**; the two handles are independent values
addressing one channel:

```fleen
ch = channel<int>(0);
peer = std.concurrent.split(ch);

std.async.run([sender(move ch), receiver(move peer)]);
```

- `split` is the only way one channel gains two handles.
- `clone ch` is a compile error — a channel cannot be cloned; use `split`.
- A channel cannot be stored in a struct field or array element; keep handles
  in locals and pass them with `move`.

## 11.5 `std.concurrent.close` and the `unit` EOF sentinel (0.1.0)

<!-- decision: 0.1.0 D26 D27 D28 D36 -->

`std.concurrent.close(ch) -> unit` closes a channel. `close` is a module-path
builtin, **not** a reserved word (`close` remains a valid identifier); it
does not consume the handle, and it is **idempotent**, setting a shared closed
flag visible through every `std.concurrent.split` handle.

After `close`:

- `send` attempted after close → runtime error `SendOnClosedChannel`. Sends
  already parked before close (a rendezvous handoff or a full buffer's parked
  senders) remain deliverable and drain through `recv`.
- `recv` still drains buffered residuals and pre-close parked senders first.
  Once drained, `recv` on a **`channel<unit>`** returns **`unit`** as an EOF
  sentinel — not a `Result`. `recv` keeps its `T` return type; typeck does not
  require callers to handle EOF. On a **non-unit** channel, a closed-drained
  `recv` raises `RecvOnClosedChannelTypeMismatch` (at the recv, or at `close`
  for a receiver already parked), so the `unit` EOF is type-correctly
  observable only on `channel<unit>`.
- Close also wakes parked receivers (with `unit` EOF on `channel<unit>`) and
  `select` waiters on that channel (a closed channel is recv-ready).

```fleen
import std.concurrent;
import std.io;

func main() {
    c = channel<unit>(0);
    std.concurrent.close(c);
    eof: unit = c.recv();   // unit EOF sentinel — no deadlock
    std.io.println("done");
}
```

For a non-unit channel, signal "done" with a protocol value (for example a
`Result` or a sentinel payload) and close it only to wake waiters.

## 11.6 `select` (0.1.0)

<!-- decision: 0.1.0 D29 D30 D31 D32 D36 -->

`select` waits on several channels at once:

```fleen
tag = select {
    when ch1 { v = ch1.recv(); std.io.println("ch1 ", v as string); }
    when ch2 { v = ch2.recv(); std.io.println("ch2 ", v as string); }
    otherwise { std.io.println("nothing ready"); }
};
```

- `select` is a **reserved word**. At least one `when` arm is required;
  `otherwise` is optional.
- Each `when` condition must be a **channel place** — a bare `Ident` naming a
  local or parameter of type `channel<T>` (read-only; mutability is
  irrelevant). Any other expression or non-channel identifier is
  `SelectNonChannelPlace`.
- Arm bodies (including `otherwise`) are statement blocks whose own value is
  discarded and must be `unit`-typed (`SelectArmTypeMismatch` otherwise). The
  arm body is responsible for calling `recv` on the ready channel; `select`
  does not bind a value.
- **Readiness is recv-readiness**: buffer non-empty, a parked sender (rendezvous
  or full buffer), or closed (residuals / parked senders drain first, then
  EOF). A parked receiver is not a readiness condition. The first ready arm in
  declaration order wins.
- If no arm is ready: with `otherwise`, take it immediately (tag `-1`);
  without `otherwise`, suspend until any arm channel becomes recv-ready. A
  select with no `otherwise` and no runnable task is `ChannelDeadlock`.
- The whole `select` is an expression yielding the `int` **tag**: the 0-based
  index of the first ready arm, or `-1` if `otherwise` was taken. A statement
  position discards the tag by the ordinary statement-discard rule.

## 11.7 Deadlock

`for` cannot iterate a channel. When a `run`'s task set can make no further
progress — every remaining task is parked on a channel send, receive, or
`select` with no `otherwise` that no other task will ever satisfy — the
runtime raises a `ChannelDeadlock` error immediately instead of waiting:

```fleen
async func lonely(c: channel<int>) {
    v = c.recv();            // nobody will ever send
}

func main() {
    ch = channel<int>(0);
    std.async.run([lonely(move ch)]);    // runtime error: ChannelDeadlock
}
```

For a non-unit channel, a sender signals "done" with a protocol value of its
own choosing — for example a `Result` or a sentinel payload — which the
receiver matches with `choose` (§11.5).

## 11.8 Complete example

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
    ch = channel<int>(0);              // rendezvous channel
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
