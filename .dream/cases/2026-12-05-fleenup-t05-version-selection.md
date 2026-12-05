# 复盘 · Fleenup T05 版本选择命令面 · 2026-12-05

## 事实摘要
- 任务目标：分析 Fleenup T05（`use` / `pin` / `list` / `current`）的实现重难点与注意点，然后实现。
- 执行：先读 `docs/fleenup/TICKETS.md` T05 卡、`PLAN.md` D4/命令表/解析流程、`fleenup/src/{lib,main,settings,install}.rs` 与 `.dream/memory.yaml`；输出 7 点分析后新增 `fleenup/src/resolve.rs`（解析 + 4 个命令 + 单测），改 `lib.rs`（导出 resolve、抽出共享 `report_error`）、`main.rs`（4 个子命令 + 解析测试）、`install.rs`（`is_effective_version` 改用 resolver 并 fail-safe），最后同步 TICKETS 勾选、状态头与两段 append-only Note。
- 卡点：首轮 `cargo test -p fleenup` 3 败——① `find_pin_does_not_skip_a_malformed_nearby_lock` 期望放错层（`find_pin_file` 只定位、不解析内容）；② `installed_versions_filters_staging_and_sorts` 把 `notes` 目录当版本（`validate_version` 太宽）；③ 无配置用例 cleanup 对未创建目录 `remove_dir_all.expect()` 失败。修正为：断言移到 `ctx.resolve()` 层、版本名收紧为"数字开头且含 `.` 且白名单字符"、cleanup 用 `let _`。随后 clippy 报 `collapsible_if` / `useless_vec`，用 let-chain 与切片修正；`cargo fmt -p fleenup` 处理后格式干净。
- 验证：`cargo test -p fleenup` lib 40 + bin 13 全绿；`cargo clippy -p fleenup --all-targets -- -D warnings` 全绿；`cargo fmt -p fleenup -- --check` 干净；临时 `FLEENUP_HOME` / `FLINT_HOME` 端到端 8 步：无配置 current=2、use 写盘、pin 写盘、pinned 胜出、list 双标记、卸载 pinned 被拒(1)、卸载非生效版本成功(0)、删 pin 后回落 default。端到端期间 `pin` 在仓库根写了 `fleen-toolchain`，已删除。

## 关键决策与归因
- 先输出 7 点重难点分析再动手：来自用户明确要求（`task-specific`，本次特有，不进记忆）。
- 解析逻辑做成注入路径的纯 `SelectionContext` + `from_env` 包装：为避开并行单测改进程 cwd/env 的污染，且要让 T06 shim 复用同一优先级实现。tag: `reusable-pattern`（A）。
- 优先级 fail-fast：有效 pin 胜出时不读 settings（坏 settings 不阻断锁定项目）；找到 pin 但内容畸形/目录/悬空链接时报错，不回退到 parent pin 或 default。tag: `reusable-pattern`（B）。
- 版本名白名单校验：版本名会拼进 `$FLINT_HOME/toolchains/<v>`，必须挡住路径注入；CLI 参数与 pin 文件内容共用校验。tag: `reusable-pattern` + `security`（C）。
- 回头修 T04 守卫：T05 引入 pin 后，T04 的 `is_effective_version` 只看 default 会漏掉被 pin 的版本；改为 resolver 且解析失败 fail-safe。tag: `reusable-pattern` + 跨卡流程（D）。
- 自写测试放错层，修正测试而非削弱函数职责：tag: `reusable-pattern`（E，中置信）。
- 仓库根 smoke 写文件与 Rust 2024 clippy 细节：tag: `env-fact`（F、G，中置信）。
- `list` 过滤 `.install-*` 暂存目录、目录不存在输出 `(none)`：本卡特有口径，tag: `task-specific`，不进记忆。

## 候选洞察（标签 / 置信度 / 证据）
1. A · `reusable-pattern, rust, testing` · 高 · 证据：`SelectionContext` 注入 cwd/settings/toolchains 路径，40 个并行单测无 env 变更全绿。
2. B · `reusable-pattern, config` · 高 · 证据：`valid_pin_wins_even_when_settings_are_malformed`、`malformed_nearby_lock_does_not_fall_back_to_parent_or_default` 单测 + e2e pinned 胜出。
3. C · `reusable-pattern, security` · 高 · 证据：`validate_version_blocks_path_traversal_and_junk`、`use_and_pin_write_expected_files`（`../evil` → 2）。
4. D · `reusable-pattern, tickets` · 高 · 证据：`install.rs:239` 改造 + e2e 卸载 pinned 被拒、卸载非生效版本成功。
5. E · `reusable-pattern, testing` · 中 · 证据：首轮失败后把断言移到 `ctx.resolve()` 层，复测全绿。
6. F · `env-fact, testing` · 中 · 证据：e2e 第 3 步输出 `pinned 0.0.10 in /home/hunter/experimental/fleen/fleen-toolchain`，事后 `rm`。
7. G · `env-fact, rust` · 中 · 证据：clippy 报 `collapsible_if`，改 let-chain 后 clippy/fmt 全绿。

## 写入动作（哪些进了哪层，哪些丢弃）
- 案例存档：本文件（必写）。
- `memory.yaml`：A → `mem-injectable-paths-for-resolution`；B → `mem-config-precedence-fail-fast`；C → `mem-version-name-path-whitelist`；D → `mem-cross-ticket-guard-update`（均高置信 + 验证信号）。
- `pending.yaml`：E → `pend-test-assertion-layer`；F → `pend-smoke-test-writes-cwd`；G → `pend-rust-2024-let-chain-clippy`（中置信，`last_verified_at: null`）。
- `DREAM.md`：追加 2026-12-05 索引一行。
- 丢弃：用户"先分析再实现"的单次交互要求、T05 `list` 的具体输出格式与本卡退出码取值（均为 `task-specific`，已在案例与工单 Note 中留痕）。

## 待验证项
- T06 shim 复用 `resolve_from_env` 后的真实分发与六目标冒烟尚未验证（本卡只交付解析 API）。
- Windows 下 `fleen-toolchain` 路径查找与 pin 文件换行处理未在本机验证。
- E/F/G 三条中置信候选需在后续任务中命中一次再提升或清理。
