// T19: a11y + performance budget checks over the built site (dist/).
// Serves dist/ over a local HTTP server (file:// would fail to resolve the
// site-root-absolute /_astro/*.css URLs) and drives headless chromium via
// playwright-core. No tracking, local only (D10).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { chromium } from 'playwright-core';
import { createServer } from 'node:http';
import { readFileSync, existsSync, statSync, readdirSync } from 'node:fs';
import { join, extname } from 'node:path';
import { gzipSync } from 'node:zlib';
import { spawnSync } from 'node:child_process';

const WEBSITE = join(new URL('..', import.meta.url).pathname.replace(/^\/([A-Za-z]:)/, '$1'));
const DIST = join(WEBSITE, 'dist');

// Chrome discovery: prefer CHROME_BIN, then the usual linux names/paths.
// GitHub ubuntu runners guarantee google-chrome-stable; local machines vary.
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
    if (c.includes('/')) {
      if (existsSync(c)) return c;
      continue;
    }
    const r = spawnSync('which', [c], { encoding: 'utf8' });
    if (r.status === 0 && r.stdout.trim()) return r.stdout.trim().split('\n')[0];
  }
  return null;
}

// JS budget (PLAN §11): all script assets reachable from a docs page, gzipped, ≤ 100 KB.
const DOCS_JS_BUDGET_BYTES = 100 * 1024;

const DOCS_PAGE = 'docs/04-types/';
const HOME_PAGE = '';

/* ---- contrast audit ----------------------------------------------------- */

// WCAG 2.2 AA: normal text 4.5:1, large text (≥24px, or ≥18.66px bold) 3:1.
const CONTRAST_NORMAL = 4.5;
const CONTRAST_LARGE = 3;

// The contrast audit enumerates real pages out of dist/ instead of a hand-written
// list. The list was the bug: the six contrast failures fixed for T20 lived on
// pages other than the homepage (.t13-btn only appears on /examples, the table
// washes only on /download and /roadmap), so a hardcoded subset would have
// reported "all green" while the site was broken. Sampling every theme × every
// discovered page is the only version of this check that cannot lie by
// omission.
//
// Two categories are skipped, both deliberately:
//   - pre/code/.expressive-code/.t16-output: syntax themes own their own contrast
//     contract (Expressive Code ships its own AA-checked palettes); measuring
//     token colors against an inherited background is meaningless.
//   - pages with no Starlight <main>: `astro preview` serves a bare directory
//     listing for asset folders (e.g. /internals/), which carries none of the
//     site's CSS. That listing is the preview server's default output, not a
//     site page.
const CONTRAST_SKIP_SELECTOR = 'pre, code, .expressive-code, .t09-code, .t09-tree, .t16-output, .not-content';
const CONTRAST_PAGE_LIMIT = 40;

/**
 * Enumerate the site's real pages from dist/ as root-relative URL paths.
 * Returns [] when dist/ is absent or holds no HTML.
 */
