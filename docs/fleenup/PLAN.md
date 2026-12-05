# fleenup — Fleen 工具链管理器（设计）

> **Goal**：一个独立的工具链管理器，负责 Fleen 工具链（`fleen-vm` / `fleen-compiler` /
> `fleen-verify` / `flint-cli` + 版本匹配的 `std`）的安装、卸载、多版本切换、项目级版本
> 锁定、工具链更新与自身更新。名字与 `rustup` 同构：`fleen` + `up`，零学习成本。
>
> **Theme**：项目已具备 rustup 要解决的那些前提——六目标发布流水线、版本化 `std`
> 目录、严格的版本匹配（不匹配是硬错误）、每个 0.0.x 都有 breaking 变更——缺的只是
> 一条把现有碎片串起来的薄层。本设计只补这条薄层，不引入 channel、组件模型或一整套
> 代理二进制体系。
>
> **Status**：planning。决策 D1–D9 已在规划层面确定；每条写明它否决了什么、锁定了
> 什么。决策只能由新增条目修改，不得在工单卡片里静默改写。
>
> **What this is not**：不是包管理器（`flint` 继续管 `flint.toml` / `Flint.lock` /
> git 依赖）；没有 channel（stable / beta / nightly）；没有组件模型（4 个二进制 + `std`
> 是固定 bundle）；不改语言、不改字节码、不改 `std/` 内容；MVP 不做镜像源、LSP 集成、
> `doctor` 和 shell completions。

---

## 0. 与相邻工作的关系

| 对象 | 现状 | 与 fleenup 的关系 |
|------|------|------------------|
| `fleen-vm` / `fleen-compiler` / `fleen-verify` / `flint-cli` | 四个工具链二进制，六目标发布 | fleenup 管理它们的安装与选中，不修改它们的行为 |
| `flint` | 项目/依赖管理器：`new` / `build` / `run` / `test` / `check`，git 依赖 + `Flint.lock`（`flint-cli/src/main.rs:1`） | 职责分离：flint 管项目依赖，fleenup 管工具链；二者共享 `$FLINT_HOME` 但用不同子目录 |
| `scripts/package-release.sh` | 归档含 4 个二进制 + `std/` + README（`scripts/package-release.sh:27,53`）；安装全靠手工 copy | 需新增 fleenup 自身产物与 `SHA256SUMS`；安装说明改为指向 fleenup |
| `fleen-compiler/src/std_resolver.rs` | `FLINT_STD_PATH` → `$FLINT_HOME/std/<version>/` → 内嵌；不匹配硬错误（`std_resolver.rs:5,93,182`） | fleenup 在 `$FLINT_HOME/std/<v>/` 建兼容链接，复用第二层解析，零侵入 |
| `website/scripts/releases.js` | 构建期从 `release/<v>/meta.json` 生成 `src/config/releases.js`（`website/scripts/releases.js:9,152`） | 同源生成一个 `public/releases.json` 供 fleenup 查询可用版本与下载 URL |

---

## 1. 已定决策（D1–D9）

### D1 — 名字定为 `fleenup`

`fleenup` 与 `rustup` 同构，读名即知用途；与包管理器 `flint` 不混淆。

- **否决 `flintup`**：`flintup update` 与 `flint update` 并列会让用户分不清是更新依赖还是更新工具链。
- **否决 `flip` / `flit` / `atlas` / `quarry` / `strata`**：个性更强，但直白性弱；在 0.0.x 阶段降低新用户认知负担比独特性更重要。
- **锁定**：二进制名、CLI 名、shim 名、配置目录名全部用 `fleenup`；不再引入第二个称呼。

### D2 — 职责边界：fleenup 管工具链，flint 管项目依赖

- fleenup 只做：安装/卸载工具链、切换默认版本、项目级锁定、更新工具链与自身。
- flint 保留：`flint.toml`、`Flint.lock`、git 依赖解析及其缓存 `$FLINT_HOME/<name>-<commit>/`（`flint-cli/src/resolve.rs:7`）。
- 二者共享 `$FLINT_HOME`，但 fleenup 只占用 `toolchains/` 与 `std/` 两个子目录，与 flint 的缓存布局不冲突。
- **否决"把 install/use 塞进 flint"**：职责混淆，且 `flint` 已有的 `--quiet` / `--no-color` 约定不应被工具链语义污染。
- **锁定**：flint 不获得工具链子命令；fleenup 不读/写 `flint.toml` 或 `Flint.lock`。

