# Website — The Fleen Official Site (Tickets)

> Companion to `docs/website/PLAN.md`. One card = one unit of work, closed with
> its own build/link check. Decisions D1–D10 referenced here are **settled at
> planning level** (see PLAN §1); a card may reopen one only by adding a new
> decision entry, not by editing it silently.
>
> **Status: T01–T19 done.** T04–T08 deliver a static
> Astro + Starlight site under `website/`: `lang_docs`-generated versioned
> docs (en `/docs/...`, zh `/zh/docs/...`), hreflang + canonical, and
> Pagefind search partitioned by version with latest as default. Nothing
> here changes the language: no syntax, no opcode, no `std` module, no
> version number. The site is a presentation layer over the repository (PLAN D2).
>
> **Standing constraints on every card**
> - **Static only.** No SSR adapter, no server process, no database, no
>   account system (PLAN D1, D10).
> - **No second content base.** A page renders repository Markdown or
>   repository-derived data; the only hand-written data permitted is
>   `release/<version>/meta.json` (PLAN D2).
> - **Latest-release truth comes from the repo.** Version strings are injected
>   at build time from `Cargo.toml` + `std/VERSION`; nothing is typed into a
>   template by hand.
> - **The build is the check.** A card is not done when the page renders; it is
>   done when `astro build` plus the assertions added in that card pass on CI
>   (PLAN D9).

**Milestone → ticket map**

| Milestone | Tickets |
|-----------|---------|
| M0 内容盘点 | T01, T02, T03 |
| M1 骨架 | T04, T05, T06, T07, T08, T09 |
| M2 内容页 | T10, T11, T12, T13, T14 ✅, T15 ✅ |
| M3 演练场 | T16 ✅, T17 ✅ |
| M4 打磨 | T18 ✅, T19 ✅ |

---

## T01 — 版本事实的单一来源 + 内容基线检查 (D9) — **done**

> **Note（基线快照，2026-11-28 落地时实测）**
> - 版本号 **0.0.11**，代号 **Cartographer Ant 🗺️**。
> - 发布产物：`release/0.0.11/` 共 6 个压缩包（`x86_64-linux-gnu` / `x86_64-linux-musl` /
>   `aarch64-linux` / `x86_64-macos` / `aarch64-macos` / `x86_64-windows`）+ `RELEASE_NOTES.md`。
> - `lang_docs/` 覆盖 **0.0.4–0.0.11**（8 个版本 × zh/en 各 17 个文件）。
> - `examples/` 覆盖 0.0.1–0.0.11（11 个版本目录）；当前字节码版本 **v9**。
> - **断言落地即绿**：下方“先暴露再由 T02 修平”的剧情未发生——PLAN 2026-11-28 更正后基线
>   已一致（五处均 0.0.11，`README.md` 顶部亦已 0.0.11），T02 无需再修平任何版本号。
> - **note 段格式约定**（本卡建立，供 T07/T18 沿用）：卡片末尾以 `> **Note**` 引用块追加，
>   只记录实测事实与本卡引入的约定，不改写卡片原始条目（append-only）。
>
> **读取层**：`scripts/check-versions.sh`（bash + grep/sort/awk，零依赖；semver 数值比较，
>   非 字典序；跳过 `CHANGELOG` 的 `[Unreleased]`；`std/VERSION` 无尾换行需 trim）。
>   失败时退出码：1 = 版本不一致（指出哪两处）；2 = 某处无法读取。

- [x] 建立“版本事实”读取层：`scripts/check-versions.sh`，从 `Cargo.toml`、`std/VERSION`、
      `CHANGELOG.md` 头部条目读取版本号，作为站点唯一的版本来源（PLAN D2 的最后一行）。
- [x] CI 断言一：五处版本号一致 —— `Cargo.toml`、`std/VERSION`、`CHANGELOG.md` 最新条目、
      `release/` 下最大目录名、`lang_docs/` 下最大目录名。挂为 `ci.yml` 的独立 `versions` job
      （ubuntu-only，不进三 OS 矩阵，带 `timeout-minutes`）。基线已一致，落地即绿。
- [x] `README.md` 顶部已为 0.0.11（PLAN 更正确认，无需修正）；并在 `SPEC.md` §13 版本段补一句
      “版本号五处一致由 CI 保证”，使这条规则可被人读到，而不只活在 CI 里。
- [x] 记录当前基线快照，写入上方 Note。

**Depends on**: nothing.
**Refs**: PLAN §1 D9, §2, §8; PLAN §13.2 风险表首行。

---

## T02 — `lang_docs/0.0.11` 中英双语补齐 (D2, D4) — **done（内容已在仓库，无需新建）**

> **Note（核对结论，2026-11-28）**：T02 是照“`lang_docs` 最新只到 0.0.10”的旧事实写的；
> 实际 `lang_docs/0.0.11/{zh,en}` 已由 commit **`d4afed2`**（早于 website PLAN/TICKETS 撰写）
> 落盘，17 文件 × 2 语言。逐项核对均满足：zh/en 文件名逐一相同（17=17，diff 为空，D9 断言三）;
> map 主题全覆盖（`m[k]`/`Result[V,string]` 7 文件、键白名单 4 文件、std.map 八内建 8 文件、
> `map` 保留字 2 文件）；各章为增量修订（04-types 16 处、05-operators 3 处、13-stdlib 30 处、
> 15-appendix 16 处、README Contents 表逐章标 "(0.0.11)"）；README 有“Breaking set: `map`
> becomes a reserved word”，与 `docs/0.0.11/PLAN.md` §55 一致。**无独立 CI 断言**（其 zh/en
> 一致性并入 T01 落地即绿与后续 T05/T07 的 D9 断言），纯内容前置，内容已在，故整张卡关闭。

- [x] 以 `lang_docs/0.0.10/{zh,en}` 为模板，补齐 `lang_docs/0.0.11/{zh,en}`
      的 16 章 + `README.md`，内容覆盖 0.0.11 的实际变更：`map { k -> v }`
      字面量、`m[k]` 返回 `Result[V, string]`、键白名单 `{int, bool, string}`、
      八个 `std.map` 内建、`insert`/`remove` 的消费语义、插入序保留、`map`
      成为保留字。（已由 `d4afed2` 完成，核对通过）
- [x] 对既有章节做增量修订，而不是整章重写：`04-types` 增 `map[K, V]`，
      `05-operators` 增索引后缀的 map 分支，`13-standard-library` 增
      `std.map`，`15-appendix` 增保留字表一行。（核对通过）
- [x] 双语对齐：`zh` 与 `en` 的章节数量与文件名逐一相同（D9 断言三）。（17=17）
- [x] 更新 `lang_docs/0.0.11/README.md` 的章节索引与“本版破坏性变更”一节。（核对通过）

**Depends on**: T01（基线断言先落地，补齐后断言转绿，才算闭环）。
**Refs**: PLAN §2 结论 3, §8.1; `release/0.0.11/RELEASE_NOTES.md`。

---

## T03 — `release/<版本>/meta.json` 结构化元数据 (D2) — **done（范围 0.0.4–0.0.11）**

> **Note（落地记录，append-only）**
> - 用户裁定范围：0.0.4 以前不做；0.0.1–0.0.3 无 meta.json，校验脚本以
>   `MIN_VERSION = 0.0.4` 豁免（coverage 检查同样跳过）。
> - 8 份文件全部存在：`release/0.0.{4..11}/meta.json`；历史取值逐项核对了
>   各版 `RELEASE_NOTES.md` 的 Breaking 段 + `CHANGELOG.md` + `docs/<版本>/PLAN.md`，
>   非凭记忆。字节码版本以 `docs/BYTECODE.md` §10 版本表为准：0.0.4→v4、0.0.5→v5、
>   0.0.6→v6、0.0.7→v7、0.0.8→v8、0.0.9→v8（D6 不变）、0.0.10→v8（D7 不变）、0.0.11→v9。
> - 代号/emoji 来源：0.0.4/0.0.5 取自 `CHANGELOG.md` 条目；0.0.7–0.0.11 取自
>   RELEASE_NOTES 标题；0.0.6 在 RELEASE_NOTES/CHANGELOG 中无代号（历史缺口，
>   按用户裁定沿用 `docs/0.0.6/PLAN.md` 头部声明的 Busy Beaver 🦫）。
> - `decision_ref` 规则：非空时必须命中 `docs/<版本>/PLAN.md` 的 `### D<n> —` 标题；
>   空串合法（用于无 D 编号体系的条目，如 0.0.4 的保留字破坏项——该条目在
>   RELEASE_NOTES 中不挂 D 号）。
> - 校验：`scripts/validate-meta.sh`（bash + python3 标准库 json，零第三方依赖；
>   ticket 中"JSON schema 校验库以外的依赖不引入"由纯结构检查满足）；
>   已挂 `ci.yml` `versions` job（与 T01 的 `check-versions.sh` 并列，方案 A）。
>   负路径验证过：假 D 号、缺字段均 exit 1。

