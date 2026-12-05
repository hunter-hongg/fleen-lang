# 复盘 · Fleenup T07 `std` 兼容链接 · 2026-12-05

## 事实摘要

- 目标：分析并实现 `docs/fleenup/TICKETS.md` 的 T07（D5）——让 `fleen-compiler` 现有
  `std_resolver` 的第二层解析命中 fleenup 安装的 std，并验证链接失效时 shim 的
  `FLINT_STD_PATH` 注入作为第二保险。
- 执行轨迹（约 20 次工具调用）：
  1. 读 `PLAN.md`（D4/D5）、`TICKETS.md` T07、`install.rs`、`shim.rs`、
     `std_resolver.rs`、`resolve.rs`、`main.rs`、`.dream/DREAM.md` 与 memory/pending。
  2. 判定 T07 为**验证型工单**：建链/清理、`std/VERSION` 校验、shim 注入已在
     T04/T06 落地；T07 只补可测性与跨 crate 咬合证据。
  3. 基线（HEAD `53d5d23`）：`cargo test -p fleenup` lib 49 / bin 13、
     `cargo test -p fleen-compiler --lib std_resolver` 11，全绿。
  4. 重构 `install.rs:150` 起：拆出 `compat_std_link_at` /
     `create_compat_link_at` / `remove_compat_link_at` / `remove_toolchain_at` /
     `toolchain_dir_at` 注入式纯函数，env 读取版保留为薄 wrapper。
  5. mutating 边界加 `check_version()`（复用 `resolve::validate_version`），
     挡住 `uninstall ../evil` 借 compat link 路径越界删除。
  6. `remove_link_path` 改以 `symlink_metadata` + `is_symlink()` 判定，链接只删
     reparse point 本身；修掉 Windows 目标先删后 junction 悬空漏删。
  7. 新增 5 个 lib 单测（链接目标/穿透读 VERSION、陈旧目录替换、删链不伤目标、
     卸载双清、路径穿越拒绝）。
  8. `fleenup/Cargo.toml` 加 `fleen-compiler` 为 `[dev-dependencies]`；
     新建 `fleenup/tests/compat_link.rs` 4 个集成测试，`ENV_LOCK` + `EnvGuard`
     串行 env，`COMPILER_VERSION` 不硬编码版本号。
  9. 卡点：Windows junction 在 Rust `FileType::is_symlink()` 的判定无本地源码；
     用 WebFetch 查 docs + GitHub API contents 端点拉取 Rust 1.100.0 源码，
     确认 `reparse_tag & 0x20000000`（name-surrogate，junction 亦满足）后定案。
  10. `cargo fmt -p fleenup -- --check` 报 4 处格式差异，`cargo fmt -p fleenup`
      修正后复检全绿。
  11. 验证：`cargo test -p fleenup`（lib 54 / bin 13 / 集成 4）、
      `cargo test -p fleen-compiler --lib std_resolver`（11）、
      `cargo clippy -p fleenup --all-targets -- -D warnings`、`cargo fmt --check`
      全绿；临时目录 + `file://` 模拟归档端到端 install/uninstall 冒烟：
      `std/0.0.11 -> ../toolchains/0.0.11/std`，VERSION 正确，卸载后链接消失。
  12. `docs/fleenup/TICKETS.md` T07 全项勾选 + 3 段 append-only Note；
      状态行更新为 T01–T07 landed；`Cargo.lock` dev-dep 增一行。

## 关键决策与归因

| 节点 | 归因 / 分类 | 说明 |
|------|-------------|------|
| 把 T07 当验证型工单而非新增功能 | `reusable-pattern` | 机制已在 T04/T06，硬造生产代码就是过度工程；交付物是咬合证据 |
| compiler 做 dev-dependency 而非生产依赖 | `reusable-pattern` | 满足 D5「零侵入」，且不引入 crate 循环依赖 |
| 纯 `*_at(root, ...)` + 薄 env wrapper | `reusable-pattern` | 沿用 T05 的可注入路径纪律；单测零 env 变更、并行隔离 |
| 集成测试用 env 且加锁 | `reusable-pattern` / `env-fact` | `StdResolver` 直接读进程 env；Rust 2024 `set_var` 为 unsafe |
| mutating 入口重跑 whitelist | `reusable-pattern` | CLI 参数 `uninstall <version>` 未走 T05 的文件校验，属新 consumer |
| `symlink_metadata` 判定 reparse point | `env-fact` | `exists()` 对悬空 junction 返回 false 会漏删；`remove_dir_all` 于链接可能伤目标 |
| 查 GitHub API 而非 raw 直链 | `env-fact` | raw.githubusercontent.com 两次失败（HTTP 000 / 404），API contents 端点成功 |
| Windows 分支未经运行时验证 | `uncertain` | 仅源码 + Unix 验证；与 T06 `pend-windows-exec-branch` 同类风险 |

## 候选洞察（标签 / 置信度 / 证据）

- **A** `reusable-pattern` / 高 / 4 集成测试绿 + clippy/fmt 绿 + compiler 零改动：
  跨 crate 契约验证用 dev-dependency + 真实 public API，不进生产依赖、不改被测 crate。
- **B** `reusable-pattern` / 高 / 5 单测零 env 变更 + 4 集成测试串行通过：
  env 读取路径函数拆纯函数 + 薄 wrapper，env 变更集中到单二进制用 Mutex + RAII 恢复。
- **C** `env-fact` / 高（Unix 实测 + Rust std 源码）/ Windows 运行时未验证：
  删可能悬空的链接用 `symlink_metadata` + `is_symlink()`，只删链接本身。
- **D** `reusable-pattern` / 高 / 路径穿越单测绿 + 复用既有 whitelist：
  每个把外部标识拼进路径的 mutating 入口都在自己的 boundary 重跑白名单。