### D3 — 用 shim 分发，不用纯 symlink 切换

`~/.fleenup/shims/` 下放 4 个 shim（`fleen-vm` / `fleen-compiler` / `fleen-verify` /
`flint-cli`）并加入 PATH。每次调用时 shim 解析出应生效的版本，再 exec
`$FLINT_HOME/toolchains/<v>/bin/<原名>`。

- **否决"PATH 里放 `current -> toolchains/<v>/` symlink，切换即换目标"**：无法支持项目级锁定——
  `cd` 到另一个项目时 symlink 不会自动变化。
- **否决 shell hook（cd 时改 PATH/环境）**：侵入性大，zsh / bash / fish / PowerShell 行为不一致。
- **锁定**：shims 目录必须在 PATH 中；shim 用单个 Rust 二进制按 `argv[0]` 分发，通过硬链接/
  符号链接生成 4 个入口，保证跨平台一致。

### D4 — 版本解析优先级：`fleen-toolchain` → 全局默认 → 报错

shim 每次调用时按以下顺序解析：

```text
1. 从 cwd 向上逐级查找 fleen-toolchain   → pinned 版本（项目级锁定）
2. ~/.fleenup/settings.toml 的 default    → 全局默认版本
3. 都没有                                 → 报错，提示 fleenup install / fleenup use
```

命中后 exec 对应版本的真实二进制，并注入 `FLINT_STD_PATH` 指向该版本 `std/`（双保险；
即使兼容链接被改动也能工作）。

- **否决 TOML 格式的 `fleen-toolchain.toml`**：一期只需一个版本号，纯文本更省事；"纯文本
  或 TOML 双格式兼容"留到后续。
- **否决"环境变量覆盖优先级"**：增加心智负担，且 `FLINT_STD_PATH` / `FLINT_HOME` 已有语义，
  不再叠加第三种覆盖。
- **锁定**：项目锁定文件名固定为 `fleen-toolchain`，内容为一行的纯文本版本号（如 `0.0.11`）。

### D5 — 目录布局与 `std` 兼容链接

```text
$FLINT_HOME/                          # 默认 ~/.flint，与 flint 共用
├── toolchains/
│   ├── 0.0.10/
│   │   ├── bin/    # fleen-vm, fleen-compiler, fleen-verify, flint-cli
│   │   └── std/    # 与 0.0.10 匹配的 std
│   └── 0.0.11/
│       ├── bin/
│       └── std/
└── std/
    ├── 0.0.10 -> ../toolchains/0.0.10/std    # 兼容链接
    └── 0.0.11 -> ../toolchains/0.0.11/std
~/.fleenup/
├── bin/fleenup                       # 管理器自身
├── shims/                            # 加入 PATH 的 4 个代理
│   ├── fleen-vm
│   ├── fleen-compiler
│   ├── fleen-verify
│   └── flint-cli
└── settings.toml                     # 默认版本等
<project>/fleen-toolchain             # 项目级锁定（纯文本版本号）
```

安装时除了 `toolchains/<v>/std/`，必须在 `$FLINT_HOME/std/<v>/` 建兼容链接，让
`std_resolver.rs:182` 的第二层解析直接命中，不必改 `fleen-compiler`。Windows 用 junction
或复制代替符号链接，规避权限问题。

- **否决"只放 `toolchains/<v>/std/` 并修改 `std_resolver`"**：跨 crate 改动大，且 flint 直接
  调用编译器时同样需要解析到 std。
- **否决"只靠 shim 注入 `FLINT_STD_PATH`"**：用户直接调 `~/.flint/toolchains/<v>/bin/fleen-vm`
  时拿不到注入。
- **锁定**：兼容链接是安装契约的一部分，`uninstall` 必须清理对应链接。

### D6 — 独立发布产物 + SHA256 校验 + 版本索引

- fleenup 自身单独发布为 `fleenup-<v>-<target>.tar.gz`（`.zip` for Windows），不塞进工具链归档。
- `scripts/package-release.sh` 额外产出 `SHA256SUMS`；fleenup 下载后先校验再解压；解压后复核
  `std/VERSION` 与目标版本一致（沿用现有的硬错误策略，`scripts/package-release.sh:17`）。
