// T04 static-site assertions (run on `dist/` after `astro build`).
// - Static-only lock (PLAN D1): no SSR adapter output — every HTML page is a
//   real file; no server entry, no per-route `*.mjs` server chunks.
// - Page inventory: the skeleton's pages exist.
// - Local-link check: every href/src in the built HTML resolves to a real
//   file in `dist/` (anchor fragments ignored; T19 adds full anchor checks).
import { readdirSync, statSync, readFileSync, existsSync } from 'node:fs';
import { join, dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { gzipSync } from 'node:zlib';
import { LATEST_DOCS_VERSION } from '../src/config/site.js';

const dist = resolve(dirname(fileURLToPath(import.meta.url)), '..', 'dist');
let failures = 0;
const fail = (msg) => { console.error(`FAIL: ${msg}`); failures += 1; };

const walk = (dir) =>
  readdirSync(dir, { withFileTypes: true }).flatMap((e) => {
    const p = join(dir, e.name);
    return e.isDirectory() ? walk(p) : [p];
  });

const files = walk(dist);
const htmlFiles = files.filter((f) => f.endsWith('.html'));
if (htmlFiles.length === 0) fail('no HTML pages in dist/ — nothing was built');

// 1. Static-only: all HTML must be standalone files; SSR would leave server
//    entry chunks (`dist/server/`, `entry.mjs`) or unprerendered routes.
const serverArtifacts = files.filter(
  (f) => f.includes(`${dist}/server/`) || f.endsWith('entry.mjs'),
);
if (serverArtifacts.length > 0) {
  fail(`SSR artifacts found in a static build: ${serverArtifacts.join(', ')}`);
}

// 2. Page inventory: the M1 skeleton must expose at least its home page.
for (const page of ['index.html', '404.html']) {
  if (!files.includes(join(dist, page))) fail(`missing page: /${page}`);
}

// 3. Every local href/src must resolve inside dist/.
const exists = (rel) => {
  const target = join(dist, rel);
  if (files.includes(target)) return true;
  return statSync(target, { throwIfNoEntry: false })?.isDirectory()
    && files.includes(join(target, 'index.html'));
};
const external = /^(https?:)?\/\//;
for (const file of htmlFiles) {
  const html = readFileSync(file, 'utf8');
  for (const [, , url] of html.matchAll(/\b(href|src)="([^"]*)"/g)) {
    if (external.test(url) || url.startsWith('mailto:')) continue; // checked by T19
    const path = url.split('#')[0];
    if (path === '') continue; // pure in-page anchor
    const rel = path.replace(/^\//, '');
    if (!exists(rel)) fail(`${file}: unresolvable link ${url}`);
  }

  // T07 (D4): every localized page must declare reciprocal hreflang for both locales.
  // Strategy choice for en/zh mismatch (T07 checklist, "缺一侧时...策略二选一"):
  //   we chose "fail the build" over "hide the language switcher", because
  //   PLAN D4 requires both language versions to exist for a page, and a
  //   silently-hidden switcher would mask a content gap. D9(c) in
  //   scripts/build-docs.js already enforces equal chapter counts per locale;
  //   this assertion enforces it on the rendered HTML too.
  const is404 = /(^|\/)404\.html$/.test(file);
  if (!is404) {
    const alternateLinks = html.match(/<link\b[^>]*\brel=["']alternate["'][^>]*>/gi) ?? [];
    const hreflangs = new Map(); // hreflang -> href
    for (const tag of alternateLinks) {
      const h = tag.match(/\bhreflang=["']([^"']+)["']/i);
      const href = tag.match(/\bhref=["']([^"']+)["']/i);
      if (h) hreflangs.set(h[1], href?.[1] ?? '');
    }
    const isZh = file.split(/[/\\]/).includes('zh');
    const selfLang = isZh ? 'zh-CN' : 'en';
    const otherLang = isZh ? 'en' : 'zh-CN';
    if (!hreflangs.has(selfLang)) fail(`${file}: missing self hreflang="${selfLang}"`);
    if (!hreflangs.has(otherLang)) fail(`${file}: missing peer hreflang="${otherLang}"`);

    // Reciprocal href must point to the same page in the other locale (T07: language switch
    // preserves current page+version). This is a static proxy for switch behavior.
    const selfHref = hreflangs.get(selfLang) ?? '';
    const peerHref = hreflangs.get(otherLang) ?? '';
    const pathFromHref = (href) => {
      try {
        return new URL(href, 'https://fleen-lang.github.io').pathname.replace(/\/+$/, '/');
      } catch {
        return href;
      }
    };
    const expectedPeer = isZh
      ? pathFromHref(selfHref).replace(/^\/zh\//, '/')
      : `/zh${pathFromHref(selfHref)}`.replace(/\/+/g, '/');
    if (pathFromHref(peerHref) !== expectedPeer) {
      fail(`${file}: peer hreflang href ${peerHref} does not preserve page/version (expected ${expectedPeer})`);
    }
  }
}

// T08 (PLAN D6): Pagefind index, version partition, default-to-latest, JS budget.
const pagefindEntry = join(dist, 'pagefind', 'pagefind-entry.json');
if (!existsSync(pagefindEntry)) {
  fail('T08: missing dist/pagefind/pagefind-entry.json (Pagefind index not built)');
} else {
  const entry = JSON.parse(readFileSync(pagefindEntry, 'utf8'));
  const langs = Object.keys(entry.languages ?? {});
  if (!langs.includes('en')) fail('T08: Pagefind index missing "en" language');
  if (!langs.includes('zh-cn')) fail('T08: Pagefind index missing "zh-cn" language');

  // T08 Chinese tokenization: `<html lang="zh-CN">` + Pagefind auto CJK → zh-cn index.
  const pagefindDir = join(dist, 'pagefind');
  if (!files.some((f) => f.includes(`${pagefindDir}${process.platform === 'win32' ? '\\' : '/'}pagefind.zh-cn_`) && f.endsWith('.pf_meta'))) {
    fail('T08: Pagefind missing zh-cn pf_meta (Chinese tokenization)');
  }
  if (!files.some((f) => f.includes(`${pagefindDir}${process.platform === 'win32' ? '\\' : '/'}index`) && /zh-cn_/.test(f))) {
    fail('T08: Pagefind missing zh-cn index fragments (Chinese tokenization)');
  }
  if (!files.some((f) => f.includes(`${pagefindDir}${process.platform === 'win32' ? '\\' : '/'}filter`) && /zh-cn_/.test(f))) {
    fail('T08: Pagefind missing zh-cn filter data (Chinese tokenization)');
  }
  const zhSample = join(dist, 'zh', 'docs', `01-lexical-structure`, 'index.html');
  if (existsSync(zhSample) && !readFileSync(zhSample, 'utf8').includes('<html lang="zh-CN"')) {
    fail('T08: Chinese page missing <html lang="zh-CN"> for Pagefind language detection');
  }
}

// Search override must expose latest version and default filter call.
const searchJs = files.find((f) => /Search\.astro_astro_type_script_index_0_lang\..+\.js$/.test(f));
if (!searchJs) {
  fail('T08: missing Search component JS bundle in dist/_astro');
} else {
  const js = readFileSync(searchJs, 'utf8');
  if (!js.includes('triggerFilters')) fail('T08: Search JS missing triggerFilters (default-to-latest)');
}

// Sample docs pages for version filter + pagefind-body rules.
const sampleDoc = (rel) => join(dist, rel, 'index.html');
const rootLatest = sampleDoc('docs/01-lexical-structure');
const zhRootLatest = sampleDoc('zh/docs/01-lexical-structure');
const pinnedLatest = sampleDoc(`docs/${LATEST_DOCS_VERSION}/01-lexical-structure`);
const oldVersion = sampleDoc('docs/0.0.10/01-lexical-structure');
for (const [name, file, expectBody, expectFilter] of [
  ['root-latest', rootLatest, true, LATEST_DOCS_VERSION],
  ['zh-root-latest', zhRootLatest, true, LATEST_DOCS_VERSION],
  ['pinned-latest', pinnedLatest, false, null],
  ['old-version', oldVersion, true, '0.0.10'],
]) {
  if (!existsSync(file)) {
    fail(`T08: missing sample page ${name}: ${file}`);
    continue;
  }
  const h = readFileSync(file, 'utf8');
  const hasBody = h.includes('data-pagefind-body');
  if (hasBody !== expectBody) {
    fail(`T08: ${name} data-pagefind-body=${hasBody}, expected ${expectBody}`);
  }
  if (expectFilter) {
    const filterTag = `data-pagefind-filter="version"`;
    if (!h.includes(filterTag) || !h.includes(`>${expectFilter}<`)) {
      fail(`T08: ${name} missing version filter ${expectFilter}`);
    }
  }
  if (!h.includes(`data-latest-version="${LATEST_DOCS_VERSION}"`)) {
    fail(`T08: ${name} missing data-latest-version="${LATEST_DOCS_VERSION}"`);
  }
}

// First-screen JS budget on docs pages (gzip) must be <= 100KB.
const docsSample = readFileSync(rootLatest, 'utf8');
const scriptSrcs = [...docsSample.matchAll(/<script[^>]+src="([^"]+)"/g)].map((m) => m[1]);
const preloadSrcs = [
  ...docsSample.matchAll(/<link[^>]+rel="modulepreload"[^>]+href="([^"]+)"/g),
].map((m) => m[1]);
const jsRefs = [...new Set([...scriptSrcs, ...preloadSrcs].filter((p) => p.endsWith('.js')))];
let totalGzip = 0;
for (const p of jsRefs) {
  const abs = join(dist, p.replace(/^\//, ''));
  if (!existsSync(abs)) { fail(`T08: JS ref missing ${p}`); continue; }
  totalGzip += gzipSync(readFileSync(abs)).length;
}
const totalGzipKb = totalGzip / 1024;
if (totalGzipKb > 100) {
  fail(`T08: docs page first-screen JS ${totalGzipKb.toFixed(1)}KB gzip exceeds 100KB budget`);
}
console.log(`T08: pagefind indexed, version filter default=${LATEST_DOCS_VERSION}, docs JS ${totalGzipKb.toFixed(1)}KB gzip`);

if (failures > 0) {
  console.error(`\n${failures} check(s) failed`);
  process.exit(1);
}
console.log(`OK: ${htmlFiles.length} static page(s), all local links resolve`);