- **E** `reusable-pattern` / 高 / T07 实测闭环 + 卡面 Note：
  验证型工单交付证明（跨 crate 测试 + 验收断言 + 端到端冒烟）+ 卡面记录拆分，不硬造代码。
- **P1** `uncertain` / 中 / 无 Windows 运行时证据：junction 清理分支需在 T12 六目标冒烟补验。
- **P2** `env-fact` / 中 / 本次两次失败 + API 成功：raw GitHub 抓取失败改走 API contents 端点。

## 写入动作

- `memory.yaml` 新增 5 条：`mem-cross-crate-devdep-contract-test` (A)、
  `mem-pure-at-injected-env-wrapper` (B)、`mem-reparse-point-removal` (C)、
  `mem-mutating-boundary-revalidate` (D)、`mem-verification-ticket-deliverable` (E)。
- `pending.yaml` 新增 2 条：`pend-windows-junction-cleanup-target-smoke` (P1)、
  `pend-raw-github-webfetch-fallback` (P2)。
- 既有条目命中 +1：`mem-injectable-paths-for-resolution` 1→2、
  `mem-version-name-path-whitelist` 1→2、`mem-revalidate-config-at-new-consumer` 0→1、
  `mem-ticket-acceptance-line` 1→2、`mem-spec-crate-structure` 1→2、
  `pend-rust-2024-let-chain-clippy` 0→1。
- 丢弃（仅本任务特有，不写入）：具体文件路径、测试计数、T07 卡面文案、`Cargo.lock` 单行 diff。
- 用户已确认候选清单后才落盘（人在回路）。

## 待验证项

- P1：真实 Windows 目标上先删 junction 目标，再断言 `fleenup uninstall` 能清掉悬空 junction；
  并入 T12 六目标冒烟，与 `pend-windows-exec-branch` 一起验收。
- P2：下次 WebFetch raw 直链失败时优先改走 GitHub API contents 端点，记录是否稳定复现。

## 两轴代码审查修复（2026-12-05，本次会话）

### 审查结论
- **Standards（标准轴）**：零硬违规。`cargo fmt` / `clippy -D warnings` / `workspace test` /
  `cargo doc` 全绿；无 `unwrap`/`expect` in non-test；`fleen-compiler` 未改一行（D5 零侵入）。
  三项 judgment-call：①五份重复 temp-dir helper（Duplicated Code）；②`remove_compat_link`
  死代码（Middle Man）；③`check_version() -> io::Result<()>` 丢弃已校验值（Primitive Obsession）。
- **Spec（规格轴）**：零缺口、零 scope creep。五项验收复验通过；两项"加固"（`check_version`
  与 junction dangling 修复）均在卡 Note 中有据可查，非静默蔓延。

### 处理动作
1. **五份 helper 收敛到 `lib.rs::testutil`**：`install.rs` / `resolve.rs` / `shim.rs` /
   `settings.rs` / `tests/compat_link.rs` 各删本地 `temp_home` / `temp_root` 定义，改为
   `use crate::testutil::temp_root`。关键取舍：`testutil` 不能挂 `#[cfg(test)]`（集成测试
   是独立 crate，编译被测 lib 时不带 cfg(test) 看不到 gated 项），用 `#[doc(hidden)] pub`
   ——非公开 API、仅测试可见性。`mem-shared-test-helper-module` 记入 memory。
2. **死代码删除**：`remove_compat_link` 与 `compat_std_link` 生产侧零调用（`run_uninstall`
   走 `remove_toolchain`，建链/读链均经 `_at` 版本）。删除二者；`remove_link_path` 保留为
   私有 fn（真正做链接删除，`remove_compat_link_at` 仍调）；`compat_std_link_at` 加
   `#[doc(hidden)]` 注明仅为测试可见性。同批：`toolchain_dir` / `create_compat_link` /
   `remove_toolchain` 各有 1–4 处生产调用，保留。
3. **`checked_version` 改写**：`fn check_version(version: &str) -> io::Result<()>` 改为
   `fn checked_version(version: &str) -> io::Result<&str>`，返回已校验版本。三处
   `*_at` 函数（`create_compat_link_at` / `remove_compat_link_at` / `remove_toolchain_at`）
   各 `let version = checked_version(version)?;` 隐式信任改为绑定，后续拼路径只用校验值。
4. **卡 Note 追加审查修复段**：`docs/fleenup/TICKETS.md` T07 卡末尾以 `> **Note（两轴代码
   审查修复）**` 追加，记录四项动作与复验结果（append-only，不改写前文）。

### 复验（全绿）
- `cargo fmt -- --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test --workspace`（34 个 test result ok 行，含 fleenup lib 54 / bin 13 / 集成 4）
- `cargo doc --no-deps`（无 warning）

### 写入动作
- `memory.yaml` 新增 1 条：`mem-shared-test-helper-module`（`pub mod testutil` +
  `#[doc(hidden)]`，为集成测试 crate 可见；`#[cfg(test)]` gate 不适用于集成测试依赖路径）。
- `memory.yaml` 既有条目 hit_count +1：`mem-cross-crate-devdep-contract-test` 0→1、
  `mem-pure-at-injected-env-wrapper` 0→1、`mem-reparse-point-removal` 0→1、
  `mem-mutating-boundary-revalidate` 0→1、`mem-verification-ticket-deliverable` 0→1
  （审查独立复跑五个 T07 单测 + 四项集成测试，均为 verified 信号）。
- `DREAM.md` 追加 T07 审查修复条目。
- 本 case 文件追加本段（append-only）。
- 丢弃（仅本任务特有）：具体行号、helper 命名细节、各 dead-code 判定的 grep 输出。
