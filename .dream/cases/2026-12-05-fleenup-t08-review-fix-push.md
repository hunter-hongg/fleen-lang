# 复盘 · Fleenup T08 审查/修复/推送 · 2026-12-05

## 事实摘要

- **任务目标**：对 Fleenup T08（`update` / `self update`）做两轴 code review；随后按用户要求“全部修复，然后提交并推送”。
- **执行轨迹（关键步骤）**：
  1. 读取 `code-review` skill，确认固定点为 `HEAD=f6400f9`（T08 变更为未提交，范围限 `fleenup` crate，排除 `.dream/*`）；读取 `docs/fleenup/TICKETS.md`/`PLAN.md` D8、`SPEC.md`、`LESSON.md`。
  2. 并行启动 Standards / Spec 两个子 agent（`ses_db76f5957ffenykje5rTRUG7HD` / `ses_db76f5956ffeItM5pweYSL2dm5`），汇总两轴报告（不合并不重排）。
  3. 修复 Standards：`clippy::err_expect`×2（`expect_err`）、`pub fn env_releases_path()` 补 doc、`SPEC.md §1` fleenup 树补 `update.rs` + lib.rs 描述补全、抽 `install::download_to` 复用 curl 下载、`run_self_update` 改为接收预解析 `color`（与其余命令一致）并去掉重复 sweep。
  4. 修复 Spec：`run_update` 不再薄转发拒绝已装版本的 `run_install`；新增 `run_install_replacing`/`commit_staging`（download→SHA256→extract→staging→原子替换，失败恢复旧安装；`install` 仍拒绝已装版本）；`self update` 兼容 T01 归档（`.tar.gz/.zip`，解包定位 `fleenup`/`fleenup.exe`）与裸二进制，`manager` 字段缺失时报 "not published yet"；Windows 按 `fleenup.exe` 命名做 rename-aside + marker，swap 失败回滚 old 并清 marker，启动 sweep 幂等。
  5. 补测试：`update_reinstalls_installed_version_but_install_refuses`（install 拒绝 vs update 修复、版本集合不变、compat link 保持）；强化 `self_update_replaces_manager_binary_only`（toolchains/settings/pin/版本集合不变）；归档名识别/二进制定位单测。
  6. 运行 fmt/clippy/test；提交 `1fa01d5`（`feat(fleenup): T08 — update/self-update with repair and review fixes`）并 push `origin/master`（`f6400f9..1fa01d5`）。`.dream/*` 未提交。
- **结果与验证信号（客观）**：
  - `cargo fmt -p fleenup -- --check` 通过。
  - `cargo clippy -p fleenup --all-targets -- -D warnings` 通过；baseline `f6400f9`（干净 worktree）同命令亦通过；修复前工作树报 2 个 `clippy::err_expect`（`update.rs` 两处 `err().expect()`）。
  - `cargo test -p fleenup` 通过：lib 62 + bin 13 + integration 4 + doc 0（全绿）。新增/变更测试覆盖 reinstall/repair 与 self-update 不变量。
  - 本地实证（`/tmp` 沙箱，file:// 归档）：已安装 `1.2.3` 后 `fleenup update 1.2.3` 从 `error: 1.2.3 is already installed; uninstall it first`(exit 1) 变为成功重装(exit 0)；普通 `install` 仍拒绝已装版本。
  - `git push` 成功：`f6400f9..1fa01d5  master -> master`。
  - 未验证：Windows 真实运行中 `fleenup.exe` 的 rename 占用/清理（仅代码路径 + Linux 单测）。

## 关键决策与归因

- `reusable-pattern`：`run_update` 原为 `run_install` 薄壳，但 `run_install` 含 `dest.exists()` 拒绝，和 D8 “带参数重装修复指定版本”冲突。根因是“薄复用”只复用了实现链，没复用/核对前置条件语义；修复为显式 replace 模式（staging+原子替换+失败恢复）并加 repair 端到端测试。
- `reusable-pattern`：`self update` 原硬编码 `manager` 字段+拒绝归档+不解包，与 T01 `fleenup-<v>-<target>.tar.gz/.zip` 命名及“尚未发布”现实冲突。修复为“缺字段优雅失败 + 归档/裸二进制双形态 + SHA256 先行 + 解包定位二进制”。
- `env-fact`（中置信，部分验证）：Windows 需以 `fleenup.exe` 命名处理 live/old/marker，且替换失败要回滚 old/清 marker；Linux 单测覆盖 sweep/marker/回滚逻辑，但无 Windows 运行时实测。
- `reusable-pattern` / process：此前 T08 案例声称“clippy 全绿”，本次实测工作树 clippy 失败（baseline 干净）。门禁结论必须以实际命令复现为准（L3/L4 同型）。

## 候选洞察（标签 / 置信度 / 证据）

1. **[reusable-pattern / 高置信 / 已验证]** 薄复用 install 路径做 update 时，先对照 spec 前置条件；不一致则加显式 replace 模式（下载→SHA256→staging→原子替换，失败恢复旧安装）并加 repair 分支端到端测试。证据：修复前 `update 1.2.3` exit 1；修复后 exit 0；`update_reinstalls_installed_version_but_install_refuses` 通过。
2. **[reusable-pattern / 高置信 / 已验证]** self-update 消费未发布 manager 制品时：索引缺字段报 “not published yet”；兼容 T01 归档 `.tar.gz/.zip`（解包定位 `fleenup`/`fleenup.exe`）与裸二进制；SHA256 在解包/替换前校验。证据：真实 `releases.json` 无 `manager` 时优雅失败；归档识别/定位/sha256-mismatch 保留旧二进制单测通过。
3. **[reusable-pattern, env-fact / 中置信 / 未在 Windows 运行时验证]** Windows 自更新用真实 `fleenup.exe` 名做 live/old/marker，启动 sweep，替换失败回滚 old 并清 marker。证据：代码已修复+Linux 单测通过；无 Windows 运行中 exe 实测。
4. **[reusable-pattern, process / 高置信 / 已验证]** 门禁结论只以实际命令结果为准（fmt/clippy/tests），不转述案例/记忆中的“已绿”。证据：旧案例称 clippy 绿，本次实测 `clippy -D warnings` 报 2 个 `err_expect`（baseline 干净）；修复后三门禁全绿。

## 写入动作（哪些进了哪层，哪些丢弃）

- 案例存档：本文件。
- 长期记忆（`memory.yaml`）：#1 `mem-update-replace-mode-guard`、#2 `mem-self-update-manager-artifact-shape`、#4 `mem-gate-claims-reproduced`；并将 `mem-update-thin-reuse`/`mem-self-update-rename-sweep`/`mem-download-inject-fnmut`/`mem-ticket-acceptance-line`/`mem-spec-crate-structure`/`mem-cross-ticket-guard-update`/`mem-injectable-paths-for-resolution`/`mem-clap-nested-subcommand-name` 的 `hit_count` +1。
- 待验证池（`pending.yaml`）：#3 `pend-windows-self-update-runtime`（Windows 运行时未验证）。
- 丢弃：T01 具体产物命名细节（已被 #2 吸收为可执行规则）、纯过程抱怨（无验证价值）。

## 待验证项

- T01 发布 fleenup 管理器制品后，确认 `releases.json` 的 `manager` 字段形态与 T01 归档命名一致，端到端验证 `fleenup self update` 下载/解包/替换成功。
- 在 Windows 上实测运行中 `fleenup.exe` 的 rename-aside + marker + 下次启动 sweep + swap 失败回滚。
