// T05-T07 generator assertions (run without a build; Node stdlib only).
// Covers the logic the D9 build gate depends on:
//   - chapter cross-link rewriting + the D9(a) broken-link assertion
//   - quickstart extraction from the README's getting-started section
//   - end-to-end run(): chapter/quickstart/sidebar emission + loud failure
//     on a missing chapter (D9c) and on a missing quickstart section.
//   - T06/T07: versioned layout, old-version banner/canonical, zh quickstart
//     locale blurb, per-version chapter-count guard, zh hand-written preservation.
// Run: node --test tests/build-docs.mjs
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, mkdirSync, writeFileSync, readFileSync, existsSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { brokenCrossLinks, extractQuickstart, run } from '../scripts/build-docs.js';
import { githubAnchor, parseDecisionMarker } from '../scripts/decisions.js';

const README_BODY = `# Fleen 0.0.0 · Test

Intro line.

## Contents

A table.

## Running a Fleen program

Source files use the \`.fln\` extension.

\`\`\`bash
cargo fln hello.fln
\`\`\`
`;

test('brokenCrossLinks flags chapter links that point at no generated chapter', () => {
  const files = [
    { name: 'docs/01-a.md', body: 'see [b](/docs/02-b) and [missing](/docs/99-nope)' },
    { name: 'docs/02-b.md', body: 'back to [a](/docs/01-a#anchor)' },
  ];
  assert.deepEqual(brokenCrossLinks(files), ['docs/01-a.md -> /docs/99-nope']);
});

test('brokenCrossLinks accepts docs root, quickstart, and anchored chapter links', () => {
  const files = [
    { name: 'docs/01-a.md', body: '[home](/docs/) [qs](/docs/quickstart) [b](/docs/02-b#section)' },
    { name: 'docs/02-b.md', body: '[a](/docs/01-a)' },
  ];
  assert.deepEqual(brokenCrossLinks(files), []);
});

test('brokenCrossLinks checks both locales and versioned paths', () => {
  const files = [
    { name: 'docs/0.0.1/01-a.md', body: '[ok](/docs/0.0.1/02-b)' },
    { name: 'zh/docs/0.0.1/01-a.md', body: '[broken](/zh/docs/0.0.1/03-nope)' },
    { name: 'docs/0.0.1/02-b.md', body: '' },
    { name: 'zh/docs/0.0.1/02-b.md', body: '' },
  ];
  assert.deepEqual(brokenCrossLinks(files), ['zh/docs/0.0.1/01-a.md -> /zh/docs/0.0.1/03-nope']);
});

test('extractQuickstart returns only the getting-started section body', () => {
  const qs = extractQuickstart(README_BODY);
  assert.match(qs, /^Source files use/);
  assert.ok(!qs.includes('## Contents'));
  assert.ok(!qs.includes('# Fleen 0.0.0'));
  assert.ok(!qs.startsWith('#')); // the heading itself is not included
});

test('extractQuickstart returns null when the section is absent', () => {
  assert.equal(extractQuickstart('# T\n\n## Contents\n\nx\n'), null);
});

function writeVersion(versionDir, { dropChapter16 = false, dropQuickstart = false, dropChapter16ZhOnly = false, chapterCount = 16 } = {}) {
  for (const loc of ['en', 'zh']) {
    mkdirSync(join(versionDir, loc), { recursive: true });
    const heading = loc === 'en' ? 'Running a Fleen program' : '运行 Fleen 程序';
    writeFileSync(
      join(versionDir, loc, 'README.md'),
      dropQuickstart ? '# T\n\n## Contents\n\nx\n' : `${README_BODY.replace('Running a Fleen program', heading)}\n`,
    );
    const max = dropChapter16 || (dropChapter16ZhOnly && loc === 'zh') ? 15 : chapterCount;
    for (let i = 1; i <= max; i += 1) {
      const n = String(i).padStart(2, '0');
      const next = i === max ? '01' : String(i + 1).padStart(2, '0');
      const title = loc === 'en' ? `Chapter ${n}` : `第 ${n} 章`;
      writeFileSync(join(versionDir, loc, `${n}-c.md`), `# ${title}\n\nLink to [other](${next}-c.md).\n`);
    }
  }
}

function makeFakeRepo(opts = {}) {
  const root = mkdtempSync(join(tmpdir(), 'fleen-docsgen-'));
  writeVersion(join(root, 'lang_docs', '0.0.0'), opts);
  return { root };
}

