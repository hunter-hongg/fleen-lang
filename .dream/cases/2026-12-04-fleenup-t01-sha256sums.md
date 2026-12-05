# 复盘 · fleenup T01 发布侧 SHA256SUMS（可独立部分） · 2026-12-04

## 事实摘要

- **任务目标**:落地 `docs/fleenup/TICKETS.md` T01 中可独立先行的部分——让发布流水线为每份工具链归档产出 `sha256sum` 可校验的 `.sha256` 文件（D6），并把侧车文件带进 GitHub release。
- **范围**:T01 是"半张卡"。TICKETS 顶部依赖提示明写"`SHA256SUMS` 部分可独立先落地，但 fleenup 自身六目标产物依赖 T03 提供的 fleenup 二进制"。本轮只做前半：侧车文件 + workflow 上传/校验。
- **执行轨迹**:
  1. 读 `docs/fleenup/PLAN.md`(D6)与 `TICKETS.md`(T01 卡片 + 依赖提示),确认拆分边界。
  2. 读现有打包脚本 `scripts/package-release.sh`(bash,Linux/macOS 六目标里的五个)与 `scripts/package-release.ps1`(Windows `.zip`),发现两侧独立、产物最终汇到同一 release。
  3. 改 `.sh`:压缩后用 `sha256sum | awk` 取小写哈希,`printf '%s  %s\n'` 写 `<archive>.tar.gz.sha256`,`echo` 两个路径。
  4. 改 `.ps1`:用 `Get-FileHash -Algorithm SHA256` + `ToLowerInvariant()` 复现小写哈希(PS 5.1 无 `sha256sum`),`Set-Content -Encoding ASCII -NoNewline` 写 `.zip.sha256`,对齐 bash 侧格式。
  5. 改 `release.yml`:三个 *nix build job 的 upload 从单行 `*.tar.gz` 改为多行 `path:` 块(带上 `.tar.gz.sha256`);Windows job 上传 `.zip` + `.zip.sha256`,并新增"校验 sidecar round-trip"一步(用 `Get-FileHash` 复核,非 `sha256sum`)。
  6. 同步 TICKETS:T01 勾选已落地子项 + append-only Note(记明两侧格式约定、`.ps1` 复现方式、未落地项待 T03);顶部状态行 "none started" → "T01 SHA256SUMS portion landed"。

- **结果与验证信号**:
  - 在 `release/0.0.11/` **真实六份归档**上生成 `SHA256SUMS` → `sha256sum -c` **六份全 OK**(含 Windows `.zip`)。
  - 端到端跑改后的 `package-release.sh` → 正确产出 sidecar、内容格式 `<hash>␠␠<bare>`、同目录 `-c` 校验 OK;测试产物已清理。
  - `bash -n scripts/package-release.sh` 通过;`release.yml` YAML 解析通过。
  - `std/VERSION` 与目标版本不符的硬错误检查未改动(卡片要求"保留不动")。
  - 本机无 `pwsh`/`shellcheck`,`.ps1` 未做解析器校验,但已对照现有 `-Encoding`/`Write-Error` 用法对齐。

## 关键决策与归因

| 发现/决策 | 归因 | 标签 |
|---|---|---|
| bash 与 PowerShell 必须产出同一种 `.sha256`,否则 GitHub release 上六份产物校验口径不一致 | 两侧打包脚本分立(`.sh`/`.ps1`),产物最终汇到同一 release | reusable-pattern |
| Windows 无 `sha256sum`,用 `Get-FileHash`+`ToLowerInvariant()` 复现小写哈希,`-NoNewline`+ASCII 对齐 bash | PS 5.1 缺 coreutils;大小写不统一会让 `sha256sum -c` 失配 | reusable-pattern, env-fact |
| sidecar 写**裸文件名**(不带 `target/release-artifacts/` 前缀) | `sha256sum -c` 在下载目录跑时才对得上 | reusable-pattern |
| publish job 沿用既有 `artifacts/*` 无需改 | `download-artifact` 的 `merge-multiple: true` 已把六份打平 | env-fact |
| T01 拆两半,fleenup 产物部分不硬造 | 依赖提示明写依赖 T03;硬造违反 LESSON(不写不存在的 crate) | task-specific |

## 候选洞察(标签 / 置信度 / 证据)

1. **规则**:跨平台发布归档时同步产出 `<hash>␠␠<bare-filename>` 格式的 `.sha256` 侧车(小写十六进制、两个空格、裸文件名),并在 CI 里为每个产物上传侧车并 round-trip 校验一次。Windows 侧用 `Get-FileHash` + `ToLowerInvariant()` 复现,勿假设有 `sha256sum`。
   - 标签:`reusable-pattern, env-fact, release, ci` · 置信度:高
   - 证据:六份真实归档 `sha256sum -c` 全 OK;改后脚本实测产出并同目录校验 OK。
   - 已独立验证:是。

2. **规则**:发布侧工单若某子项依赖一个尚未创建的 crate 二进制,把可独立落地的部分先实现,并在卡片 note 里 append-only 记明"未落地项 + 依赖哪张卡";不要为了让卡片看起来完整而硬造二进制。
   - 标签:`reusable-pattern, process, release, tickets` · 置信度:高
   - 证据:T01 顶部依赖提示明写拆分;本轮未硬造 fleenup crate。
   - 已独立验证:是(本卡即实例)。

3. **规则**:CI 里 `sha256sum -c` 校验发布产物时,校验必须在"产物所在目录"或用裸文件名;带目录前缀的侧车在下载目录会失配。
   - 标签:`reusable-pattern, env-fact, release` · 置信度:中
   - 证据:同目录实测 OK;但"带前缀必失配"未反向实测。
   - 已独立验证:否。

## 写入动作

- 案例存档:本文件(总是写)。
- `memory.yaml`:候选 1、2 待用户确认后写入(高置信 + 有验证信号)。
- `pending.yaml`:候选 3 待用户确认后写入(中置信)。
- `DREAM.md`:追加一行索引。

## 待验证项

1. **带目录前缀的侧车是否必失配**:候选 3 的反向未实测。下次若有人在 CI 用带路径前缀的 `.sha256` 做 `-c`,观察是否报 "No such file or directory",以把置信度提到高。
2. **`.ps1` 在真实 Windows runner 上**:本机无 pwsh,`Get-FileHash`+`Set-Content -NoNewline -Encoding ASCII` 产出的侧车与 bash 侧字节级一致,需等下一次 release 的 Windows job 跑通"Verify sha256 sidecar"一步才算完全验证。
3. **T01 后半(fleenup 六目标产物 + `fleenup.exe --version` 自检)**:待 T03 提供 fleenup crate 后在本卡补完。
