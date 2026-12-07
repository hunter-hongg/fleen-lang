# 复盘 · Fleenup T11 PATH 幂等注入与回滚 · 2026-12-07

## 事实摘要

- 起点：用户要求“分析 Fleenup T11 实现重难点，注意点，然后实现”。T11 卡面在
  `docs/fleenup/TICKETS.md`，设计约束在 `docs/fleenup/PLAN.md` D7。
- 先读 T11 卡片、D7、T09 `fleenup-init.sh`、T10 `fleenup-init.ps1` 测试、
  `main.rs` / `update.rs` / `lib.rs` / `settings.rs` / `shim.rs`、`.dream/pending.yaml`。
  判断：T09/T10 已完成锚点写入与备份，T11 真正新增的是 `fleenup self uninstall`
  按同一锚点回滚 + 删除本体与 shims，其余是验收加固。
- 分析输出六点交给用户：跨语言锚点契约、profile 覆盖面（不能只看 `$SHELL`）、
  字节级移除与失败安全、删除边界（D2/D8 对称）、Windows 运行中 exe、退出码/回归门禁。
- 实现：新增 `fleenup/src/self_uninstall.rs`（约 630 行，含 19 个 lib 单测）：
  `remove_anchor_blocks` / `profile_candidates` / `compact_timestamp` /
  `plan_profile_cleanup` / `apply_profile_cleanup` / `remove_manager_artifacts` /
  `self_uninstall_at` / `run_self_uninstall`。锚点常量与 sh 脚本逐字一致，用
  `#[cfg(test)] const INIT_SH = include_str!(...)` 做契约测试。
- CLI 在 `main.rs` 加 `SelfCommands::Uninstall` 与 2 个单测；新增
  `fleenup/tests/self_uninstall.rs`（2 个集成测试，用 `CARGO_BIN_EXE_fleenup`
  注入 `HOME`/`FLEENUP_HOME` 跑真实二进制）。
- 文档：`docs/fleenup/TICKETS.md` T11 五项勾选 + append-only Note（含实测计数与
  Windows 未验证声明）；`SPEC.md` §1 结构树同步 `self_uninstall.rs`。
- 门禁：`cargo test --workspace`；`cargo test -p fleenup`（lib 73 / bin 15 /
  compat_link 4 / self_uninstall 2）；`cargo clippy -p fleenup --all-targets
  -- -D warnings`；`cargo fmt -p fleenup -- --check`；`sh -n`；`npm test` 95/95；
  `git diff --check`。本机端到端 smoke：`.bashrc` 锚点块完整移除、备份
  `.fleenup-backup-20261207124131-.bashrc` 存在、本体与 shim 消失、工具链保留、
  二次运行 exit 0。
- 中途 clippy 报三类错：`BinaryRemoval::Staged` 仅在 `cfg(windows)` 构造、
  `INIT_SH` 仅测试用、`staged` 在 Unix 上无需 `mut`；分别用 `#[cfg(windows)]` /
  `#[cfg(test)]` / 条件声明修掉，重跑全绿。
- 用户随后要求“先提交并推送，然后做梦”。提交 `b8a878f
  feat(fleenup): T11 — PATH anchor rollback and self uninstall`，`git push origin
  master` 成功（79cd06f..b8a878f），工作区干净。本机未安装 Windows target，
  `cfg(windows)` 分支未编译实跑。

## 关键决策与归因

- `reusable-pattern`：把“写锚点”和“删锚点”看成同一份跨语言文本契约，只匹配起止
  分隔符、不匹配内容行，才能同时覆盖 canonical / 自定义 home / fish 三种写法。
- `reusable-pattern`：破坏性多文件改写必须先全量校验再写回，否则畸形 profile 会
  造成“二进制已删、锚点还在”的半状态。
- `reusable-pattern`：self uninstall 与 self update 对称，只拥有管理器自身；工具链
  存活用测试固定，而不是靠文档承诺。
- `env-fact`：Rust `-D warnings` 下 `cfg(windows)` 专用变体/常量在 Unix 编译视为
  dead code，必须按平台门控而非 `allow(dead_code)`。
- `task-specific`：T11 的五项 checkbox 几乎全被 T09/T10 提前落地，本卡产出主要集中
  在一个新模块与其测试；这是该票的历史分层，不是通用模式。
- `uncertain`：Windows `.exe` staging/`.cmd` 清理路径只在 Unix 侧编译审查，未实跑。

## 候选洞察（标签 / 置信度 / 证据）

1. `mem-cross-language-text-contract-test` / reusable-pattern + testing / high /
   证据：`self_uninstall.rs` 的 `include_str!` 契约测试读 `fleenup-init.sh` 并断言
   `PATH_ANCHOR_START/END` 与 canonical 行一致，两端漂移即编译/测试失败；门禁实跑绿。
2. `mem-plan-then-apply-destructive-rewrite` / reusable-pattern + filesystem / high /
   证据：`plan_profile_cleanup` 先校验全部 profile，`apply_profile_cleanup` 才写；
   `malformed_profile_blocks_everything` 测试断言畸形时 profile 与 manager 均未被删。
   同时保留 CRLF/末行无换行的字节原样（两个单测）。
3. `mem-self-uninstall-own-artifacts-only` / reusable-pattern + fleenup / high /
   证据：`remove_manager_artifacts` 只删 manager / shim binary / 四个 shim 入口；
   集成测试断言 `toolchains/0.0.11` 与 `settings.toml` 存活。
4. `mem-cfg-gated-items-under-deny-warnings` / env-fact + rust + clippy / high /
   证据：clippy 三条 `Staged` / `INIT_SH` / `staged` 错误，按 `#[cfg(windows)]` /
   `#[cfg(test)]` 门控后 `clippy -D warnings` 绿。
5. `mem-cli-binary-integration-test` / reusable-pattern + testing / high /
   证据：新增 `tests/self_uninstall.rs` 用 `env!("CARGO_BIN_EXE_fleenup")` 注入
   `HOME`/`FLEENUP_HOME` 跑真实 CLI，补齐纯函数单测覆盖不到的 env/退出码链路，实跑 2/2。
6. `pend-windows-uninstall-branch-unrun` / uncertain / medium / 本机无 Windows target，
   `.exe` rename + marker sweep + `.cmd` 清理未编译未实跑，T12 六目标冒烟需覆盖。

既有规则命中：
`mem-ticket-acceptance-line`（逐字读验收）、`mem-gate-claims-reproduced`（提交推送前
实跑全部门禁）、`mem-injectable-paths-for-resolution`（user_home/now 注入）、
`mem-self-update-rename-sweep`（复用 pending marker）、
`mem-clap-nested-subcommand-name`（沿用 `name="self", subcommand`）、
`pend-notes-count-and-quote-format`（Note 中计数取自实际 cargo/npm 输出，逐行保留 `> `）。

## 写入动作（哪些进了哪层，哪些丢弃）

- 案例存档：本文件。
- 长期记忆：新增 1–5 共 5 条；既有 6 条命中各 hit_count +1。
- 待验证池：新增 `pend-windows-uninstall-branch-unrun`。
- 丢弃：`task-specific` 的“T09/T10 提前完成 T11 大部分条目”不写入；未把 Windows
  分支当作已验证事实写入 memory。

## 待验证项

- T12 六目标冒烟实跑 Windows 路径：运行中 `.exe` rename 到 `.old` + marker sweep、
  `.cmd` 包装清理，以及 T10 用户级 PATH 在 self uninstall 后的回退（本卡只做 Unix
  profile 锚点，Windows PATH 回退仍待明确验收）。