- [x] 定义并落地 `release/<版本>/meta.json` 的最小字段集：
      `version`、`codename`、`emoji`、`status`（`released` / `implemented` /
      `planned`）、`bytecode_version`、`breaking_changes[]`
      （每条 `{ item, decision_ref }`）。
- [x] 为 `0.0.4`–`0.0.11` 各写一份（用户裁定 0.0.4 以前不做；原条目
      "0.0.1–0.0.11" 按此收窄）。历史取值以各版本 `RELEASE_NOTES.md`
      与 `CHANGELOG.md` 为准，不凭记忆填写；写入前逐条核对原文。（已完成，见上方 Note）
- [x] 校验脚本：字段齐全、枚举值合法、`breaking_changes[].decision_ref`
      指向真实存在的 `docs/<版本>/PLAN.md` 决策编号。（`scripts/validate-meta.sh`）
- [x] 不引入 JSON schema 校验库以外的依赖；脚本与其断言并进 CI（D9）。
      （python3 标准库 json，无第三方依赖；已进 `ci.yml` `versions` job）

**Depends on**: nothing（可与 T01 并行）。
**Refs**: PLAN §1 D2, §7.6, §8。

---

## T04 — `website/` 骨架与 CI 构建 (D1, D9)

- [x] 初始化 `website/`（Astro + Starlight），提交 `package.json`、
      `astro.config.mjs`、最小的 `src/pages/index.astro`。（锁定精确版本：
      astro 7.4.13、@astrojs/starlight 0.43.2、sharp 0.35.5、typescript 5.9.3、
      @astrojs/check 0.9.12；node engines `>=22.23.4`；`package-lock.json` 入库，
      CI 用 `npm ci`）
- [x] 锁定静态输出：不使用任何 SSR adapter；构建产物为纯静态目录。
      （`astro.config.mjs` 无 adapter、默认 `output: "static"`；由
      `website/tests/static-output.mjs` 断言 `dist/` 无 `server/` / `entry.mjs`
      等 SSR 残留，并逐一解析全部 HTML 的本地 `href`/`src`）
- [x] 新增 `.github/workflows/site.yml`：安装依赖 → `astro build` → 断言检查 →
      上传产物。Node 版本与缓存策略与既有 `ci.yml` 保持一致。
      （actions/setup-node node 22 + npm 缓存，路径 `website/package-lock.json`；
      触发 master push / PR，与 ci.yml 一致）
- [x] 记录构建产物体积基线（首次可行构建后写入本票据 note），后续卡对照。

**Depends on**: nothing.
**Refs**: PLAN §1 D1, §10 技术选型表, §11。

> **Note（2026-11-28 首次构建基线，本地实测）**
>
> 产物 `website/dist`：30 个文件，共 860.4 KB（原始）/ 410.8 KB（gzip -9）。
> 分项（原始/gzip KB）：HTML 45.1/12.2（index、404、introduction 三页）、
> JS 554.7/139.1（`_astro/*`，全部懒加载或渐进增强）、CSS 146.9/27.0、
> pagefind 624.9/232.5（搜索索引，按需拉取，不计入首屏）。
> 页面清单：`/`、`/404.html`、`/introduction/`；本地链接全部可解析，无外链。
>
> 实现注意点（0.43.x + Astro 7 实测）：
> - **docs 集合必须由项目自己注册**：Starlight 0.43 不再自动注入 `docs`
>   内容集合，缺 `src/content.config.ts`（`docsLoader` + `docsSchema`）会在
>   构建期报 `Invalid frontmatter props passed to the <StarlightPage/>`
>   与 `The collection "docs" does not exist`。
> - **`<StarlightPage />` 要求必填 `frontmatter.title`**：裸用
>   `<StarlightPage />` 无法通过 schema 校验，最小写法为
>   `<StarlightPage frontmatter={{ title: 'Fleen' }} />`。
> - **`sidebar` 顶层必须是数组**：0.43 拒绝旧文档里的对象/分组键写法
>   （`Expected type "array", received "object"`）；本卡先不配侧栏，T05
>   按 `lang_docs` 生成时再补。
> - **TS 预设路径是 `astro/tsconfigs/strict`**：旧文档的
>   `astro/ts-config/strict` 在当前版本不存在。
> - **favicon 必须真实存在**：Starlight 默认 `<head>` 引用 `/favicon.svg`，
>   没有 `public/favicon.svg` 时链接断（本卡补了占位 favicon，静态断言
>   曾据此抓出缺失，负路径验证过断言会失败）。
> - **构建期既有警告（可接受，后续卡消除）**：`i18n` 集合为空（T07 双语
>   落地后消失）、`sitemap` 缺 `site` 配置跳过（T19 定域名后处理）、
>   `Entry docs → 404 was not found`（404 页非 docs 内容，Starlight 0.43
>   的既有噪音）。

---

## T05 — 文档路由：`/docs` 由 `lang_docs` 生成 (D2) — **done**

- [x] 构建期读取 `lang_docs/<最新版本>/{en,zh}/01..16`，按文件名前缀的序号
      排序生成侧栏；`README.md` 作为 `/docs` 首页。
- [x] 章节标题取自 Markdown 一级标题，不另立一份目录清单（否则即第二份内容源）。
- [x] 页内锚点、上一章/下一章、代码块复制按钮。
- [x] 新增 `/docs/quickstart`：内容取自 `README.md` 的安装与 `flint new`
      段落，不新写一份上手文档。
- [x] 断言：16 章全部可访问；任一章节缺失则构建失败（D9）。

**Depends on**: T02, T04.
**Refs**: PLAN §2, §7.1, §7.2, §8 单一事实来源表。

---

## T06 — 版本选择器、旧版本横幅与 canonical (D3) — **done**

- [x] 版本列表来自 `lang_docs/` 目录扫描，只列出真实存在的版本。
- [x] `/docs/<version>/<章节>` 作为旧版本固定路径；`/docs/<章节>` 指向最新。
- [x] 旧版本页面顶部横幅："你正在看 <旧版本> 的文档，最新为 <当前版本>"，
      链接指向同章节的最新版。
- [x] 旧版本页面的 `canonical` 指向最新版对应页；`/docs/<章节>` 自身
      canonical 指向自己。
- [x] 断言：每个 `/docs/<章节>` 在旧版本路径下都存在同名页，否则构建失败。

**Depends on**: T05.
**Refs**: PLAN §1 D3, §8.1。

---

## T07 — 双语路由与 hreflang (D4) — **done**

- [x] 英文无前缀（`/docs/...`）、中文 `/zh/docs/...`；语言切换保留当前页面
      与当前版本。
- [x] 每页输出 `hreflang="en"` 与 `hreflang="zh-CN"` 双向声明。
- [x] 断言：`zh` 与 `en` 章节数量一致；缺一侧时该页隐藏语言切换并让构建
      失败的策略二选一，并在本票据 note 记录所选。
- [x] 语言切换不通过 cookie 或客户端脚本实现（D4 拒绝项）。

**Depends on**: T05.
**Refs**: PLAN §1 D4, §8.1。

> **Note**（T07，缺一侧策略，D4/D9）：选择“**构建失败**”而非“隐藏语言切换”。
> 原因：PLAN D4 要求每页两种语言版本都存在；静默隐藏切换会掩盖内容缺口。
> `scripts/build-docs.js` 的 D9(c) 在生成期断言 en/zh 章节数一致且逐章对齐；
> `tests/static-output.mjs` 在构建产物上断言每个非 404 页面都有互指的
> `hreflang="en"` 与 `hreflang="zh-CN"` alternate，且 peer href 保留当前页面/版本。

---

## T08 — Pagefind 搜索 (D6) — **done**

- [x] 在 `astro build` 之后运行 Pagefind 索引，产出 `pagefind/` 静态资源
      （Starlight 0.43 `astro:build:done` 钩子触发；卡片原文写作
      `_pagefind/`，以 Pagefind/Starlight 实际输出目录 `pagefind/` 为准）。
- [x] 搜索框接入 Starlight 的搜索钩子；中文内容使用中文分词/索引设置。
- [x] 搜索结果按版本分区，默认只搜当前最新版。
- [x] 首屏 JS 增量测量：搜索框不得把文档页 JS 推过 100KB（gzip）预算。

**Depends on**: T05, T07.
**Refs**: PLAN §1 D6, §10, §11 性能预算。