- 可用版本查询复用网站数据层：`website/scripts/releases.js` 同源生成 `public/releases.json`，
  供 fleenup 列出版本和拼接下载 URL；归档命名沿用 `website/scripts/download.js:30` 的
  `fleen-<v>-<target>` 规则。
- **否决"把 fleenup 加进 `BINARIES`（`scripts/package-release.sh:27`）"**：工具链归档塞进管理器
  自己，导致每次装工具链都重复下载管理器。
- **锁定**：校验失败立即中止安装、不解压；发布流水线必须同时产出 fleenup 产物与 `SHA256SUMS`。

### D7 — Bootstrap：`fleenup-init.sh` / `fleenup-init.ps1`

两个脚本托管在 `website/public/`，URL 为 `https://fleen-lang.github.io/fleenup-init.sh`
（Windows 为 `.ps1`）。流程：

1. 探测 OS / 架构 → 映射到六个发布 shortname 之一。
2. 查最新 fleenup 版本（读 `releases.json`）。
3. 下载对应产物 + SHA256 校验。
4. 安装本体到 `~/.fleenup/bin/fleenup`。
5. 注册 shims 目录到 PATH（写 shell profile，可跳过）。
6. 可选：立即 `fleenup install` + `fleenup use`，装好默认工具链。

平台映射：

| 探测结果 | 归档 shortname |
|---------|---------------|
| Linux x86_64（glibc） | `x86_64-linux-gnu` |
| Linux x86_64（`ldd` 显示 musl） | `x86_64-linux-musl` |
| Linux aarch64 | `aarch64-linux` |
| macOS arm64 / x86_64 | `aarch64-macos` / `x86_64-macos` |
| Windows x86_64 | `x86_64-windows` |

PATH 注入用带锚点的注释行，重复运行靠锚点去重：

```bash
# >>> fleenup >>>
export PATH="$HOME/.fleenup/shims:$HOME/.fleenup/bin:$PATH"
# <<< fleenup <<<
```

覆盖 `~/.zshrc` / `~/.bashrc` / `~/.profile` 与 fish 的 `conf.d`；Windows 改用户级 PATH
环境变量。写 profile 前先备份到 `~/.fleenup-backup-<timestamp>`。

- **否决"只打印手动指令让用户自己配"**：新用户门槛过高。
- **否决"强制改 PATH 且不可关闭"**：提供 `FLEENUP_NO_MODIFY_PATH=1` 逃生舱。
- **锁定**：锚点注释格式固定；`fleenup self uninstall` 靠同一锚点精确移除，可干净回退。
- **可复现用法**：支持先下载脚本、校验其 `.sha256`、再执行的两步法。

### D8 — 更新语义：工具链更新与自身更新分离

- `fleenup update [version]`：不带参数升级到最新发布版；带参数重装修复指定版本。
- `fleenup self update`：只更新 `~/.fleenup/bin/fleenup` 自身，不改动已安装工具链、不切换
  默认版本、不触碰项目锁定。
- Windows 上运行中的 exe 不可直接覆盖：采用 rename 后下次启动清理旧文件的策略。
- **否决"后台自动更新"**：不可控，且会与项目级版本锁定冲突。
- **锁定**：两类更新互不隐式触发；更新不持有 `flint` 的依赖状态。

### D9 — MVP 边界

MVP 命令：`install` / `uninstall` / `use` / `pin` / `update` / `self update` / `list` / `current`。

后续再议：`run <v> -- <cmd...>`（临时执行，CI 友好）、`doctor`、`completions <shell>`、镜像源、
自动更新。

- **否决"一期全做"**：范围膨胀会拖慢首个可用版本。
- **锁定**：后续命令不进入 MVP 验收；新增命令不得绕过 D1–D8。

---

## 2. 命令与用法

