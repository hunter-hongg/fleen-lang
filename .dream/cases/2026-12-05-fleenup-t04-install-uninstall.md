# 复盘 · Fleenup T04 install/uninstall 实现 · 2026-12-05

## 事实摘要
- 任务目标：实现 fleenup 的 install/uninstall 子命令（T04），含 SHA256 校验、解压、std/VERSION 复核、std 兼容链接。
- 执行：新增 fleenup/src/install.rs；在 main.rs 接入 Install/Uninstall 子命令；lib.rs 暴露 install/settings。
- 验证：cargo build -p fleenup、cargo test -p fleenup（23 passed）、cargo clippy -p fleenup -- -D warnings 全绿。

## 关键决策与归因
- 无 HTTP 依赖，下载用 curl 子进程，解压用 tar/unzip，SHA256 用 sha256sum。tag: reusable-pattern（轻量 CLI 工具可外部化网络/归档工具）。
- releases.json 含 JS 注释头，需剥离。tag: env-fact。
- 手写最小 JSON 解析器，避免新增依赖。tag: task-specific（权衡，生产应考虑 serde_json）。

## 候选洞察
1. CLI 工具在无网络 crate 时，外部化下载/校验/解压到系统命令是可行的 pragmatic 方案。置信度 中；证据：build 通过。
2. releases.json 的注释头需要剥离后再 parse。置信度 高；证据：实际文件。
3. bin 与 lib 共享模块时，bin 需重复声明 mod settings 才能编译 install。置信度 高；证据：编译错误 E0432。

## 写入动作
- 案例存档：本文件。
- pending：候选 1/2/3 进 pending（中置信，待更多验证）。
- memory：无高置信+独立验证的条目（除 env-fact 候选 2 可考虑），暂不写 memory。

## 待验证项
- install 端到端真实下载（需网络）未测。
- Windows junction 路径未在本机验证。

## 代码审查后修订（2026-12-05）
- 手写最小 JSON 解析器已被替换：`serde_json` 的 crate 在本地 registry 缓存中，可离线加入。
  审查指出手写解析器对字符串内 `{}`/`[]`、子串 key 匹配、`\u` 转义处理不可靠；不要为了省一个
  依赖而重复实现 JSON 解析。tag: feedback。
- 安装链路改为唯一临时目录 + `toolchains/` 内暂存目录 + 校验通过后同文件系统改名；所有失败
  路径（含兼容链接失败）都清理暂存，不预删除已有安装。
- Windows 侧 SHA256/解压改用 PowerShell `Get-FileHash` / `Expand-Archive`；zip 解压需剥离归档
  顶层目录（tar 侧 `--strip-components=1` 的等价）；`mklink /J` 目标必须绝对化。
- `--no-color` 与 `NO_COLOR` 经纯函数 `color_enabled_with` 接入；bin 通过 lib crate 复用模块，
  不再与 lib 重复 `mod` 声明。
- 本地模拟归档（file://）端到端 15 项检查全过；Windows 路径仍未在本机验证。
