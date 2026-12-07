# 复盘 · Fleenup T11 两轴代码审查 + 全修掉 + 提交推送 · 2026-12-07

> 承接 `cases/2026-12-07-fleenup-t11-path-rollback.md`（实现复盘）：本次是对
> `b8a878f` 的 Standards/Spec 双轴 review，发现 4 项，全部修掉并提交
> `1edb8cf`，推送成功（b8a878f..1edb8cf）。

## 事实摘要

- 输入：用户指令"审查 Fleenup T11"。基点 `b8a878f`（T11 实现提交），diff =
  `fleenup/src/self_uninstall.rs`（新增 638 行）、`fleenup/tests/self_uninstall.rs`、
  `fleenup/src/{lib,main}.rs`、`website/tests/fleenup-init.mjs`、
  `docs/fleenup/TICKETS.md`、`SPEC.md`。
- 审查方式：本 harness 无 sub-agent 工具（`pend-no-subagent-tool-here`，
  命中 +1），由主上下文分两轴串行执行。
  - Standards 轴：对照 `fleenup/CLAUDE.md` / `SPEC.md` 纪律（`-D warnings`、
    禁 `unwrap`/`panic`、无全局可变状态、错误带 span）逐行过 diff，另做 Fowler
    代码味基线扫描（重复代码 / 特性依恋 / 基本类型偏执 / 霰弹式修改 / 推测泛化）。
  - Spec 轴：对照 `docs/fleenup/TICKETS.md` T11 卡片与 PLAN D7/D8 逐条核对
    验收项与 Note 声明。
- 发现（4 项）：
  1. **Standards·重复代码**：`tests/self_uninstall.rs` 手写
     `bin_name`/`shim_name` 镜像了库里的 `self_uninstall::binary_file_name`
     （私有）与 `shim::tool_file_name`（公开）——双源命名，Windows 侧漂移无
     人察觉（本机无 Windows target，无法编译实跑）。
  2. **Spec·文档事实错误**：TICKETS.md T11 Note 写"交回 T08 的
     `sweep_pending_update` 下次启动清理"——实际 `main.rs` 自 T03 起就在
     **每个**命令入口调 `sweep_pending_update`（`main.rs:105`），非 self
     update 专属。
  3. **Spec·措辞不精确**：`self_uninstall.rs` 模块注释与
     `UninstallError::Io` 变体注释写 "IO/usage → exit code 2"，但本命令并不
     产生 usage 错误，"usage" 一词无依据。
  4. **Spec·口径未注明**：TICKETS.md Note 未说明 Io→2 / Malformed→1 的
     退出码口径（与 T03 卡 `2 = usage/IO` 的既有口径存在张力，属有意选择
     但未记录）。
- 修复（`1edb8cf`，仅 3 文件 19+/16−）：
  - `self_uninstall.rs`：`binary_file_name` 由 private 提升 `pub`（文档注明
    "shared so the e2e tests can reuse the same naming instead of mirroring
    it by hand"）；模块注释与 `Io` 变体注释改为 "IO problem (exit code 2)"
    并补 "usage-class problems never reach this command"。
  - `tests/self_uninstall.rs`：`bin_name`/`shim_name` 改为委托
    `self_uninstall::binary_file_name` / `shim::tool_file_name`，删除 8 行
    手写镜像。
  - `docs/fleenup/TICKETS.md`：sweep 描述更正为"`main.rs` 在**每个** fleenup
    命令启动时的 `sweep_pending_update` 钩子完成（T03 起即挂在 main 入口，
    并非 `self update` 专属）"；补一行"退出码口径：IO 失败 2，畸形锚点块
    （状态类）1"。
- 验证信号：`cargo fmt -- --check` 绿、`cargo clippy -p fleenup
  --all-targets -- -D warnings` 绿、`cargo test -p fleenup` 4 套件
  （lib 73 / bin 15 / compat_link 4 / self_uninstall 2）全绿。提交仅 3 文件，
  未夹带工作区里未跟踪的 `.dream/` 新文件（遵循 L9：release 类停点由用户
  决策；本次为普通 fix 提交）。推送 `b8a878f..1edb8cf` 成功。
- 中间小卡点：`edit` 工具一次 oldText 缩进不匹配（TICKETS.md 中 `>` 引用行
  前缀），重读片段后二次命中。

## 关键决策与归因

- **双轴 review 无 sub-agent 也能成立**：主上下文先 Standards 后 Spec 串行
  出报告，两轴结论互不污染（各轴只看自己轴的判据）。→ 印证既有
  `pend-no-subagent-tool-here`（hit +1，仍 pending：真正的并行隔离未获得）。
