# Fleen 0.1.2 · Shape 与独立可执行参考

本文档覆盖 Fleen 编程语言 0.1.2 在 0.1.1 基础上的新增内容。完整语言参考见 [0.1.1](../../0.1.1/zh/README.md) 及其链接的各章。

> **状态：开发中。** 0.1.x 不是 semver 稳定性承诺，1.0.0 才是。在 `v0.1.2` 发布流水线完成前，已发布语言仍是 0.1.0。

0.1.2 计划新增：

- **Shape 系统**（有界多态）：`shape` 声明、`conform` 实现、类型参数约束 `[T: Show]`、点调用方法 `x.show()`。见 [18 Shapes](18-shapes.md)。
- **独立可执行**（`fleen-run`）：把 `.fln` 源码编译为字节码，嵌入单个二进制，并在运行时通过 Fleen VM 执行。见 [19 Standalone](19-standalone.md)。

**字节码仍保持内容驱动的 v10 基线**——不新增操作码、不新增 `FieldTypeTag` 值、不改表结构，也不改动 `fleen-verify` / `fleen-vm`。无破坏性变更：`shape` 与 `conform` 是新增保留字；`x.show()` 是此前会解析失败的新表达式形式。