// A complete fake repo for the decision tests: lang_docs + docs/PLAN.md + Cargo.toml (for decisions.repoUrl).
function makeDecisionRepo() {
  const root = mkdtempSync(join(tmpdir(), 'fleen-decgen-'));
  writeVersion(join(root, 'lang_docs', '0.0.0'), {});
  mkdirSync(join(root, 'docs', '0.0.0'), { recursive: true });
  writeFileSync(join(root, 'docs', '0.0.0', 'PLAN.md'), '### D1 — Some decision title here\n\nbody\n');
  mkdirSync(root, { recursive: true });
  writeFileSync(
    join(root, 'Cargo.toml'),
    '[workspace.package]\nrepository = "https://github.com/hunter-hongg/fleen-lang"\n',
  );
  return { root };
}

test('run() emits versioned + latest-root docs, quickstart, and sidebar under /docs', () => {
  const { root } = makeFakeRepo();
  const langDocs = join(root, 'lang_docs');
  const contentDir = join(root, 'content');
  const sidebarPath = join(root, 'sidebar.js');

  const result = run({ langDocsDir: langDocs, contentDir, sidebarPath });
  assert.equal(result.version, '0.0.0');
  assert.equal(result.chapters, 16);
  assert.equal(result.sidebarEntries, 19); // 16 chapters + Overview + Quick Start + Standard Library Reference (T14)

  for (let i = 1; i <= 16; i += 1) {
    const n = String(i).padStart(2, '0');
    assert.ok(existsSync(join(contentDir, 'docs', `${n}-c.md`)), `missing en latest ${n}`);
    assert.ok(existsSync(join(contentDir, 'zh', 'docs', `${n}-c.md`)), `missing zh latest ${n}`);
    assert.ok(existsSync(join(contentDir, 'docs', '0.0.0', `${n}-c.md`)), `missing en versioned ${n}`);
    assert.ok(existsSync(join(contentDir, 'zh', 'docs', '0.0.0', `${n}-c.md`)), `missing zh versioned ${n}`);
  }
  assert.ok(existsSync(join(contentDir, 'docs', 'index.md')));
  assert.ok(existsSync(join(contentDir, 'docs', 'quickstart.md')));
  assert.ok(existsSync(join(contentDir, 'zh', 'docs', 'quickstart.md')));

  const sidebar = readFileSync(sidebarPath, 'utf8');
  assert.match(sidebar, /export const docsSidebar = \[/);
  assert.match(sidebar, /"\/docs\/quickstart"/);
  assert.match(sidebar, /"\/docs\/01-c"/);
  assert.match(sidebar, /"\/docs\/0.0.0"/);

  const gen = readFileSync(join(contentDir, 'docs', '01-c.md'), 'utf8');
  assert.match(gen, /\]\(\/docs\/02-c\)/);
  assert.match(gen, /rel: "canonical"/);

  // T08: root-latest indexed with version filter; pinned-latest excluded from Pagefind.
  assert.match(gen, /data-pagefind-filter="version"/);
  assert.match(gen, />0\.0\.0</);
  assert.doesNotMatch(gen, /\bpagefind:\s*false\b/);
  const pinned = readFileSync(join(contentDir, 'docs', '0.0.0', '01-c.md'), 'utf8');
  assert.match(pinned, /\bpagefind:\s*false\b/);
  assert.doesNotMatch(pinned, /data-pagefind-filter="version"/);
  const zhRoot = readFileSync(join(contentDir, 'zh', 'docs', '01-c.md'), 'utf8');
  assert.match(zhRoot, /data-pagefind-filter="version"/);

  // T08: site config exports latest version for Search override.
  const site = readFileSync(join(root, 'site.js'), 'utf8');
  assert.match(site, /LATEST_DOCS_VERSION = "0\.0\.0"/);

  rmSync(root, { recursive: true, force: true });
});

test('run() preserves hand-written tracked pages in contentDir (does not rmSync the tree)', () => {
  const { root } = makeFakeRepo();
  const langDocs = join(root, 'lang_docs');
  const contentDir = join(root, 'content');
  mkdirSync(contentDir, { recursive: true });
  const handwritten = join(contentDir, 'introduction.md');
  writeFileSync(handwritten, '---\ntitle: Introduction\n---\n\nhand-written, must survive a rebuild\n');

  run({ langDocsDir: langDocs, contentDir, sidebarPath: join(root, 'sidebar.js') });

  assert.ok(existsSync(handwritten), 'generator deleted a hand-written page');
  assert.equal(readFileSync(handwritten, 'utf8'), '---\ntitle: Introduction\n---\n\nhand-written, must survive a rebuild\n');

  rmSync(root, { recursive: true, force: true });
});