> **Note（2026-11-29 实测）**
> - **索引与分区**：`build-docs.js` 为每个生成文档页注入隐藏的
>   `<span data-pagefind-filter="version" hidden>…</span>`；根最新页
>   (`/docs/...`) 带最新版本过滤值，旧版本页带各自版本；`/docs/<latest>/...`
>   固定副本标 `pagefind: false`，避免与根最新页重复索引。Pagefind 构建后
>   `pagefind-entry.json` 报告 `en=146, zh-cn=146` 页（较去重前 164/164 降低
>   18/18，恰为一版 × 2 语种的固定副本）。
> - **默认最新**：`src/components/Search.astro` 覆盖 Starlight Search，设置
>   `openFilters: ['version']` 并在 PagefindUI 初始化后调用
>   `triggerFilters({ version: LATEST_DOCS_VERSION })`；版本来自生成的
>   `src/config/site.js`。过滤器 UI 保持可见，用户可手动切换到旧版本。
> - **中文**：Starlight locale `zh-CN`（`<html lang="zh-CN">`）+ Pagefind 1.6.0 自动 CJK 索引；
>   中文页进入 `zh-cn` 分区（`pagefind.zh-cn_*.pf_meta` + `index/zh-cn_*` + `filter/zh-cn_*`）；
>   `pagefind-entry.json` 含 `zh-cn`；dist 含 `wasm.en.pagefind` 与 `wasm.unknown.pagefind`（无 `wasm.zh-cn.pagefind`）。
> - **首屏 JS**：`node tests/static-output.mjs` 实测文档页首屏 JS（`<script src>`
>   + modulepreload）共 **4.3 KB gzip**（5 个文件），远低于 100 KB 预算；
>   Pagefind UI 通过 `requestIdleCallback` 动态加载，不计入首屏。
> - **断言**：`static-output.mjs` 新增 T08 检查（pagefind-entry 存在且含
>   en/zh-cn、Search JS 含 triggerFilters、根最新/固定最新/旧版本的
>   data-pagefind-body + 版本过滤器 + data-latest-version、JS 预算）；
>   `build-docs.mjs` 新增过滤器/pagefind:false/site.js 断言。

---

## T09 — 首页七段结构 (D2) — **done**

- [x] Hero、语言一览、工具链流水线、五分钟上手、版本带、诚实的现状、页脚。
- [x] 代码块内容取自 `examples/` 或 `README.md`，不新写示例。
- [x] 安装命令与版本带由构建期版本注入生成，模板内不出现字面量版本号。
- [x] 工具链图用 HTML/CSS + 内联 SVG 实现，不引入图表库。
- [x] 页面在窄屏（375px）下不出现横向滚动。

**Depends on**: T04, T01。
**Refs**: PLAN §6, §4 视觉方向。

> **Note（落地记录，append-only）**
>
> **实现重难点与注意点**（实现前分析 + 实测结论）：
>
> 1. **D2 单一事实来源 vs. 首页要写一堆文案。** 任何写死在 `.astro` 里的代码块/版本号
>    都是第二份内容库。解法：新建零依赖构建期数据层 `website/scripts/homepage.js`，
>    产出生成物 `src/config/homepage.js`（gitignore），`npm run build` =
>    `node scripts/build-docs.js && node scripts/homepage.js && astro build`。
>    每个片段都从 `examples/` 或 `README.md` 的**连续原文行**抽取（`sliceLines` 去公共缩进展示并断言原始切片连续存在；`extractFunc` 取源码子串）；每段有锚点断言防行号漂移，源缺失或漂移即构建失败。
>    绝不新写示例；只有文案/结构是本地的，代码与事实不是。
> 2. **版本号五处一致（T01/D9）→ 首页不得手写。** 版本号读 `Cargo.toml` `[workspace.package]`
>    **并** `std/VERSION` 并断言相等；代号/emoji/status/字节码版本/破坏性变更读
>    `release/<version>/meta.json`（字段/枚举核心校验与 T03 `validate-meta.sh` 对齐：version 一致、status 枚举、`bytecode_version>=1`、`breaking_changes` 项 `item`/`decision_ref` 格式；`decision_ref` 指向真实 PLAN D 标题由 T03 CI 脚本兜底）；
>    三个要点取 `release/<version>/RELEASE_NOTES.md` `## Highlights` 前 3 条顶层要点（转纯文本，
>    取 `**粗体标题**`），少于 3 条构建失败；上一个版本取 `release/` 语义序（今 `0.0.10`）。
>    **安装命令由构建期版本注入**：`cargo install --git <repo> --tag v<X.Y.Z> flint-cli --name flint`
>    （`X.Y.Z` 注入）；**模板零字面量版本号**（`tests/static-output.mjs` + `tests/homepage.mjs` 断言首页与 T09 stub 模板均不含 `0.0.<n>`；
>    版本带/安装命令含注入版本）。`0.0.x` 现状串由版本号 `major.minor` 推导，非字面量。
> 3. **no-broken-links 门禁（D9）vs. T09 引用未来路由。** 首页要求 hero「Run in playground」→`/play`、
>    版本带「全部发布记录」→`/releases`、现状「/roadmap」、页脚 示例/下载/贡献，但这些页是
>    T11/T12/T13/T15/T16。解法：**诚实最小占位页**（配对 `/zh/...` 保证 T07 hreflang 互指），
>    `data-t09-stub`、明确「尚未构建 T<n>」+ 仓库/CHANGELOG 替代链接，不伪装已实现；后续票据覆盖。
>    CHANGELOG/License 链外链 GitHub（`repoUrl`，仓库事实，`CHANGELOG.md`/`LICENSE-MIT`）。
> 4. **hero「Run in playground」+ P1 未到（T16）。** T16 依赖 T09。本卡只放链接 `/play`，
>    占位页诚实说明；不实现 wasm 执行（D7/D8 归 T16），不用 disabled 按钮骗人。
> 5. **命令名诚实。** 仓库无已发布 crates.io 产物；单行安装 = 从发布 tag 源码装
>    `cargo install --git ... flint-cli`。CLI 二进制包名 `flint-cli`（自称 `flint`），
>    `cargo install --name flint` 装出 `flint` 二进制以满足 PLAN §6 `flint new`→`flint run`。
>    五分钟三行命令（装 → `flint new hello` → `cd hello && flint run`）+ `flint-cli new` 实际脚手架目录树
>    （`flint.toml` + `src/main.fln`）+ 输出 `Hello, World!`（`std.io.println("Hello, World!")` 的真实输出；README 中的 `→` 是注释标记，非程序输出）。
>    第 3 行含 `cd hello` 以保证可直接执行，同时保留 PLAN §6 的 `flint new`/`flint run` 意图；与 README `flint-cli`(as `flint`) 一致。
> 6. **片段 provenance 断言。** `extractFunc` 返回源码子串（花括号配平）；`sliceLines` 取 1-based 连续原文行，断言原始切片连续存在后去公共缩进展示；`buildHomepage` 对每段施加锚点断言，防行号漂移。
>    `extractHighlights` 只取顶层 `- ` + `**title**`。**未实现特性不以「已支持」语气**（诚实现状 + `status` 徽章 + 占位页）。
> 7. **窄屏 375px 无横向滚动。** 全部 `min-width:0`、`grid minmax(0,1fr)`、`overflow-wrap`、
>    `flex-wrap`；**代码块/命令内部 `overflow-x:auto` 滚动，不产生页面级横向滚动**；
>    `.t09-home` `overflow-x:clip` 保险。`tests/static-output.mjs` 以 headless Chromium（CDP）在 375px 视口自动断言 en+zh 首页
>    `clientWidth==375`、`scrollWidth<=clientWidth`、`body.scrollWidth<=clientWidth`、`scrollX==0`（build-is-the-check）。
> 8. **样式。** `website/src/styles/home.css` + Starlight `customCss`；PLAN §4 teal 强调 +
>    现有 `--sl-*` 主题变量（暗/亮双主题）；无插图；**工具链用 CSS grid/flex + 内联 SVG 箭头**；
>    `aria` / `aria-label` / `aria-hidden` / `focus-visible` / skip-link 沿用；无第三方脚本；
>    复制按钮渐进增强（`navigator.clipboard`，无 JS 仍可手动复制）。
> 9. **双语。** `Home.astro` `locale=en|zh`，`/` + `/zh/` 成对，文案双语，代码/事实不双语，
>    链接保留语言前缀（`/zh/docs/...`），T07 hreflang 互指 + 全局链接/锚点检查（`tests/static-output.mjs`）绿。
>
> **语法高亮**：本卡不引入 Fleen Shiki 语法（**T10**）；代码块输出
> `<pre><code class="language-fleen">`，T10 在不改片段来源的前提下接入高亮。
>
> **质量门**：`node scripts/homepage.js` + `npm test`（`tests/build-docs.mjs` + 新增
> `tests/homepage.mjs`，19 pass）+ `npm run build` + `node tests/static-output.mjs`
> （新增 T09 七段/版本带/安装/流水线/零字面量版本断言，链接 + hreflang + Pagefind 全绿）+
> `astro check` 0 error。**新增 T09 断言**见 `tests/static-output.mjs` `T09` 段。
>
> **落地文件**：`website/scripts/homepage.js`；`website/src/components/Home.astro`；
> `website/src/components/StubPage.astro`；`website/src/styles/home.css`；`src/pages/index.astro`、
> `src/pages/zh/index.astro`；占位 `src/pages/{play,releases,examples,download,contribute,roadmap}.astro`
> + `src/pages/zh/...`；`astro.config.mjs` `customCss`；`package.json` build/test；`.gitignore`；
> `tests/static-output.mjs`、`tests/homepage.mjs`。