```bash
# Bootstrap（新用户）
curl -fsSL https://fleen-lang.github.io/fleenup-init.sh | sh
# 两步法：先下载脚本、校验、再执行
curl -fsSL -o fleenup-init.sh https://fleen-lang.github.io/fleenup-init.sh
sha256sum -c fleenup-init.sh.sha256
sh fleenup-init.sh

# 带参 bootstrap
FLEENUP_VERSION=0.0.11 FLEENUP_TOOLCHAIN=0.0.11 sh fleenup-init.sh
FLEENUP_NO_MODIFY_PATH=1 sh fleenup-init.sh
FLEENUP_HOME=/opt/fleenup sh fleenup-init.sh
```

| 命令 | 作用 |
|------|------|
| `fleenup install [version]` | 下载 + 校验 + 解压安装指定版本（默认最新）；建立 `std` 兼容链接 |
| `fleenup uninstall <version>` | 卸载；默认拒绝卸载当前生效版本，需 `--force` 才强制 |
| `fleenup use <version>` | 设置全局默认版本（`settings.toml` 的 `default`） |
| `fleenup pin <version>` | 在当前目录写 `fleen-toolchain` |
| `fleenup update [version]` | 升级到最新版；带版本则重装修复该版本 |
| `fleenup self update` | 更新 fleenup 自身 |
| `fleenup self uninstall` | 移除 fleenup 本体与 shims，并按锚点清理 PATH 注入 |
| `fleenup list` | 已安装版本 + 来源标记（`default` / `pinned`） |
| `fleenup current` | 当前生效版本及来源 |
| `fleenup run <version> -- <cmd...>` | *后续*：临时用某版本执行，不切换 |

典型工作流：

```bash
fleenup install            # 装最新 0.0.11
fleenup use 0.0.11
fleen-vm ...               # 已走 shim，自动用 0.0.11

cd proj-a && fleenup pin 0.0.10   # proj-a 永远用 0.0.10
cd proj-b && fleenup pin 0.0.11   # proj-b 用 0.0.11

fleenup update             # 升到最新，旧版保留
fleenup use 0.0.10         # 随时回退

# CI：锁定版本后直接跑
fleenup install 0.0.11 && fleenup pin 0.0.11 && flint test
```

---

## 3. Shim 分发与版本解析

shim 的判定逻辑（每次调用都执行，开销可忽略）：

```text
argv[0] 决定要调用哪个工具（fleen-vm / fleen-compiler / fleen-verify / flint-cli）
   ↓
从 cwd 向上查找 fleen-toolchain → 找到则取 pinned 版本
   ↓ 未找到
读 settings.toml 的 default
   ↓ 未找到
报错并提示 fleenup install / fleenup use（退出码沿用 2 = usage/IO 错误）
   ↓ 命中版本 V
exec $FLINT_HOME/toolchains/V/bin/<argv[0]>，注入 FLINT_STD_PATH=.../toolchains/V/std
```

- shim 是单二进制按 `argv[0]` 分发，4 个入口用硬链接/符号链接生成。
- 退出码沿用工具链契约：`0` 成功 / `1` 编译·验证·运行时错误 / `2` 用法·IO 错误。
- 版本不存在（被卸载）时，shim 报明确错误并提示 `fleenup install <v>`，不静默回退到别的版本。

---

## 4. Bootstrap 细节

- **幂等**：已安装 fleenup 时提示改用 `fleenup self update`，除非显式 `--force`。
- **校验**：脚本自身支持 `.sha256` 两步校验；下载的二进制必须先校验 SHA256 再解压。
- **失败可回滚**：写 profile 前备份；校验/解压失败时不留半成品目录。
- **环境变量**：`FLEENUP_HOME`（管理器自身目录）、`FLEENUP_VERSION`（管理器版本）、
  `FLEENUP_TOOLCHAIN`（bootstrap 后顺带安装的工具链版本）、`FLEENUP_NO_MODIFY_PATH`。
- **Windows**：`fleenup-init.ps1` 下载 `.zip`、设置用户级 PATH、shim 用 `.exe` + `.cmd`
  包装；self-update 处理文件占用（rename + 下次启动清理）。

---

## 5. 发布流水线与网站改动清单

