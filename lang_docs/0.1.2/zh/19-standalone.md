# 19 · 独立可执行（0.1.2，规划中）

0.1.2 增加独立执行路径，使 Fleen 程序可以打包后运行，无需分别调用编译器/VM 命令。

> **状态：开发中。** 以下打包形态已在规划层面定稿（PLAN D5），实现按卡片逐步落地。

## 19.1 `fleen-run`

工作区新增 `fleen-run` crate，依赖 `fleen-compiler`、`fleen-vm` 与 `fleen-verify`。它可以一步编译、校验并执行 `.fln` 源码：

```bash
cargo run -p fleen-run -- path/to/program.fln
```

该命令会编译源码，对生成的字节码做静态校验，并通过 Fleen VM 执行。CLI 与 `fleen-vm` 的 `.fln` 驱动保持一致：`--quiet`、`--no-color`、`-- <program_args>`、仅接受 `.fln` 输入，以及 0/1/2 退出码约定与 `std.os.exit` 透传。

## 19.2 嵌入字节码模式

对于独立二进制，编译后的 `.fln` 字节码会在构建期嵌入（通过 `include_bytes!` 或等价的 build script）。运行时二进制解包或直接加载嵌入的字节码，并通过 `fleen-vm` 执行。

这是打包/部署层面的能力，不是语言变更：不新增操作码、不新增 `FieldTypeTag` 值、不改表结构，也不提升字节码版本。

## 19.3 运行时说明

- VM 执行嵌入字节码的方式与执行普通 `.flnc` 模块一致。
- 若使用临时解包，应支持 `--temp-dir` 覆盖，并在执行后清理。
- standalone 路径在运行时不要求磁盘上存在源码文件。
