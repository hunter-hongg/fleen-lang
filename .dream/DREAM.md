# Dream · 跨任务复盘机制

本目录是跨任务复盘日志与长期记忆的落盘位置：手动触发 `dreaming` skill，对已完成任务做结构化复盘；无验证信号的结论只进 `pending.yaml`，不进 `memory.yaml`。

## 复盘日志索引（append-only）

- 2026-12-01 · WebSite T16 审查/修复/推送 → 写入 2 条到 memory，2 条进 pending，案例见 cases/2026-12-01-website-t16-playground-review.md
- 2026-12-04 · WebSite T19 质量门收尾(a11y/性能/Lighthouse)+ 收尾三项 → 写入 4 条到 memory,2 条进 pending,案例见 cases/2026-12-04-website-t19-quality-gates.md
- 2026-12-04 · fleenup T01 发布侧 SHA256SUMS(可独立部分) → 写入 2 条到 memory、1 条进 pending(已确认),案例见 cases/2026-12-04-fleenup-t01-sha256sums.md
- 2026-12-05 · fleenup T02 releases.json 数据层 → 写入 1 条到 memory (mem-ticket-acceptance-line)、2 条进 pending (generated-file-header-strip / release-sidecar-local-missing),案例见 cases/2026-12-05-fleenup-t02-releases-json.md
- 2026-12-05 · Fleenup T04 install/uninstall → 3 条进 pending，案例见 cases/2026-12-05-fleenup-t04-install-uninstall.md
- 2026-12-05 · Fleenup T04 代码审查修复 + serde_json 替换 + 提交推送 → 写入 2 条到 memory、2 条新增+1 条更新进 pending，案例见 cases/2026-12-05-fleenup-t04-review-fixes.md
- 2026-12-05 · Fleenup T05 版本选择命令面(use/pin/list/current) → 写入 4 条到 memory、3 条进 pending，案例见 cases/2026-12-05-fleenup-t05-version-selection.md
- 2026-12-05 · Fleenup T06 shim 二进制 + 版本解析(实现 + 两轴代码审查修复) → 写入 6 条到 memory、3 条进 pending、5 条既有规则 hit_count +1，案例见 cases/2026-12-05-fleenup-t06-shim.md