test('run() preserves hand-written zh pages (Standards Finding 3 regression)', () => {
  const { root } = makeFakeRepo();
  const langDocs = join(root, 'lang_docs');
  const contentDir = join(root, 'content');
  mkdirSync(join(contentDir, 'zh'), { recursive: true });
  const handwrittenZh = join(contentDir, 'zh', 'introduction.md');
  writeFileSync(handwrittenZh, '---\ntitle: 介绍\n---\n\nzh hand-written\n');

  run({ langDocsDir: langDocs, contentDir, sidebarPath: join(root, 'sidebar.js') });

  assert.ok(existsSync(handwrittenZh), 'generator deleted a hand-written zh page');
  assert.equal(readFileSync(handwrittenZh, 'utf8'), '---\ntitle: 介绍\n---\n\nzh hand-written\n');
  rmSync(root, { recursive: true, force: true });
});

test('run() fails loudly when a chapter is missing (D9c, per-version)', () => {
  const { root } = makeFakeRepo({ dropChapter16: true });
  const langDocs = join(root, 'lang_docs');
  assert.throws(
    () => run({ langDocsDir: langDocs, contentDir: join(root, 'content'), sidebarPath: join(root, 'sidebar.js') }),
    /en\/0\.0\.0 must contain chapters 01\.\.16; got 15/,
  );
  rmSync(root, { recursive: true, force: true });
});

test('run() fails loudly when an old version is missing a chapter in both locales (Standards Finding 2)', () => {
  const root = mkdtempSync(join(tmpdir(), 'fleen-docsgen-'));
  writeVersion(join(root, 'lang_docs', '0.0.1')); // latest, complete
  writeVersion(join(root, 'lang_docs', '0.0.0'), { dropChapter16: true }); // old, missing in both
  const langDocs = join(root, 'lang_docs');
  assert.throws(
    () => run({ langDocsDir: langDocs, contentDir: join(root, 'content'), sidebarPath: join(root, 'sidebar.js') }),
    /en\/0\.0\.0 must contain chapters 01\.\.16; got 15/,
  );
  rmSync(root, { recursive: true, force: true });
});

test('run() fails loudly when the README lacks a quickstart section (ticket /quickstart)', () => {
  const { root } = makeFakeRepo({ dropQuickstart: true });
  const langDocs = join(root, 'lang_docs');
  assert.throws(
    () => run({ langDocsDir: langDocs, contentDir: join(root, 'content'), sidebarPath: join(root, 'sidebar.js') }),
    /Running a Fleen program/,
  );
  rmSync(root, { recursive: true, force: true });
});

test('run() emits locale-correct zh root quickstart blurb (Standards Finding 1)', () => {
  const { root } = makeFakeRepo();
  const langDocs = join(root, 'lang_docs');
  const contentDir = join(root, 'content');
  run({ langDocsDir: langDocs, contentDir, sidebarPath: join(root, 'sidebar.js') });

  const zhQs = readFileSync(join(contentDir, 'zh', 'docs', 'quickstart.md'), 'utf8');
  assert.match(zhQs, /本文是\[完整参考\]\(\/zh\/docs\/\)的节选/);
  assert.doesNotMatch(zhQs, /An excerpt of the \[full reference\]\(\/\)/);

  const enQs = readFileSync(join(contentDir, 'docs', 'quickstart.md'), 'utf8');
  assert.match(enQs, /An excerpt of the \[full reference\]\(\/docs\/\)/);
  rmSync(root, { recursive: true, force: true });
});

