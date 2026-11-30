// T15 — 路线图 / 实现内幕 / 贡献 的静态输出断言（PLAN §7.8/§7.9, D9 build-is-the-check）。
// 追加到 static-output.mjs 的检查：
//   - /roadmap、/internals/pipeline|bytecode|vm、/contribute 及其 /zh 镜像各 7 个页面
//     存在、含 data-t15 标记、无 data-t09-stub 标记；
//   - 时间线节点覆盖 RELEASES.releases 全集（版本目录漂移即失败）；
//   - 贡献页入口 = 仓库 URL（构建期读 Cargo.toml）+ GitHub blob 入口（盘上校验）；
//   - 实现内幕页引用源文件存在（docs/BYTECODE.md、docs/DESIGN.md、SPEC.md）；
//   - 无字面 0.0.x 版本号/日期（事实全部来自数据层）；无未定义 i18n 键渲染出的空 <h2>。
import { readFileSync, existsSync, readdirSync } from 'node:fs';
import { join, resolve, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import { RELEASES } from '../src/config/releases.js';
import { ROADMAP } from '../src/config/roadmap.js';
import { INTERNALS } from '../src/config/internals.js';
import { REPO } from '../src/config/repo.js';
import { validateMeta } from '../scripts/releases.js';
import { semverDesc } from '../scripts/lib/repo.js';

// 仓库根（dist = <root>/website/dist，本文件在 <root>/website/tests/）。
const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..');

let failures = 0;
const fail = (m) => {
  failures += 1;
  console.error(`T15: ${m}`);
};

const dist = process.argv[2];
if (!dist) {
  console.error('usage: node tests/t15-static.mjs <dist>');
  process.exit(2);
}

// 页面清单：locale → 相对 dist 的路径。internals 三页由 INTERNALS.pages 驱动。
const pagePaths = {
  en: [
    'roadmap/index.html',
    'internals/pipeline/index.html',
    'internals/bytecode/index.html',
    'internals/vm/index.html',
    'contribute/index.html',
  ],
  zh: [
    'zh/roadmap/index.html',
    'zh/internals/pipeline/index.html',
    'zh/internals/bytecode/index.html',
    'zh/internals/vm/index.html',
    'zh/contribute/index.html',
  ],
};
for (const slug of INTERNALS.pages.map((p) => p.slug)) {
  if (!pagePaths.en.includes(`internals/${slug}/index.html`)) {
    fail(`T15: INTERNALS.pages has slug ${slug} but no en page path`);
  }
  if (!pagePaths.zh.includes(`zh/internals/${slug}/index.html`)) {
    fail(`T15: INTERNALS.pages has slug ${slug} but no zh page path`);
  }
}

// 时间线节点 = release/ 目录全集（D2：数据层与 T12 同源），不得有 RELEASES 之外的节点。
// T12 的 RELEASES.releases 是 0.0.4+（版本目录 + release/0.0.x/meta.json 的 T12 口径）；
// 0.0.1–0.0.3 无 meta.json（历史 RELEASE_NOTES.md H1 约定），由数据层补全 —— 故
// 时间线全集 = RELEASES 版本 ∪ release/ 下无合法 meta.json 的版本目录（现状是
// 0.0.1–0.0.3）。不硬编码历史清单 —— T03 的 MIN_VERSION=0.0.4 裁定以 release/ 目录 +
// validateMeta 的允许缺失行为为准（T15 review：第二事实源漂移隐患）。
const historicalNodes = readdirSync(join(REPO_ROOT, 'release'), { withFileTypes: true })
  .filter((e) => e.isDirectory())
  .map((e) => e.name)
  .filter((v) => {
    try {
      validateMeta(JSON.parse(readFileSync(join(REPO_ROOT, 'release', v, 'meta.json'), 'utf8')), v);
      return false; // 合法 meta.json → 已在 RELEASES 里
    } catch {
      return true; // 无/非法 meta.json → 历史节点（数据层按 H1 约定补全）
    }
  });
const expectedNodes = [...RELEASES.releases.map((r) => r.version), ...historicalNodes];
if (JSON.stringify(ROADMAP.nodes.map((n) => n.version).sort()) !== JSON.stringify([...expectedNodes].sort())) {
  fail(`T15: roadmap nodes ${ROADMAP.nodes.map((n) => n.version)} != releases ${expectedNodes}`);
}
if (ROADMAP.nodes.length !== expectedNodes.length) {
  fail(`T15: roadmap has ${ROADMAP.nodes.length} nodes, releases has ${expectedNodes.length}`);
}

// 贡献页入口：仓库 URL（Cargo.toml repository）必须在贡献页出现；
// 工单入口指向 /docs/<ticketsVersion>/TICKETS.md（构建期版本，非字面量）。
for (const [locale, rels] of Object.entries(pagePaths)) {
  for (const rel of rels) {
    const file = join(dist, rel);
    if (!existsSync(file)) {
      fail(`T15: missing ${rel}`);
      continue;
    }
    const html = readFileSync(file, 'utf8');
    const marker = rel.includes('internals/')
      ? 'data-t15-internals'
      : rel.includes('roadmap')
        ? 'data-t15-content'
        : 'data-t15-contribute';
    if (!html.includes(marker)) fail(`T15: ${rel} missing ${marker} marker`);
    if (html.includes('data-t09-stub')) fail(`T15: ${rel} still marked as T09 stub`);
  }
}

// 贡献页入口：仓库 URL（Cargo.toml repository）必须出现且带 target=_blank + rel=noopener；
// 工单入口指向 GitHub blob（T15 review：静态站点不服务仓库根文件，仓库相对 href 是 404）。
// 入口文件在盘上的存在性由 scripts/roadmap.js 构建期校验，这里对断言覆盖的路径再复核。
const expectedTicketsHref = `${REPO.repoUrl}/blob/master/docs/${REPO.ticketsVersion}/TICKETS.md`;
for (const rel of ['contribute/index.html', 'zh/contribute/index.html']) {
  const file = join(dist, rel);
  if (!existsSync(file)) continue;
  const html = readFileSync(file, 'utf8');
  // 只认贡献页入口的仓库链接；Starlight header 的仓库链接不带 target（天然排除）。
  const escapedUrl = REPO.repoUrl.replace(/\//g, '\\/');
  const repoLink = [...html.matchAll(new RegExp(`<a[^>]*href="${escapedUrl}"[^>]*`, 'g'))]
    .map((m) => m[0])
    .find((tag) => /target="_blank"/.test(tag));
  if (!repoLink) fail(`T15: ${rel} missing repo entry link ${REPO.repoUrl}`);
  else if (!/rel="noopener"/.test(repoLink)) {
    fail(`T15: ${rel} repo entry link lacks rel=noopener`);
  }
  if (!html.includes(expectedTicketsHref)) fail(`T15: ${rel} missing tickets entry ${expectedTicketsHref}`);
  // 入口文件在盘上（D9；与 roadmap.js 的构建期断言同口径）。
  for (const p of [join(REPO_ROOT, 'docs', REPO.ticketsVersion, 'TICKETS.md'), join(REPO_ROOT, 'LESSON.md')]) {
    if (!existsSync(p)) fail(`T15: entry-point file missing on disk: ${p}`);
  }
  // en/zh 入口集等价（T07 配对模式；T15 review：zh 曾缺 CI 入口）。
  if (!/\.github\/workflows/.test(html)) fail(`T15: ${rel} missing CI entry (.github/workflows)`);
  // 空 <h2> 哨兵：未定义的 i18n 键曾渲染出 <h2></h2>（T15 review）。
  if (/<h2[^>]*>\s*<\/h2>/.test(html)) fail(`T15: ${rel} renders an empty <h2> (undefined i18n key?)`);
}

// 字面 0.0.x 检查（T09 homepage.mjs 口径）：检查 T15 的**模板源文件**而不是 dist ——
// dist 内容块里的 data-t15-node="0.0.1"、/releases/0.0.4 等是数据层驱动的合法输出，
// 文本级正则会误报；手写版本号只会出现在模板里（T15 review：roadmap nextBody 曾手写
// “0.0.11”，应取 ROADMAP.latest）。
const t15Templates = [
  'src/components/RoadmapContent.astro',
  'src/components/ContributeContent.astro',
  'src/components/InternalsPage.astro',
  'src/pages/roadmap.astro',
  'src/pages/zh/roadmap.astro',
  'src/pages/contribute.astro',
  'src/pages/zh/contribute.astro',
  'src/pages/internals/[slug].astro',
  'src/pages/zh/internals/[slug].astro',
];
for (const rel of t15Templates) {
  const src = readFileSync(join(REPO_ROOT, 'website', rel), 'utf8');
  if (/\b0\.0\.\d+\b/.test(src)) fail(`T15: ${rel} contains a literal 0.0.x version (take it from the data layer)`);
}

// 空 <h2> 哨兵：未定义的 i18n 键曾渲染出 <h2></h2>（T15 review；扩展到全部 T15 页面 ——
// 修复时 internals 页的同款问题在 contribute 之外复现过）。
for (const rels of Object.values(pagePaths)) {
  for (const rel of rels) {
    const file = join(dist, rel);
    if (!existsSync(file)) continue;
    if (/<h2[^>]*>\s*<\/h2>/.test(readFileSync(file, 'utf8'))) {
      fail(`T15: ${rel} renders an empty <h2> (undefined i18n key?)`);
    }
  }
}

// 实现内幕页：引用源文件必须存在（D2 源事实：BYTECODE.md / SPEC.md；DESIGN.md
// 保留是因为 pipeline 页的 Positioning 节仍渲染自 docs/DESIGN.md §1）。
const sourceFiles = ['docs/BYTECODE.md', 'docs/DESIGN.md', 'SPEC.md'];
for (const f of sourceFiles) {
  if (!existsSync(join(REPO_ROOT, f))) fail(`T15: source file missing: ${f}`);
}
// 内幕页的正文渲染自这些文件：三个页各至少一节含非空 HTML 正文（数据层已校验，
// 这里做构建期终检：渲染产物里必须出现源文件的 H1/章节标题字样）。
for (const slug of INTERNALS.pages.map((p) => p.slug)) {
  for (const rel of [`internals/${slug}/index.html`, `zh/internals/${slug}/index.html`]) {
    const file = join(dist, rel);
    if (!existsSync(file)) continue;
    const html = readFileSync(file, 'utf8');
    const page = INTERNALS.pages.find((p) => p.slug === slug);
    for (const s of page.sections) {
      const heading = s.title;
      if (!html.includes(heading)) fail(`T15: ${rel} missing section heading: ${heading}`);
    }
  }
}

// 路线图时间线：每个 release 版本必须出现在表格 DOM 中（data-t15-node 属性）。
for (const rel of ['roadmap/index.html', 'zh/roadmap/index.html']) {
  const file = join(dist, rel);
  if (!existsSync(file)) continue;
  const html = readFileSync(file, 'utf8');
  for (const v of expectedNodes) {
    if (!html.includes(`data-t15-node="${v}"`)) fail(`T15: ${rel} missing timeline node ${v}`);
  }
  // 时间线行序 = 旧 → 新（semver 升序）。RELEASES.releases 是 T12 的降序，这里按 semver 升序重排比对
  // （复用 lib/repo.js 的比较器，不重复实现 —— T15 review）。
  const domOrder = [...html.matchAll(/data-t15-node="([^"]+)"/g)].map((m) => m[1]);
  const asc = [...expectedNodes].sort((a, b) => semverDesc(b, a));
  if (JSON.stringify(domOrder) !== JSON.stringify(asc)) {
    fail(`T15: ${rel} timeline DOM order ${domOrder} != semver-ascending ${asc}`);
  }
  // 0.1.0 之后三件套必须列出。
  for (const p of ROADMAP.post010) {
    if (!html.includes(p.name)) fail(`T15: ${rel} missing post-0.1.0 item ${p.name}`);
  }
}

if (failures > 0) {
  console.error(`\nT15: ${failures} check(s) failed`);
  process.exit(1);
}
console.log(
  `T15: roadmap + internals(${INTERNALS.pages.length}) + contribute verified on 2 locales, ${expectedNodes.length} timeline node(s)`,
);
