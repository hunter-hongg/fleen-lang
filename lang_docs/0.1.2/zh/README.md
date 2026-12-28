# Fleen 0.1.2 · Shape 与独立可执行参考

本文档覆盖 Fleen 编程语言 0.1.2 在 0.1.1 基础上的新增内容。完整语言参考见 [0.1.1](../../0.1.1/zh/README.md) 及其链接的各章。

> **状态：已在 master 实现（S-T01–S-T08），发布打包待进行。** 0.1.x 不是 semver 稳定性承诺，1.0.0 才是。在 `v0.1.2` 发布流水线完成前，已发布语言仍是 0.1.0。

0.1.2 新增：

- **Shape 系统**（有界多态）：`shape` 声明、`conform` 实现、类型参数约束 `[T: Show]`、点调用方法 `x.show()`。见 [18 Shapes](18-shapes.md)。
- **独立可执行**（`fleen-run`）：一步运行 `.fln` 源码（`fleen-run <file.fln>`）；或构建自包含二进制，在构建期用 `include_bytes!` 嵌入编译后的字节码，运行时解包到私有临时目录并通过 Fleen VM 执行（`fleen-run --embedded [--temp-dir DIR]`）。见 [19 Standalone](19-standalone.md)。

**字节码仍保持内容驱动的 v10 基线**——不新增操作码、不新增 `FieldTypeTag` 值、不改表结构，也不改动 `fleen-verify` / `fleen-vm`。无破坏性变更：`shape` 与 `conform` 是新增保留字；`x.show()` 是此前会解析失败的新表达式形式。