test('run() emits old-version banner, canonical to latest, and latest link (T06)', () => {
  const root = mkdtempSync(join(tmpdir(), 'fleen-docsgen-'));
  writeVersion(join(root, 'lang_docs', '0.0.1')); // latest
  writeVersion(join(root, 'lang_docs', '0.0.0')); // old
  const langDocs = join(root, 'lang_docs');
  const contentDir = join(root, 'content');
  run({ langDocsDir: langDocs, contentDir, sidebarPath: join(root, 'sidebar.js') });

  const oldEn = readFileSync(join(contentDir, 'docs', '0.0.0', '01-c.md'), 'utf8');
  assert.match(oldEn, /banner: \{ content: "You are viewing documentation for version 0\.0\.0\. The latest version is 0\.0\.1\."/);
  assert.match(oldEn, /rel: "canonical", href: "https:\/\/fleen-lang\.github\.io\/docs\/01-c\/"/);
  assert.match(oldEn, /\[前往最新版 0\.0\.1 同页\]\(\/docs\/01-c\/\)/);

  const oldZh = readFileSync(join(contentDir, 'zh', 'docs', '0.0.0', '01-c.md'), 'utf8');
  assert.match(oldZh, /你正在查看 0\.0\.0 版的文档，最新版为 0\.0\.1。/);
  assert.match(oldZh, /https:\/\/fleen-lang\.github\.io\/zh\/docs\/01-c\/"/);
  assert.match(oldZh, /\(\/zh\/docs\/01-c\/\)/);

  const latestEn = readFileSync(join(contentDir, 'docs', '01-c.md'), 'utf8');
  assert.doesNotMatch(latestEn, /banner:/);
  assert.match(latestEn, /rel: "canonical", href: "https:\/\/fleen-lang\.github\.io\/docs\/01-c\/"/);

  rmSync(root, { recursive: true, force: true });
});

// ── T19 decision cross-links (markers rewritten to GitHub PLAN anchors) ──────────────

test('githubAnchor lowercases, strips punctuation, and drops em-dashes', () => {
  assert.equal(githubAnchor('D1 — `map` is reserved'), 'd1--map-is-reserved');
  assert.equal(githubAnchor('D6: main returning `Result`'), 'd6-main-returning-result');
  assert.equal(githubAnchor('D9: flint scope — git deps, CLI'), 'd9-flint-scope--git-deps-cli');
});

test('parseDecisionMarker extracts version:D<n> keys from a decision comment', () => {
  assert.deepEqual(parseDecisionMarker('<!-- decision: 0.0.7 D1 -->'), { keys: ['0.0.7:D1'] });
  // Multiple targets: one marker can point at several decisions in the same or across versions.
  assert.deepEqual(parseDecisionMarker('<!-- decision: 0.0.2 D6, 0.0.9 D2 -->').keys, [
    '0.0.2:D6',
    '0.0.9:D2',
  ]);
  assert.equal(parseDecisionMarker('<!-- plain note -->'), null);
  assert.equal(parseDecisionMarker('<!-- decision: nope -->'), null);
});

test('run() rewrites decision markers in generated chapter to a PLAN anchor link', () => {
  const { root } = makeDecisionRepo();
  const langDocs = join(root, 'lang_docs');
  const contentDir = join(root, 'content');
  // Write a PLAN.md for 0.0.0 with a decision the chapter marker points at.
  mkdirSync(join(root, 'docs', '0.0.0'), { recursive: true });
  writeFileSync(
    join(root, 'docs', '0.0.0', 'PLAN.md'),
    '### D1 — Some decision title here\n\nbody\n',
  );
  // Inject a decision marker into one chapter (en + zh).
  for (const loc of ['en', 'zh']) {
    const p = join(langDocs, '0.0.0', loc, '01-c.md');
    writeFileSync(p, readFileSync(p, 'utf8') + '\n\n<!-- decision: 0.0.0 D1 -->\n');
  }
  run({ root, langDocsDir: langDocs, contentDir, sidebarPath: join(root, 'sidebar.js') });

  const repo = 'https://github.com/hunter-hongg/fleen-lang';
  const en = readFileSync(join(contentDir, 'docs', '01-c.md'), 'utf8');
  assert.match(en, /\[↗ D1\]\(https:\/\/github\.com\/hunter-hongg\/fleen-lang\/blob\/master\/docs\/0\.0\.0\/PLAN\.md#d1-some-decision-title-here\)/);
  const zh = readFileSync(join(contentDir, 'zh', 'docs', '01-c.md'), 'utf8');
  assert.match(zh, /blob\/master\/docs\/0\.0\.0\/PLAN\.md#d1-some-decision-title-here/);
  rmSync(root, { recursive: true, force: true });
});

test('run() fails loudly when a decision marker names an unknown version/decision (D9)', () => {
  const { root } = makeDecisionRepo();
  const langDocs = join(root, 'lang_docs');
  const contentDir = join(root, 'content');
  // no such decision in the PLAN (makeDecisionRepo only defines D1) → unknown decision
  const p = join(langDocs, '0.0.0', 'en', '01-c.md');
  writeFileSync(p, readFileSync(p, 'utf8') + '\n\n<!-- decision: 0.0.0 D99 -->\n');
  assert.throws(() => run({ root, langDocsDir: langDocs, contentDir, sidebarPath: join(root, 'sidebar.js') }), /unknown decision/);
  rmSync(root, { recursive: true, force: true });
});

test('0.1.1 adds chapter 17 (Generics) while earlier versions keep 01..16', () => {
  const { root } = makeFakeRepo();
  const langDocs = join(root, 'lang_docs');
  writeVersion(join(langDocs, '0.1.1'), { chapterCount: 17 });
  const contentDir = join(root, 'content');
  const sidebarPath = join(root, 'sidebar.js');
  const result = run({ langDocsDir: langDocs, contentDir, sidebarPath });
  assert.equal(result.version, '0.1.1');
  assert.equal(result.chapters, 17);
  assert.ok(existsSync(join(contentDir, 'docs', '17-c.md')));
  assert.ok(existsSync(join(contentDir, 'zh', 'docs', '17-c.md')));
  rmSync(root, { recursive: true, force: true });
});
