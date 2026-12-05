# 复盘 · Fleenup T06 shim 二进制 + 版本解析 · 2026-12-05

## 事实摘要
- 任务目标：分析 Fleenup T06（shim 二进制 + 版本解析）的实现重难点与注意点，然后实现。
- 执行：先读 `docs/fleenup/TICKETS.md` T06 卡、`PLAN.md` D3/D4/§3 分发流程、`fleenup/src/{lib,main,settings,resolve,install}.rs`、两份 `Cargo.toml` 与 `.dream/memory.yaml`；输出 7 点分析。在 merge-base HEAD `29b6a02` 跑 `cargo test -p fleenup resolve::tests`（12 项全绿）固定基线后，新增 `src/shim.rs`（argv0 白名单、`plan`、`build_command`、平台 `dispatch`、`create_shim_entries`）与 `src/bin/fleenup-shim.rs`（薄入口），`Cargo.toml` 显式声明两个 bin，`lib.rs` 导出 `shim`，最后同步 `SPEC.md` §1 与 T06 卡片 Note。
- 卡点：①首轮 `cargo test` 两轮 `OsString` 未导入（顶层签名与测试模块各一次），补齐后通过；②`cargo fmt --check` 报 diff，跑 `cargo fmt -p fleenup` 后干净；③端到端首轮 `ln` 硬链接报 `Invalid cross-device link`（`/tmp` tmpfs 与工作区跨设备），改用符号链接后 8 步冒烟全绿，正好触发 `create_shim_entries` 设计的回退路径；④卡 Note 初稿误写“9 项”单测（实际 8 项）且一行漏 `>` 引用前缀，自查修正。
- 验证：`cargo test -p fleenup` lib 49 + bin 13 全绿（新增 8 项 shim 单测）；`cargo clippy -p fleenup --all-targets -- -D warnings`、`cargo fmt -p fleenup -- --check` 全绿；临时 `FLEENUP_HOME`/`FLINT_HOME` 八步端到端：`use` 写盘 → shim 调用（参数 + `FLINT_STD_PATH` 正确）→ 目标退出码 7 透传 → pinned 胜出 → 删 pin 回落 default → pin 9.9.9 报 exit 2 含版本名 + `fleenup install 9.9.9` → 无配置 exit 2 含 install/use 提示 → 未知 shim 名 exit 2。

## 关键决策与归因
- 先输出 7 点重难点分析再动手：用户明确要求，与 T05 同构。tag: `task-specific`，不进记忆。
- shim 直接复用 T05 `SelectionContext::resolve`，不另写 pin/settings 读取：优先级必须单点，且 T05 已注入 ctx 便于测试。复用既有 `mem-injectable-paths-for-resolution` / `mem-config-precedence-fail-fast`。tag: `reusable-pattern`。
- `argv[0]` 做文件名提取 + 双分隔符兼容 + 扩展名剥离 + 四工具名白名单，未知名 exit 2：防止 shim 变成任意程序启动器，并覆盖 Windows 调用形态。tag: `reusable-pattern` + `security`。
- 纯 `plan` / 薄 `dispatch` 分层：`exec` 成功后不返回，无法单测；把解析+校验+`Command` 构造做成注入 ctx 的纯函数，单测断言 program/args/env。tag: `reusable-pattern`。
- 配置值在新边界复核：pin 读取时已校验版本名，`settings.toml` 的 `default` 没有；shim 拼路径前再跑 `validate_version`。复用既有 `mem-version-name-path-whitelist` 并扩展“跨卡消费方边界”。tag: `reusable-pattern` + `security`。
- 入口创建硬链接优先 + EXDEV 回退：本机实测跨设备失败，符号链接回退生效。tag: `env-fact` + `reusable-pattern`。
- 回归留证：先在 merge-base 跑基线测试并把结果写进卡 Note，再加新入口层测试防绕过 resolver。tag: `reusable-pattern` + `process`。
- 卡 Note 数字/引用块自查：写完对照实际测试输出与 Markdown 格式；中置信。tag: `reusable-pattern`。

