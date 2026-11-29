// T15 — 路线图 / 实现内幕 / 贡献 的静态输出断言（PLAN §7.8/§7.9, D9 build-is-the-check）。
// 追加到 static-output.mjs 的检查：
//   - /roadmap、/internals/pipeline|bytecode|vm、/contribute 及其 /zh 镜像各 7 个页面
//     存在、含 data-t15 标记、无 data-t09-stub 标记；
//   - 时间线节点覆盖 RELEASES.releases 全集（版本目录漂移即失败）；
//   - 贡献页入口 = 仓库 URL（构建期读 Cargo.toml）+ 三个固定入口（非外部链接）；
//   - 实现内幕页引用源文件存在（docs/BYTECODE.md、docs/DESIGN.md、SPEC.md）；
//   - 无字面 0.0.x 版本号/日期（事实全部来自数据层）。
import { readFileSync, existsSync } from 'node:fs';
import { join } from 'node:path';
import { RELEASES } from '../src/config/releases.js';
import { ROADMAP } from '../src/config/roadmap.js';
import { INTERNALS } from '../src/config/internals.js';
import { REPO } from '../src/config/repo.js';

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
// 时间线全集 = RELEASES 版本 ∪ 0.0.1–0.0.3（roadmap.js 的 H1 约定节点）。
const historicalNodes = ['0.0.1', '0.0.2', '0.0.3'];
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

// 贡献页入口：仓库 URL（Cargo.toml repository）与工单入口版本必须来自数据层（非字面 0.0.x）；
// 仓库链接必须带 target=_blank + rel=noopener（外部链接安全）。
for (const rel of ['contribute/index.html', 'zh/contribute/index.html']) {
  const file = join(dist, rel);
  if (!existsSync(file)) continue;
  const html = readFileSync(file, 'utf8');
  // 只认贡献页入口的仓库链接（带 ↗ 标记）；Starlight header 的仓库链接是 rel="me"（非 noopener），
  // 属 T05 全局 chrome，不在 T15 检查范围。
  // 仓库入口链接 = 带 target=_blank 的那个（Starlight header 的仓库链接不带 target，天然排除）。
  const escapedUrl = REPO.repoUrl.replace(/\//g, '\\/');
  const repoLink = [...html.matchAll(new RegExp(`<a[^>]*href="${escapedUrl}"[^>]*`, 'g'))]
    .map((m) => m[0])
    .find((tag) => /target="_blank"/.test(tag));
  if (!repoLink) fail(`T15: ${rel} missing repo entry link ${REPO.repoUrl}`);
  else if (!/rel="noopener"/.test(repoLink)) {
    fail(`T15: ${rel} repo entry link lacks rel=noopener`);
  }
  const ticketsHref = rel.startsWith('zh/')
    ? `/zh/docs/${REPO.ticketsVersion}/TICKETS.md`
    : `/docs/${REPO.ticketsVersion}/TICKETS.md`;
  if (!html.includes(ticketsHref)) fail(`T15: ${rel} missing tickets entry ${ticketsHref}`);
  // 字面 0.0.x 检查：贡献页入口内容不得写死任何版本号（T09 口径，T15 扩展）。
  // 例外：工单入口链接 /docs/<ticketsVersion>/TICKETS.md 里的版本号是数据层输出的
  // href（非字面量），从内容中剔除后再查；侧栏/版本选择器是 T05 chrome，不在本检查范围。
  const content = extractT15Block(html, 'data-t15-contribute').replace(
    ticketsHref,
    '',
  );
  if (/\b0\.0\.\d+\b/.test(content)) fail(`T15: ${rel} contribute content contains a literal 0.0.x version`);
}

// 抽取 <div class="t15-contribute" data-t15-contribute> 块（到 </div> 闭合的下一节）。
function extractT15Block(html, marker) {
  const start = html.indexOf(marker);
  if (start < 0) return '';
  const close = html.indexOf('<footer', start);
  return html.slice(start, close > 0 ? close : undefined);
}

// 实现内幕页：引用源文件必须存在（D2 源事实：BYTECODE.md / SPEC.md；DESIGN.md
// 保留是因为 pipeline 页的 Positioning 节仍渲染自 docs/DESIGN.md §1）。
const sourceFiles = ['docs/BYTECODE.md', 'docs/DESIGN.md', 'SPEC.md'];
// dist = <repo>/website/dist，仓库根在 dist/../.. 下。
for (const f of sourceFiles) {
  if (!existsSync(join(dist, '..', '..', f))) fail(`T15: source file missing: ${f}`);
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
  // 时间线行序 = 旧 → 新（semver 升序）。RELEASES.releases 是 T12 的降序，这里按 semver 升序重排比对。
  const domOrder = [...html.matchAll(/data-t15-node="([^"]+)"/g)].map((m) => m[1]);
  const asc = [...expectedNodes].sort((a, b) => {
    const pa = a.split('.').map(Number);
    const pb = b.split('.').map(Number);
    for (let i = 0; i < 3; i += 1) if (pa[i] !== pb[i]) return pa[i] - pb[i];
    return 0;
  });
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
