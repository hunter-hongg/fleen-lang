// T15 — static-output assertions for /roadmap / internals / contribute (PLAN §7.8/§7.9, D9 build-is-the-check).
// Checks added on top of static-output.mjs:
//   - /roadmap, /internals/pipeline|bytecode|vm, /contribute and their /zh mirrors — 7 pages each
//     exist, carry the data-t15 marker, and have no data-t09-stub marker;
//   - timeline nodes cover the full set of RELEASES.releases (a version directory drift fails);
//   - the contribute page's entry points = the repo URL (read from Cargo.toml at build time) + GitHub blob entries (validated on disk);
//   - the internals pages' referenced source files exist (docs/BYTECODE.md, docs/DESIGN.md, SPEC.md);
//   - no literal 0.0.x version numbers/dates (facts all come from the data layer); no empty <h2> rendered from an undefined i18n key.
import { readFileSync, existsSync, readdirSync } from 'node:fs';
import { join, resolve, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import { RELEASES } from '../src/config/releases.js';
import { ROADMAP } from '../src/config/roadmap.js';
import { INTERNALS } from '../src/config/internals.js';
import { REPO } from '../src/config/repo.js';
import { validateMeta } from '../scripts/releases.js';
import { semverDesc } from '../scripts/lib/repo.js';

// repo root (dist = <root>/website/dist; this file lives in <root>/website/tests/).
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

// page manifest: locale → path relative to dist. The three internals pages are driven by INTERNALS.pages.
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

// Timeline nodes = the full set of release/ directories (D2: the data layer shares a source with T12); no nodes outside RELEASES.
// T12's RELEASES.releases covers 0.0.4+ (version directories + release/0.0.x/meta.json, the T12 scope);
// 0.0.1–0.0.3 have no meta.json (the historical RELEASE_NOTES.md H1 convention) and are completed by the data layer — hence
// the full timeline = RELEASES versions ∪ version directories under release/ without a valid meta.json (currently
// 0.0.1–0.0.3). No hardcoded historical list — T03's MIN_VERSION=0.0.4 ruling follows the release/ directory +
// validateMeta's allow-missing behavior (T15 review: the second-source drift hazard).
const historicalNodes = readdirSync(join(REPO_ROOT, 'release'), { withFileTypes: true })
  .filter((e) => e.isDirectory())
  .map((e) => e.name)
  .filter((v) => {
    try {
      validateMeta(JSON.parse(readFileSync(join(REPO_ROOT, 'release', v, 'meta.json'), 'utf8')), v);
      return false; // a valid meta.json → already in RELEASES
    } catch {
      return true; // no/invalid meta.json → historical node (completed by the data layer per the H1 convention)
    }
  });
const expectedNodes = [...RELEASES.releases.map((r) => r.version), ...historicalNodes];
if (JSON.stringify(ROADMAP.nodes.map((n) => n.version).sort()) !== JSON.stringify([...expectedNodes].sort())) {
  fail(`T15: roadmap nodes ${ROADMAP.nodes.map((n) => n.version)} != releases ${expectedNodes}`);
}
if (ROADMAP.nodes.length !== expectedNodes.length) {
  fail(`T15: roadmap has ${ROADMAP.nodes.length} nodes, releases has ${expectedNodes.length}`);
}

// Contribute-page entry points: the repo URL (Cargo.toml repository) must appear on the contribute page;
// the tickets entry points at /docs/<ticketsVersion>/TICKETS.md (a build-time version, not a literal).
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

// Contribute-page entry points: the repo URL (Cargo.toml repository) must appear with target=_blank + rel=noopener;
// the tickets entry points at a GitHub blob (T15 review: the static site does not serve repo root files; a repo-relative href is a 404).
// The on-disk existence of the entry files is validated at build time by scripts/roadmap.js; this re-checks the paths the assertions cover.
const expectedTicketsHref = `${REPO.repoUrl}/blob/master/docs/${REPO.ticketsVersion}/TICKETS.md`;
for (const rel of ['contribute/index.html', 'zh/contribute/index.html']) {
  const file = join(dist, rel);
  if (!existsSync(file)) continue;
  const html = readFileSync(file, 'utf8');
  // Only the contribute-page entry's repo link counts; Starlight header repo links carry no target (excluded naturally).
  const escapedUrl = REPO.repoUrl.replace(/\//g, '\\/');
  const repoLink = [...html.matchAll(new RegExp(`<a[^>]*href="${escapedUrl}"[^>]*`, 'g'))]
    .map((m) => m[0])
    .find((tag) => /target="_blank"/.test(tag));
  if (!repoLink) fail(`T15: ${rel} missing repo entry link ${REPO.repoUrl}`);
  else if (!/rel="noopener"/.test(repoLink)) {
    fail(`T15: ${rel} repo entry link lacks rel=noopener`);
  }
  if (!html.includes(expectedTicketsHref)) fail(`T15: ${rel} missing tickets entry ${expectedTicketsHref}`);
  // The entry files exist on disk (D9; same posture as roadmap.js's build-time assertion).
  for (const p of [join(REPO_ROOT, 'docs', REPO.ticketsVersion, 'TICKETS.md'), join(REPO_ROOT, 'LESSON.md')]) {
    if (!existsSync(p)) fail(`T15: entry-point file missing on disk: ${p}`);
  }
  // The en/zh entry sets are equivalent (T07 pairing pattern; T15 review: zh once lacked the CI entry).
  if (!/\.github\/workflows/.test(html)) fail(`T15: ${rel} missing CI entry (.github/workflows)`);
  // Empty <h2> sentinel: an undefined i18n key once rendered <h2></h2> (T15 review).
  if (/<h2[^>]*>\s*<\/h2>/.test(html)) fail(`T15: ${rel} renders an empty <h2> (undefined i18n key?)`);
}

// Literal 0.0.x check (the T09 homepage.mjs posture): check T15's **template source files**, not dist —
// data-t15-node="0.0.1", /releases/0.0.4, and the like inside dist content blocks are legal, data-layer-driven output;
// text-level regexes would false-hit; hand-written version numbers only appear in templates (T15 review: roadmap's nextBody once
// hand-wrote "0.0.11"; it should use ROADMAP.latest).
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

// Empty <h2> sentinel: an undefined i18n key once rendered <h2></h2> (T15 review; extended to all T15 pages —
// the same issue on the internals pages recurred outside contribute when it was fixed).
for (const rels of Object.values(pagePaths)) {
  for (const rel of rels) {
    const file = join(dist, rel);
    if (!existsSync(file)) continue;
    if (/<h2[^>]*>\s*<\/h2>/.test(readFileSync(file, 'utf8'))) {
      fail(`T15: ${rel} renders an empty <h2> (undefined i18n key?)`);
    }
  }
}

// Internals pages: the referenced source files must exist (D2 source facts: BYTECODE.md / SPEC.md;
// DESIGN.md is kept because the pipeline page's Positioning section is still rendered from docs/DESIGN.md §1).
const sourceFiles = ['docs/BYTECODE.md', 'docs/DESIGN.md', 'SPEC.md'];
for (const f of sourceFiles) {
  if (!existsSync(join(REPO_ROOT, f))) fail(`T15: source file missing: ${f}`);
}
// The internals bodies are rendered from these files: each of the three pages has at least one section with a non-empty HTML body (the data layer already validates;
// this is the final build-time check: the rendered output must contain the source file's H1/section heading text).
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

// Roadmap timeline: every release version must appear in the table DOM (the data-t15-node attribute).
for (const rel of ['roadmap/index.html', 'zh/roadmap/index.html']) {
  const file = join(dist, rel);
  if (!existsSync(file)) continue;
  const html = readFileSync(file, 'utf8');
  for (const v of expectedNodes) {
    if (!html.includes(`data-t15-node="${v}"`)) fail(`T15: ${rel} missing timeline node ${v}`);
  }
  // Timeline row order = old → new (semver ascending). RELEASES.releases is T12's descending order; reorder it here semver-ascending for comparison
  // (reusing lib/repo.js's comparator, not reimplementing it — T15 review).
  const domOrder = [...html.matchAll(/data-t15-node="([^"]+)"/g)].map((m) => m[1]);
  const asc = [...expectedNodes].sort((a, b) => semverDesc(b, a));
  if (JSON.stringify(domOrder) !== JSON.stringify(asc)) {
    fail(`T15: ${rel} timeline DOM order ${domOrder} != semver-ascending ${asc}`);
  }
  // The post-0.1.0 trio must be listed.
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