## 候选洞察（标签 / 置信度 / 证据）
1. `reusable-pattern` · 高 · `mem-argv0-dispatch-whitelist`：argv[0] 分发取文件名（兼容 `/` 与 `\`）、去 `.exe`/`.cmd`/`.bat` 后按工具名白名单校验，未知名拒绝。证据：`tool_name_from_argv0` 测试 + e2e 未知名 exit 2。
2. `reusable-pattern` · 高 · `mem-pure-prepare-thin-exec`：需要 exec/spawn 的分发器把“解析+校验+构造 Command”做成注入 ctx 的纯函数，spawn 留薄壳，测试断言 program/args/env 不真启动进程。证据：`build_command` 单测 + e2e 退出码 7 透传。
3. `env-fact` · 高 · `mem-exdev-hardlink-fallback`：shim 入口创建硬链接优先，并准备符号链接（Unix）/复制（Windows）回退；跨文件系统硬链接 EXDEV 失败。证据：首轮 `ln` 报 `Invalid cross-device link`，符号链接路径实测生效。
4. `reusable-pattern, security` · 高 · `mem-revalidate-config-at-new-consumer`：新消费方把配置值拼进路径前必须自带白名单复核，即使上游卡已校验。证据：`plan_rejects_missing_binary_and_unsafe_default`（`../evil`）。
5. `reusable-pattern, process` · 高 · `mem-baseline-tests-before-shim`：涉及解析优先级的卡先在 merge-base 跑现有解析单测留证，再加新入口层测试断言同一优先级经新入口生效。证据：HEAD `29b6a02` 12 项全绿 + 8 项 shim 层。
6. `uncertain` · 中 · `pend-windows-exec-branch`：Windows 无 exec，`status()` + 转发 code 的分支未在真机验证，T12 六目标冒烟须核对。证据：仅有 Unix 端到端，`cfg(windows)` 分支未执行。
7. `reusable-pattern` · 中 · `pend-notes-count-and-quote-format`：卡 Note 中写的测试数/引用块前缀要对照实际输出与格式。证据：本次 9→8 与缺 `>` 后自查修正。

## 写入动作（哪些进了哪层，哪些丢弃）
- 案例存档：本文件（必写）。
- `memory.yaml`：1–5 → `mem-argv0-dispatch-whitelist` / `mem-pure-prepare-thin-exec` / `mem-exdev-hardlink-fallback` / `mem-revalidate-config-at-new-consumer` / `mem-baseline-tests-before-shim`（均高置信 + 验证信号）。
- `pending.yaml`：6 → `pend-windows-exec-branch`，7 → `pend-notes-count-and-quote-format`（中置信，`last_verified_at: null`）。
- `hit_count` +1：本次实际命中且验证通过的 `mem-injectable-paths-for-resolution`、`mem-config-precedence-fail-fast`、`mem-version-name-path-whitelist`、`mem-ticket-acceptance-line`、`mem-spec-crate-structure`。
- `DREAM.md`：追加 2026-12-05 索引一行。
- 丢弃：用户“先分析再实现”的单次交互要求、T06 具体退出码取值与 Note 文案（均为 `task-specific`，已在卡 Note 留痕）。

---

# 追加 · T06 两轴代码审查 + 修复 · 2026-12-05

## 事实摘要
- 任务目标：用 code-review skill 对 T06 做 Standards/Spec 两轴审查，修掉发现项，提交推送。
- 固定点：HEAD `29b6a02`（T05 提交）；diff 含 2 个新文件（`shim.rs` / `bin/fleenup-shim.rs`）全文。
- 本环境**无 sub-agent/Task 工具**，两轴由主上下文分轴自查（非并行独立上下文）——与 skill 预设的并行子代理机制不符，已在报告中声明。
- 审查结论：Standards 0 硬违例 + 3 判定项；Spec 0 缺失/0 蔓延/0 错实现。修复 1 项（cfg 重复 → `tool_file_name` 单点），其余 2 项判定为合理/推迟。提交 `53d5d23`，推送 `29b6a02..53d5d23`。

## 关键决策与归因
- **Primitive Obsession 判为「不做」**：`version: String` 改 newtype 需重构 T05 已定稿、被 shim 共用的 resolver API，超出 T06 清理范围；路径守卫已在唯一关键点（插值前）就位。属「审查发现的 smell ≠ 必修」，按 repo 标准优先于 Fowler baseline（skill 明文：documented repo standard overrides baseline）。tag: `reusable-pattern` + `process`。
- **Middle Man 判为「不修」**：`run` 拥有真实职责（退出码映射、NO_COLOR），`dispatch` 因 `exec` 必须留薄 bin 层；加注释属噪音。tag: `task-specific`。
- **cfg 重复确修**：`plan` 与 `create_shim_entries` 各写一份 `#[cfg(windows)] .exe` → 抽 `tool_file_name` 单点共用。两处、小、同一抽象，值得 DRY。tag: `reusable-pattern`。

## 候选洞察（标签 / 置信度 / 证据）
1. `reusable-pattern, process` · 高 · **code review 报的 smell 是判断起点，不是待办清单**：每条按「repo 标准 > Fowler baseline」「范围内/外」过滤，敢于对合理项写「不修 + 理由」。证据：本次 3 判定项仅修 1，其余给出明确不修理由，用户未异议。→ 见 `mem-review-smell-not-todo`（本次新增，memory）。
2. `reusable-pattern` · 高 · **同一 cfg 平台分叉在 ≥2 处出现就抽单点 helper**：证据：`tool_file_name` 抽取后 clippy/fmt/test 全绿。→ 复用既有 DRY 认知，不单独立条，并入 1 的判断框架。
3. `env-fact` · 高 · **本 harness 无 sub-agent 工具**：code-review/dreaming 等假设并行子代理的 skill 在此只能由主上下文分轴模拟。证据：本会话工具清单无 Task/spawn。→ 见 `pend-no-subagent-tool-here`（中置信，进 pending）。

## 写入动作（本次追加事件）
- 案例存档：本追加段（必写）。
- `memory.yaml`：+1 → `mem-review-smell-not-todo`（高置信，证据充分）。
- `pending.yaml`：+1 → `pend-no-subagent-tool-here`（中置信，`last_verified_at: null`）。
- 丢弃：Middle Man 不修的细节、`tool_file_name` 具体签名（`task-specific`，已在提交 `53d5d23` 与本段留痕）。

## 待验证项（追加）
- `pend-no-subagent-tool-here` 需在下次触发并行子代理类 skill 时再确认是否确无该工具。
- `tool_file_name` 的 Windows 分支仍未在真机编译验证（并入 `pend-windows-exec-branch` 一并 T12 核对）。

## 待验证项（原实现事件）
- Windows 的 `status()` + 退出码转发分支未在真机执行；`create_shim_entries` 的复制回退也未在 Windows 验证。
- T12 六目标冒烟需覆盖 shim 调用；T01 的 fleenup 六目标产物尚未把 `fleenup-shim` 二进制纳入打包。
- 6、7 两条中置信候选需在后续任务命中一次再提升或清理。