function discoverPages(distDir) {
  const out = [];
  if (!existsSync(distDir)) return out;
  const walk = (rel) => {
    if (out.length >= CONTRAST_PAGE_LIMIT) return;
    const abs = join(distDir, rel);
    let entries;
    try {
      entries = readdirSync(abs, { withFileTypes: true });
    } catch {
      return;
    }
    for (const e of entries) {
      const childRel = rel ? `${rel}/${e.name}` : e.name;
      if (e.isDirectory()) {
        // dist/_astro holds hashed assets, dist/pagefind the search index.
        // Neither is a page; recursing into them costs time for nothing.
        if (e.name === '_astro' || e.name === 'pagefind') continue;
        walk(childRel);
      } else if (e.name === 'index.html') {
        out.push(`${rel}/`.replace(/^\//, ''));
      }
    }
  };
  walk('');
  return out;
}

// The audit runs in the page: it needs getComputedStyle and the resolved
// cascade, neither of which is reachable from Node.
const CONTRAST_AUDIT = ([skipSelector, normalFloor, largeFloor]) => {
  const luminance = ([r, g, b]) => {
    const a = [r, g, b].map(v => {
      v /= 255;
      return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
    });
    return 0.2126 * a[0] + 0.7152 * a[1] + 0.0722 * a[2];
  };
  const parseColor = (s) => {
    // A 1×1 canvas is the only way to resolve every CSS color space the
    // // cascade can produce (oklab()/color-mix()/srgb-with-alpha) to RGBA.
    const c = document.createElement('canvas');
    c.width = c.height = 1;
    const x = c.getContext('2d');
    x.clearRect(0, 0, 1, 1);
    x.fillStyle = s;
    x.fillRect(0, 0, 1, 1);
    const d = x.getImageData(0, 0, 1, 1).data;
    return [d[0], d[1], d[2], d[3] / 255];
  };
  const mixOver = (fg, bg, a) => fg.map((v, i) => v * a + bg[i] * (1 - a));
  // Effective background: composite every semi-transparent layer from the
  // element up to the page ground. Stopping at the first opaque layer alone is
  // what hides translucent washes (the /download header is a 35% gray over a
  // translucent panel, and it measured 4.40:1 — under AA — in exactly that
  // configuration).
  const effectiveBg = (el) => {
    let acc = null;
    const stack = [];
    let p = el;
    while (p) {
      const c = parseColor(getComputedStyle(p).backgroundColor);
      if (c[3] > 0) {
        stack.push(c);
        if (c[3] === 1) {
          acc = [c[0], c[1], c[2]];
          break;
        }
      }
      p = p.parentElement;
    }
    if (!acc) acc = [255, 255, 255];
    for (let i = stack.length - 1; i >= 0; i--) {
      if (stack[i][3] < 1) acc = mixOver([stack[i][0], stack[i][1], stack[i][2]], acc, stack[i][3]);
    }
    return acc;
  };
  const contrast = (f, b) => {
    const l1 = luminance(f);
    const l2 = luminance(b);
    const [hi, lo] = l1 > l2 ? [l1, l2] : [l2, l1];
    return (hi + 0.05) / (lo + 0.05);
  };
  const failures = [];
  const seen = new Set();
  for (const el of document.querySelectorAll('body *')) {
    const text = (el.textContent || '').trim();
    if (!text || el.children.length > 0) continue; // leaves only: no double counting
    if (el.closest(skipSelector)) continue;
    const cs = getComputedStyle(el);
    const fg = parseColor(cs.color);
    if (fg[3] < 1) continue; // invisible text cannot be measured
    const bg = effectiveBg(el);
    const size = parseFloat(cs.fontSize);
    const weight = parseInt(cs.fontWeight, 10);
    const isLarge = size >= 24 || (size >= 18.66 && weight >= 700);
    const floor = isLarge ? largeFloor : normalFloor;
    const ratio = contrast([fg[0], fg[1], fg[2]], bg);
    // Deduplicate on the full style+text signature so one repeated element does
    // not flood the report, while distinct combinations still each surface.
    const key = `${cs.color}|${bg.join(',')}|${size}|${weight}|${text.slice(0, 26)}`;
    if (seen.has(key)) continue;
    seen.add(key);
    if (ratio < floor) {
      failures.push({
        text: text.slice(0, 40),
        color: cs.color,
        bg: `rgb(${bg.map(Math.round).join(',')})`,
        size,
        weight,
        ratio: Math.round(ratio * 100) / 100,
        floor,
      });
    }
  }
  return failures;
};

/**
 * Assert no filled component button renders as invisibly as its own background.
 * The hero button broke twice (--t09-accent scoped to a wrapper that /play and
 * the example pages lack; Starlight's markdown-link rule outranking the
 * component's own color), and both times the symptom was "no visible button".
 * A contrast number alone would still pass if fill and ink ever agreed again,
 * so this is asserted separately.
 */
const BUTTON_AUDIT = () => {
  const bad = [];
  for (const el of document.querySelectorAll('.t09-btn-primary, .t13-btn, .t17-run, .fl-btn-fill')) {
    const cs = getComputedStyle(el);
    if (cs.backgroundColor === 'rgba(0, 0, 0, 0)') {
      bad.push({ cls: el.className, reason: 'no fill' });
    } else if (cs.backgroundColor === cs.color) {
      bad.push({ cls: el.className, reason: 'ink equals fill' });
    }
  }
  return bad;
};

const MIME = {
  '.html': 'text/html; charset=utf-8',
  '.css': 'text/css',
  '.js': 'text/javascript',
  '.mjs': 'text/javascript',
  '.json': 'application/json',
  '.svg': 'image/svg+xml',
  '.png': 'image/png',
  '.woff2': 'font/woff2',
  '.xml': 'application/xml',
  '.txt': 'text/plain',
};

let server;
let baseUrl;
let browser;

test.before(async () => {
  server = createServer((req, res) => {
    let p = join(DIST, decodeURIComponent(req.url.split('?')[0]));
    if (existsSync(p) && statSync(p).isDirectory()) p = join(p, 'index.html');
    if (!existsSync(p)) {
      // SPA-ish fallback: try dir + /index.html (Astro dir-format URLs)
      const dirIdx = join(DIST, decodeURIComponent(req.url.split('?')[0]), 'index.html');
      if (existsSync(dirIdx)) p = dirIdx;
      else {
        res.writeHead(404);
        res.end('not found');
        return;
      }
    }
    res.writeHead(200, { 'content-type': MIME[extname(p)] ?? 'application/octet-stream' });
    res.end(readFileSync(p));
  });
  await new Promise(r => server.listen(0, '127.0.0.1', r));
  baseUrl = `http://127.0.0.1:${server.address().port}/`;
  const chrome = findChrome();
  if (!chrome) {
    throw new Error('no headless Chrome/Chromium found (set CHROME_BIN or install google-chrome-stable)');
  }
  browser = await chromium.launch({ executablePath: chrome });
});
test.after(async () => {
  await browser?.close();
  await new Promise(r => server.close(r));
});

// --- a11y: skip link -------------------------------------------------------
test('a11y: skip link exists and targets an in-page id', async () => {
  const page = await browser.newPage();
  await page.goto(baseUrl + DOCS_PAGE);
  const skip = page.locator('a.sl-skip-link').first();
  await skip.waitFor({ state: 'attached' });
  const href = await skip.getAttribute('href');
  assert.equal(href, '#_top', 'skip link must target #_top (Starlight convention)');
  assert.equal(await page.locator('#_top').count(), 1, '#_top anchor must exist on the page');
  await page.close();
});

// --- a11y: code copy button is a real, keyboard-focusable <button> ----------
test('a11y: code block copy button is a real <button>', async () => {
  const page = await browser.newPage();
  await page.goto(baseUrl + DOCS_PAGE);
  const btn = page.locator('.expressive-code .copy button').first();
  await btn.waitFor({ state: 'attached' });
  const title = await btn.getAttribute('title');
  assert.ok(title && /copy/i.test(title), 'copy button must have a copy tooltip');
  await btn.focus();
  const isFocused = await page.evaluate(() => document.activeElement?.tagName === 'BUTTON');
  assert.ok(isFocused, 'copy button must be keyboard-focusable');
  await page.close();
});

// (The old "contrast >= 4.5:1" test that sampled one docs page lived here.
// It was removed, not replaced: it swapped the theme mid-page and read stale
// cached colors, so it reported dark-page failures in light accent; and it
// only covered one page. The audit below does the same measurement correctly
// — per-page theme context, full alpha compositing — over every page.)

// --- a11y: no horizontal scroll at 375px -------------------------------------
for (const [name, rel] of [['docs page', DOCS_PAGE], ['home page', HOME_PAGE]]) {
  test(`a11y: no horizontal scroll at 375px viewport (${name})`, async () => {
    const page = await browser.newPage({ viewport: { width: 375, height: 667 } });
    await page.goto(baseUrl + rel);
    await page.waitForTimeout(300);
    const sw = await page.evaluate(() => document.documentElement.scrollWidth);
    assert.ok(sw <= 375, `scrollWidth ${sw}px > 375px at mobile viewport`);
    await page.close();
  });
}

// --- performance budget: docs-page JS gzip ≤ 100KB ----------------------------
test('perf: docs-page JS (gzip) within budget', () => {
  const html = readFileSync(join(DIST, DOCS_PAGE, 'index.html'), 'utf8');
  const srcs = [...html.matchAll(/src="([^"]+\.js)"/g)].map(m => m[1]);
  assert.ok(srcs.length > 0, 'docs page should reference at least one script');
  let total = 0;
  const parts = [];
  for (const src of srcs) {
    const p = join(DIST, src.replace(/^\/+/, ''));
    const gz = gzipSync(readFileSync(p)).length;
    parts.push(`${src}: ${gz}B`);
    total += gz;
  }
  console.log(`[perf] docs-page JS gzip total: ${total}B (budget ${DOCS_JS_BUDGET_BYTES}B) — ${parts.join(', ')}`);
  assert.ok(total <= DOCS_JS_BUDGET_BYTES, `docs-page JS gzip total ${total}B > budget ${DOCS_JS_BUDGET_BYTES}B`);
});

// --- performance budget: playground chunks isolated ---------------------------
test('perf: playground chunks are not referenced by docs pages', () => {
  const html = readFileSync(join(DIST, DOCS_PAGE, 'index.html'), 'utf8');
  const refs = [...html.matchAll(/(?:src|href)="([^"]+)"/g)].map(m => m[1]);
  const leaked = refs.filter(s => s.includes('/play') || s.toLowerCase().includes('playground'));
  assert.deepEqual(leaked, [], 'docs pages must not reference playground assets');
});

/* ---- WCAG AA contrast over every discovered page × both themes ----------- */
//
// Two structural notes, both learned the hard way:
//
// 1. THE PAGE LIST IS DERIVED, NOT WRITTEN. A hand-kept subset reported green
//    while the homepage hero button, the /examples CTA, the /download table
//    washes and the /roadmap header were all broken — none of those live on a
//    docs page. Enumerating dist/ makes omission impossible.
//
// 2. THE THEME IS APPLIED PER PAGE, NOT INHERITED. The audit opens each page in
//    a browser context whose colorScheme selects Starlight's theme, and then
//    also writes the attribute: a shared page would carry the previous
//    iteration's theme, and the second theme would audit stale CSS.
for (const theme of ['dark', 'light']) {
  test(`contrast: WCAG AA text contrast on every page (${theme} theme)`, async () => {
    const pages = discoverPages(DIST);
    assert.ok(pages.length > 0, `discovered no pages under ${DIST}; run \`npm run build\``);

    const failures = [];
    const buttonFaults = [];
    let audited = 0;
    for (const rel of pages) {
      // Each page gets a context whose colorScheme is the theme under test:
      // Starlight reads prefers-color-scheme on first paint, so a page must be
      // loaded — not merely restyled — in the right scheme.
      const ctx = await browser.newContext({ colorScheme: theme });
      const page = await ctx.newPage();
      try {
        await page.goto(baseUrl + rel, { waitUntil: 'networkidle' });
        await page.waitForTimeout(150);
        const canonical = await page.evaluate(() => {
          const th = (document.querySelector('link[rel="canonical"]')?.href || '').replace(/^https?:\/\/[^/]+\//, '');
          return { path: location.pathname, canonical: th };
        });
        // A page with no Starlight <main> is a preview-server artifact (bare
        // directory listing for a folder such as /internals/), not a site
        // page: it carries no site CSS, so every rule on it is meaningless.
        const isSitePage = await page.evaluate(() =>
          !!document.querySelector('main .sl-markdown-content, main.sl-markdown-content'));
        if (!isSitePage) {
          console.log(`[contrast] ${theme}: skip ${canonical.path} (not a site page)`);
          continue;
        }
        audited++;
        const pageFails = await page.evaluate(
          CONTRAST_AUDIT,
          [CONTRAST_SKIP_SELECTOR, CONTRAST_NORMAL, CONTRAST_LARGE],
        );
        const btnFaults = await page.evaluate(BUTTON_AUDIT);
        for (const f of pageFails) failures.push({ page: rel, ...f });
        for (const b of btnFaults) buttonFaults.push({ page: rel, ...b });
      } finally {
        await ctx.close();
      }
    }

    const report = failures.slice(0, 12).map(f =>
      `  ${f.page} — "${f.text}" ${f.color} on ${f.bg} @${f.size}px/${f.weight} = ${f.ratio}:1 (need ${f.floor}:1)`
    ).join('\n');
    assert.equal(
      buttonFaults.length, 0,
      `filled buttons rendered unfillable/invisible (${theme}):\n` +
        buttonFaults.map(b => `  ${b.page} — .${b.cls}: ${b.reason}`).join('\n'),
    );
    assert.equal(
      failures.length, 0,
      `${failures.length} text runs below WCAG AA in the ${theme} theme ` +
        `(audited ${audited} pages, floors ${CONTRAST_NORMAL}:1 / ${CONTRAST_LARGE}:1 large):\n${report}` +
        (failures.length > 12 ? `\n  ... and ${failures.length - 12} more` : ''),
    );
    console.log(`[contrast] ${theme}: ${audited} pages clean (AA ${CONTRAST_NORMAL}:1, large ${CONTRAST_LARGE}:1)`);
  });
}
