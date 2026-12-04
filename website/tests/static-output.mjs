// T04 static-site assertions (run on `dist/` after `astro build`).
// - Static-only lock (PLAN D1): no SSR adapter output — every HTML page is a
//   real file; no server entry, no per-route `*.mjs` server chunks.
// - Page inventory: the skeleton's pages exist.
// - Local-link check: every href/src in the built HTML resolves to a real
//   file in `dist/` (anchor fragments ignored; T19 adds full anchor checks).
import { readdirSync, readFileSync, existsSync, mkdtempSync, rmSync, statSync } from 'node:fs';
import { join, dirname, resolve, extname } from 'node:path';
import { fileURLToPath } from 'node:url';
import { gzipSync } from 'node:zlib';
import { spawn, spawnSync } from 'node:child_process';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { LATEST_DOCS_VERSION } from '../src/config/site.js';
import { TARGETS } from '../scripts/download.js';
import { extractLexerKeywords, validateGrammar, TOKEN_RS } from '../scripts/fleen-grammar.js';

const dist = resolve(dirname(fileURLToPath(import.meta.url)), '..', 'dist');
let failures = 0;
const fail = (msg) => { console.error(`FAIL: ${msg}`); failures += 1; };

let DOWNLOAD = null;
try {
  ({ DOWNLOAD } = await import('../src/config/download.js'));
} catch (e) {
  fail(`T11: cannot import src/config/download.js (run \`npm run build\` first): ${e.message}`);
}

let RELEASES = null;
try {
  ({ RELEASES } = await import('../src/config/releases.js'));
} catch (e) {
  fail(`T12: cannot import src/config/releases.js (run \`npm run build\` first): ${e.message}`);
}

let EXAMPLES = null;
try {
  ({ EXAMPLES } = await import('../src/config/examples.js'));
} catch (e) {
  fail(`T13: cannot import src/config/examples.js (run \`npm run build\` first): ${e.message}`);
}

let STD = null;
try {
  ({ STD } = await import('../src/config/std.js'));
} catch (e) {
  fail(`T14: cannot import src/config/std.js (run \`npm run build\` first): ${e.message}`);
}

let REPO = null;
try {
  ({ REPO } = await import('../src/config/repo.js'));
} catch (e) {
  fail(`T15: cannot import src/config/repo.js (run \`npm run build\` first): ${e.message}`);
}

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
  // Strategy choice for en/zh mismatch (T07 checklist, "when one side is missing... pick one of the two strategies"):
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

// ---- T09 — homepage seven-section structure (PLAN §6; D2 no second content base; D9 no literal version) ----
const T09_SECTIONS = ['hero', 'glance', 'toolchain', 'quickstart', 'versions', 'status', 'footer'];
const homepages = [join(dist, 'index.html'), join(dist, 'zh', 'index.html')];
for (const file of homepages) {
  if (!existsSync(file)) { fail(`T09: missing homepage ${file}`); continue; }
  const html = readFileSync(file, 'utf8');
  // all seven sections present with exactly seven markers
  const marks = [...html.matchAll(/data-t09-section="([^"]+)"/g)].map((m) => m[1]);
  for (const s of T09_SECTIONS) if (!marks.includes(s)) fail(`T09: ${file} missing section ${s}`);
  if (marks.length !== T09_SECTIONS.length) fail(`T09: ${file} has ${marks.length} sections, expected 7`);
  // version strip: current + previous + all releases + status/bytecode
  if (!html.includes(`>${LATEST_DOCS_VERSION}<`)) fail(`T09: ${file} version band missing injected version`);
  if (!html.includes('data-t09-version="current"')) fail(`T09: ${file} missing current version card`);
  if (!html.includes('data-t09-version="previous"')) fail(`T09: ${file} missing previous version card`);
  if (!html.includes('/releases')) fail(`T09: ${file} missing all-releases link`);
  // the install command is injected from the build-time version (not a literal), and is copyable
  const installMatch = html.match(/data-t09-install[\s\S]*?<code class="t09-install-cmd">([^<]+)<\/code>/);
  if (!installMatch) fail(`T09: ${file} missing copyable install command`);
  else if (!installMatch[1].includes(`v${LATEST_DOCS_VERSION}`)) fail(`T09: ${file} install command missing injected v${LATEST_DOCS_VERSION}: ${installMatch[1]}`);
  // three-line commands
  if (!html.includes('data-t09-commands')) fail(`T09: ${file} missing quickstart commands`);
  // toolchain: nine phases + four standalone executables + inline SVG (no chart library)
  for (const stage of ['Lex', 'ASI', 'Parse', 'Resolve', 'Typeck', 'Lower', 'Codegen', 'Verify', 'Execute']) {
    if (!html.includes(`data-stage="${stage}"`)) fail(`T09: ${file} pipeline missing stage ${stage}`);
  }
  for (const tool of ['fleen-compiler', 'fleen-verify', 'fleen-vm', 'flint']) {
    if (!html.includes(`data-tool="${tool}"`)) fail(`T09: ${file} pipeline missing tool ${tool}`);
  }
  if (!/data-t09-pipeline[\s\S]*?<svg[\s\S]*?<\/svg>/.test(html)) fail(`T09: ${file} pipeline missing inline SVG`);
  // code blocks exist (from build-time injection)
  if (!html.includes('func fib')) fail(`T09: ${file} hero snippet (fib) missing`);
  if (!html.includes('data-t09-hero-code')) fail(`T09: ${file} hero code block missing`);
  // six footer items
  for (const label of ['CHANGELOG', 'License']) if (!html.includes(label)) fail(`T09: ${file} footer missing ${label}`);
}
// D9/T09: no literal version numbers (0.0.x) appear in the templates themselves; covers the homepage and the new T09 templates.
const t09SourceRoot = resolve(dirname(fileURLToPath(import.meta.url)), '..', 'src');
const t09Sources = [
  resolve(t09SourceRoot, 'components', 'Home.astro'),
  resolve(t09SourceRoot, 'pages', 'index.astro'),
  resolve(t09SourceRoot, 'pages', 'zh', 'index.astro'),
  ...['contribute', 'download', 'examples', 'play', 'releases', 'roadmap'].flatMap((p) => [
    resolve(t09SourceRoot, 'pages', `${p}.astro`),
    resolve(t09SourceRoot, 'pages', 'zh', `${p}.astro`),
  ]),
];
for (const src of t09Sources) {
  if (!existsSync(src)) { fail(`T09: source missing ${src}`); continue; }
  const txt = readFileSync(src, 'utf8');
  if (/\b0\.0\.\d+\b/.test(txt)) fail(`T09: literal version number in template ${src}`);
}
console.log(`T09: homepage seven-section structure verified on ${homepages.length} locales`);