---

## T10 — Fleen TextMate 语法 + Shiki 集成 (D5) — **done**

- [x] 编写 `fleen.tmLanguage.json`：关键字、类型、字面量、注释、字符串插值
      `${…}`、`\$` 转义。
- [x] 关键字集合**从编译器的关键字表生成**（`fleen-compiler/src/lexer/`），
      语法文件里不手写关键字列表；新增保留字时重新生成。
- [x] 断言四（D9）：生成的语法文件关键字集 == lexer 关键字表；不一致则
      构建/测试门禁失败（CI 在 build 前后运行测试与静态断言）。
- [x] 用 `examples/0.0.11/` 的真实文件目视抽查高亮：字符串插值、`map` 字面量、
      `choose` 模式、`#feature curry` 指令行。

**Depends on**: T04。
**Refs**: PLAN §1 D5, §10 技术选型表。

> **Note（落地记录，append-only）**
>
> **实现**
> - `website/scripts/fleen-grammar.js` 从 `fleen-compiler/src/lexer/token.rs`
>   的 `keyword_str()` + `is_keyword()` 提取关键字（43 个，单一事实来源），
>   按作用域分类（control / declaration / operator.word / storage.type /
>   constant.language.boolean），生成 TextMate 语法
>   `website/src/grammars/fleen.tmLanguage.json`（gitignore，构建期生成）。
>   关键字列表不手写在语法文件中；新增保留字只需改 lexer + 运行
>   `npm run grammar`，D9 断言四会在漂移时失败。
> - 语法覆盖：`//` 行注释、`/* */` 块注释（非嵌套，与 lexer 一致）、
>   双引号字符串、合法转义 `\n \t \r \\ \" \' \$`（`\$` 为 0.0.10 D4）、
>   非法转义标记、`${...}` 插值（含 best-effort 花括号平衡，内嵌 `$self`）、
>   `#feature <name>` 指令行、整数/浮点字面量、函数声明名、运算符与标点。
>   后四类为超出 T10 清单最小项的附加覆盖（与 D5 “keywords, literals,
>   types, comments, and `${}` interpolation” 目标一致），已显式记录。
> - `astro.config.mjs` 通过 `starlight({ expressiveCode: { shiki: { langs: [fleenGrammar] } } })`
>   注册语法（Astro 7.4.13 + Starlight 0.43.2 + astro-expressive-code 0.44.4，
>   Shiki 4）。`package.json` build 增加 `node scripts/fleen-grammar.js`；
>   `npm test` 增加 `tests/fleen-grammar.mjs`。
>
> **D9 断言四（build-is-the-check）**
> - `tests/fleen-grammar.mjs`：lexer 关键字提取、`is_keyword()` 交叉检查、
>   分类覆盖、grammar keyword set == lexer keyword table（相等性断言）、
>   漂移检测（多/少关键字均失败）、结构类别检查、幂等生成。纳入 `npm test`（CI site.yml 在 build 前运行）。
> - `tests/static-output.mjs` 增加 T10：生成语法存在且关键字集与 lexer 相等；
>   dist 中 `data-language="fleen"` 代码块被高亮（非纯文本 fallback，按多色
>   span 判定）；实测 2847/2919 块高亮。
>
> **目视抽查（ticket 要求）**：在 Shiki 4.6.0 下对 ticket 指定四类形态抽样验证，
>   均产生多 span 高亮：字符串插值 `"hello ${x + 1}"`、`map { 1 -> "one" }` 字面量、
>   `choose move r { when Ok(v) ... when Err(e) ... }` 模式、
>   `#feature curry` 指令行。前三类在 `examples/0.0.11/` 真实文件/文档形态上验证；
>   `#feature curry` 在真实文件 `examples/0.0.8/curry_demo.fln` 上验证（0.0.11 examples 中无该指令形态，该语法特性来自 0.0.8）。
>
> **注意点**
> - Expressive Code 渲染的是 EC 结构；纯文本 fallback 表现为整块单色。T10 静态断言以“存在 fleen 块且有高亮块”为门禁，不强制 100%（少量块可能因内容/上下文呈现单色），避免脆弱。
> - 语法文件 gitignore，构建前由脚本生成；`astro.config.mjs` 在加载时若缺失给出明确报错提示 `npm run grammar`。
> - 生成脚本与测试只用 Node stdlib，无第三方依赖。

---

## T11 — 下载页 `/download` (D2) — **done**

- [x] 构建期扫描 `release/<最新版本>/` 目录，生成六目标表（`x86_64-linux-gnu`、
      `x86_64-linux-musl`、`aarch64-linux`、`x86_64-macos`、`aarch64-macos`、
      `x86_64-windows`），文件名与哈希不手写。
- [x] 每行：产物名、大小、SHA256、可复制的下载/校验命令。
- [x] 附 std 解析顺序说明（`FLINT_STD_PATH` → `$FLINT_HOME/std/<version>/`
      → 编译期内嵌）与"版本不匹配是硬错误"。
- [x] 断言：六目标齐全；缺任一目标则构建失败（D9）。

**Depends on**: T04, T01。
**Refs**: PLAN §7.7, §8。

> **Note（落地记录，append-only）**
>
> **重难点 / 注意点**
>
> 1. **“文件名与哈希不手写” vs. 发布产物被 gitignore。** `release/**/*.tar.gz`、
>    `release/**/*.zip` 在 `.gitignore` 中，CI checkout 没有二进制产物。T11 仍以
>    `release/<最新版本>/` 的真实文件为事实来源：`website/scripts/download.js` 扫描目录、
>    按六目标固定命名匹配、用 `node:crypto` 计算 SHA256、用 `statSync` 取字节大小，
>    缺任一目标直接抛错（D9）。为让 CI 满足“扫描真实文件”，`site.yml` 在 Build 前新增
>    “Fetch release artifacts (T11)” 步骤：若六个目标文件缺失，则用
>    `gh release download v${VERSION} -R ${GITHUB_REPOSITORY} -D release/${VERSION} -p '*.tar.gz' -p '*.zip' --clobber`
>    下载（`GH_TOKEN: ${{ github.token }}`）。本地有产物时跳过下载。
> 2. **版本事实单一来源。** 版本号从 `Cargo.toml [workspace.package].version` 与
>    `std/VERSION` 读取并断言一致（与 T01/T09 同口径）；repo URL 从 `Cargo.toml`
>    `repository` 读取；下载 URL 由 `${repoUrl}/releases/download/v${version}/${file}`
>    构建期生成。模板无字面量 `0.0.x`。
> 3. **六目标是固定集合，不是“目录里有什么就展示什么”。** `TARGETS` 常量固定
>    `x86_64-linux-gnu`、`x86_64-linux-musl`、`aarch64-linux`、`x86_64-macos`、
>    `aarch64-macos`、`x86_64-windows` 及其扩展名；脚本按预期文件名逐一检查，缺失报错
>    并给出 gh 下载提示。额外文件不影响；目标缺失即失败。
> 4. **复制命令要可直接执行。** 每行给两条可复制命令：下载
>    `curl -LO <github-release-asset-url>`；校验按目标平台生成——Linux/macOS 用
>    `echo "<sha256>  <file>" | sha256sum -c -`（macOS 也可用 `shasum -a 256 -c -`），
>    Windows 用 PowerShell `Get-FileHash` 自动比对。按钮用 `navigator.clipboard`
>    渐进增强，无 JS 仍可手动复制。
> 5. **std 解析顺序与硬错误必须显式。** 页面展示
>    `FLINT_STD_PATH` → `$FLINT_HOME/std/<version>/` → 编译期内嵌，并突出
>    “版本不匹配是硬错误 / A version mismatch is a hard error”（`data-t11-hard-error`）。
> 6. **窄屏与 HTML 转义。** 表格放在 `overflow-x:auto` 容器内，页面级不产生横向滚动；
>    代码块独立横向滚动。静态断言检查 dist HTML 时需兼容 HTML 转义（`"` → `&quot;`,
>    `<version>` → `&lt;version&gt;`），否则会误报“命令缺失”。
> 7. **占位页替换。** `src/pages/download.astro`、`src/pages/zh/download.astro` 从
>    `StubPage`（`data-t09-stub`）替换为真实 `Download` 组件；D4 hreflang 由既有全局规则保证。
>
> **落地文件**
> - `website/scripts/download.js`：构建期数据层（TARGETS、sha256File、humanSize、buildDownload）。
> - `website/src/components/Download.astro`：双语下载页组件。
> - `website/src/pages/download.astro`、`website/src/pages/zh/download.astro`：真实页面。
> - `website/src/config/download.js`：生成物（gitignore）。
> - `website/tests/download.mjs`：单测（命名、humanSize、sha256、buildDownload 成功/缺目标/版本不一致/缺 release dir）。
> - `website/tests/static-output.mjs`：T11 断言（两语种页面、六目标 data-t11-target、
>   文件名/sha256/size/下载命令/校验命令、std 顺序、hard-error、无 stub 标记）。
> - `website/package.json`：build 增加 `node scripts/download.js`，test 增加 `tests/download.mjs`，新增 `download` script。
> - `website/.gitignore`：忽略 `src/config/download.js`。
> - `.github/workflows/site.yml`：Build 前下载 gitignored release artifacts。
>
> **质量门**：`npm test`（35 pass，含 download 7 项）+ `npm run build`（341 pages）+
> `node tests/static-output.mjs`（T11 两语种、六目标、sha256/命令/std/hard-error 全绿；
> T08/T09/T10/T09-375px 无回归）。

