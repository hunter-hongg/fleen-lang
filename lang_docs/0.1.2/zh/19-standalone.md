# 19 · 独立可执行（0.1.2）

0.1.2 通过 `fleen-run` crate 提供独立执行路径，包含两种模式：一步源码执行（`fleen-run <file.fln>`）和嵌入字节码模式（`fleen-run --embedded`），后者把构建期编译并嵌入的字节码交给链接进同一二进制的 Fleen VM 执行。

这是建立在现有编译器、校验器与 VM 之上的打包/部署层，不是语言变更：不新增操作码、不修改 `FieldTypeTag`、不改表结构，字节码保持内容驱动的 **v10** 基线。独立执行部分（S-T05–S-T08）对 `fleen-compiler`、`fleen-vm` 与 `fleen-verify` 零改动（S-T01–S-T04 的 shape 功能扩展了 `fleen-compiler`）。

> **状态：已在 master 实现（S-T05–S-T08）。** 版本号提升、tag 与发布归档由独立的 0.1.2 发布看板处理。0.1.x 不是 semver 稳定性承诺，1.0.0 才是。

## 19.1 `fleen-run` CLI 与源码模式

`fleen-run` 依赖 `fleen-compiler`、`fleen-vm` 与 `fleen-verify`。在源码模式下，它一步完成 `.fln` 编译、用 `fleen-verify` 对字节码做静态校验（字节码通过校验前绝不执行），并通过 Fleen VM 运行：

```bash
cargo run -p fleen-run -- path/to/program.fln
# 或在 `cargo build -p fleen-run` 之后直接运行：
target/debug/fleen-run path/to/program.fln
```

CLI 标志与参数：

- `--quiet` —— 抑制程序 stdout（诊断仍输出到 stderr）。
- `--no-color` —— 禁用诊断中的 ANSI 颜色。
- `-- <program_args>` —— `--` 之后的尾部参数传递给程序，由 `std.os.args()` 返回（不含 `argv[0]`）。不加 `--` 的额外位置参数会被拒绝并以退出码 2 结束。

源码模式只接受扩展名为 `.fln` 的文件，CLI 上不接受 `.flnc` 文件。`--quiet` 等标志可写在 `<file.fln>` 之前或之后。不带 `<file.fln>` 也不带 `--embedded` 直接运行 `fleen-run` 属于用法错误（退出码 2）。

## 19.2 嵌入字节码模式

### 构建期嵌入（S-T06 实际实现）

- `fleen-run/build.rs` 用 `fleen_compiler::compile` 编译 `EMBEDDED_SOURCE` 指定的源文件，并把 `codegen::to_bytes` 序列化结果写入 `$OUT_DIR/embedded.flnc`。在本仓库中 `EMBEDDED_SOURCE` 为 `../tests/e2e/valid/standalone_run.fln`（含循环与 shape 调用的非平凡程序），build script 同时为其输出 `cargo:rerun-if-changed`。
- `fleen-run/src/lib.rs` 通过 `include_bytes!` 把序列化后的字节码嵌入 crate 与二进制，暴露为 `pub const EMBEDDED_FLNC: &[u8]`，并暴露 `EMBEDDED_SOURCE`（相对于 `fleen-run` crate 根目录即 `CARGO_MANIFEST_DIR` 的源文件路径，例如 `../tests/e2e/valid/standalone_run.fln`，并非仓库根目录相对路径）。解包逻辑是二进制内部实现（`src/unpack.rs`），不提供公开的解包库 API。

若要用当前 crate 打包其他程序，把 `fleen-run/build.rs` 中的 `EMBEDDED_SOURCE` 改为你的 `.fln` 路径，再执行 `cargo build --release -p fleen-run`。生成的 `target/release/fleen-run` 二进制即携带你的编译后字节码和 Fleen VM，可复制到其他机器上独立运行，无需磁盘上的 `.fln` 源文件或工具链。`--embedded` 在运行时从不从命令行读取源码路径。（本阶段尚未提供通用的 `fleen-run build app.fln -o app` 打包命令。）

### 运行时执行（S-T07 实际实现）

嵌入模式的运行方式：

```bash
fleen-run --embedded [--temp-dir DIR] [--quiet] [--no-color] [-- <program_args>]
```

