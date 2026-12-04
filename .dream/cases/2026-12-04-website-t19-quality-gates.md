# 复盘 · WebSite T19 质量门收尾(a11y/性能/Lighthouse)+ 收尾三项 · 2026-12-04

## 事实摘要

- **任务目标**:完成 `docs/website/TICKETS.md` T19 的五个子项(决策交叉链接、锚点检查进 CI、a11y、性能实测、Lighthouse ≥95)与"完成后"三项(README 官网链接、SPEC §1 登记 website/、PLAN/TICKETS 状态同步)。
- **范围**:决策链接/锚点检查器在前一轮已完成;本轮聚焦 a11y + 性能 + Lighthouse + 状态同步,以及复盘时的 chrome 路径修复。
- **执行轨迹**:
  1. 尝试为 Expressive Code 显式配置复制按钮(`themes` + `frames.showCopyToClipboardButton`)→ 构建后发现 docs 页 HTML 引用 `ec.w36nc.css` 而磁盘上是 `ec.xo8es.css`(ref/disk 哈希错位)。
  2. 诊断中先踩到 `file://` 陷阱:用 `file://` 加载 dist 页面时站点根绝对路径 `/_astro/*.css` 全部 404 → 页面无样式 → 375px 滚动宽度 781–919px、对比度 0 组可测,**全部失真**。
  3. 重写 `website/tests/a11y-budget.mjs`:本地 HTTP 服务 `dist/` + playwright-core 驱动 chromium;对比度在页面内用 canvas `fillStyle` 换算(兼容 Starlight 0.43 的 `oklch()` 输出)。
  4. 二分定位哈希错位:完整脚本链 build + 修改后的 EC 配置 → 确定性复现(多次);HEAD 配置 + 完整链 → 从不复现;裸 `astro build`(不跑链上脚本)+ 修改配置 → 从不复现。HEAD 配置下复制按钮本来就存在(EC 默认开启)→ 回滚配置,错位消失。
  5. 写 `tests/lighthouse.mjs`(Lighthouse 13.7 需要 CDP port:自spawn chromium 解析 `DevTools listening on ws://127.0.0.1:PORT`)→ 两页 × 四类全部 ≥95。
  6. 工单/文档同步:T19 卡片勾选 + 实测 note(JS gzip 4390B、Lighthouse 分数、剩余扣分项取舍)、状态行 T01–T19 done、M4 表 T19 ✅、PLAN 状态行 implemented、SPEC §1 树 + 职责表登记 `website/`、README Documentation 区加官网链接。
  7. CI(`site.yml`)静态断言步追加 `node --test tests/a11y-budget.mjs`;`package.json` 的 `test-static` 同步追加。
  8. **复盘阶段自查**:两个新测试脚本硬编码 `/usr/bin/chromium`,GitHub ubuntu runner 保证的是 `google-chrome-stable` → 为两个脚本补 `findChrome()`(CHROME_BIN + which 候选,与 `static-output.mjs` 同模式),复验 a11y 8/8、Lighthouse OK、npm test 64/64 全绿。

- **结果与验证信号**:
  - `npm test`:64 passed, 0 failed。
  - 全新 `npm run build`:421 页;docs 页 EC css ref/disk 一致。
  - `npm run test-static`(static-output + t15 + link-anchors + a11y-budget):全绿。
  - `node --test tests/a11y-budget.mjs`:8 passed(skip link、copy button、双主题对比度、双页 375px、JS 预算、演练场隔离)。
  - `node tests/lighthouse.mjs`:docs/04-types 98/100/100/100;home 99/100/100/100。
  - findChrome 修复后:三套件复验全绿。
  - 未验证/未定论:EC 哈希错位的**确切机制**(见待验证项)。

## 关键决策与归因

