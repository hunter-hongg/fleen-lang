// T19: a11y + performance budget checks over the built site (dist/).
// Serves dist/ over a local HTTP server (file:// would fail to resolve the
// site-root-absolute /_astro/*.css URLs) and drives headless chromium via
// playwright-core. No tracking, local only (D10).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { chromium } from 'playwright-core';
import { createServer } from 'node:http';
import { readFileSync, existsSync, statSync } from 'node:fs';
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

// --- a11y: contrast ≥ 4.5:1 in both themes ----------------------------------
// Colors are resolved inside the browser via canvas fillStyle (handles oklch /
// color-mix) so the checker works regardless of the CSS color format used.
function luminance(r, g, b) {
  const a = [r, g, b].map(v => {
    v /= 255;
    return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * a[0] + 0.7152 * a[1] + 0.0722 * a[2];
}

function contrast(fg, bg) {
  const l1 = luminance(...fg);
  const l2 = luminance(...bg);
  const [hi, lo] = l1 > l2 ? [l1, l2] : [l2, l1];
  return (hi + 0.05) / (lo + 0.05);
}

const toRgb = `(() => {
  const cv = document.createElement('canvas');
  cv.width = cv.height = 1;
  const cx = cv.getContext('2d');
  return s => {
    cx.clearRect(0, 0, 1, 1);
    cx.fillStyle = s;
    cx.fillRect(0, 0, 1, 1);
    const d = cx.getImageData(0, 0, 1, 1).data;
    return [d[0], d[1], d[2], d[3]];
  };
})()`;

// Simpler: do the entire contrast computation in-page, return failures.
for (const theme of ['dark', 'light']) {
  test(`a11y: text contrast >= 4.5:1 computed in-page (${theme})`, async () => {
    const page = await browser.newPage();
    await page.goto(baseUrl + DOCS_PAGE);
    await page.evaluate(t => {
      localStorage.setItem('starlight-theme', t);
      document.documentElement.setAttribute('data-theme', t);
    }, theme);
    const result = await page.evaluate(([toRgbSrc]) => {
      const toRgb = eval(toRgbSrc);
      const lum = ([r, g, b]) => {
        const a = [r, g, b].map(v => {
          v /= 255;
          return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
        });
        return 0.2126 * a[0] + 0.7152 * a[1] + 0.0722 * a[2];
      };
      const ratio = (fg, bg) => {
        const l1 = lum(fg);
        const l2 = lum(bg);
        const [hi, lo] = l1 > l2 ? [l1, l2] : [l2, l1];
        return (hi + 0.05) / (lo + 0.05);
      };
      const mainBgRaw = getComputedStyle(document.body).backgroundColor;
      const failures = [];
      let checked = 0;
      const samples = [
        ...document.querySelectorAll(
          'main p, main h1, main h2, main h3, main li, main td, main th, main code, main a'
        ),
      ].slice(0, 300);
      for (const el of samples) {
        if (!el.textContent.trim()) continue;
        const cs = getComputedStyle(el);
        let bg = cs.backgroundColor;
        if (bg === 'rgba(0, 0, 0, 0)' || bg === 'transparent') bg = mainBgRaw;
        const f = toRgb(cs.color);
        const b = toRgb(bg);
        if (f[3] === 0 || b[3] === 0) continue;
        const r = ratio(f.slice(0, 3), b.slice(0, 3));
        checked++;
        if (r < 4.5) failures.push(`${el.tagName}: ${r.toFixed(2)}:1 (fg=${cs.color}, bg=${bg}, text="${el.textContent.trim().slice(0, 30)}")`);
      }
      return { checked, failures };
    }, [toRgb]);
    assert.ok(result.checked > 50, `only ${result.checked} pairs measured`);
    assert.deepEqual(result.failures, [], `contrast failures:\n  ${result.failures.join('\n  ')}`);
    await page.close();
  });
}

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
