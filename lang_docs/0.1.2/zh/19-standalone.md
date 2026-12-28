# 19 · 独立可执行（0.1.2，规划中）

0.1.2 增加独立执行路径，使 Fleen 程序可以打包后运行，无需分别调用编译器/VM 命令。

> **状态：开发中。** 以下打包形态已在规划层面定稿（PLAN D5），实现按卡片逐步落地。

## 19.1 `fleen-run`

工作区新增 `fleen-run` crate，依赖 `fleen-compiler`、`fleen-vm` 与 `fleen-verify`。它可以一步编译、校验并执行 `.fln` 源码：

```bash
cargo run -p fleen-run -- path/to/program.fln
```

该命令会编译源码，对生成的字节码做静态校验，并通过 Fleen VM 执行。`.fln` 路径的 CLI 与 `fleen-vm` 驱动保持一致：`--quiet`、`--no-color`、`-- <program_args>`、仅接受 `.fln` 输入，以及 0/1/2 退出码约定与 `std.os.exit` 透传。

## 19.2 嵌入字节码模式

`fleen-run` 也会在构建期嵌入编译好的 `.flnc` payload（`build.rs` + `include_bytes!`）。**不传位置参数文件**直接运行 `fleen-run` 时，会解包嵌入的字节码并在 Fleen VM 上执行，无需调用编译器：

```bash
cargo run -p fleen-run
cargo run -p fleen-run -- --temp-dir /tmp/my-fleen-tmp
```

这是打包/部署层面的能力，不是语言变更：不新增操作码、不新增 `FieldTypeTag` 值、不改表结构，也不提升字节码版本。

## 19.3 运行时说明

- VM 执行嵌入字节码的方式与执行普通 `.flnc` 模块一致（解码 → 静态校验 → 执行）。
- 嵌入模式会把 payload 解包到系统临时目录（或 `--temp-dir <DIR>` 指定目录）下新建的 `fleen-run-<pid>-<seq>` 子目录中，并在执行后删除该子目录。
- standalone 嵌入路径在运行时不要求磁盘上存在 `.fln` 源码文件。