| 发现/决策 | 归因 | 标签 |
|---|---|---|
| `file://` 下 `/​_astro/*.css` 404,页面半裸奔,测量失真 | 站点根绝对路径资源在 file 协议下无法解析;必须 HTTP 服务 dist | reusable-pattern, env-fact |
| EC `themes` 配置变更 → 页面 HTML 引用的 EC CSS 哈希与磁盘产物错位 | 完整链 build 确定性复现、HEAD 配置不复现;机制未完全钉死 | reusable-pattern(现象), uncertain(机制) |
| EC 复制按钮默认开启,无需任何配置 | HEAD 配置下 `<button title="Copy to clipboard">` 已在产物中 | env-fact |
| Starlight 0.43 颜色是 `oklch()`,rgb 正则解析得 0 组 | 页面内 canvas fillStyle 换算后 100+ 组可测 | reusable-pattern, env-fact |
| 测试脚本硬编码 chrome 路径 | CI runner 只保证 `google-chrome-stable`;static-output.mjs 已有 findChrome 先例,新脚本没复用 | reusable-pattern(T15 教训的变体:检查必须真的能在 CI 跑) |
| Lighthouse 不进 CI 门禁 | 卡片口径"结果记入本票据 note";LH 依赖重、分数受负载抖动 | task-specific |

## 候选洞察(标签 / 置信度 / 证据)

1. **规则**:对 Astro/Starlight 站点做浏览器级检查(a11y、对比度、滚动)必须经本地 HTTP 服务 `dist/`,不得用 `file://` —— 站点根绝对路径 `/_astro/*.css` 在 file 协议下 404,页面无样式,一切测量失真。
   - 标签:`reusable-pattern, env-fact, website, testing` · 置信度:高
   - 证据:file:// 下 0 组对比度、scrollWidth 781–919px;HTTP 服务下 8/8 通过、375px 双页达标。
   - 已独立验证:是。

2. **规则**:测 Starlight 主题对比度时,`getComputedStyle` 返回 `oklch()`,rgb 正则会解析出 0 组;在页面上下文里用 canvas `fillStyle` 渲染后读 `getImageData` 换算,再算 WCAG 对比度。
   - 标签:`reusable-pattern, env-fact, website, css` · 置信度:高
   - 证据:正则路径 0 pairs 断言失败;canvas 路径 100+ pairs 双主题全过。
   - 已独立验证:是。

3. **规则**:测试脚本中的 chrome 路径不得硬编码;用 `CHROME_BIN` 环境变量 + PATH 候选发现(GitHub ubuntu runner 保证 `google-chrome-stable`,本机各异);模式见 `static-output.mjs` / `a11y-budget.mjs` 的 `findChrome()`。
   - 标签:`reusable-pattern, env-fact, testing, ci` · 置信度:高
   - 证据:硬编码在本机绿、在 runner 上不可靠( runner 镜像无 `/usr/bin/chromium` 保证);修复后复验全绿。
   - 已独立验证:部分(逻辑与 static-output 先例一致;真实 runner 运行待下一次 CI)。

4. **规则**:Starlight 的 EC 复制按钮默认开启,不要为它添加 `expressiveCode.themes` 等配置;改动 EC 主题相关配置会触发页面 HTML 引用的 EC 产物哈希与 `dist/_astro` 实际文件错位(本仓库确定性复现),遇到"HTML 引用与磁盘产物不一致"先查近期 EC/主题配置变更并 `rm -rf dist` 重建。
   - 标签:`reusable-pattern, env-fact, website, astro` · 置信度:高(现象)/ 机制未钉死
   - 证据:配置回滚后 ref/disk 一致,多次复验;完整链 + 新配置 100% 复现错位。
   - 已独立验证:现象是;机制进 pending。

## 写入动作

- 案例存档:本文件(总是写)。
- `memory.yaml`:候选 1–4 待用户确认后写入(高置信 + 有验证信号)。
- `pending.yaml`:EC 哈希错位机制 + CI runner 实跑确认,待确认后写入。

## 待验证项

1. **EC 哈希错位的确切机制**:Astro 7.4.13 / Starlight 0.43.2 / EC 0.44.4 组合下,为何改 `themes` 配置会让链式 build 的 HTML 引用与产物文件错位(且裸 `astro build` 不触发)。怀疑方向:链上某脚本触发的 content-layer/增量缓存交互。下次若有人动 EC 配置,先 `rm -rf dist` 并观察是否仍错位,以钉死机制。
2. **CI runner 实跑**:a11y 套件在 GitHub ubuntu runner 上用 `google-chrome-stable` 首次跑通,才算 chrome 发现规则完全验证(T15 教训:挂上 CI ≠ 在 CI 跑过)。