---

## T12 — 发布记录页 `/releases` 与 `/releases/<版本>` (D2) — **done**

- [x] 列表页：版本号、代号 + emoji、日期、一句话摘要、是否含破坏性变更
      （数据来自 T03 的 `meta.json`）。
- [x] 详情页：渲染 `release/<版本>/RELEASE_NOTES.md`，末尾追加结构化字段
      （破坏性变更集合、字节码版本、发布产物数）。
- [x] 列表按版本倒序；`status` 为 `planned` / `implemented` 的版本加状态徽章，
      不得呈现为已发布。
- [x] `/releases/<版本>` 页面输出结构化数据（D9 的 SEO 要求）。

> **Note（落地记录，append-only）**
> - **数据层**：`website/scripts/releases.js` 在构建期扫描 `release/*/meta.json`
>   （T03 范围 0.0.4+），渲染同目录 `RELEASE_NOTES.md` 为 HTML（`@astrojs/markdown-remark`
>   `createMarkdownProcessor`，`syntaxHighlight: false`），生成
>   `src/config/releases.js`（gitignored）。版本倒序；缺 meta/notes/字段形状不符直接抛错
>   （D9）。
> - **meta.json 小幅扩展（T03 兼容）**：为支持列表的“日期/一句话摘要”和详情的“发布产物数”，
>   向 0.0.4–0.0.11 的 `meta.json` 增加了 `date`、`summary`、`artifact_count`
>   （手写事实数据，符合 D2 “仅允许 meta.json 手写”）；`scripts/validate-meta.sh`
>   同步要求这三个字段（`date` 为 `YYYY-MM-DD`，`summary` 非空，`artifact_count >= 0`），
>   `bash scripts/validate-meta.sh` 仍绿（8/8）。
> - **渲染细节**：Starlight 页面自带 H1，故构建期将 RELEASE_NOTES 标题整体降一级
>   （h1→h2…h5→h6）避免重复 H1。RELEASE_NOTES 内的相对仓库链接（如 `docs/...`、`SPEC.md`）
>   在构建期重写为 `${repoUrl}/blob/master/...`，保证静态链接检查通过且可点击。
> - **页面/组件**：`Releases.astro`（列表）+ `ReleaseDetail.astro`（详情）；
>   `/releases`、`/zh/releases` 替换原 StubPage；`/releases/[version]`、`/zh/releases/[version]`
>   通过 `getStaticPaths` 生成 8×2 详情页。详情页与列表页均输出 JSON-LD（D9 SEO）。
> - **构建/测试接线**：`package.json` build 增加 `node scripts/releases.js`，test 增加
>   `tests/releases.mjs`，新增 `releases` script；`.gitignore` 忽略生成物；StubPage 注释移除 T12。
> - **质量门**：`cd website && node --test tests/build-docs.mjs tests/homepage.mjs tests/fleen-grammar.mjs tests/download.mjs tests/releases.mjs`
>   44 pass（含 releases 9 项）；`npm run build` 357 pages；`node tests/static-output.mjs`
>   T12 断言全绿（2 个列表页 + 16 个详情页：倒序、字段、破坏性变更指示、planned/implemented 徽章规则、
>   结构化字段、JSON-LD），T08/T09/T10/T11/375px 无回归；`bash scripts/validate-meta.sh` 8/8。
> - **Review 修正（append-only）**：`buildReleases` 与 `scripts/validate-meta.sh`
>   现校验 `meta.artifact_count` 与 `release/<v>/` 实际 `*.tar.gz/*.zip` 数一致
>   （两者均在观察到产物时强制匹配；产物未下载时跳过计数比对，避免 gitignored 产物
>   缺失导致误报）。详情结构化字段按规范仅保留破坏性变更集合、字节码版本、发布产物数；
>   重复 helper 提取到 `website/scripts/lib/repo.js`；中英文详情页共用
>   `ReleaseDetailPage.astro`。

**Depends on**: T03, T04。
**Refs**: PLAN §7.6, §8。

---

## T13 — 示例库 `/examples` (D2) — **done**

- [x] 构建期扫描 `examples/0.0.1`–`examples/0.0.11`，按版本分组列表。
- [x] 单例页：带行号源码 + 预期输出 + 对应 `tests/e2e/valid/<名称>.expected`
      的链接。
- [x] 精选位：`examples/0.0.11/tour/`，展示 `flint.toml`、`src/` 目录树与
      跨模块调用片段。
- [x] 多文件示例（`tour`）明确标注"需 `--project` / `flint run`，浏览器内
      演练场暂不支持"，避免与 T17 的能力混淆（D8）。

> **Note（落地记录，append-only）**
> - **数据层**：`website/scripts/examples.js` 在构建期扫描 `examples/<version>/`
>   （`VERSION_RE` 目录，semver 降序分组），识别顶层 `*.fln` 为单文件示例、含
>   `flint.toml` 的子目录为多文件项目示例。输出 `src/config/examples.js`
>   （gitignored，D2）。缺少精选 `examples/0.0.11/tour` 或版本目录无示例直接抛错
>   （D9 build-is-the-check）。
> - **预期输出解析**：优先同目录 `<name>.expected`，否则回退
>   `tests/e2e/valid/<name>.expected`；若存在 `.stderr`/`.exit` 则记录为 error
>   预期（`err_exit`）；无记录则页面显示诚实的“未记录预期输出”标记，不伪造。
>   `tests/e2e/valid/<name>.expected` 仅在实际存在时渲染仓库链接。
> - **精选 tour（T13 item 3）**：`0.0.11/tour` 详情页展示 `flint.toml`、`src/`
>   目录树、跨模块调用片段（启发式选取 main/import-heavy 源文件片段）与项目目录树；
>   项目文件以 `<details>` 展开显示带行号源码。
> - **D8 边界**：所有 `kind=project` 示例在列表与详情页标注“需 `--project` /
>   `flint run`，浏览器内演练场暂不支持”；不提供可运行的 playground 行为（T17）。
> - **页面/组件**：`Examples.astro`（列表）+ `ExampleDetail.astro`（详情）+
>   `ExampleDetailPage.astro`（StarlightPage 包装）；`/examples`、`/zh/examples` 替换
>   StubPage；`/examples/[version]/[name]`、`/zh/examples/[version]/[name]` 通过
>   `getStaticPaths` 生成 18×2 详情页。列表页输出 JSON-LD ItemList。
> - **构建/测试接线**：`package.json` build 增加 `node scripts/examples.js`，test 增加
>   `tests/examples.mjs`，新增 `examples` script；`.gitignore` 忽略
>   `src/config/examples.js`；StubPage 注释移除 T13。
> - **质量门**：`cd website && node --test tests/build-docs.mjs tests/homepage.mjs tests/fleen-grammar.mjs tests/download.mjs tests/releases.mjs tests/examples.mjs`
>   48 pass（含 examples 4 项）；`npm run build` 393 pages（393 HTML indexed by Pagefind）；
>   `node tests/static-output.mjs` T13 断言全绿（2 个列表页 + 36 个详情页：分组、
>   featured、行号源码、预期输出/none 标记、e2e 链接、project 的 flint.toml/src 树/
>   跨模块片段/D8 警告），T08/T09/T10/T11/T12/375px 无回归。
> - **Review 修正（code-review）**：移除 `examples.js` 模块级可变状态 `_root`/`ROOT_PLACEHOLDER`
>   与死代码 `readExpectedOutput`/`readProjectFile`，统一为 `resolveExpectedOutput(root, ...)`；
>   `ExampleDetail.astro` 删除未使用 `e2eFlnHref` no-op；单文件详情页补充 PLAN §7.5
>   “Open in playground” 链接（`/play#code=...`，供 T17 消费）；无对应
>   `tests/e2e/valid/<name>.expected` 时显示诚实 missing note 并链接 `tests/e2e/valid/`；
>   project cross-module snippet 亦标记 `data-t13-source`；`tests/examples.mjs` real-repo 用例改用
>   临时 `outPath`；static-output 增加 file 详情页 `data-t13-open-playground` 断言。

