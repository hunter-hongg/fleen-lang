# fleenup — Fleen 工具链管理器（Tickets）

> Companion to `docs/fleenup/PLAN.md`. One card = one unit of work, closed with
> its own build/CI assertion. Decisions D1–D9 referenced here are **settled at
> planning level** (see PLAN §1); a card may reopen one only by adding a new
> decision entry, not by editing it silently.
>
> **Status: T01–T13 planned.** Greenfield: no fleenup crate exists yet. T01's
> `SHA256SUMS` portion is landed (checksum sidecars in both packaging scripts + the
> release workflow upload/verify); T01's fleenup-binary portion and T02–T13 are `- [ ]`.
>
> **Standing constraints on every card**
> - **职责边界**（D2）：fleenup 只管工具链；`flint` 继续管 `flint.toml` / `Flint.lock` /
>   git 依赖。卡片不得给 flint 加工具链子命令，也不得让 fleenup 读写 flint 的 manifest。
> - **版本事实来自仓库**：版本号读 `Cargo.toml` / `std/VERSION` / `release/<v>/meta.json`；
>   可用版本与下载 URL 读构建期生成的 `releases.json`（D6）。任何模板里都不手写版本号。
> - **退出码契约**：`0` 成功 / `1` 编译·验证·运行时错误 / `2` 用法·IO 错误（沿用工具链标准）。
> - **The build is the check**：卡片完成的标准不是"能跑"，而是该卡新增的 CI 断言在流水线里通过。
> - **回归优先**：涉及版本解析优先级的改动，先在 merge-base 固定当前行为，再改实现。
> - **新增 crate 同步 SPEC**：按 `.dream/memory.yaml` 的 `mem-spec-crate-structure`，
>   引入 workspace crate 的同一次改动必须更新 `SPEC.md` §1 结构树与 Crate Responsibilities 表，
>   并对照 `Cargo.toml` members 核对。
>
> **Note 段格式约定**（本卡建立，供后续卡片沿用）：卡片末尾以 `> **Note**` 引用块追加，
> 只记录实测事实与本卡引入的约定，不改写卡片原始条目（append-only）。

**Milestone → ticket map**

| Milestone | Tickets |
|-----------|---------|
| M0 发布侧准备 | T01, T02 |
| M1 管理器核心 | T03, T04, T05 |
| M2 分发机制 | T06, T07, T08 |
| M3 Bootstrap | T09, T10, T11 |
| M4 集成 | T12, T13 |

**依赖提示**：T01 的 `SHA256SUMS` 部分可独立先落地，但"fleenup 自身六目标产物"部分依赖
T03 提供的 fleenup 二进制；T09/T10 的 bootstrap 依赖 T06 的 shim 与 T08 的 `self update`
语义才能完整验收。

---

## T01 — 发布侧：SHA256SUMS + fleenup 自身六目标产物 (D6)

> **Depends on**: T03（fleenup crate）for the binary portion；`SHA256SUMS` 部分可独立先落地。
>
> 让发布流水线同时产出工具链归档的校验文件，以及 fleenup 自身的六目标归档。

- [x] `scripts/package-release.sh` 为每个归档产出同名 `.sha256`（或汇总 `SHA256SUMS`），
      内容为 `sha256sum` 可校验格式；现有 `std/VERSION` 与目标一致检查（`scripts/package-release.sh:17`）
      保留不动。
- [ ] 打包 fleenup 自身为 `fleenup-<v>-<target>.tar.gz`（Windows 为 `.zip`），六目标齐全；
      独立产物，不塞进工具链归档的 `BINARIES`（`scripts/package-release.sh:27`，D6）。
- [x] `.github/workflows/release.yml` 各 build job 产出 fleenup 产物；`publish` job 一并上传。
      （已落地的是：各 build job 的 upload 现在连 `.sha256` 一起上传、`publish` 经既有
      `artifacts/*` 一并上传；fleenup 产物本身待 T03。）
