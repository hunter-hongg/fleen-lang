# 复盘 · fleenup T02 — releases.json 数据层 · 2026-12-05

## 事实摘要

任务目标：实现 fleenup T02 —— 构建期生成 `public/releases.json`（`latest` + 各版本 `targets`：
shortname → `file`/`url`/`sha256`/`size`），缺任一目标或校验文件即构建失败并点名。

执行轨迹：
1. 读 `docs/fleenup/PLAN.md`（D6）、`TICKETS.md`（T02 卡片）、`website/scripts/releases.js` /
   `download.js` / `lib/repo.js`，及 T01 已落地的 sidecar 格式（`package-release.sh`/`.ps1`）。
2. 实现 `buildReleasesIndex`（`releases.js`）+ 8 个单测（`tests/releases-index.mjs`）；接线
   `package.json`（build/test）与 `website/.gitignore`（`public/releases.json`）。
3. 首跑 `node scripts/releases.js` 发现本地 `release/0.0.11/` 缺全部 6 份 `.sha256` sidecar →
   按 T01 格式补齐（`<hash>  <bare-name>`；Windows zip 用 `.ps1` 等价格式：无尾换行）。
4. 写测试时先写了"无 sidecar 也能构建"的用例；跑全量测试才注意到它与 T02 验收行"缺任一目标
   **或校验文件**即构建失败"冲突 → 删测试、恢复 sidecar 必填路径。
5. 全量验收：`npm test` 72/72；`public/releases.json` 与 `release/0.0.11/` 六目标 sha256+size
   逐一对上（脚本比对）；`npm run build` 全链路通过（`T02 OK: 8 version(s), latest=0.0.11`）。
6. 更新 `docs/fleenup/TICKETS.md`：T02 勾选 + Note + 状态行。

## 关键决策与归因

| 节点 | 决策 | 归因 |
|---|---|---|
| 版本范围语义 | 最新版做全量六目标+sidecar 校验；旧版本仅 `codename`/`date` 条目，不强制归档在库 | task-specific（卡片明写"缺任一目标或校验文件即构建失败"绑定在数据层上；旧版本 sidecar 只在 tag 发布时产出，归档在 GitHub assets） |
| sha256 来源 | 一律从归档文件重算；sidecar 在场时必须与重算一致，不一致即失败 | reusable-pattern（L3 纪律的具体化：数据层不信任中间产物；验证信号 = 重算比对） |
| sidecar 必填 vs 可选 | 必填（最新版）。中途先写了"可选"测试，跑测试暴露与验收行冲突 | **本任务主卡点**：实现前未逐词读验收行；"卡片 > 自写测试"的冲突判定规则可复用（P1） |
| 本地 sidecar 缺失处理 | 按 T01 格式补齐 6 份（含 Windows 无尾换行） | env-fact：sidecar 随 tag 发布流程产出，本地 checkout 可能整体缺失（P3） |
| JSON 注释头行 | 生成物首行 `// Auto-generated...`；消费方需 strip | env-fact（P2，技巧约定） |
| 旧测试保全 | 给 `releases.js` 加 index 功能后 9 个旧 `releases.mjs` 测试全绿 | reusable-pattern（L11 重构纪律：新增功能不得破坏既有行为，跑旧测试是最低成本守护） |

## 候选洞察（标签 / 置信度 / 证据）

- P1 实现仓库工单卡片时，"验收"行的每个短语都是硬需求：先逐词读出失败模式（缺什么/报什么错），
  再决定实现语义；自写测试与验收行冲突时，卡片胜出。
  〔reusable-pattern, tickets〕置信度：高；证据：轨迹 4（冲突被测试暴露后修的是测试而非卡片）。
- P2 本仓库生成物含注释头行；消费方读 JSON 前需 `JSON.parse(raw.replace(/^\/\/.*\n/,''))`。
  〔env-fact, website〕置信度：中；证据：测试与验收脚本均依赖该技巧，但无独立故障场景。
- P3 `release/<v>/*.sha256` 只随 tag 发布流程产出，本地 checkout 可能整体缺失；构建前区分
  "未发布/未下载"与"构建 bug"，缺失时按 T01 格式补齐（Windows 无尾换行）。
  〔env-fact, release〕置信度：中；证据：本任务实测遇缺并补齐，但"何时补/何时报"边界未独立验证。

## 写入动作

- `memory.yaml`：+1（mem-ticket-acceptance-line，P1，高置信 + 验证信号）
- `pending.yaml`：+2（pend-generated-file-json-header-strip ← P2；pend-release-sidecar-local-missing
  ← P3；`expires_after: 2027-03-31`）
- 案例存档：本文件
- 工作树 6 份 `release/0.0.11/*.sha256` 随 T02 改动提交（数据层前置条件，用户已确认）

## 待验证项

- P2：下次消费生成物（fleenup T03+ 或 CI）时确认 strip 头行是通用需要还是本仓库特例。
- P3：下一次 tag 发布后核对本地 checkout 的 sidecar 实际来源（git 跟踪 vs 发布脚本产出），
  据此收紧"缺失时"的处理边界。