**Depends on**: T04。
**Refs**: PLAN §7.5, §8。

---

## T14 — 标准库参考 `/docs/std` (D2) — **done**

- [x] 解析 `std/*.fln` 的导出签名，按模块生成页面：`io` / `str` / `num` /
      `arr` / `collection` / `os` / `time` / `async` / `concurrent` / `map`。
- [x] 每项标注：签名、是否 intrinsic、是否为 0.0.x 新增（取自 `CHANGELOG.md`）。
- [x] 版本号取自 `std/VERSION`；与 `Cargo.toml` 不一致时构建失败（复用 T01 断言）。
- [x] 不手抄任何签名；解析失败（无法识别的导出形式）时构建失败而非静默跳过。

**Depends on**: T05。
**Refs**: PLAN §7.3, §8。

> **Note（落地记录，append-only）**
> - 实现于 commit `d6ffc77`（2026-11-29）；当时只同步了 M2 里程碑表 ✅ 与
>   顶部状态行，本卡片漏勾，本次核对补齐（`node --test tests/std.mjs` 7 例全绿）。
> - **数据层**：`website/scripts/std.js` 构建期解析 `std/*.fln`，覆盖 10 个
>   模块（io/str/num/arr/collection/os/time/async/concurrent/map）；`collection`
>   页合并 `collection/iter.fln` + `collection/range.fln` 两个叶子模块，
>   `std/mod.fln` 与 `std/result.fln`（prelude 内建，归语言参考第 13 章）不生成页。
>   三种导出形式：`pub func`、`VM intrinsic` 注释块、`pub enum`；按全限定名去重，
>   逐条记录源文件（range 项链接 range.fln 而非 iter.fln）。
> - **补全表**：`arr` / `collection` / `async` / `concurrent` 是编译器内嵌的
>   schematic builtins，注释头无逐条调用形态；`INLINE_EXPORTS` 仅在模块解析出
>   0 条时按 `typeck/builtins.rs` 的 `BuiltinSig` 补全，不覆盖已解析项。
> - **版本与新增标记**：`readVersionFacts` 复用 T01 断言（`std/VERSION` ≡
>   `Cargo.toml`）；"new in 0.0.x" 由 `CHANGELOG.md` 按全限定名匹配，未命中标
>   baseline，不伪造日期。解析出 0 条且无补全表即构建失败（D2，不静默跳过）。
> - **页面与接线**：`StdRef.astro` + en/zh 各 11 页（index + 10 模块）：签名、
>   intrinsic 徽章、added-in/baseline、按版本文档与 hreflang 互指；
>   `build-docs.js` 在最新版侧栏加入口（18→19 项）。`package.json` build 加
>   `node scripts/std.js`、test 加 `tests/std.mjs`（7 例）、`.gitignore` 忽略
>   生成物 `src/config/std.js`；`static-output.mjs` T14 段校验 STD.version、
>   10 模块、导出非空、added_in 合法、页面 `data-t14-std` 标记。
> - **质量门**：落地时 49 项 website 测试全绿、`astro build` 绿，无新增
>   astro-check error（28 项 Examples.astro 既有 error 来自 T13）。

---

## T15 — 路线图 / 实现内幕 / 贡献指南 (D2, D10) ✅

- [x] `/roadmap`：由 `docs/<版本>/PLAN.md` 与 T03 的 `meta.json` 生成时间线；
      `Generics` / `Operator overloading` / `FFI` 标为"0.1.0 之后"，不给日期。
      数据层 `scripts/roadmap.js`（T12 同源的 meta.json + 0.0.1–0.0.3 的
      RELEASE_NOTES.md H1 约定补全历史节点），时间线 旧 → 新；0.1.0 之后
      三件套（generics / operator overloading / FFI）无日期。
- [x] `/internals` 三页：编译流水线（**八个阶段**的输入输出——SPEC §6 阶段表是
      Lex → ASI → Parse → Resolve → Typeck → Lower → Codegen → Execute，数据层提取该表
      并逐行断言名称（九段全流水线 = 八阶段 + 独立 verify 环节，页内已注明）、
      字节码与校验器（v1→v9 演进表 + 内容驱动版本规则，docs/BYTECODE.md 提取）、
      虚拟机（栈式执行、帧布局、错误行列号，docs/BYTECODE.md §3/§8 提取；
      T15 卡初稿写 `docs/DESIGN.md` 系笔误——VM 内幕的源文件以 BYTECODE.md 为准）。
      数据层 `scripts/internals.js`，正文构建期渲染自仓库源文件（D2）；
      **T15 卡初稿的"九个阶段"笔误已按 SPEC §6 八阶段修正**。
- [x] `/contribute`：从 `SPEC.md` 提炼分支模型、提交信息规范、四道门
      （`fmt` / `clippy -D warnings` / `test` / `doc`）、测试目录约定、修 bug
      先写测试；并显式提醒"内部文档先商定决策再落盘"（`LESSON.md` L1）。
      仓库 URL 由 `scripts/roadmap.js` 从 `Cargo.toml` 的 `repository` 读取
      （构建期，非字面量）。
- [x] 三页均不出现"已支持"语气的未实现特性；每处能力陈述附带版本或 `planned`
      标记（0.1.0 之后三件套只列名 + "0.1.0 之后"，无日期）。

**实现记录**：`website/scripts/roadmap.js` + `scripts/internals.js`（数据层，
T12 同源 + 源文件提取），`src/components/RoadmapContent.astro` +
`InternalsPage.astro`（渲染），`src/pages/{roadmap,contribute,internals/[slug]}.astro`
及 `/zh` 镜像（替换 T09 占位）。测试：`tests/roadmap.mjs`（数据层 16 例）+
`tests/t15-static.mjs`（构建后断言：7 页 × 2 语言的标记 / 时间线全集与行序 /
0.1.0 之后三件套 / 贡献页仓库入口 `target=_blank`+`rel=noopener` / 字面
0.0.x 检查 / 内幕页源文件在盘上）。`static-output.mjs` 对 T15 的
仓库根链接（`docs/<版本>/PLAN.md` 等，静态文档路由不服务）做定向豁免
（正则 `/^\/(?:zh\/)?docs\/(?:SPEC\.md|LESSON\.md|0\.0\.\d+\/(?:PLAN|TICKETS)\.md)$/`，
由 T19 的仓库链接门兜底）。

**Depends on**: T04, T03。
**Refs**: PLAN §7.8, §7.9, §7.10。

> **Note（T15 review 修正，append-only）**
> - **CI 接线**：`tests/t15-static.mjs` 原先只挂在本机 `test-static` script，`site.yml` 从未执行
>   —— "Assert static output" 步骤现同时跑 `static-output.mjs` 与 `t15-static.mjs dist`
>   （D9 "build is the check" 真正闭环到 CI）。
> - **入口链接改 GitHub blob**：仓库相对 `/docs/<v>/TICKETS.md`、`/docs/LESSON.md`、`/docs/SPEC.md`
>   在静态站点上是 404（T05 只生成 lang_docs 章节，不服务仓库根文件）；contribute 页入口改指
>   GitHub blob/tree，入口文件的存在性改由 `scripts/roadmap.js` 构建期对盘上文件断言（D9），
>   `t15-static.mjs` 复核；internals 页的 SPEC.md 链接同改外链。`static-output.mjs` 的
>   T15 定向豁免随之整体删除（豁免是全局的、T19 兑现前放水面过大）。
> - **zh/en 等价**：两份手写 contribute 页漂移（zh 缺 CI 入口；en 的 `T.sourceNoteTitle`
>   未定义，渲染出空 `<h2>`）—— 收敛为共用 `ContributeContent.astro`（沿用 T12 的
>   `ReleaseDetailPage` 单组件先例）。
> - **§7.10 补齐**：贡献页补上分支模型、提交信息规范、四道门、测试目录约定与
>   “修 bug 先写测试”（SPEC §2/§7/§10），及 LESSON.md L1 显式提示；工单入口文案
>   “T01–T08” → “T01–T11”（0.0.7–0.0.9 各卡最高 T11）。
> - **导读与正文对齐**：bytecode 页补渲染 BYTECODE §9（.flnc 布局）、vm 页补渲染 §3.3
>   （帧布局/调用约定）—— 导读承诺的内容正文必须真的渲染。
> - **字面量与死代码**：roadmap `nextBody` 手写的 “0.0.11” 改取 `ROADMAP.latest`；
>   `t15-static.mjs` 的 `historicalNodes` 硬编码清单改为 release/ 目录 + `validateMeta`
>   推导；semver 比较复用 `lib/repo.js`；删 `INTERNALS.latest`、`meta.highlights`、
>   空 no-op、恒真断言、无生产者的 `releasing` 状态分支。
> - **记录勘误**：上方实现记录曾写“数据层 16 例 / 7 页 × 2 语言”，实测 `tests/roadmap.mjs`
>   10 例、页面清单为 5 页 × 2 语言（本条即更正）。