// ---- T09: no horizontal scroll at 375px narrow (build-time assertion, D9 build-is-the-check) ----
const VIEWPORT_PAGES = [
  { name: 'home-en', path: '/' },
  { name: 'home-zh', path: '/zh/' },
];

const MIME = {
  '.html': 'text/html; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.mjs': 'text/javascript; charset=utf-8',
  '.svg': 'image/svg+xml',
  '.json': 'application/json; charset=utf-8',
  '.woff2': 'font/woff2',
  '.png': 'image/png',
  '.ico': 'image/x-icon',
  '.txt': 'text/plain; charset=utf-8',
  '.xml': 'application/xml; charset=utf-8',
};

function startStaticServer(rootDir) {
  return new Promise((resolveServer, reject) => {
    const server = createServer((req, res) => {
      const url = new URL(req.url || '/', 'http://127.0.0.1');
      let p = decodeURIComponent(url.pathname);
      if (p.endsWith('/')) p += 'index.html';
      const candidates = [
        join(rootDir, p.replace(/^\//, '')),
        join(rootDir, p.replace(/^\//, ''), 'index.html'),
      ];
      const file = candidates.find((c) => existsSync(c) && statSync(c).isFile());
      if (!file) {
        res.statusCode = 404;
        res.end('not found');
        return;
      }
      try {
        const body = readFileSync(file);
        res.setHeader('Content-Type', MIME[extname(file).toLowerCase()] || 'application/octet-stream');
        res.end(body);
      } catch (e) {
        res.statusCode = 500;
        res.end(String(e));
      }
    });
    server.listen(0, '127.0.0.1', () => resolveServer(server));
    server.on('error', reject);
  });
}

function findChrome() {
  const candidates = [
    process.env.CHROME_BIN,
    'google-chrome-stable',
    'google-chrome',
    'chromium-browser',
    'chromium',
    '/usr/bin/google-chrome-stable',
    '/usr/bin/google-chrome',
    '/usr/bin/chromium-browser',
    '/usr/bin/chromium',
  ].filter(Boolean);
  for (const c of candidates) {
    try {
      const p = spawnSyncWhich(c);
      if (p) return p;
    } catch {
      // ignore
    }
  }
  return null;
}

function spawnSyncWhich(cmd) {
  if (cmd.includes('/')) return existsSync(cmd) ? cmd : null;
  const r = spawnSync('which', [cmd], { encoding: 'utf8' });
  if (r.status === 0) {
    const out = r.stdout.trim().split('\n')[0];
    return out || null;
  }
  return null;
}

async function waitForDevtoolsUrl(proc, timeoutMs = 15000) {
  return await new Promise((resolveUrl, reject) => {
    let buf = '';
    const timer = setTimeout(() => reject(new Error('chrome DevTools URL timeout')), timeoutMs);
    const onData = (chunk) => {
      buf += String(chunk);
      const m = buf.match(/DevTools listening on (ws:\/\/[^\s]+)/);
      if (m) {
        clearTimeout(timer);
        proc.stderr.off('data', onData);
        proc.stdout.off('data', onData);
        resolveUrl(m[1]);
      }
    };
    proc.stderr.on('data', onData);
    proc.stdout.on('data', onData);
    proc.on('exit', (code) => {
      clearTimeout(timer);
      reject(new Error(`chrome exited early: ${code}\n${buf}`));
    });
  });
}

async function cdpSession(wsUrl) {
  const ws = new WebSocket(wsUrl);
  await new Promise((resolveOpen, reject) => {
    ws.addEventListener('open', resolveOpen, { once: true });
    ws.addEventListener('error', reject, { once: true });
  });
  let id = 0;
  const pending = new Map();
  ws.addEventListener('message', (ev) => {
    const msg = JSON.parse(String(ev.data));
    if (msg.id && pending.has(msg.id)) {
      const { resolve: res, reject: rej } = pending.get(msg.id);
      pending.delete(msg.id);
      if (msg.error) rej(new Error(msg.error.message || JSON.stringify(msg.error)));
      else res(msg.result);
    }
  });
  const send = (method, params = {}) => new Promise((res, rej) => {
    const msgId = ++id;
    pending.set(msgId, { resolve: res, reject: rej });
    ws.send(JSON.stringify({ id: msgId, method, params }));
  });
  const close = () => { try { ws.close(); } catch {} };
  return { send, close };
}


// ---- T10 — Fleen TextMate grammar + Shiki integration (D5, D9 assertion 4) ----
{
  const grammarPath = join(dist, '..', 'src', 'grammars', 'fleen.tmLanguage.json');
  if (!existsSync(grammarPath)) {
    fail('T10: generated grammar missing at src/grammars/fleen.tmLanguage.json (run npm run grammar)');
  } else {
    const grammar = JSON.parse(readFileSync(grammarPath, 'utf8'));
    const tokenRs = readFileSync(TOKEN_RS, 'utf8');
    const lexerKws = extractLexerKeywords(tokenRs);
    for (const err of validateGrammar(grammar, lexerKws)) fail(`T10 D9: ${err}`);
  }

  let fleenBlocks = 0;
  let highlightedFleenBlocks = 0;
  for (const file of htmlFiles) {
    const html = readFileSync(file, 'utf8');
    for (const m of html.matchAll(/<pre[^>]*data-language="fleen"[^>]*>[\s\S]*?<\/pre>/g)) {
      fleenBlocks += 1;
      const block = m[0];
      const colors = new Set([...block.matchAll(/style="--0:(#[0-9A-Fa-f]{6})/g)].map((x) => x[1].toLowerCase()));
      if (colors.size >= 2) highlightedFleenBlocks += 1;
    }
  }
  if (fleenBlocks === 0) fail('T10: no data-language="fleen" code blocks found in dist');
  if (highlightedFleenBlocks === 0) fail(`T10: found ${fleenBlocks} fleen blocks but none highlighted (all plaintext fallback)`);
  console.log(`T10: grammar validated against lexer; ${highlightedFleenBlocks}/${fleenBlocks} fleen blocks highlighted`);
}

// ---- T11 — download page /download (D2, D9) ----
{
  const t11FailuresBefore = failures;
  const downloadPages = [
    { file: join(dist, 'download', 'index.html'), locale: 'en', path: '/download/' },
    { file: join(dist, 'zh', 'download', 'index.html'), locale: 'zh', path: '/zh/download/' },
  ];
  const expectedTargets = TARGETS.map((t) => t.id);

  if (!DOWNLOAD || !Array.isArray(DOWNLOAD.artifacts)) {
    fail('T11: src/config/download.js missing DOWNLOAD.artifacts');
  } else {
    const ids = DOWNLOAD.artifacts.map((a) => a.target);
    if (JSON.stringify(ids) !== JSON.stringify(expectedTargets)) {
      fail(`T11: DOWNLOAD.targets mismatch: ${ids.join(', ')} !== ${expectedTargets.join(', ')}`);
    }
    if (DOWNLOAD.artifacts.length !== expectedTargets.length) {
      fail(`T11: expected ${expectedTargets.length} artifacts, got ${DOWNLOAD.artifacts.length}`);
    }
    if (DOWNLOAD.version !== LATEST_DOCS_VERSION) {
      fail(`T11: DOWNLOAD.version ${DOWNLOAD.version} != LATEST_DOCS_VERSION ${LATEST_DOCS_VERSION}`);
    }
    const stdOrder = ['FLINT_STD_PATH', '$FLINT_HOME/std/<version>/', 'embedded at compile time'];
    if (JSON.stringify(DOWNLOAD.stdResolution) !== JSON.stringify(stdOrder)) {
      fail(`T11: DOWNLOAD.stdResolution mismatch: ${JSON.stringify(DOWNLOAD.stdResolution)}`);
    }
  }

  const htmlEsc = (s) =>
    String(s).replace(/&/g, '&amp;').replace(/"/g, '&quot;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
  const includesRawOrEsc = (html, s) => html.includes(s) || html.includes(htmlEsc(s));

  for (const pg of downloadPages) {
    if (!existsSync(pg.file)) {
      fail(`T11: missing ${pg.path}`);
      continue;
    }
    const html = readFileSync(pg.file, 'utf8');
    if (!html.includes('data-t11-download')) fail(`T11: ${pg.path} missing data-t11-download marker`);
    for (const target of expectedTargets) {
      if (!html.includes(`data-t11-target="${target}"`)) fail(`T11: ${pg.path} missing target ${target}`);
    }
    // file names, sizes, SHA256, copyable download/verify commands (D2: all from the scan, never hand-written)
    for (const a of DOWNLOAD?.artifacts ?? []) {
      if (!html.includes(a.file)) fail(`T11: ${pg.path} missing artifact filename ${a.file}`);
      if (!html.includes(a.sha256)) fail(`T11: ${pg.path} missing sha256 for ${a.file}`);
      if (!/^[0-9a-f]{64}$/.test(a.sha256)) fail(`T11: bad sha256 format for ${a.file}: ${a.sha256}`);
      if (!html.includes(a.sizeHuman)) fail(`T11: ${pg.path} missing size ${a.sizeHuman} for ${a.file}`);
      if (!includesRawOrEsc(html, a.downloadCommand)) fail(`T11: ${pg.path} missing download command for ${a.file}`);
      if (!includesRawOrEsc(html, a.verifyCommand)) fail(`T11: ${pg.path} missing verify command for ${a.file}`);
    }
    // std resolution-order notes + a version mismatch is a hard error (D2/§7.7)
    for (const token of ['FLINT_STD_PATH', '$FLINT_HOME/std/<version>/', 'data-t11-hard-error']) {
      if (!includesRawOrEsc(html, token)) fail(`T11: ${pg.path} missing std/hard-error token: ${token}`);
    }
    const hardErrorText = pg.locale === 'zh' ? '版本不匹配是硬错误' : 'version mismatch is a hard error';
    if (!html.toLowerCase().includes(hardErrorText.toLowerCase())) {
      fail(`T11: ${pg.path} missing hard-error message: ${hardErrorText}`);
    }
    if (html.includes('data-t09-stub')) fail(`T11: ${pg.path} still marked as T09 stub`);
  }
  if (failures === t11FailuresBefore) {
    console.log(`T11: download page verified on ${downloadPages.length} locales, ${expectedTargets.length} targets`);
  }
}

// ---- T12 — release notes pages /releases and /releases/<version> (D2, D9) ----
{
  const t12FailuresBefore = failures;
  const listPages = [
    { file: join(dist, 'releases', 'index.html'), locale: 'en', path: '/releases/' },
    { file: join(dist, 'zh', 'releases', 'index.html'), locale: 'zh', path: '/zh/releases/' },
  ];
  const htmlEsc = (s) =>
    String(s).replace(/&/g, '&amp;').replace(/"/g, '&quot;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
  const includesRawOrEsc = (html, s) => html.includes(s) || html.includes(htmlEsc(s));

  if (!RELEASES || !Array.isArray(RELEASES.releases)) {
    fail('T12: src/config/releases.js missing RELEASES.releases');
  } else {
    const versions = RELEASES.releases.map((r) => r.version);
    const sorted = [...versions].sort((a, b) => {
      const pa = a.split('.').map(Number), pb = b.split('.').map(Number);
      for (let i = 0; i < 3; i += 1) if (pa[i] !== pb[i]) return pb[i] - pa[i];
      return 0;
    });
    if (JSON.stringify(versions) !== JSON.stringify(sorted)) {
      fail(`T12: releases not in descending version order: ${versions.join(', ')}`);
    }
    if (RELEASES.latest !== versions[0]) {
      fail(`T12: RELEASES.latest ${RELEASES.latest} != first release ${versions[0]}`);
    }

    for (const pg of listPages) {
      if (!existsSync(pg.file)) {
        fail(`T12: missing ${pg.path}`);
        continue;
      }
      const html = readFileSync(pg.file, 'utf8');
      if (!html.includes('data-t12-releases')) fail(`T12: ${pg.path} missing data-t12-releases marker`);
      if (html.includes('data-t09-stub')) fail(`T12: ${pg.path} still marked as T09 stub`);

      // Order in DOM: data-t12-release attributes appear in descending version order.
      const domOrder = [...html.matchAll(/data-t12-release="([^"]+)"/g)].map((m) => m[1]);
      if (JSON.stringify(domOrder) !== JSON.stringify(versions)) {
        fail(`T12: ${pg.path} release DOM order ${domOrder.join(',')} != ${versions.join(',')}`);
      }

      for (const r of RELEASES.releases) {
        if (!html.includes(`data-t12-release="${r.version}"`)) fail(`T12: ${pg.path} missing release ${r.version}`);
        if (!includesRawOrEsc(html, r.codename)) fail(`T12: ${pg.path} missing codename for ${r.version}`);
        if (!html.includes(r.emoji)) fail(`T12: ${pg.path} missing emoji for ${r.version}`);
        if (!html.includes(r.date)) fail(`T12: ${pg.path} missing date for ${r.version}`);
        if (!includesRawOrEsc(html, r.summary)) fail(`T12: ${pg.path} missing summary for ${r.version}`);

        // Breaking changes indicator
        const hasBreaking = r.breaking_changes.length > 0;
        const marker = `data-t12-release="${r.version}"`;
        const cardStart = html.indexOf(marker);
        // Find the next card or end of list to scope the check
        const nextCard = html.indexOf('data-t12-release="', cardStart + marker.length);
        const cardHtml = cardStart >= 0 ? html.slice(cardStart, nextCard >= 0 ? nextCard : cardStart + 4000) : '';
        if (hasBreaking) {
          if (!cardHtml.includes('data-t12-breaking="yes"')) fail(`T12: ${pg.path} ${r.version} missing breaking=yes indicator`);
        } else {
          if (!cardHtml.includes('data-t12-breaking="no"')) fail(`T12: ${pg.path} ${r.version} missing breaking=no indicator`);
        }

        // Status badge: planned/implemented get badge, released must not.
        if (r.status === 'released') {
          if (cardHtml.includes('data-t12-status-badge=')) fail(`T12: ${pg.path} ${r.version} released must not have status badge`);
        } else {
          if (!cardHtml.includes(`data-t12-status-badge="${r.status}"`)) fail(`T12: ${pg.path} ${r.version} missing status badge ${r.status}`);
        }
      }
    }

    // Detail pages
    for (const r of RELEASES.releases) {
      for (const loc of [{ locale: 'en', base: '/releases/' }, { locale: 'zh', base: '/zh/releases/' }]) {
        const path = `${loc.base}${r.version}/`;
        const file = join(dist, path.replace(/^\//, ''), 'index.html');
        if (!existsSync(file)) {
          fail(`T12: missing detail page ${path}`);
          continue;
        }
        const html = readFileSync(file, 'utf8');
        if (!html.includes('data-t12-detail')) fail(`T12: ${path} missing data-t12-detail`);
        if (!html.includes(`data-t12-release="${r.version}"`)) fail(`T12: ${path} missing release marker`);
        if (html.includes('data-t09-stub')) fail(`T12: ${path} still marked as T09 stub`);

        // Renders RELEASE_NOTES.md content (demoted headings) - spot check key tokens.
        if (!html.includes('data-t12-notes')) fail(`T12: ${path} missing notes container`);
        // Check a stable token from rendered notes (codename appears in title in most releases)
        if (!includesRawOrEsc(html, r.codename)) fail(`T12: ${path} missing codename in detail`);

        // Appended structured fields: breaking changes, bytecode version, artifact count.
        if (!html.includes('data-t12-structured')) fail(`T12: ${path} missing structured section`);
        if (!html.includes('data-t12-field="bytecode"')) fail(`T12: ${path} missing bytecode field`);
        if (!html.includes(`>v${r.bytecode_version}<`)) fail(`T12: ${path} missing bytecode version v${r.bytecode_version}`);
        if (!html.includes('data-t12-field="artifact-count"')) fail(`T12: ${path} missing artifact-count field`);
        if (!html.includes(`>${r.artifact_count}<`)) fail(`T12: ${path} missing artifact count ${r.artifact_count}`);

        if (r.breaking_changes.length === 0) {
          if (!html.includes('data-t12-breaking="none"')) fail(`T12: ${path} missing breaking=none`);
        } else {
          if (!html.includes('data-t12-breaking="yes"')) fail(`T12: ${path} missing breaking=yes`);
          for (const bc of r.breaking_changes) {
            if (!includesRawOrEsc(html, bc.item)) fail(`T12: ${path} missing breaking change item: ${bc.item.slice(0, 40)}`);
          }
        }

        // Structured data JSON-LD (D9 SEO requirement).
        if (!html.includes('application/ld+json')) fail(`T12: ${path} missing JSON-LD`);
        if (!html.includes(r.version)) fail(`T12: ${path} missing version in page`);
        // Check JSON-LD contains softwareVersion
        const ldMatch = html.match(/<script[^>]*type="application\/ld\+json"[^>]*>([\s\S]*?)<\/script>/);
        if (!ldMatch) {
          fail(`T12: ${path} cannot extract JSON-LD`);
        } else {
          try {
            const ld = JSON.parse(ldMatch[1]);
            const ldStr = JSON.stringify(ld);
            if (!ldStr.includes(r.version)) fail(`T12: ${path} JSON-LD missing version ${r.version}`);
            if (!ldStr.includes(r.date)) fail(`T12: ${path} JSON-LD missing date ${r.date}`);
          } catch (e) {
            fail(`T12: ${path} invalid JSON-LD: ${e.message}`);
          }
        }
      }
    }
  }
  if (failures === t12FailuresBefore) {
    const n = RELEASES?.releases?.length ?? 0;
    console.log(`T12: releases verified on 2 list pages + ${n * 2} detail pages`);
  }
}

// ---- T13 — examples library /examples (D2, D8) ----
{
  const t13FailuresBefore = failures;
  const listPages = [
    { file: join(dist, 'examples', 'index.html'), locale: 'en', path: '/examples/' },
    { file: join(dist, 'zh', 'examples', 'index.html'), locale: 'zh', path: '/zh/examples/' },
  ];
  const htmlEsc = (s) =>
    String(s).replace(/&/g, '&amp;').replace(/"/g, '&quot;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
  const includesRawOrEsc = (html, s) => html.includes(s) || html.includes(htmlEsc(s));

  if (!EXAMPLES || !Array.isArray(EXAMPLES.groups)) {
    fail('T13: src/config/examples.js missing EXAMPLES.groups');
  } else {
    const all = EXAMPLES.groups.flatMap((g) => g.examples);
    const versions = EXAMPLES.groups.map((g) => g.version);
    if (EXAMPLES.total !== all.length) fail(`T13: EXAMPLES.total ${EXAMPLES.total} != ${all.length}`);
    if (!EXAMPLES.featured || EXAMPLES.featured.version !== '0.0.11' || EXAMPLES.featured.name !== 'tour') {
      fail(`T13: featured must be 0.0.11/tour, got ${JSON.stringify(EXAMPLES.featured)}`);
    }

    for (const pg of listPages) {
      if (!existsSync(pg.file)) { fail(`T13: missing ${pg.path}`); continue; }
      const html = readFileSync(pg.file, 'utf8');
      if (!html.includes('data-t13-examples')) fail(`T13: ${pg.path} missing data-t13-examples marker`);
      if (html.includes('data-t09-stub')) fail(`T13: ${pg.path} still marked as T09 stub`);
      if (!html.includes('data-t13-featured="0.0.11/tour"')) fail(`T13: ${pg.path} missing featured 0.0.11/tour`);
      for (const v of versions) {
        if (!html.includes(`data-t13-version-group="${v}"`)) fail(`T13: ${pg.path} missing version group ${v}`);
      }
      for (const e of all) {
        const marker = `data-t13-example="${e.version}/${e.name}"`;
        if (!html.includes(marker)) fail(`T13: ${pg.path} missing example ${e.version}/${e.name}`);
      }
      // D8 warning present for multi-file tour on list
      if (!html.includes('data-t13-multifile-warning')) fail(`T13: ${pg.path} missing multi-file warning marker`);
    }

    for (const e of all) {
      for (const loc of [{ base: '/examples/' }, { base: '/zh/examples/' }]) {
        const path = `${loc.base}${e.version}/${e.name}/`;
        const file = join(dist, path.replace(/^\//, ''), 'index.html');
        if (!existsSync(file)) { fail(`T13: missing detail page ${path}`); continue; }
        const html = readFileSync(file, 'utf8');
        if (!html.includes('data-t13-detail')) fail(`T13: ${path} missing data-t13-detail`);
        if (!html.includes(`data-t13-kind="${e.kind}"`)) fail(`T13: ${path} missing kind ${e.kind}`);
        if (html.includes('data-t09-stub')) fail(`T13: ${path} still marked as T09 stub`);

        if (e.kind === 'file') {
          if (!html.includes('data-t13-source')) fail(`T13: ${path} missing line-numbered source`);
          // Line numbers: at least " 1 | " or "1 | "
          if (!/1\s*\|\s*/.test(html)) fail(`T13: ${path} missing source line numbers`);
          if (!html.includes('data-t13-open-playground')) fail(`T13: ${path} missing open-in-playground link (PLAN §7.5)`);
        }
        if (e.kind === 'project') {
          if (!html.includes('data-t13-multifile-warning')) fail(`T13: ${path} missing D8 multi-file warning`);
          if (!html.includes('flint.toml')) fail(`T13: ${path} missing flint.toml`);
          if (!html.includes('data-t13-src-tree')) fail(`T13: ${path} missing src/ tree`);
          if (!html.includes('data-t13-cross-module')) fail(`T13: ${path} missing cross-module snippet`);
          // D8 exact warning text intent
          const hasProjectWarning = html.includes('--project') && (html.includes('flint run') || includesRawOrEsc(html, 'flint run'));
          if (!hasProjectWarning) fail(`T13: ${path} missing --project/flint run warning`);
        }

        // Expected output or explicit none marker
        const hasExpected = html.includes('data-t13-expected="stdout"') || html.includes('data-t13-expected="error"');
        const hasNone = html.includes('data-t13-expected="none"');
        if (!hasExpected && !hasNone) fail(`T13: ${path} missing expected output section`);

        // E2E expected link when present
        if (e.e2e?.expectedPath) {
          if (!html.includes('data-t13-e2e-expected')) fail(`T13: ${path} missing e2e expected link`);
          if (!html.includes(e.e2e.expectedPath)) fail(`T13: ${path} missing e2e expected path ${e.e2e.expectedPath}`);
        }
      }
    }

    // Featured tour specific checks (ticket T13)
    const tour = all.find((e) => e.version === '0.0.11' && e.name === 'tour');
    if (!tour) {
      fail('T13: 0.0.11/tour not found in config');
    } else {
      for (const loc of ['/examples/0.0.11/tour/', '/zh/examples/0.0.11/tour/']) {
        const html = readFileSync(join(dist, loc.replace(/^\//, ''), 'index.html'), 'utf8');
        if (!html.includes('data-t13-flint-toml')) fail(`T13: ${loc} missing flint.toml section`);
        if (!html.includes('data-t13-src-tree')) fail(`T13: ${loc} missing src/ tree section`);
        if (!html.includes('data-t13-cross-module')) fail(`T13: ${loc} missing cross-module snippet section`);
        if (!html.includes('data-t13-multifile-warning')) fail(`T13: ${loc} missing D8 warning`);
      }
    }
  }
  if (failures === t13FailuresBefore) {
    const n = EXAMPLES?.total ?? 0;
    console.log(`T13: examples verified on 2 list pages + ${n * 2} detail pages`);
  }
}

async function assertNoHorizontalScrollAt375() {
  const chrome = findChrome();
  if (!chrome) {
    fail('T09: no headless Chrome/Chromium found for 375px viewport assertion');
    return;
  }
  const server = await startStaticServer(dist);
  const port = server.address().port;
  const userDataDir = mkdtempSync(join(tmpdir(), 't09-chrome-'));
  const proc = spawn(chrome, [
    '--headless=new',
    '--no-sandbox',
    '--disable-gpu',
    '--hide-scrollbars',
    '--remote-debugging-port=0',
    `--user-data-dir=${userDataDir}`,
    'about:blank',
  ], { stdio: ['ignore', 'pipe', 'pipe'] });

  try {
    const browserWsUrl = await waitForDevtoolsUrl(proc);
    const devtoolsPort = new URL(browserWsUrl).port;
    let pageWsUrl = browserWsUrl;
    try {
      const res = await fetch(`http://127.0.0.1:${devtoolsPort}/json/new?${encodeURIComponent('about:blank')}`, { method: 'PUT' });
      if (res.ok) {
        const info = await res.json();
        if (info.webSocketDebuggerUrl) pageWsUrl = info.webSocketDebuggerUrl;
      }
    } catch {
      // fall back to browser ws url
    }
    const cdp = await cdpSession(pageWsUrl);
    try {
      await cdp.send('Page.enable');
      await cdp.send('Runtime.enable');
      for (const pg of VIEWPORT_PAGES) {
        await cdp.send('Emulation.setDeviceMetricsOverride', {
          width: 375,
          height: 800,
          deviceScaleFactor: 1,
          mobile: true,
        });
        const url = `http://127.0.0.1:${port}${pg.path}`;
        await cdp.send('Page.navigate', { url });
        // wait for load
        await new Promise((r) => setTimeout(r, 1500));
        const { result } = await cdp.send('Runtime.evaluate', {
          expression: `(() => {
            const de = document.documentElement;
            const b = document.body;
            return JSON.stringify({
              clientWidth: de.clientWidth,
              scrollWidth: de.scrollWidth,
              bodyScrollWidth: b ? b.scrollWidth : -1,
              scrollX: window.scrollX,
            });
          })()`,
          returnByValue: true,
        });
        const m = JSON.parse(result.value);
        if (m.clientWidth !== 375) {
          fail(`T09: ${pg.name} viewport width ${m.clientWidth}, expected 375`);
        }
        if (m.scrollWidth > m.clientWidth) {
          fail(`T09: ${pg.name} horizontal scroll at 375px: scrollWidth=${m.scrollWidth} clientWidth=${m.clientWidth}`);
        }
        if (m.bodyScrollWidth > m.clientWidth) {
          fail(`T09: ${pg.name} body horizontal scroll at 375px: bodyScrollWidth=${m.bodyScrollWidth} clientWidth=${m.clientWidth}`);
        }
        if (m.scrollX !== 0) {
          fail(`T09: ${pg.name} scrollX=${m.scrollX} at 375px`);
        }
      }
      console.log(`T09: 375px no-horizontal-scroll verified on ${VIEWPORT_PAGES.length} locale homepages`);
    } finally {
      cdp.close();
    }
  } finally {
    try { proc.kill('SIGKILL'); } catch {}
    await new Promise((r) => server.close(r));
    rmSync(userDataDir, { recursive: true, force: true });
  }
}

await assertNoHorizontalScrollAt375();

// ---- T16 — playground P1 + wasm executor skeleton (D7, D8) ----
{
  // /play pages exist, not stubs, have playground blocks + timeout acceptance case.
  for (const rel of ['play/index.html', 'zh/play/index.html']) {
    const pg = join(dist, rel);
    if (!existsSync(pg)) { fail(`T16: missing ${rel}`); continue; }
    const html = readFileSync(pg, 'utf8');
    if (html.includes('data-t09-stub')) fail(`T16: ${rel} still marked as T09 stub`);
    if (!html.includes('data-playground')) fail(`T16: ${rel} missing data-playground`);
    if (!html.includes('data-playground-run')) fail(`T16: ${rel} missing run button`);
    if (!html.includes('data-playground-output')) fail(`T16: ${rel} missing output area`);
    if (!html.includes('/playground/playground.js')) fail(`T16: ${rel} missing playground client script`);
    if (!html.includes('while true')) fail(`T16: ${rel} missing while-true acceptance case`);
    if (!html.includes('data-t16-playground="infiniteLoop"')) fail(`T16: ${rel} missing infiniteLoop acceptance block`);
  }

  // Homepage P1: at least 3 fixed snippets with run->output (D8 P1).
  for (const rel of ['index.html', 'zh/index.html']) {
    const html = readFileSync(join(dist, rel), 'utf8');
    const runs = html.match(/data-playground-run/g) || [];
    if (runs.length < 3) fail(`T16: ${rel} expected >=3 playground run buttons, got ${runs.length}`);
    if (!html.includes('data-playground-output')) fail(`T16: ${rel} missing playground output area`);
    if (!html.includes('/playground/playground.js')) fail(`T16: ${rel} missing playground client script`);
  }

  // Worker + wasm artifacts in dist (D7: Web Worker, wasm, no network fetch).
  for (const rel of [
    'playground/playground.js',
    'playground/worker.js',
    'playground/pkg/fleen_wasm.js',
    'playground/pkg/fleen_wasm_bg.wasm',
  ]) {
    if (!existsSync(join(dist, rel))) fail(`T16: missing dist/${rel}`);
  }
  const playgroundJs = readFileSync(join(dist, 'playground/playground.js'), 'utf8');
  if (!playgroundJs.includes('2000')) fail('T16: playground client missing 2s timeout');
  if (!playgroundJs.includes('terminate')) fail('T16: playground client missing worker.terminate()');
  if (!playgroundJs.includes('new Worker')) fail('T16: playground client missing Web Worker creation');
  const workerJs = readFileSync(join(dist, 'playground/worker.js'), 'utf8');
  if (!workerJs.includes('fleen_wasm')) fail('T16: worker missing wasm import');
  if (!workerJs.includes("postMessage")) fail('T16: worker missing postMessage');
  console.log('T16: playground P1 pages, worker, wasm artifacts, and timeout guard verified');

  // ---- T17 — /play P2: editor + diagnostics + presets ----
  const t17Play = ['play/index.html', 'zh/play/index.html'].map((rel) =>
    readFileSync(join(dist, rel), 'utf8'),
  );
  for (const html of t17Play) {
    if (!html.includes('data-t17-play')) fail('T17: /play missing data-t17-play container');
    if (!html.includes('data-t17-editor')) fail('T17: /play missing editor textarea');
    if (!html.includes('data-t17-run')) fail('T17: /play missing run button');
    if (!html.includes('data-t17-output')) fail('T17: /play missing output area');
    if (!html.includes('data-t17-diags')) fail('T17: /play missing diagnostics panel');
    if (!html.includes('data-t17-presets')) fail('T17: /play missing preset examples dropdown');
    if (!html.includes('data-t17-import-hint')) fail('T17: /play missing import hint');
    if (!html.includes('data-t17-local-note')) fail('T17: /play missing "local only" notice');
  }
  const t17Js = readFileSync(join(dist, 'playground/playground.js'), 'utf8');
  if (!t17Js.includes('data-t17-editor')) fail('T17: playground.js missing editor wiring');
  if (!t17Js.includes('diagnostics')) fail('T17: playground.js missing diagnostics field');
  if (!t17Js.includes('renderDiagnostics')) fail('T17: playground.js missing renderDiagnostics');
  if (!t17Js.includes('#code=')) fail('T17: playground.js missing URL hash code sharing');
  const t17Worker = readFileSync(join(dist, 'playground/worker.js'), 'utf8');
  if (!t17Worker.includes('diagnostics')) fail('T17: worker.js missing diagnostics passthrough');
  // wasm RunOutput type definition must expose diagnostics
  const t17Dts = readFileSync(join(dist, 'playground/pkg/fleen_wasm.d.ts'), 'utf8');
  if (!t17Dts.includes('diagnostics')) fail('T17: fleen_wasm.d.ts missing diagnostics accessor');
  console.log('T17: /play P2 editor, diagnostics, presets, and worker verified');

  // ---- T18 — /play P3: multi-file project + share hash ----
  for (const html of t17Play) {
    if (!html.includes('data-t18-filebar')) fail('T18: /play missing file bar');
    if (!html.includes('data-t18-tabs')) fail('T18: /play missing file tabs container');
    if (!html.includes('data-t18-add')) fail('T18: /play missing add-file button');
    if (!html.includes('data-files=')) fail('T18: /play missing multi-file preset');
  }
  if (!t17Js.includes('run_project')) fail('T18: playground.js missing run_project dispatch');
  if (!t17Js.includes('wirePlayP3')) fail('T18: playground.js missing file-manager wiring');
  if (!t17Js.includes('#p=')) fail('T18: playground.js missing project share hash');
  if (!t17Worker.includes('run_project')) fail('T18: worker.js missing run_project dispatch');
  if (!t17Dts.includes('run_project')) fail('T18: fleen_wasm.d.ts missing run_project');
  console.log('T18: multi-file project UI, share hash, and worker verified');
}

// ---- T14 — std reference /docs/std (PLAN §7.3, D2) ----
{
  const t14FailuresBefore = failures;
  if (!STD) {
    fail('T14: src/config/std.js not generated');
  } else {
    if (typeof STD.version !== 'string' || !/^\d+\.\d+\.\d+$/.test(STD.version)) {
      fail(`T14: STD.version missing or malformed: ${STD.version}`);
    }
    if (!Array.isArray(STD.modules) || STD.modules.length !== 10) {
      fail(`T14: expected 10 std modules, got ${STD.modules?.length ?? 'null'}`);
    } else {
      const expectedModules = ['io', 'str', 'num', 'arr', 'collection', 'os', 'time', 'async', 'concurrent', 'map'];
      for (const name of expectedModules) {
        const mod = STD.modules.find((m) => m.name === name);
        if (!mod) fail(`T14: missing std module '${name}'`);
        else if (mod.items.length === 0) fail(`T14: std.${name} has zero exports`);
      }
      // verify every export's added_in is either null (baseline) or a legal version number
      for (const mod of STD.modules) {
        for (const item of mod.items) {
          if (item.added_in !== null && !/^\d+\.\d+\.\d+$/.test(item.added_in)) {
            fail(`T14: std.${mod.name}.${item.name} has invalid added_in: ${item.added_in}`);
          }
        }
      }
    }

    // verify the HTML page exists and carries the data-t14-std marker
    const t14Pages = [
      'docs/std/index.html',
      'zh/docs/std/index.html',
      'docs/std/io/index.html',
      'docs/std/str/index.html',
      'docs/std/num/index.html',
      'docs/std/arr/index.html',
      'docs/std/collection/index.html',
      'docs/std/os/index.html',
      'docs/std/time/index.html',
      'docs/std/async/index.html',
      'docs/std/concurrent/index.html',
      'docs/std/map/index.html',
      'zh/docs/std/io/index.html',
      'zh/docs/std/str/index.html',
      'zh/docs/std/map/index.html',
    ];
    for (const rel of t14Pages) {
      const pg = join(dist, rel);
      if (!existsSync(pg)) { fail(`T14: missing ${rel}`); continue; }
      const html = readFileSync(pg, 'utf8');
      if (!html.includes('data-t14-std')) fail(`T14: ${rel} missing data-t14-std marker`);
      if (html.includes('data-t09-stub')) fail(`T14: ${rel} still marked as T09 stub`);
    }

    // the sidebar should contain a /docs/std entry
    const sidebarSrc = join(dirname(fileURLToPath(import.meta.url)), '..', 'src', 'config', 'sidebar.js');
    if (existsSync(sidebarSrc)) {
      const sidebarContent = readFileSync(sidebarSrc, 'utf8');
      if (!sidebarContent.includes('/docs/std')) fail('T14: sidebar.js missing /docs/std entry');
      if (!sidebarContent.includes('标准库参考')) fail('T14: sidebar.js missing 标准库参考 zh label');
    }
  }

  if (failures > t14FailuresBefore) fail('T14: some std reference checks failed');
  else console.log('T14: std reference data + 15 HTML pages + sidebar entry verified');
}

if (failures > 0) {
  console.error(`\n${failures} check(s) failed`);
  process.exit(1);
}
console.log(`OK: ${htmlFiles.length} static page(s), all local links resolve`);