运行时 `--embedded` 会：

1. 把 `EMBEDDED_FLNC` 解包到 `<base>/fleen-run-<pid>-<nanos>-<seq>/program.flnc`。`<base>` 为 `--temp-dir` 指定的目录；未指定时为 `std::env::temp_dir()`（在 Unix 上遵循 `TMPDIR`）。每次运行的子目录在 Unix 上以 `0700` 权限创建，目录名唯一，因此并发运行不会互相冲突。
2. 从磁盘读回解包后的 `.flnc`，用 `from_bytes` 解码，运行 `fleen_verify::verify` 静态校验，再通过 `Vm::with_args(...).with_quiet(...)` 执行。运行时不需要磁盘上存在 `.fln` 源文件，当前工作目录也不需要包含源码文件。
3. 在退出前显式清理该次运行的子目录。删除基于 `symlink_metadata`（从不跟随符号链接），只删除该子目录——绝不删除 `<base>` 本身或 `<base>` 内预先存在的文件/目录。RAII 守卫（`Drop`）也会在清理尚未成功时重试一次。

`--temp-dir DIR` 指定的是每次运行解包子目录所在的**基础目录**：可以是已存在的目录（其中原有内容会被保留，目录本身也不会被删），也可以是 `fleen-run` 能创建出来的路径。如果 `--temp-dir` 指向普通文件或无法在其中创建解包目录，`fleen-run` 会在 stderr 输出可操作的 IO 错误信息并以退出码 2 退出。

## 19.3 模式组合与退出码

| 调用形式 | 结果 |
|----------|------|
| `fleen-run <file.fln>` | 源码模式：编译 → 校验 → 运行 |
| `fleen-run --embedded [--temp-dir DIR]` | 嵌入模式：解包 → 解码 → 校验 → 运行 → 清理 |
| 裸 `fleen-run` | 用法错误，退出码 2 |
| `--embedded` 与 `<file.fln>` 同时给出 | 用法错误（标志冲突），退出码 2 |
| 未配 `--embedded` 使用 `--temp-dir`，或 `--temp-dir` 与 `<file.fln>` 同用 | 用法错误，退出码 2（不会创建基础目录） |

退出码约定（与 `fleen-vm` 一致）：

- **0** —— 程序正常执行完成。
- **1** —— 编译错误、`.flnc` 解码错误、静态校验失败或运行时错误（stderr 带诊断信息）。
- **2** —— 用法 / IO 错误（输入文件缺失或不是 `.fln`、CLI 模式/标志组合非法、临时目录解包失败或读回解包后的 `.flnc` 失败）。
- **`std.os.exit(code)`** —— 直接把 `code` 透传为进程退出码，不输出运行时诊断（例如 `std.os.exit(3)` 以 3 退出）。

如果执行结束后清理解包目录失败（例如基础目录变成了只读），`fleen-run` 会在 stderr 打印警告并给出残留目录路径以便手动删除（同时 `Drop` 会重试一次），但不会覆盖程序的退出码。

## 19.4 测试夹具与覆盖

- `tests/e2e/valid/standalone_run.fln` —— 循环 + `Show` shape 点调用（输出 `15`）；即 crate 默认嵌入的负载。
- `tests/e2e/valid/standalone_shape_bounds.fln` —— 有界泛型 `[T: Show]` / `[T: Double]`、带类型参数的 shape `Eq[T]` 以及区间循环。
- `tests/e2e/valid/standalone_os_args.fln` —— `std.os.args()` 遍历；无尾部参数时输出 `argc=0`（满足共享矩阵 `.expected`），也支持 `-- <program_args>`。
- `fleen-run/tests/standalone_e2e.rs` 用真实 `fleen-run` 运行全部 `tests/e2e/valid/standalone_*.fln` 并比对 `.expected`，在隔离环境中校验 `--embedded` 输出与 `EMBEDDED_SOURCE` 的 `.expected` 一致，并覆盖非法 shape 错误和 `--temp-dir` 既有文件保留。`fleen-run/tests/cli.rs` 固定标志、模式、清理失败与退出码契约；`fleen-vm/tests/e2e.rs` 也在 `fleen-vm` 上运行同一批 `valid/` 夹具。