---

## T16 — 演练场 P1 + wasm 执行器骨架 (D7, D8) — **done**

- [x] 用 `wasm-pack` 把 `fleen-compiler` + `fleen-vm` 编译为 `wasm32-unknown-unknown`，
      暴露 `run(source) -> { stdout, stderr, exit_code }`。
- [x] **Web Worker 执行器**：主线程不执行任何编译器代码；超时（2s）后
      `worker.terminate()` 并重建 worker。无限 `while` 必须可回收，这是本卡的
      第一验收项。
- [x] 桩函数（wasm 侧实现，不改 VM 语义）：`read_line` 返回空串、
      `std.io.sleep` 立即返回、`os.args` 为空数组。
- [x] std 使用编译期内嵌副本，运行时不发起任何网络请求。
- [x] P1 界面：首页 3–5 个固定片段的"运行 → 看输出"，不做编辑器；`/play` 与 `/zh/play` 提供同一组固定片段与 `while true {}` 超时验收块（P2 编辑器仍不在范围内）。
- [x] 验收：`while true {}` 片段在 2s 内被终止，页面仍可再次运行其它片段。

**Depends on**: T09。
**Refs**: PLAN §1 D7, D8, §9.1, §9.2。

> **Note（落地记录，append-only）**
>
> **实现重难点 / 注意点**（实现前分析 + 落地结论）：
>
> 1. **wasm32 目标兼容性（VM 语义不变）**。`fleen-vm` 原生路径使用
>    `std::time::Instant/SystemTime`、`std::thread::sleep`、`std::io::stdin`
>    和 `println!`；这些在 `wasm32-unknown-unknown` 上不可用或会 panic。
>    处理：以 `#[cfg(target_arch = "wasm32")]` 仅在 wasm 目标分支替换行为，
>    native 路径保持不变（D7/D8 “桩函数 wasm 侧实现，不改 VM 语义”）。
>    具体：`mono_ms()` wasm 返回 0；`std.io.read_line` 返回空串；
>    `std.io.sleep` 立即返回（不记录 deadline）；`std.time.now_millis`
>    返回 0；scheduler `next_task` 在 wasm 上逻辑推进 timer 而非
>    `thread::sleep`；`emit_line` 在 wasm 无捕获缓冲时不调用 `println!`。
> 2. **stdout 捕获而非真实 stdout**。VM 原本 `emit_line -> println!`。
>    新增 `Vm::with_capture_output()` / `take_output()` / `captured_output()`，
>    捕获模式下写入内部 `String` 缓冲；`with_quiet` 语义不变。wasm runner
>    总是启用捕获。
> 3. **单入口 wasm API**。新增 workspace crate `fleen-wasm`（`cdylib+rlib`），
>    暴露 `run(source) -> RunOutput { stdout, stderr, exit_code }`。内部流程：
>    `fleen_compiler::compile` → `fleen_verify::verify` → `Vm::new(...).with_capture_output().run()`；
>    编译/校验/运行时错误映射到 stderr+exit_code=1，`Value::Err` 传播为
>    exit_code=1，`std.os.exit` 透传退出码。`wasm-bindgen` getter 返回
>    `stdout/stderr/exit_code`。
> 4. **Web Worker 硬超时（第一验收项）**。主线程（`public/playground/playground.js`）
>    只负责 UI + worker 生命周期；worker（`public/playground/worker.js`）加载
>    wasm 并执行 `run`。每次运行设 2s `setTimeout`；超时后 `worker.terminate()`
>    + 重建 worker，返回 timeout 消息并允许再次运行。`while true {}` 因此可回收。
> 5. **std 内嵌、无运行时网络**。编译器使用编译期内嵌 `std_src`；`std_resolver`
>    在 wasm 环境无 env/fs 有效路径时回落到 Embedded。playground 仅加载同源
>    静态 `pkg/fleen_wasm.js` + `_bg.wasm`，不请求 std 文件。
> 6. **P1 界面不引入编辑器**。首页 Hero + 4 个语言卡片共 5 个固定片段提供
>    Run→Output；`/play` 提供同一组固定片段 + `while true {}` 超时验收块。
>    卡片由 `<a>` 改为 `<article>`，标题保留链接，避免“按钮嵌入锚点”的无效 HTML。
>    可运行源由 `scripts/homepage.js` 在构建期基于仓库抽取片段拼装最小 main，
>    不手写第二份内容事实。
> 7. **构建/CI 接线**。`website/scripts/build-playground.js` 调用
>    `wasm-pack build fleen-wasm --target web --out-dir ../website/public/playground/pkg --release`；
>    `website/package.json` build 在 `astro build` 前执行它；`site.yml` 增加 Rust
>    wasm target + wasm-pack 安装。`website/public/playground/pkg/` gitignored。
> 8. **测试**。`cargo test -p fleen-wasm` 覆盖 run 成功/编译错/运行时错/stdout 捕获
>    以及 while-true 编译校验 smoke；`website/tests/static-output.mjs` 新增 T16 断言
>    （play 页非 stub、有 playground 块、含 infiniteLoop、首页 >=3 运行按钮、
>    dist 含 worker/pkg 产物、client 含 2s timeout+terminate）。本卡运行时验收
>    仍以浏览器手测为准（Worker 终止语义无法仅靠静态断言证明）。
>
> **落地文件**：`fleen-wasm/{Cargo.toml,src/lib.rs}`；`fleen-vm/src/{vm.rs,executor.rs}`（捕获+wasm stub）；
> `website/public/playground/{worker.js,playground.js}`；`website/scripts/build-playground.js`；
> `website/src/components/PlaygroundP1.astro`；`website/src/pages/{play.astro,zh/play.astro}`；
> `website/src/components/Home.astro`、`website/scripts/homepage.js`、`website/src/styles/home.css`；
> `website/package.json`、`website/.gitignore`、`.github/workflows/site.yml`、`website/tests/static-output.mjs`。

---

## T17 — 演练场 P2：`/play` 编辑器与诊断 (D8)

- [x] `/play` 全屏页：左编辑器、右输出（stdout + 退出码 + stderr）。
- [x] 错误诊断：把编译器的 `Diagnostic` 映射为行列号 + 消息 + 可点击定位。
- [x] 预置示例下拉：`fib`、`choose` 穷尽匹配、`move`/`clone` 所有权、
      `async` 双任务、`std.map`、一个故意报错的样例。
- [x] "Open in playground" 从文档/示例页携带代码跳转（T05、T13 的代码块）。
- [x] 常驻提示"代码在浏览器内本地执行，不离开设备"。
- [x] 仍然只支持单文件；`import` 输入给出明确提示而非静默失败。

**Depends on**: T16, T13。
**Refs**: PLAN §7.4, §9.2 P2, §9.3。

> **Note（2026-12-01 实现落地，commit c69f8e6）**
> - T17 六项验收全部实现：`/play` 左编辑器/右输出（stdout + 退出码 + stderr）；
>   编译器 `Diagnostic` 映射为 1-based 行列 + 消息 + 可点击定位；预置示例下拉
>   （fib / choose 穷尽 / move-clone / async 双任务 / std.map / 故意报错）；
>   `#code=` URL 哈希携带代码（T13 "Open in playground" 链接已用此格式）；
>   常驻"代码在浏览器内本地执行，不离开设备"提示；`import` 输入给出明确
>   单文件提示而非静默失败（D8）。
> - Rust 侧：`fleen-wasm` 的 `run` 返回 `RunOutput::diagnostics`
>   （`Diagnostics { stage, message, line, col }`，成功时为空）。`cargo fmt` /
>   `clippy` / `test`（6 用例）全绿。
> - 前端侧：`worker.js` 透传 `diagnostics`；`playground.js` 新增
>   `wirePlayP2` / `renderDiagnostics` / 预置下拉 / 哈希分享 / import 提示。
> - 构建校验：`astro build` 421 页全绿；`static-output.mjs` 新增 T17 断言段
>   通过。`website/public/playground/pkg/` 由 `build-playground.js`（wasm-pack）
>   重新生成，gitignored。
>
> **Review 修复（2026-12-02, commit 见 git log）**
> - Standards：`Diagnostics` 结构体改名为 `Diagnostic`（单数）；五个近同体的
>   `diags_for_*` 函数收敛为 `StagedError` trait + `diags_for_stage` / `diag_for_stage`；
>   JS 侧四处手工拼的失败结果收敛为 `failResult` helper；`normalizeDiagnostics` 去掉
>   对 wasm-bindgen 已保证字段的防御性 null 检查；`PlaygroundP1.astro` 改名为
>   `Playground.astro`；`renderDiagnostics` 陈旧注释（gutter marker）已删。
> - Spec：退出码在非零时**始终**渲染（`setOutput` 统一）；`import` 提示改为
>   "`import std.*` 可用；导入本地模块将在运行时报错"；移除规格外 `hello` 预置。
>
> **Review 后续（2026-12-04，用户反馈：网页上不该出现中文）**
> - `/play` 页（en 与 zh）的 P2 输出框默认文案之前写死为中文
>   （`运行后输出显示在此处。`），英文页也显示中文；现移入组件的
>   双语 `T` 文案表（`outputEmpty`），各语言页只显示自身语言。

