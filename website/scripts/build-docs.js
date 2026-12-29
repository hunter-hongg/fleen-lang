// T06+T07 — build-time: generate the version's chapters + README of lang_docs/<each-version>/{en,zh}
// as a Starlight docs collection. Routing layout (slug→locale is decided by the first path
// segment of the slug; docs always live under the docs/ subdirectory to match the /docs/...
// routes of PLAN D3/D4):
//
//   English (root locale): src/content/docs/docs/<version>/*.md → /docs/<version>/<chapter>
//                                 src/content/docs/docs/*.md        → /docs/<chapter>        (latest only, D3)
//   Chinese (zh locale):   src/content/docs/zh/docs/<version>/*.md → /zh/docs/<version>/<chapter>
//                                 src/content/docs/zh/docs/*.md     → /zh/docs/<chapter>     (latest only)
//
// Old-version pages get frontmatter injected (PLAN §8.1):
//   banner: "You are viewing version 0.0.9 of the docs; the latest is 0.0.11" (bilingual)
//   head:   <link rel="canonical" href="<latest-version equivalent /docs/... URL>"> (SEO)
//
// The latest version appears on both the root route (/docs/<chapter>) and the pinned route (/docs/<latest>/<chapter>).
//
// Zero third-party deps; a missing chapter, locale mismatch, or broken cross-link exits non-zero immediately (build failure).
// Read-only on lang_docs; no copy is rewritten (only chapter cross-links are rewritten to version-prefixed Starlight slug paths).
// This script only removes files it generated itself; it never touches hand-written, committed pages under src/content/docs/.
//
// Assertions (PLAN D9):
//   (a) generated chapter cross-links all point to real chapter slugs (a bad link fails);
//   (c) en / zh chapter counts agree and chapter numbers align one-for-one; per-version chapter count == chapterCountFor(version).
import { readdirSync, readFileSync, writeFileSync, mkdirSync, rmSync, existsSync } from 'node:fs';
import { join, dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const SCRIPTS_DIR = dirname(fileURLToPath(import.meta.url));
const ROOT = resolve(SCRIPTS_DIR, '..', '..'); // fleen repo root
const WEBSITE_DIR = resolve(SCRIPTS_DIR, '..'); // website/

import { VERSION_RE, semverDesc } from './lib/repo.js';
import { buildDecisions, parseDecisionMarker } from './decisions.js';
import { readRepoUrl as readRepoUrlShared } from './lib/repo.js';

const QUICKSTART_HEADING = { en: 'Running a Fleen program', zh: '运行 Fleen 程序' };
const CHAPTER_COUNT = 16;
// 0.1.1 adds chapter 17 (Generics); 0.1.2 adds chapters 18 (Shapes) and 19
// (Standalone); earlier versions keep the 01..16 contract.
function chapterCountFor(version) {
  if (semverDesc(version, '0.1.2') <= 0) return CHAPTER_COUNT + 3;
  if (semverDesc(version, '0.1.1') <= 0) return CHAPTER_COUNT + 1;
  return CHAPTER_COUNT;
}

function versionsIn(langDocsDir) {
  if (!existsSync(langDocsDir)) {
    throw new Error(`T06: lang_docs dir not found: ${langDocsDir}`);
  }
  const versions = readdirSync(langDocsDir).filter((d) => VERSION_RE.test(d));
  if (versions.length === 0) {
    throw new Error(`T06: no versions found under ${langDocsDir}`);
  }
  return versions.sort(semverDesc);
}

function readUtf8(path) {
  try {
    return readFileSync(path, 'utf8');
  } catch (err) {
    throw new Error(`T06: cannot read ${path}: ${err.code ?? err.message}`);
  }
}

function chapterFiles(dir) {
  return readdirSync(dir)
    .filter((f) => /^\d\d-.*\.md$/.test(f))
    .sort((a, b) => a.localeCompare(b));
}

// The chapter title comes from the Markdown H1. A missing H1 fails; no silent fallback to "Untitled".
function firstH1(md, source) {
  const m = md.match(/^#\s+(.+)/m);
  if (!m) throw new Error(`T06: ${source} has no H1 heading; cannot derive its sidebar title`);
  return m[1].trim();
}

// Rewrite intra-chapter cross-links "01-xxx.md" -> "/docs/<version>/01-xxx" (Starlight slug paths), preserving anchors.
// When version is the empty string (the latest version is published on the root route), the target is "/docs/01-xxx".
// When locale is 'zh', the target is "/zh/docs/<version>/<chapter>" or "/zh/docs/<chapter>".
// slug→locale is decided by the first path segment of the slug; docs live under the docs/ subdirectory, so slugs are docs/...
// Only link targets are rewritten; no textual content is changed (D2: read repo Markdown, do not rewrite copy).
function rewriteLinks(md, { version = '', locale = 'en' } = {}) {
  const prefix = (locale === 'zh' ? '/zh' : '') + '/docs' + (version ? `/${version}` : '');
  return md.replace(
    /]\((\d\d-[^)]*?)\.md(#.*)?\)/g,
    (_m, file, anchor = '') => `](${prefix}/${file}${anchor || ''})`,
  );
}

// T19 — decision cross-links: rewrite the `<!-- decision: 0.0.7 D1 -->` markers in the language
// reference into GitHub anchor links to the corresponding decision in docs/<version>/PLAN.md.
// The marker is an HTML comment and never enters visible copy (D2: read repo Markdown, do not
// rewrite text); the link renders in place as `↗ D<n>`.
// A target missing from the registry (version without PLAN / decision number out of range) throws (D9: a bad link fails the build).
function rewriteDecisionMarkers(md, { decisions, source }) {
  if (!decisions) return md;
  const html = md.replace(/<!--[\s\S]*?-->/g, (comment) => {
    const parsed = parseDecisionMarker(comment);
    if (!parsed) return comment; // plain comment, keep as-is
    const links = [];
    for (const key of parsed.keys) {
      const dec = decisions.flat.get(key);
      if (!dec) {
        const [v, dn] = key.split(':'); // dn is already "D1"
        throw new Error(
          `T19: ${source} references unknown decision ${v} ${dn} — add it to docs/${v}/PLAN.md`,
        );
      }
      const url = `${decisions.repoUrl}/blob/master/docs/${dec.version}/PLAN.md#${dec.anchor}`;
      links.push(`[↗ D${dec.d}](${url})`);
    }
    return links.join(' ');
  });
  return html;
}

// D9(a): rewritten cross-links must point at really generated chapters. Returns the list of
// unresolvable targets (empty = all resolve).
// files: [{ name, body }]; name is the path relative to the content root,
//   e.g. "docs/0.0.11/01-c.md", "zh/docs/0.0.11/01-c.md", "docs/01-c.md".
export function brokenCrossLinks(files) {
  const norm = (s) => s.replace(/\/+$/, '') || '/';
  const slugs = new Set(files.map((f) => norm(`/${f.name.replace(/\.md$/, '')}`)));
  // Root routes / docs index / quickstart (the latest version is published under /docs/...).
  for (const s of ['/', '/docs', '/zh', '/zh/docs', '/docs/quickstart', '/zh/docs/quickstart']) {
    slugs.add(norm(s));
  }
  const broken = [];
  // Match chapter cross-links: optional /zh locale prefix, fixed /docs root, optional /<version>/, then a chapter number
  //   /docs/02-b            latest page
  //   /zh/docs/02-b         latest Chinese page
  //   /docs/0.0.11/02-b     版本页
  //   /zh/docs/0.0.11/02-b  版本中文页
  const linkRe = /\]\(((?:\/zh)?\/docs\/(?:\d+\.\d+\.\d+\/)?\d\d-[^)#]*)(#[^)]*)?\)/g;
  for (const { name, body } of files) {
    for (const [, target] of body.matchAll(linkRe)) {
      if (!slugs.has(norm(target))) broken.push(`${name} -> ${target}`);
    }
  }
  return broken;
}

// Extract the quickstart section body from the README (not including the heading itself). Returns null when missing.
export function extractQuickstart(readme, heading = QUICKSTART_HEADING.en) {
  const headingRe = /^##\s+(.+)$/gm;
  let start = -1;
  let m;
  while ((m = headingRe.exec(readme)) !== null) {
    if (m[1].trim() === heading) {
      start = m.index;
      break;
    }
  }
  if (start === -1) return null;
  const rest = readme.slice(start);
  const afterTitle = rest.indexOf('\n');
  const end = rest.indexOf('\n## ', afterTitle + 1);
  return (end === -1 ? rest.slice(afterTitle + 1) : rest.slice(afterTitle + 1, end)).trim();
}

function jsString(s) {
  return JSON.stringify(String(s));
}

function isGeneratedDocFile(name) {
  return name === 'index.md' || name === 'quickstart.md' || /^\d\d-.*\.md$/.test(name);
}

// Clean up "files generated by the previous round with the same names": only the generated
// artifacts are removed; hand-written pages (introduction.md etc., already committed) are
// left untouched — never rmSync a whole directory.
// Cleanup scope: generated files and version subdirectories under contentDir/docs/ (en)
// and contentDir/zh/docs/ (zh), plus old generated files under contentDir/zh/ (migration
// compatibility). The zh/ directory itself is never deleted wholesale, to avoid wiping
// hand-written zh pages (Standards Finding 3).
function cleanGenerated(contentDir) {
  const cleanDir = (dir) => {
    if (!existsSync(dir)) return;
    for (const entry of readdirSync(dir)) {
      const full = join(dir, entry);
      if (isGeneratedDocFile(entry)) {
        rmSync(full, { force: true });
      } else if (VERSION_RE.test(entry)) {
        rmSync(full, { recursive: true, force: true });
      }
    }
  };

  // Migration compatibility: the old structure placed generated files at the contentDir root and the zh/ root.
  cleanDir(contentDir);
  const zhDir = join(contentDir, 'zh');
  cleanDir(zhDir);

  // New structure: generated files live under the docs/ subdirectory.
  cleanDir(join(contentDir, 'docs'));
  cleanDir(join(zhDir, 'docs'));

  mkdirSync(join(contentDir, 'docs'), { recursive: true });
  mkdirSync(join(zhDir, 'docs'), { recursive: true });
}

// Old-version banner text (PLAN §8.1).
function bannerText(locale, version, latestVersion) {
  if (locale === 'zh') {
    return `你正在查看 ${version} 版的文档，最新版为 ${latestVersion}。`;
  }
  return `You are viewing documentation for version ${version}. The latest version is ${latestVersion}.`;
}

// T08: Pagefind version filter. Each indexed page gets a hidden filter value so
// search can partition by version and default to the latest (PLAN D6/T08).
function versionFilterSpan(version) {
  return `<span data-pagefind-filter="version" hidden>${version}</span>\n\n`;
}

// Write a page and record it in `files`. `frontMatter` excludes the `---` fences.
function emitPage(outPath, frontMatter, body, files, name) {
  writeFileSync(outPath, `---\n${frontMatter}\n---\n\n${body}\n`);
  files.push({ name, body });
}

// canonical <link> + optional `pagefind: false` front-matter suffix.
function canonicalHead(url, pagefindDisable = '') {
  return `\nhead: [{ tag: "link", attrs: { rel: "canonical", href: "${url}" } }]${pagefindDisable}`;
}

// Front-matter for versioned pages: old-version banner + canonical, canonical
// for latest-pinned copies (excluded from Pagefind), or just `pagefind:false`.
// `pagefindDisable` is `'\npagefind: false'` for pinned-latest, '' otherwise.
function versionedExtra(isOld, isLatest, canonical, pagefindDisable, banner) {
  if (isOld) {
    return `\nbanner: { content: ${jsString(banner)} }${canonicalHead(canonical, pagefindDisable)}`;
  }
  if (isLatest) return canonicalHead(canonical, pagefindDisable);
  return pagefindDisable;
}

// Canonical URL of the latest-version equivalent page (/docs/... root route, no version prefix, D3).
function canonicalUrl(locale, chapterSlug) {
  const base = (locale === 'zh' ? '/zh' : '') + '/docs';
  const slug = chapterSlug ? chapterSlug.replace(/^\/+|\/+$/g, '') : '';
  const path = slug ? `${base}/${slug}/` : `${base}/`;
  return `https://fleen-lang.github.io${path.replace(/\/+/g, '/')}`;
}

const LOCALE_PREFIX = { en: '', zh: '/zh' };
const DOCS_BASE = '/docs';

function docsPath(locale, ...segments) {
  const seg = segments.filter(Boolean).join('/');
  return `${LOCALE_PREFIX[locale]}${DOCS_BASE}/${seg ? `${seg}/` : ''}`.replace(/\/+/g, '/');
}

function sidebarLink(...segments) {
  const seg = segments.filter(Boolean).join('/');
  return `${DOCS_BASE}/${seg ? seg : ''}`.replace(/\/+/g, '/');
}

// Generate all pages for a single (version, locale), returning { files, items }.
function generateVersion(locale, versionDir, outDir, version, latestVersion, isLatest, decisions) {
  const readme = readUtf8(join(versionDir, locale, 'README.md'));
  const title = firstH1(readme, `${locale}/README.md`);

  const isOld = version !== latestVersion;
  const localeDir = locale === 'zh' ? 'zh/' : '';

  const files = [];
  const items = []; // { label, link, zhLabel }

  // The README serves as the docs index page (/docs/<version>/ or /docs/).
  const readmeLinked = rewriteDecisionMarkers(rewriteLinks(readme, { version, locale }), {
    decisions,
    source: `${locale}/README.md`,
  });
  // T08: pinned-latest duplicate is excluded from Pagefind (root-latest is indexed);
  // old-version pages carry a version filter for partitioned search.
  const pagefindDisable = isLatest ? '\npagefind: false' : '';
  const filterPrefix = isLatest ? '' : versionFilterSpan(version);
  const indexExtra = versionedExtra(
    isOld,
    isLatest,
    canonicalUrl(locale, ''),
    pagefindDisable,
    bannerText(locale, version, latestVersion),
  );
  const indexBody = `${filterPrefix}${readmeLinked}`;
  emitPage(
    join(outDir, 'index.md'),
    `title: ${jsString(title)}${indexExtra}`,
    indexBody,
    files,
    `${localeDir}docs/${version}/index.md`,
  );
  items.push({ label: 'Overview', link: isLatest ? DOCS_BASE : sidebarLink(version), zhLabel: '概览' });

  const expectedChapters = chapterCountFor(version);
  const chaps = chapterFiles(join(versionDir, locale));
  if (chaps.length !== expectedChapters) {
    throw new Error(
      `T06: expected ${expectedChapters} chapters for ${locale}/${version}, got ${chaps.length}`,
    );
  }

  for (let i = 0; i < chaps.length; i += 1) {
    const f = chaps[i];
    const md = readUtf8(join(versionDir, locale, f));
    const chapTitle = firstH1(md, f);
    const linked = rewriteDecisionMarkers(rewriteLinks(md, { version, locale }), {
      decisions,
      source: `${locale}/${f}`,
    });
    const chapSlug = f.replace(/\.md$/, '');
    const chapExtra = versionedExtra(
      isOld,
      isLatest,
      canonicalUrl(locale, chapSlug),
      pagefindDisable,
      bannerText(locale, version, latestVersion),
    );
    let body = linked;
    if (isOld) {
      const latestLink = docsPath(locale, chapSlug);
      body = `${linked}\n\n> [前往最新版 ${latestVersion} 同页](${latestLink}) | [Go to latest version ${latestVersion}](${latestLink})`;
    }
    body = `${filterPrefix}${body}`;
    emitPage(join(outDir, f), `title: ${jsString(chapTitle)}${chapExtra}`, body, files, `${localeDir}docs/${version}/${f}`);
    items.push({
      label: chapTitle,
      link: isLatest ? sidebarLink(chapSlug) : sidebarLink(version, chapSlug),
      zhLabel: locale === 'zh' ? chapTitle : '',
    });
  }

  // /docs/<version>/quickstart
  const qs = extractQuickstart(readme, QUICKSTART_HEADING[locale]);
  if (!qs) {
    throw new Error(
      `T06: ${locale} README for ${version} has no '## ${QUICKSTART_HEADING[locale]}' section for /${version}/quickstart`,
    );
  }
  const qsExtra = versionedExtra(
    isOld,
    isLatest,
    canonicalUrl(locale, 'quickstart'),
    pagefindDisable,
    bannerText(locale, version, latestVersion),
  );
  let qsBody = qs;
  if (isOld) {
    const latestLink = docsPath(locale, 'quickstart');
    qsBody = `${qs}\n\n> [前往最新版 ${latestVersion} 同页](${latestLink}) | [Go to latest version ${latestVersion}](${latestLink})`;
  }
  qsBody = `${filterPrefix}${qsBody}`;
  emitPage(join(outDir, 'quickstart.md'), `title: Quick Start${qsExtra}`, qsBody, files, `${localeDir}docs/${version}/quickstart.md`);
  items.push({
    label: 'Quick Start',
    link: isLatest ? sidebarLink('quickstart') : sidebarLink(version, 'quickstart'),
    zhLabel: '快速开始',
  });

  // T14: standard library reference (/docs/std, rendered for the latest version only; old versions get no standalone std pages).
  if (isLatest) {
    items.push({
      label: 'Standard Library Reference',
      link: sidebarLink('std'),
      zhLabel: '标准库参考',
    });
  }

  return { files, items };
}

// The latest version is also published to the root routes (/docs/<chapter>, /zh/docs/<chapter>).
// D3: /docs/<chapter>'s own canonical points at itself; the same for the root-route index page.
function publishLatestRoot(locale, versionDir, rootOutDir, latestVersion, decisions) {
  const readme = readUtf8(join(versionDir, locale, 'README.md'));
  const localeDir = locale === 'zh' ? 'zh/' : '';
  const files = [];
  // T08: root-latest pages are the indexed canonical copy for the latest version.
  const filterPrefix = versionFilterSpan(latestVersion);

  const readmeLinked = rewriteDecisionMarkers(rewriteLinks(readme, { locale }), {
    decisions,
    source: `${locale}/README.md (root)`,
  });
  const indexBody = `${filterPrefix}${readmeLinked}`;
  emitPage(
    join(rootOutDir, 'index.md'),
    `title: ${jsString(firstH1(readme, `${locale}/README.md`))}${canonicalHead(canonicalUrl(locale, ''))}`,
    indexBody,
    files,
    `${localeDir}docs/index.md`,
  );

  const expectedChapters = chapterCountFor(latestVersion);
  const chaps = chapterFiles(join(versionDir, locale));
  if (chaps.length !== expectedChapters) {
    throw new Error(
      `T06: expected ${expectedChapters} chapters for ${locale}/${latestVersion}, got ${chaps.length}`,
    );
  }
  for (let i = 0; i < chaps.length; i += 1) {
    const f = chaps[i];
    const md = readUtf8(join(versionDir, locale, f));
    const chapLinked = rewriteDecisionMarkers(rewriteLinks(md, { locale }), {
      decisions,
      source: `${locale}/${f} (root)`,
    });
    const chapSlug = f.replace(/\.md$/, '');
    const chapBody = `${filterPrefix}${chapLinked}`;
    emitPage(
      join(rootOutDir, f),
      `title: ${jsString(firstH1(md, f))}${canonicalHead(canonicalUrl(locale, chapSlug))}`,
      chapBody,
      files,
      `${localeDir}docs/${f}`,
    );
  }

  const qs = extractQuickstart(readme, QUICKSTART_HEADING[locale]);
  if (!qs) {
    throw new Error(`T06: ${locale} README lacks quickstart section`);
  }
  const qsBlurb =
    locale === 'zh'
      ? `本文是[完整参考](${docsPath('zh')})的节选。完整的语言指南请见该页。`
      : `An excerpt of the [full reference](${docsPath('en')}). See that page for the complete guide.`;
  const qsBody = `${filterPrefix}${qsBlurb}\n\n${qs}`;
  emitPage(
    join(rootOutDir, 'quickstart.md'),
    `title: Quick Start${canonicalHead(canonicalUrl(locale, 'quickstart'))}`,
    qsBody,
    files,
    `${localeDir}docs/quickstart.md`,
  );

  return files;
}

function assertVersionChapters(versionDir, version) {
  const count = chapterCountFor(version);
  for (const locale of ['en', 'zh']) {
    const dir = join(versionDir, locale);
    const chaps = chapterFiles(dir);
    const nums = chaps.map((f) => Number(f.slice(0, 2)));
    const expected = Array.from({ length: count }, (_, i) => i + 1);
    if (chaps.length !== count || nums.some((n, i) => n !== expected[i])) {
      throw new Error(
        `T06: ${locale}/${version} must contain chapters 01..${String(count).padStart(2, '0')}; got ${chaps.length} [${nums.join(',')}]`,
      );
    }
  }
  const enNums = chapterFiles(join(versionDir, 'en')).map((f) => Number(f.slice(0, 2)));
  const zhNums = chapterFiles(join(versionDir, 'zh')).map((f) => Number(f.slice(0, 2)));
  if (enNums.length !== zhNums.length || enNums.some((n, i) => n !== zhNums[i])) {
    throw new Error(
      `T06: ${version} en/zh chapter numbers misaligned: en=${enNums.join(',')} zh=${zhNums.join(',')}`,
    );
  }
}

// Main flow; returns stats for test assertions; does not rely on process.exit.
// `paths` overrides the default directories so tests can inject a temporary lang_docs / output dir.
export function run(paths = {}) {
  const websiteDir = paths.websiteDir ?? WEBSITE_DIR;
  const langDocsDir = paths.langDocsDir ?? join(paths.root ?? ROOT, 'lang_docs');
  const contentDir = paths.contentDir ?? join(websiteDir, 'src', 'content', 'docs');
  const sidebarPath = paths.sidebarPath ?? join(websiteDir, 'src', 'config', 'sidebar.js');

  const versions = versionsIn(langDocsDir);
  const latestVersion = versions[0];

  // T19 — decision cross-links: at build time, parse the decision heading table in docs/<version>/PLAN.md
  // (D2 read-only; decision titles are never hand-copied; a missing target fails the build, D9).
  const decisions = buildDecisions({ root: paths.root ?? ROOT });
  decisions.repoUrl = readRepoUrlShared(paths.root ?? ROOT, 'T19');

  cleanGenerated(contentDir);

  const allFiles = []; // { name, body } used for D9(a)
  const versionSidebar = {}; // version -> { en: items, zh: items }

  for (const version of versions) {
    const versionDir = join(langDocsDir, version);
    const isLatest = version === latestVersion;
    assertVersionChapters(versionDir, version); // D9(c) + T06: every version has 01..16 in both locales

    const enOut = join(contentDir, 'docs', version);
    const zhOut = join(contentDir, 'zh', 'docs', version);
    mkdirSync(enOut, { recursive: true });
    mkdirSync(zhOut, { recursive: true });

    const enResult = generateVersion('en', versionDir, enOut, version, latestVersion, isLatest, decisions);
    const zhResult = generateVersion('zh', versionDir, zhOut, version, latestVersion, isLatest, decisions);

    versionSidebar[version] = { en: enResult.items, zh: zhResult.items };
    allFiles.push(...enResult.files, ...zhResult.files);

    if (isLatest) {
      const enRootOut = join(contentDir, 'docs');
      const zhRootOut = join(contentDir, 'zh', 'docs');
      mkdirSync(enRootOut, { recursive: true });
      mkdirSync(zhRootOut, { recursive: true });
      allFiles.push(...publishLatestRoot('en', versionDir, enRootOut, latestVersion, decisions));
      allFiles.push(...publishLatestRoot('zh', versionDir, zhRootOut, latestVersion, decisions));
    }
  }

  // Generate the sidebar config: the first entry is the "Versions" group (listing every version that really exists), followed by the latest version's chapters.
  const lines = [
    '// Auto-generated by scripts/build-docs.js (T06/T07). Do not edit by hand.',
    'export const docsSidebar = [',
  ];

  lines.push(`  { label: "Versions", translations: { zh: "版本" }, items: [`);
  for (let i = 0; i < versions.length; i += 1) {
    const v = versions[i];
    const last = i === versions.length - 1;
    lines.push(
      `    { label: ${jsString(v)}, link: ${jsString(sidebarLink(v))}, translations: { zh: ${jsString(v)} } }${last ? '' : ','}`,
    );
  }
  lines.push(`  ],},`);

  const latestItems = versionSidebar[latestVersion];
  const enItems = latestItems.en;
  const zhItems = latestItems.zh;
  for (let i = 0; i < enItems.length; i += 1) {
    const en = enItems[i];
    const zh = zhItems[i];
    lines.push(
      `  { label: ${jsString(en.label)}, link: ${jsString(en.link)}, translations: { zh: ${jsString(zh.zhLabel || en.label)} } },`,
    );
  }
  lines.push('];');

  mkdirSync(dirname(sidebarPath), { recursive: true });
  writeFileSync(sidebarPath, lines.join('\n') + '\n');

  // T08: expose latest version for Search component override (default-to-latest filter).
  const siteConfigPath = join(dirname(sidebarPath), 'site.js');
  writeFileSync(
    siteConfigPath,
    `// Auto-generated by scripts/build-docs.js (T08). Do not edit by hand.\nexport const LATEST_DOCS_VERSION = ${jsString(latestVersion)};\n`,
  );

  // D9(c) post-loop guard (actionable): latest sidebar must expose every chapter in both locales.
  const latestChapterCount = chapterCountFor(latestVersion);
  const chapRe = /\d\d-/;
  const enSidebarChaps = enItems.filter((it) => chapRe.test(it.link));
  const zhSidebarChaps = zhItems.filter((it) => chapRe.test(it.link));
  const chapNum = (link) => Number(link.match(/\d\d/)?.[0]);
  if (
    enSidebarChaps.length !== latestChapterCount ||
    zhSidebarChaps.length !== latestChapterCount ||
    enSidebarChaps.some((e, i) => chapNum(e.link) !== chapNum(zhSidebarChaps[i].link))
  ) {
    throw new Error(
      `T06: latest ${latestVersion} sidebar chapter mismatch: en=${enSidebarChaps.length} [${enSidebarChaps.map((e) => chapNum(e.link)).join(',')}], zh=${zhSidebarChaps.length} [${zhSidebarChaps.map((e) => chapNum(e.link)).join(',')}]`,
    );
  }

  // D9(a): every chapter cross-link must resolve to a real chapter, or the build fails.
  const broken = brokenCrossLinks(allFiles);
  if (broken.length > 0) {
    throw new Error(`T06: ${broken.length} broken chapter cross-link(s):\n  ${broken.join('\n  ')}`);
  }

  return {
    version: latestVersion,
    versions,
    chapters: latestChapterCount,
    sidebarEntries: enItems.length,
  };
}

// Only runs when executed directly as a script (tests reuse it via import { run } to avoid side effects).
if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const { version, versions, chapters, sidebarEntries } = run();
  console.log(
    `T06 OK: latest=${version} (${versions.join(', ')}) — ${chapters} chapters, ${sidebarEntries} sidebar entries`,
  );
}