- [ ] Windows job 在现有 `std.io.read_line` smoke 之外加 `fleenup.exe --version` 自检。
- [x] 验收（工具链产物部分）：六个工具链产物的 `.sha256` 均可 `sha256sum -c` 通过（已在
      `release/0.0.11/` 真实归档上实测全绿，含 Windows `.zip`）；
      `std/VERSION` 与 tag 版本不符时打包脚本按既有硬错误退出（未改动）。

> **Note**：本卡建立 note 段 append-only 约定（见顶部）；产物命名沿用
> `website/scripts/download.js:30` 的 `fleen-<v>-<target>` 规则，fleenup 产物用同前缀换名。
>
> **Note（SHA256SUMS 部分落地，fleenup 产物部分待 T03）**：本卡按顶部"依赖提示"拆分。
> 已落地：`scripts/package-release.sh` 与 `scripts/package-release.ps1` 各自为产物写
> `<hash>  <bare-file-name>` sidecar（小写十六进制、两个空格、裸文件名，两侧格式一致，
> 可 `sha256sum -c` 校验）；`.ps1` 用 `Get-FileHash` + `ToLowerInvariant()` 复现该格式
> （Windows 无 `sha256sum`），并以 `-NoNewline` + ASCII 写出以对齐 bash 侧。
> `release.yml`：三个 *nix build job 的 upload 改为同时上传 `*.tar.gz` + `*.tar.gz.sha256`，
> Windows job 上传 `*.zip` + `*.zip.sha256` 并新增"校验 sidecar round-trip"一步
> （用 `Get-FileHash` 复核，非 `sha256sum`）；`publish` 沿用既有 `artifacts/*` 通道无需改。
> 已在 `release/0.0.11/` 六份真实归档上实测 `sha256sum -c` 全绿。
> 未落地（依赖 T03 的 fleenup crate，不得硬造）：六目标 fleenup 归档、Windows
> `fleenup.exe --version` 自检；这两项待 T03 提供二进制后在本卡补完。

---

## T02 — `releases.json` 数据层 (D6)

> 给 fleenup 一个查询"有哪些版本、下载哪、校验值是多少"的单一来源，与网站数据层同源。

- [ ] `website/scripts/releases.js` 在生成 `src/config/releases.js` 的同时，生成
      `public/releases.json`（构建期，产物不手写）。
- [ ] JSON 至少含：`latest`、`version`（各版本条目）、`targets`（shortname → `file` /
      `url` / `sha256` / `size`），并从 `release/<v>/meta.json` 读 codename / 日期。
- [ ] 缺任一目标或校验文件即构建失败（沿用 `website/scripts/download.js` 的 D9 纪律），
      错误消息指出缺哪个目标。
- [ ] fleenup 侧只消费此 JSON，不自行拼 GitHub API URL；下载 URL 由 JSON 给出。
- [ ] 验收：`releases.json` 与 `release/<v>/` 目录实测一致；CI 断言缺目标时构建失败。

---

## T03 — CLI 骨架 + `settings.toml` (D1, D2)

> 新建 workspace crate `fleenup`，提供命令入口与全局配置读写。

- [ ] 新增 `fleenup/` crate（clap-derive CLI），加入 `Cargo.toml` members；二进制名 `fleenup`。
- [ ] 统一 `--quiet` / `--no-color` 全局 flag（沿用 0.0.5 的 clap CLI 标准）；
      退出码契约 `0/1/2`（`after_help` 文案写明）。
- [ ] `settings.toml` 读写：`default` 字段；`FLEENUP_HOME` 环境变量，默认 `~/.fleenup`。
- [ ] `fleenup --version` 可用，版本号与 `Cargo.toml` 一致。
- [ ] 同一次改动更新 `SPEC.md` §1 结构树与职责表，并对照 `Cargo.toml` members 核对。
- [ ] 验收：`cargo test -p fleenup` + `cargo clippy -p fleenup -- -D warnings` 通过；
      帮助文本与退出码有单测。

---

## T04 — `install` / `uninstall` (D5, D6)

> 工具链的安装与卸载，含完整性校验与 `std` 兼容链接的建立/清理。