---

## T18 — 演练场 P3：多文件与分享 (D8)

- [x] 虚拟文件系统（VFS）：内存中的多文件项目，路径与 `import` 规则一致。
- [x] 编译入口切换到项目模式，与 `flint`/`--project` 的解析顺序保持同一语义。
- [x] URL 编码源码分享：`#` 片段或压缩查询参数，长度上限与降级策略需在
      本票据 note 中记录。
- [x] 明确不实现：`flint.toml` 的 git 依赖解析、`FLINT_HOME` 缓存、跨项目导入。

**Depends on**: T17。
**Refs**: PLAN §1 D8, §9.2 P3, §9.3。

> **Note（2026-12-02 实现落地）**
> - Rust 侧：`fleen-wasm` 新增 `run_project(files_json)`，JSON 形如
>   `[{"path": "...", "source": "..."}]`（手写最小解析器，仅覆盖
>   `JSON.stringify` 的这个封闭形状，不含嵌套/数字/null）。根文件判定与
>   `flint build_project` 同规则（`src/main.fln` 或 `main.fln`）；`std.*`
>   导入由 `Session::compile_project` 自动挂载，无外部 std 解析。
>   编译诊断新增 `file` 字段（经 source map 解析到具体文件，1-based 行列）；
>   运行期错误不携带 file（字节码 span map 无文件上下文，T18 已知限制）。
>   `cargo fmt` / `clippy` / `test`（13 用例）全绿。
> - 前端侧：`worker.js` 按 `msg.type` 分发 `run` / `run_project`；
>   `playground.js` 新增 `wirePlayP3` 文件栏（tab 切换、加文件、删文件——
>   根文件不可删），运行始终走项目模式；诊断行显示 `file:line:col`，点击
>   先切到对应文件再定位行列；预置示例新增"多文件项目"（main 导入 util）。
> - **分享格式与降级策略**（本卡要求记录）：单根文件沿用 `#code=`（T13
>   "Open in playground" 格式）；多文件用 `#p=` + `encodeURIComponent`
>   后的 JSON 文件列表。**长度上限 30000 字符**（编码后），超过则不再写入
>   hash（分享功能降级为不可用，页面运行不受影响）。压缩查询参数未做——
>   30000 字符对演练场规模的源码足够，引入压缩会为分享链接增加解码复杂度。
> - 明确不实现（按卡片）：`flint.toml` git 依赖、`FLINT_HOME` 缓存、
>   跨项目导入。
> - 构建校验：`astro build` 421 页全绿；`tests/static-output.mjs` 新增
>   T18 断言段通过。`website/public/playground/pkg/` 由 wasm-pack 重新生成
>   （gitignored）。

---

## T19 — 质量门收尾：a11y、性能预算与决策交叉链接 (D9) — **done**

- [x] 链接与锚点检查（含 `/zh/` 镜像与旧版本路径）接入 CI，坏链接即失败。
- [x] 视觉与 a11y：暗/亮主题对比度 ≥ 4.5:1、跳过导航链接、代码块键盘可复制；
      窄屏（375px）无横向滚动。
- [x] 性能：文档页 JS ≤ 100KB（gzip）；演练场独立代码分割，不进入文档页。
      **记录实测值**，不以"应该达标"代替测量。
- [x] 决策交叉链接：支持 Markdown 中的 `<!-- decision: D3 -->` 标记，渲染为
      指向 `docs/<版本>/PLAN.md` 对应决策的链接；至少为语言参考中每章的
      非平凡规则接入一次。
- [x] 四大 Lighthouse 项 ≥ 95，结果记入本票据 note（性能/a11y/最佳实践/SEO）。

> **Note（实测值，2026-12-04 落地时测量，构建于本机 chromium）**
>
> - **决策交叉链接**：`website/scripts/decisions.js` 从 `docs/<version>/PLAN.md`
>   解析决策注册表（86 项 / 10 个版本），GitHub 锚点推导（`D1 — map` →
>   `#d1--map`）带单测；`build-docs.js` 在构建期把 `<!-- decision: <ver> D<n> -->`
>   注释改写为 `[↗ D<n>]` 链接（指向 GitHub 上的 PLAN.md blob 锚点）。16 章
>   × en/zh 全部接入（ch01→0.0.11 D1、ch02→0.0.2 D8、ch03→0.0.2 D3、ch04→0.0.7 D1、
>   ch05→0.0.2 D4、ch06→0.0.2 D7、ch07→0.0.8 D2、ch08→0.0.2 D1、ch09→0.0.2 D6、
>   ch10→0.0.4 D1、ch11→0.0.4 D3、ch12→0.0.3 D6、ch13→0.0.3 D8、ch14→0.0.3 D9、
>   ch15→0.0.6 D6、ch16→0.0.5 D1）。未知决策引用 = 构建失败（D9）。标记是
>   HTML 注释，渲染正文逐字节不变（D2）。锚点全页检查器
>   `tests/link-anchors.mjs`（覆盖 /zh/ 镜像、旧版本路径、每个 href/src +
>   #fragment 对目标页 id 校验）已接入 `test-static` 与 CI。
> - **a11y 实测**（`tests/a11y-budget.mjs`，接入 CI；headless chromium +
>   playwright-core，本地 HTTP 服务 dist——file:// 会解析不了站点根绝对路径
>   `/_astro/*.css`，页面半裸奔，测出的对比度/滚动值全部失真）：
>   - 跳过导航链接：Starlight `a.sl-skip-link → #_top` 存在且锚点可达。
>   - 代码块复制：Expressive Code 渲染真实 `<button title="Copy to clipboard">`，
>     键盘可聚焦（`btn.focus()` 后 `document.activeElement` 为 BUTTON）。
>   - 对比度：dark / light 两主题下 main 内 p/h1–h3/li/td/th/code/a 共 100+
>     前景/背景对全部 ≥ 4.5:1（颜色经 canvas fillStyle 换算，兼容 oklch()）。
>   - 375px 无横向滚动：`/docs/04-types/` 与首页 `/` 的
>     `document.documentElement.scrollWidth ≤ 375`。
> - **性能实测**：文档页首屏 JS gzip 合计 **4390B**
>     （page 1116B + Search 1685B + MobileTOC 369B + TOC 56B + ec.js 1164B），
>     预算 100KB —— 余量 95.7%。演练场 chunk（`/playground/`、wasm）不出现在
>     文档页的任何 src/href 引用中（断言覆盖）。首页 375px 断言在 T09
>     （`static-output.mjs`）已建，本卡补齐文档页。
> - **Lighthouse 实测**（`tests/lighthouse.mjs`，Lighthouse 13.7 + 本机
>   chromium，localhost 静态服务，两页 × 四类）：
>   - `/docs/04-types/`：performance **98**，accessibility **100**，
>     best-practices **100**，seo **100**。
>   - `/`：performance **99**，accessibility **100**，best-practices **100**，
>     seo **100**。
>   - 剩余扣分项（均非阻断）：未用 CSS ~45KiB（Starlight 全量主题）、
>     未用 JS ~25KiB、render-blocking ~700ms——按 D10 与"静态优先"取舍，
>     不为此引入额外构建复杂度。
>   - Lighthouse 不进 CI 门禁（依赖体积 + 每次数分钟的运行成本，且分数受
>     机器负载抖动），按卡片口径"结果记入本票据 note"以本地实测为准；
>     a11y 断言（对比度/滚动/跳转链接/复制按钮）与预算断言（JS gzip /
>     演练场隔离）进 CI，构建即检查（D9）。

**Depends on**: T05–T18 全部。
**Refs**: PLAN §1 D9, §11, §12 M4。

---

## 完成后

- [x] 在 `README.md` 增加官网入口链接（发布后）——Documentation 区的
      "Official website: <https://fleen-lang.github.io>"。
- [x] 在 `SPEC.md` §1 仓库结构树中登记 `website/`，保持结构与现实一致——
      结构树（含 `fleen-wasm/`）与 Crate Responsibilities 表均已登记。
- [x] 本文件与 `docs/website/PLAN.md` 的状态行同步更新为已实现——PLAN.md 头部
      "Status: implemented (T01–T19 done)"，本文件头部 "Status: T01–T19 done."，
      M2/M3/M4 里程碑表均已标 ✅。

**Refs**: PLAN §14 结论；`SPEC.md` §1。
