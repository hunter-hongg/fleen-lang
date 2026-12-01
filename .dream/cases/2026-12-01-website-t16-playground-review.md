# 复盘 · WebSite T16 审查/修复/推送 · 2026-12-01

## 事实摘要
- **任务目标**：按 `code-review` skill 审查 WebSite T16（演练场 P1 + wasm 执行器骨架），修掉全部发现，提交并推送。
- **固定点/范围**：`HEAD 513a97577fd4b9b0522e6467eb2efe909ebfc980`；审查对象为当时工作树中未提交的 T16 变更（`git diff HEAD` + 未跟踪 `fleen-wasm/`、playground 资源、build 脚本、P1 组件）。
- **执行轨迹**：
  1. 读取 T16 spec（`docs/website/TICKETS.md` T16）与 `docs/website/PLAN.md` D7/D8；确认 standards 来源（`SPEC.md`、website PLAN/TICKETS、Fowler smell baseline）。
  2. 并行启动 Standards/Spec 两个 subagent，汇总两轴报告。
  3. 修复全部发现：更新 `SPEC.md` §1 crate 结构/职责；抽取 `PlaygroundRunControls.astro` 消除重复；playground worker/script URL 改为 base-aware；T16 checklist 补充 `/play`+`/zh/play`；wasm `std.io.sleep` 增加 `i64::MIN` sentinel，`Suspend` 命中时跳过 detach/park。
  4. 运行验证，提交 `2b08aa9 feat(website): implement T16 playground P1 wasm runner`，推送 `origin/master`。
- **结果与验证信号**：
  - `cargo fmt --all`：通过。
  - `cargo clippy -p fleen-wasm -p fleen-vm --all-targets -- -D warnings`：通过。
  - `cargo test -p fleen-wasm`：5 passed, 0 failed。
  - `cargo test -p fleen-vm`：通过（含 doc-tests 结束正常）。
  - `cd website && npm test`：60 passed, 0 failed。
  - `git push`：`513a975..2b08aa9  master -> master`。
  - 未验证：浏览器中 Worker 2s hard timeout 终止/重建/页面可复用的真实运行时行为；wasm32 目标下 async sleep “无额外 cooperative yield”的行为。

## 关键决策与归因

| 发现/决策 | 归因 | 标签 |
|---|---|---|
| 新增 `fleen-wasm` 未同步 `SPEC.md` §1 | `SPEC.md` 明确为单一事实源，crate 结构变化必须同步文档 | reusable-pattern, env-fact |
| Home/PlaygroundP1 run/output/source 块重复 | P1 两处 UI 共享同一交互结构，重复会造成属性漂移 | task-specific |
| playground worker/script URL 根路径硬编码 | 站点若非根部署会失效；当前 dist 默认根路径掩盖问题 | reusable-pattern, env-fact |
| wasm `std.io.sleep` 立即返回但 async lowering 仍发 `Suspend` | lower 目标无关；VM wasm stub 只返回 Unit 会让 Suspend 走无 deadline park-ready 路径，产生额外 yield | reusable-pattern, env-fact |
| T16 checklist 仅写首页 P1 | 落地包含 `/play`+`/zh/play` 验收页，文档需反映真实范围但不引入 P2 编辑器 | task-specific |
| Worker terminate/reusability 仅静态断言 | 字符串/产物断言不能证明浏览器运行时生命周期 | uncertain |

## 候选洞察（标签 / 置信度 / 证据）

1. **规则**：在本仓库新增 workspace crate 或顶层目录结构项时，同步更新 `SPEC.md` §1 Repository Structure 树和 Crate Responsibilities 表；提交前对照 `Cargo.toml` members。
   - 标签：`reusable-pattern, env-fact, repo-structure, spec`
   - 置信度：高
   - 证据：Standards hard finding；修复后 fmt/clippy/tests/push 通过。
   - 已独立验证：是（仓库规范 + 本次变更验证）。

2. **规则**：Website playground worker/client script URL 不得硬编码站点根绝对路径；使用 `document.currentScript.src` 或 `import.meta.env.BASE_URL` 派生。
   - 标签：`reusable-pattern, env-fact, website, playground, astro`
   - 置信度：高
   - 证据：Standards judgement finding；修复后 `website npm test` 60 passed。
   - 已独立验证：是（现有测试通过）；非根 BASE_URL 实际部署未单独验证。

3. **规则**：wasm32 stub `std.io.sleep` 为立即返回时，若 async lowering 仍发射 trailing `Suspend`，VM 应在 Suspend detach 前消费 wasm-only sentinel，避免额外 cooperative yield。
   - 标签：`reusable-pattern, env-fact, wasm, vm, async`
   - 置信度：中
   - 证据：Spec risky finding；修复后 fmt/clippy/fleen-wasm host tests/fleen-vm tests 通过。
   - 已独立验证：部分（无 wasm32 运行时行为验证）。

4. **规则**：Web Worker hard-timeout terminate/recreate 语义不能仅靠静态字符串/产物断言证明；T16 类验收需保留浏览器手测或自动化 browser smoke。
   - 标签：`uncertain, testing, website, playground`
   - 置信度：中
   - 证据：Spec risky finding；T16 ticket note 已记录手测限制。
   - 已独立验证：否。

## 写入动作（哪些进了哪层，哪些丢弃）

- **memory.yaml**：写入洞察 1、2（高置信 + 有验证信号）。
- **pending.yaml**：写入洞察 3、4（中置信/部分验证或未验证）。
- **仅案例存档**：洞察/决策 2、5 为任务特定或文档对齐动作，不写入长期记忆。
- **丢弃**：无。

## 待验证项

- 在 wasm32 浏览器/wasm runtime 中验证 async `std.io.sleep` stub 不产生额外 cooperative yield（仅立即返回语义）。
- 对 `/play` 与首页 playground 执行浏览器手测：`while true {}` 在 2s 内被 terminate，worker 重建后可再次运行其它片段。
- 在非根 `BASE_URL` 部署下验证 playground worker/client script 路径解析。