- [ ] `fleenup install [version]`：读 `releases.json` → 探测目标 → 下载 → SHA256 校验 →
      解压到 `$FLINT_HOME/toolchains/<v>/`；默认版本为最新。
- [ ] 校验失败立即中止、不解压、不留半成品目录。
- [ ] 安装后复核 `std/VERSION` 与目标版本一致（不匹配按硬错误退出，不静默回退）。
- [ ] `fleenup uninstall <version>`：删除 `toolchains/<v>/` 与 `$FLINT_HOME/std/<v>/` 兼容链接；
      默认拒绝卸载当前生效版本，需 `--force`。
- [ ] 验收：损坏归档安装失败且目录洁净；`std` 版本不匹配时报错；卸载后链接同步消失。

---

## T05 — `use` / `pin` / `list` / `current` (D4)

> 版本选择与项目级锁定的命令面。

- [ ] `fleenup use <version>` 写 `settings.toml` 的 `default`。
- [ ] `fleenup pin <version>` 在当前目录写 `fleen-toolchain`，内容为一行纯文本版本号（D4）。
- [ ] `fleenup list` 列出已安装版本并标记来源（`default` / `pinned`）。
- [ ] `fleenup current` 输出当前生效版本及其来源。
- [ ] 验收：单测覆盖"pinned 与 default 同时存在时 pinned 胜出"；`fleen-toolchain` 格式断言。

---

## T06 — Shim 二进制 + 版本解析 (D3, D4)

> 让 `fleen-vm` / `fleen-compiler` / `fleen-verify` / `flint-cli` 按选中版本分发。

- [ ] 单 Rust 二进制按 `argv[0]` 分发；4 个入口用硬链接/符号链接生成，跨平台一致。
- [ ] 版本解析顺序：从 cwd 向上找 `fleen-toolchain` → `settings.toml` default →
      报错并提示 `fleenup install` / `fleenup use`（退出码 2）。
- [ ] 命中版本 V 后 exec `$FLINT_HOME/toolchains/V/bin/<argv[0]>`，注入
      `FLINT_STD_PATH=.../toolchains/V/std`。
- [ ] 目标版本被卸载时报明确错误，不静默回退到别的版本。
- [ ] **回归优先**：先在 merge-base 固定"无 `fleen-toolchain` 时用全局默认、无默认时报错"
      的行为，再改 shim。
- [ ] 验收：构造两个配置文件断言 pinned 胜出；删除项目文件后断言回落到 default；
      版本缺失时退出码 2 且错误信息含版本名。

---

## T07 — `std` 兼容链接 (D5)

> 让现有 `std_resolver` 的第二层解析无需改动即可命中 fleenup 安装的 std。

- [ ] 安装时在 `$FLINT_HOME/std/<v>/` 建指向 `toolchains/<v>/std/` 的链接；
      Windows 用 junction 或复制规避权限问题。
- [ ] 验证 `fleen-compiler/src/std_resolver.rs:182` 的第二层解析命中该链接。
- [ ] shim 的 `FLINT_STD_PATH` 注入作为第二保险：兼容链接被破坏时仍可解析（D5）。
- [ ] `uninstall` 同步清理链接。
- [ ] 验收：`std/VERSION` 匹配；故意放入不匹配版本时断言硬错误；链接失效时注入生效。

---

## T08 — `update` / `self update` (D8)

> 两类更新分离：工具链更新不碰管理器自身，管理器更新不碰已装工具链。

- [ ] `fleenup update [version]`：不带参数升级到最新发布版；带参数重装修复指定版本。
- [ ] `fleenup self update`：只替换 `~/.fleenup/bin/fleenup`；不改动已安装工具链、
      不切默认版本、不触碰 `fleen-toolchain`。
- [ ] Windows 上 self-update 处理文件占用：rename 后下次启动清理旧文件。
- [ ] 验收：更新前后已安装版本集合不变；带 pinned 的项目在 self-update 后解析结果不变。

---

## T09 — `fleenup-init.sh` (D7)

> Linux / macOS 的 bootstrap 脚本。

