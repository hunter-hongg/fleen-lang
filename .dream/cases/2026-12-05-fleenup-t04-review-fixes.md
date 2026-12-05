# 复盘 · Fleenup T04 代码审查修复与提交推送 · 2026-12-05

## 事实摘要
- 任务目标：接续上次中断的 T04 代码审查（`/skill:code-review 审查Fleenup T04`），把审查报告的全部 finding 修掉，然后提交并推送。
- 执行轨迹：恢复 Orca 交接记录 → 加载 code-review skill → 并行跑 Standards / Spec 两个审查 agent → 汇总两轴报告 → 逐项修复 → 验证 → 提交 `28c8154` 并推送 `origin/master`。
- 修复项：SPEC.md §1 同步；格式与单测补齐；`--no-color`/`NO_COLOR` 接入；bin/lib 重复 `mod` 去掉；审议式注释清理；安装改暂存目录 + 校验后改名 + 全失败路径清理；不预删已有安装；Windows 改用 `Get-FileHash`/`Expand-Archive`、zip 剥离顶层目录、`mklink /J` 绝对化；临时文件名唯一化；哈希工具缺失不再误报 mismatch。
- 卡点：用户打断了一次大文件 `Write`，随后确认磁盘文件仍是原始 493 行、写入未生效；用户质疑「为什么偏偏要手写JSON解析器，难道Rust没有现成的库吗」，于是将手写解析器替换为 `serde_json`。
- 结果与验证信号：全工作区 `cargo test` 通过；`clippy -p fleenup --all-targets -- -D warnings` 与 `cargo fmt --all -- --check` 通过；本地模拟归档（`file://`）端到端 15 项检查全过；提交推送完成，工作区干净。

## 关键决策与归因
- 手写 JSON 解析器 → `serde_json`：用户直接纠正。归因：过度保守地避免新依赖，牺牲正确性与可维护性；本地 registry 实际已有 `serde_json 1.0.154`，`cargo add --offline` 可完成。tag: `reusable-pattern` + `env-fact`（反馈已确认）。
- 依赖缓存核查先于实现：归因：先查 `Cargo.lock` 判定「无依赖」就自造轮子，漏查本地缓存。tag: `env-fact`。
- 暂存安装 + 全路径清理：归因：原实现兼容链接失败会留下半成品目录，且预删除已有安装不等价于原子替换。tag: `reusable-pattern`（Linux 验证，Windows 未测）。
- Windows 工具替换与 junction 绝对目标：归因：无 HTTP/压缩 crate，外部命令是既有模式；`mklink /J` 相对目标按 cwd 解析而非链接目录。tag: `env-fact`（仅代码层验证，真机未测）。
- 催促下的工作方式：归因：用户两次要求「继续，快」并质疑大段写入内容；被打断后先确认文件状态再重写符合预期。tag: `feedback`。

## 候选洞察（标签 / 置信度 / 证据）
1. 加依赖前先查本地 cargo registry 缓存与 `Cargo.lock`，有缓存就 `cargo add --offline`，不要因怕联网而自造实现。tag: `env-fact`；置信度：高；证据：`ls ~/.cargo/registry/cache/*/serde_json-*.crate` 命中 + `cargo add serde_json -p fleenup --offline` 输出「Adding serde_json v1.0.154」。
2. Rust 中遇到 JSON 解析直接用 `serde_json`，不要手写解析器；生成文件的 `//` 头只需先剥离。tag: `reusable-pattern`/`feedback`；置信度：高；证据：用户纠正 + 替换后 29+11 单测全绿、代码从 1012 行降到 798 行。
3. 安装类命令采用「唯一临时目录 → 同文件系统暂存目录 → 校验后原子改名 → 全失败路径清理」，不在解压前删除已有安装。tag: `reusable-pattern`；置信度：中；证据：Linux 端到端 15 项通过，Windows 未测。
4. Windows 上 fleenup 需以 `Get-FileHash`/`Expand-Archive` 替代 `sha256sum`/`unzip`，解压后剥离一层顶层目录，`mklink /J` 目标必须绝对化。tag: `env-fact`；置信度：中；证据：代码层实现 + 单元测试，未在 Windows 真机运行。
5. 用户催促时直接产出改动、解释从简；`Write` 被打断后先核对磁盘文件状态再续写。tag: `feedback`；置信度：中；证据：用户「你在干啥写什么啊」「继续，快」+ 打断后 `wc -l`/`tail` 确认文件完整。

## 写入动作
- 案例存档：本文件（总是写）。
- memory.yaml：条目 1、2（高置信 + 验证信号）。
- pending.yaml：条目 3、5 新增；条目 4 合并进已有 `mem-fleenup-external-tools` 并更新（Windows 真机未验证，留在 pending）。
- 丢弃：重复安装报错而非覆盖、T05 pin 优先级延后——仅属本任务语义，不写入长期记忆。

## 待验证项
- Windows 真机验证 `Get-FileHash` / `Expand-Archive` / `mklink /J` 三条路径。
- 真实网络下载（`file://` 模拟只覆盖下载后的处理链路）。
- 条目 3 在其他安装/升级命令（T05/T08）中的复用效果，命中后再升权。
