# 复盘 · Fleenup T09 两轴审查 + 全修掉 + commit/push + dreaming · 2026-12-06

## 事实摘要

- 起点：用户调用 `code-review` 审查 “Fleenup T09”。未给 fixed point；确认后用 `d88ebac`（T09 commit `7c11c1a` 的父）做 `git diff d88ebac...HEAD`。`git rev-parse --verify d88ebac` 成功，diff 非空。
- Spec source：T09 in `docs/fleenup/TICKETS.md` + `docs/fleenup/PLAN.md` D7/D6/D5/D8。
- Standards source：`AGENTS.md`（`SPEC.md`/`CLAUDE.md` symlink）+ code-review skill smell baseline；无 `CODING_STANDARDS.md`/`CONTRIBUTING.md`。
- `code-review` 按 skill 并行 spawn 两个 sub-agent：Standards (`ses_db4a3de0fffeoNuP7DDChPrAjQ`) + Spec (`ses_db4a3de0dffeqdnBqBZM0KyX7h`)。聚合输出两轴，不合并/不重排。
- 第一轮结果：Standards 无 hard violation + 3 judgement smells：`SITE_BASE` 未用、two-version fixture duplicated、invalid `FLEENUP_TOOLCHAIN` mixed responsibility。Spec 2 missing/partial + 1 wrong/risky + benign scope + confirmed-correct。
- Spec worst：`FLEENUP_HOME` read into `home=...` but not exported/passed before `FLEENUP_RELEASES_JSON=... fleenup install/use`; `fleenup` reads `FLEENUP_HOME` in `fleenup/src/settings.rs::FleenupHome::from_env`. Custom home would install manager in custom home but run toolchain in default `~/.fleenup`.
- 用户要求“全修掉，然后提交并推送”。
- 重新检查 shell，确认 `set -eu`、`FLEENUP_RELEASES_JSON`、当前 invalid `FLEENUP_TOOLCHAIN` 顺序、`register_path` 备份/追加顺序、existing test `FLEENUP_TOOLCHAIN` invalid 断言。
- 修复 `website/public/fleenup-init.sh`：
  - `FLEENUP_HOME="$home"` + `FLEENUP_RELEASES_JSON="$index_cache"` 传给 `fleenup install/use`。
  - `FLEENUP_TOOLCHAIN` semver 校验前移到任何安装前，非法 `exit 2`。
  - `FLEENUP_TOOLCHAIN` 先于 profile 写入；`committed=1` 放在所有 mutation 后。
  - 新增 `cleanup` on `EXIT`, HUP/INT/TERM `exit 1`; scratch `rm -rf`.
  - `created_artifacts`, `home_was_absent`, `committed`, profile state; rollback removes created home / manager / shim / cache / shims; restores profile backup or removes created profile; `set +e`.
  - 移除未使用 `SITE_BASE`。
- 修复 `docs/fleenup/TICKETS.md` T09 checkbox：五 Unix shortname + Windows/MINGW/MSYS/CYGWIN 拒绝指向 T10 + musl。
- 修复 `website/tests/fleenup-init.mjs`：manager stub optional env log；`makeTwoVersionFixture`; custom `FLEENUP_HOME` test; invalid `FLEENUP_TOOLCHAIN` split + no-install assertion。
- 验证：`sh -n website/public/fleenup-init.sh`; `npm test` 87/87; `npm run build`; `git diff --check`。
- commits：`e2147e5 fix(fleenup): T09 review findings — custom FLEENUP_HOME, rollback, test hygiene`; `41442a0 fix(fleenup): T09 rollback — restore profile on bootstrap failure`; `git push` `7c11c1a..e2147e5`, `e2147e5..41442a0`; `git status --short` clean after push.
- 未运行 Rust `cargo fmt/clippy/test`，本任务只改 website shell/JS + docs。
- 未添加动态 test 注入 post-verification local failure 或 profile append/backup restore；rollback 实现存在，但未直接验证。
- 用户随后调用 dreaming。

## 关键决策与归因

- `task-specific`: 两轴审查输出不合并；先确认 fixed point。
- `reusable-pattern`: child process 环境不会因 shell `home=${X:-default}` 自动导出；显式传递 resolved env。
- `reusable-pattern`: 已有 `mem-review-smell-not-todo` 继续成立；smell filter in-scope 后修。
- `reusable-pattern`: `mem-ticket-acceptance-line` 成立；checkbox 与 note 冲突要修 note/checkbox。
- `reusable-pattern`: `mem-gate-claims-reproduced` 成立；实际运行 `npm test`/build/diff check 后再说绿。
- `uncertain`: rollback/profile restore not directly tested; no half artifacts relies on shell `set -e` + cleanup correctness.

## 候选洞察（标签 / 置信度 / 证据）

1. `mem-child-process-env-explicit-propagation` / reusable-pattern + env-fact / high / confirmed by `fleenup/src/settings.rs` + `fleenup-init.sh` + custom home test. 高置信 + 验证信号 → memory.
2. `mem-gate-claims-reproduced` bump / high / commands actually run. 已存在 → hit_count +1, no duplicate.
3. `mem-review-smell-not-todo` bump / high / Standards 3 smells filtered + fixed. 已存在 → hit_count +1.
4. `mem-ticket-acceptance-line` bump / high / checkbox vs note mismatch fixed. 已存在 → hit_count +1.
5. `pend-bootstrap-rollback-not-directly-tested` / uncertain / medium / rollback added but no failure injection. pending.
6. `pend-profile-restore-not-directly-tested` / uncertain / medium / profile backup restore added but no append/backup failure test. pending.
7. `mem-no-half-artifacts-rollback` / not promoted / medium / implementation + tests green but no rollback test. Not memory.

## 写入动作（哪些进了哪层，哪些丢弃）

- 案例存档：本文件。
- 长期记忆：新增 1 条 `mem-child-process-env-explicit-propagation`；bump 3 existing.
- 待验证池：2 条 rollback testing pending.
- 丢弃：`mem-no-half-artifacts-rollback` not memory; scope-creep note no; no-subagent contradiction not updated here.

## 待验证项

- Inject post-verification local failure after manager/shim/cache/profile append to assert no half artifacts + profile restoration.
- Run six-target Windows CI T12 for `.sh` rejection; this T09 is Unix only.
