# 复盘 · fleenup T08 `update` / `self update` · 2026-12-05

## 事实摘要

任务目标:实现 fleenup 工具链管理器的 D8 更新语义——两类更新分离(工具链更新不碰管理器自身,管理器更新不碰已装工具链)。

执行轨迹(关键步骤与工具调用):
1. 读了 `docs/fleenup/PLAN.md` D8 决策与 `docs/fleenup/TICKETS.md` T08 卡片,确认两类更新分离 + Windows rename/下次启动清理 + 禁止后台自动更新。
2. 新建 `fleenup/src/update.rs`:
   - `run_update(version, quiet, color)`:薄封装,复用 T04 install 路径(no-arg→最新,带版本→重装修复)。
   - `self_update(home, index_text, download_dir, download)`:核心纯逻辑——读 releases.json→定位 latest→要求 `manager` 制品→rename 换 `~/.fleenup/bin/fleenup`→SHA256 校验→下载闭包注入(生产 curl,测试拷桩)→失败保留运行中二进制→Windows 落 pending marker。
   - `run_self_update(quiet, no_color)` + `sweep_pending_update()`(每次调用开头清 `.fleenup.old` + marker)。
3. `install.rs`:给 `VersionEntry` 加可选 `manager` 字段;抽出 `parse_target_entry` 复用于 toolchain `targets` 与 `manager`;公开 `verify_sha256` / `env_releases_path`。
4. `main.rs`:加 `update`(位置参数 version)与 `self update` 子命令(嵌套 `#[command(name="self", subcommand)]`);`main()` 开头接 `sweep_pending_update`(D8:每次后续调用开头清理)。
5. 加 6 个单测(替换二进制/已最新 no-op/无 manager 制品/SHA256 不匹配/Windows sweep/plain-binary guard),download 走注入闭包拷桩不触网。
6. 实测 CLI surface + 本地 fixture(无 manager 制品 / 坏 URL)验证优雅失败。

卡点:①`impl Fn` → 测试要 mutate 捕获标志,改 `impl FnMut` + 参数 `mut download`;②`.status()` 返回 `ExitStatus` 而非 `Result`,`matches!` 用错改 `.success()`;③`self update` 子命令名默认变 `self-command`,补 `#[command(name="self", subcommand)]`;④LSP 对 `resolve.rs` 报"let-chains 需 2024"是 stale 误报(cargo 实际编译通过,edition=2024 支持链式 let)。

结果与验证信号(客观):
- `cargo build -p fleenup` 通过。
- 6 个 `update::` 新单测全过;fleenuup 全套 77 通过;workspace `cargo test` 955+ 通过 / 0 失败。
- `cargo fmt --all -- --check`、`cargo clippy -p fleenup -- -D warnings`、`cargo doc -p fleenup`、`scripts/check-versions.sh` 全部 exit 0。
- CLI:`self --help` / `self update --help` / `update --help` 输出正确;`self update` 对无 manager 制品 fixture 报"not published yet"(exit 1)、对坏 URL 工具链 fixture 报"download failed"(exit 1),均不静默成功。

## 关键决策与归因

- **`update` 复用 install 路径而非新写**:工具链升级与 T04 安装是同一"下载→校验→std→链接"链,薄封装零新逻辑可维护。→ `reusable-pattern`。
- **download 走注入闭包**(`impl FnMut(&TargetEntry,&Path)`):纯逻辑可测、生产传 curl、测试拷桩,贴合本仓 T05/T06/T07 的 pure-and-injectable 约定(见 `shim::plan`)。→ `reusable-pattern`。
- **两轴更新严格隔离**:self update 全程只读写 `~/.fleenup/bin`,不读不写 `$FLINT_HOME/toolchains`/默认/pin;单测断言跑完不产生 `toolchains` 目录。这是 D8 边界的核心。→ `reusable-pattern`。
- **rename 换二进制而非原地写**:SHA256 校验先对新副本做,失败即中止,运行中二进制完好;Windows 跑动 exe 不可覆盖→rename aside + pending marker + 下次调用 sweep。→ `reusable-pattern`。
- **管理器制品为空时优雅"not published yet"**:T01 的 fleenup 打包尚未发布,`self update` 如实报告而非假装成功(D6:版本事实来自仓库,管理器不硬编码版本)。→ `task-specific`。
- **`manager` 字段命名与 PLAN 的 `expectedArtifactName` 有出入**:实际 releases.json 无该字段,我按 toolchain target 同形状命名为 `manager`;`is_plain_binary`(要求 `file=="fleenup"`)在 T01 真发布时兜住形状漂移。→ `uncertain`(已向用户标注)。

## 候选洞察(标签 / 置信度 / 证据)

1. **[reusable-pattern / 高置信 / 有验证] 工具链升级与安装共享"下载→SHA256→std→链接"链时,升级命令做安装路径的薄封装,别复制第二份实现**。
   证据:轨迹第 2 步 `run_update`→`run_install`;全套测试绿,无重复下载/校验逻辑。

2. **[reusable-pattern / 高置信 / 有验证] 自更新必须靠 rename 替换运行中二进制 + 失败即保留旧二进制;Windows 加 pending marker + 下次调用开头 sweep**。
   证据:轨迹第 2 步 rename 流程;单测 `self_update_rejects_sha256_mismatch` 断言失败后旧二进制完好;`sweep_pending_update_removes_marker_and_old_binary` 过。

3. **[reusable-pattern / 高置信 / 有验证] 给"下载副作用"设注入闭包(`impl FnMut` + 参数 `mut download`),让纯逻辑可测、副作用(网络)在测试里拷桩**。
   证据:轨迹第 5 步 6 个单测不触网即覆盖;闭包签名 `FnMut` 是为了测试能 mutate 捕获标志(卡点①)。

4. **[env-fact / 高置信 / 有验证] 本仓 clap 嵌套子命令要显式 `#[command(name="self", subcommand)]`,否则变体名 `SelfCommand` 变成 CLI 名 `self-command`**。
   证据:卡点③,补属性后 `fleenup self update --help` 正常。

5. **[env-fact / 高置信 / 有验证] IDE/LSP 对 `fleenup/src/resolve.rs` 报"let chains 仅 Rust 2024"是 stale 误报;真实 `cargo build` 在 edition=2024 下编译通过,应以 cargo 为准**。
   证据:卡点④,patch 后 LSP 仍报该错但 cargo build/test/clippy 全绿。

6. **[uncertain / 中置信 / 未独立验证] releases.json 的管理器制品键名最终应为 `manager`(同 toolchain target 形状)还是 PLAN 提到的 `expectedArtifactName`,待 T01 真发布 fleenup 打包时确认**。
   证据:轨迹归因第 6 条;`is_plain_binary` 是当前兜底。

## 写入动作

- 案例存档:本文件(总是写)。
- 长期记忆(`memory.yaml`):候选 1–5 高置信 + 有客观验证信号 → 拟写入(待用户确认,见下)。
- 待验证池(`pending.yaml`):候选 6 中置信未验证 → 拟写入。
- 既有规则 `hit_count` 增量:本次命中且成功复用了 `shim`/install 的 pure-and-injectable 注入约定与 `temp_root` 测试工具;待确认具体 id 后 +1。

## 待验证项

- T01 发布 fleenup 管理器制品后,核对 `manager` 键名与形状是否与 `expectedArtifactName` 一致(候选 6)。
- `self update` 的真实端到端(下载真制品→替换→重启)因制品未发布无法在本次验证;当前只验证了纯逻辑 + 优雅失败路径。