| 文件 | 改动 |
|------|------|
| `scripts/package-release.sh` | 新增 `SHA256SUMS` 产物；新增 fleenup 自身的六目标归档打包（或独立打包脚本） |
| `.github/workflows/release.yml` | 六个 build job 各产出 fleenup 产物；`publish` job 一并上传；Windows smoke test 之外可加 fleenup 自检 |
| `website/public/fleenup-init.sh` / `fleenup-init.ps1` | 新增 bootstrap 脚本及其 `.sha256` |
| `website/scripts/releases.js` | 同源生成 `public/releases.json`（版本、下载 URL、SHA256） |
| `website/src/components/Download.astro` | 安装说明从"手工 copy 4 二进制 + std"改为推荐 `fleenup-init` |
| `README.md` / `SPEC.md` | Quick Start 增加 fleenup 路径；fleenup crate 落地时同步 §1 结构树与职责表 |
| `scripts/check-versions.sh` | 若 fleenup 作为独立 crate 引入版本，纳入五处版本一致性检查 |

> **纪律**：依据 `.dream/memory.yaml` 的 `mem-spec-crate-structure`，新增 workspace crate 时
> 必须在同一次改动里更新 `SPEC.md` §1 的结构树与 Crate Responsibilities 表，并对照
> `Cargo.toml` members 核对。本 PLAN 只规划结构，不提前改动 `SPEC.md`（crate 尚未创建）。

---

## 6. 兼容性与风险

| 风险 | 缓解 |
|------|------|
| shims 目录与已有工具同名冲突 | bootstrap 检查 PATH 中是否存在同名可执行文件并警告；`FLEENUP_NO_MODIFY_PATH=1` 可完全手动 |
| `$FLINT_HOME/std/<v>/` 兼容链接失效 | shim 注入 `FLINT_STD_PATH` 作为第二保险；`uninstall` 同步清理链接 |
| Windows 符号链接权限 | 用 junction 或复制代替；self-update 用 rename 规避文件占用 |
| 版本不匹配 | 沿用现有硬错误策略，不静默回退（`fleen-compiler/src/std_resolver.rs:93`） |
| 项目锁定版本被卸载 | `uninstall` 默认拒绝卸载被 `fleen-toolchain` 引用的版本 |
| `curl | sh` 的供应链风险 | 提供两步法校验脚本本身；二进制强制 SHA256 校验后才解压 |

---

## 7. 测试与验收

沿用仓库纪律："the build is the check"——卡片未完成的标准不是"能跑"，而是对应的
CI 断言通过。

- **回归优先**：涉及"版本解析优先级"的改动，先在 merge-base 固定当前行为（无
  `fleen-toolchain` 时用全局默认、无默认时报错），再改 shim。
- **平台矩阵**：六个目标的归档都能被对应平台 bootstrap 解压并跑通 `fleenup install` →
  `fleenup use` → `flint-cli` shim 调用。
- **解析优先级**：构造 `fleen-toolchain` + `settings.toml default` 同时存在的项目，断言
  pinned 胜出；删除 `fleen-toolchain` 后断言回落到 default。
- **std 版本匹配**：安装后 `$FLINT_HOME/std/<v>/` 链接存在且 `std/VERSION` 匹配；故意放入
  不匹配版本时断言硬错误。
- **幂等与回退**：bootstrap 连续运行两次不重复写 PATH；`self uninstall` 后 profile 中锚点
  块被完整移除。
- **校验失败**：损坏的归档必须中止安装且不留下半成品目录。
- **CI 挂接**：fleenup 自身的 `cargo test` / `clippy` 进入 `ci.yml`；bootstrap 脚本的静态
  断言进入网站或独立 job。

---

## 8. 里程碑与工单建议

| 里程碑 | 建议工单 |
|--------|---------|
| M0 发布侧准备 | T01 `SHA256SUMS` + fleenup 六目标产物；T02 `releases.json` 数据层 |
| M1 管理器核心 | T03 CLI 骨架 + `settings.toml`；T04 `install` / `uninstall`；T05 `use` / `pin` / `list` / `current` |
| M2 分发机制 | T06 shim 二进制 + 版本解析；T07 std 兼容链接；T08 `update` / `self update` |
| M3 Bootstrap | T09 `fleenup-init.sh`；T10 `fleenup-init.ps1`；T11 PATH 幂等注入与回滚 |
| M4 集成 | T12 CI 挂接 + 六目标冒烟；T13 README/SPEC 文档同步 |

> 配套工单卡片建议另写 `docs/fleenup/TICKETS.md`（本 PLAN 只做设计定调，不提前展开卡片）。