- **"镜像"是双源漂移的温床，尤其跨平台**：测试手写 `cfg!(windows)` 分支镜像
  库函数，本机无 Windows target 时两侧无人编译，唯一防线是"有人记得同步"。
  修法不是删测试而是**收敛到单一事实源**（库函数提 pub，测试委托）。
- **文档声称的"交回 X 清理"必须落到具体调用点**：Note 写"下次启动清理"在
  语义上模糊了触发面（任意命令 vs 仅 self update）。审查时对每个机制类声明
  grep 实际调用点，而非信任行文。→ 复用 `mem-gate-claims-reproduced` 的
  精神（宣称须可复现/可定位），但领域从 build gate 扩到 doc-mechanism 声明。
- **私有→公开的最小改动面**：`binary_file_name` 提 pub 只改 1 行签名 + 1 段
  文档注释，比在测试里复制 cfg 块（8 行）小得多，且让"命名事实源"唯一。
- **fix 提交只含被审查文件**：工作区里同时有未跟踪的
  `.dream/cases/2026-12-07-fleenup-t11-path-rollback.md`（T11 实现复盘），
  按既有节奏（`docs(dream): ... retrospective` 独立提交）应另起一个提交，
  不混入代码 fix。

## 候选洞察（标签 / 置信度 / 证据）

| 标签 | 洞察（可执行规则句） | 置信度 | 证据 |
|------|----------------------|--------|------|
| reusable-pattern（新→memory） | 集成/e2e 测试需要平台相关命名（`.exe` 等）时，委托库中已有的 pub 命名函数（如 `shim::tool_file_name`）；确需私有时提 pub 并加"shared so tests can reuse"文档注释，而不是在测试里复制 `cfg!(windows)` 分支——复制件在缺目标平台的机器上永远不会编译。 | 高（验证信号：`cargo test -p fleenup` 全绿 + 单源后 clippy `-D warnings` 无 dead/unused 告警） | 修复 1：8 行手写镜像 → 2 行委托，diff 19+/16− |
| reusable-pattern（新→memory） | 审查文档类声明（"由 X 机制清理"、"交回 Y 处理"）时，对每个机制类动词 grep 实际调用点并核对触发面（哪个入口、哪个时机），把精确触发面写进文档；行文语义模糊的"下次启动"要展开为"每个命令入口"或"仅某命令"。 | 高（验证信号：grep `main.rs:105` 证实 T03 起全命令 sweep，文档已更正） | 修复 2：TICKETS.md Note 更正 |
| env-fact（新→pending） | 本仓 review 节奏 = "fix 提交只含被审查文件，`.dream` 复盘另起 `docs(dream)` 提交"；`git add` 用精确路径而非 `add -A`。 | 中（仅本次观察，与既有 4 次 `docs(dream)` 提交惯例一致但未成文） | 本次 3 文件 fix 提交 + 工作区未跟踪 `.dream` 新文件 |
| uncertain（丢弃） | "双轴 review 是否该先跑 Standards 还是 Spec 对发现率有影响"——本次无对照数据，不入池。 | — | — |
| 既有命中（+1） | `mem-gate-claims-reproduced`：宣称文档事实前 grep 实际调用点。 | 高 | 修复 2 的判据来源 |
| 既有命中（+1） | `pend-no-subagent-tool-here`：无 sub-agent 工具，双轴由主上下文串行模拟。 | 中 | 本次再次执行 |

## 写入动作

- `memory.yaml`：新增 2 条（`mem-test-reuse-lib-naming-source`、
  `mem-grep-mechanism-callsites-before-trusting-docs`），
  `mem-gate-claims-reproduced` hit_count +1。
- `pending.yaml`：新增 1 条（`pend-review-commit-hygiene`，medium，
  观察仓内 review/fix 提交的文件边界与 `.dream` 分提交惯例）。
- `cases/`：本文件（T11 review-fix-push 复盘；与 T11 实现复盘
  `2026-12-07-fleenup-t11-path-rollback.md` 分卷）。
- 丢弃 1 条（无对照数据的 review 轴序猜测）。

## 待验证项

- `pend-review-commit-hygiene`：后续 T12+ review 节奏中再次观察 fix 提交文件
  边界；连续 2 次命中且无人质疑则升级 memory。
- `pend-no-subagent-tool-here`（既有）：下次 code-review 类 skill 触发时再确认
  harness 仍未提供 sub-agent 工具；若提供则下线。