- [ ] 探测 OS / 架构 → 六目标 shortname；Linux x86_64 用 `ldd --version` 判断是否 musl。
- [ ] 查 `releases.json` 取最新 fleenup → 下载 → SHA256 校验 → 安装到 `~/.fleenup/bin/`。
- [ ] 注册 shims 目录到 PATH（写 profile，可跳过）；写前备份 profile。
- [ ] 可选：`FLEENUP_TOOLCHAIN` 指定后顺带 `fleenup install` + `fleenup use`。
- [ ] 脚本支持两步法：下载脚本后用 `.sha256` 校验再执行（同时产出 `.sha256` 文件）。
- [ ] 幂等：已安装时提示改用 `fleenup self update`，除非 `--force`。
- [ ] 验收：各目标平台探测映射正确；校验失败不留半成品；重复运行不重复写 profile。

---

## T10 — `fleenup-init.ps1` (D7)

> Windows bootstrap 脚本。

- [ ] PowerShell 脚本：下载 `.zip`、校验 SHA256、解压安装本体。
- [ ] 设置用户级 PATH（含 shims 与 bin 目录），不依赖改 profile 文件。
- [ ] shim 用 `.exe` + `.cmd` 包装，保证 `argv[0]` 分发在 Windows 可用。
- [ ] 与 T09 对齐的环境变量：`FLEENUP_HOME` / `FLEENUP_VERSION` / `FLEENUP_TOOLCHAIN` /
      `FLEENUP_NO_MODIFY_PATH`。
- [ ] 验收：Windows CI job 跑通 bootstrap → `fleenup --version` → shim 调用。

---

## T11 — PATH 幂等注入与回滚 (D7)

> 让 bootstrap 的 PATH 改动可预测、可重复、可撤销。

- [ ] 锚点格式固定：
      `# >>> fleenup >>>` / `export PATH="$HOME/.fleenup/shims:$HOME/.fleenup/bin:$PATH"` /
      `# <<< fleenup <<<`。
- [ ] 覆盖 `~/.zshrc` / `~/.bashrc` / `~/.profile` 与 fish 的 `conf.d`；重复运行靠锚点去重。
- [ ] 写 profile 前备份到 `~/.fleenup-backup-<timestamp>`。
- [ ] `fleenup self uninstall` 按同一锚点精确移除整块，并删除本体与 shims。
- [ ] 验收：连续运行两次 profile 中只出现一块锚点；`self uninstall` 后锚点块完整消失、
      备份文件存在。

---

## T12 — CI 挂接 + 六目标冒烟 (PLAN §7)

> 把 fleenup 纳入仓库 CI，并在六个发布目标上做端到端冒烟。

- [ ] fleenup 的 `cargo test` / `cargo clippy -- -D warnings` 进入 `.github/workflows/ci.yml`。
- [ ] 六目标冒烟：`fleenup install` → `fleenup use` → 经 shim 调用
      `fleen-vm` / `flint-cli` 各一次（沿用发布流水线已有的目标矩阵）。
- [ ] bootstrap 脚本的静态断言（锚点、环境变量名、URL 构造）进入 CI。
- [ ] 版本解析优先级测试进入 CI（T06 的用例）。
- [ ] 验收：上述 job 全绿；缺任一目标时流水线失败并指出目标名。

---

## T13 — 文档同步 (PLAN §5)

> 让用户能从 README / 官网找到 fleenup，并核对结构文档一致性。

- [ ] `README.md` Quick Start 增加 fleenup 路径（bootstrap → `install` → `use`），
      保留原 `cargo build --release` 路径作为开发者入口。
- [ ] `website/src/components/Download.astro` 的安装说明从"手工 copy 4 二进制 + std"
      改为推荐 `fleenup-init`（`scripts/package-release.sh:53-57` 的旧说明替换）。
- [ ] 核对 `SPEC.md` §1 结构树与职责表已由 T03 同步；核对 `.github/workflows` 与
      `scripts/check-versions.sh` 的版本事实一致性。
- [ ] 验收：网站构建通过且链接检查全绿；版本一致性 CI job 通过。
