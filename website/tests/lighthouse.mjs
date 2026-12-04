// T19: Lighthouse runner — 4 categories (performance / accessibility /
// best-practices / SEO) on a docs page and the homepage, over the built site
// served locally. Results asserted >= 95 and printed as a summary for the
// ticket note. Runs against localhost only — no tracking (D10).
//
// Lighthouse 13 connects to Chrome over a raw CDP websocket (it needs a
// `--remote-debugging-port` chrome, not a puppeteer page). We spawn chromium
// ourselves, reserve a debugging port, and hand the port to lighthouse.
import { spawn, spawnSync } from 'node:child_process';
import { createServer } from 'node:http';
import { readFileSync, existsSync, statSync, mkdtempSync, rmSync } from 'node:fs';
import { join, extname, dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { tmpdir } from 'node:os';
import lighthouse from 'lighthouse';

const WEBSITE = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const DIST = join(WEBSITE, 'dist');
// Chrome discovery: prefer CHROME_BIN, then the usual linux names/paths.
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
const CHROME = findChrome();
if (!CHROME) {
  console.error('no headless Chrome/Chromium found (set CHROME_BIN or install google-chrome-stable)');
  process.exit(2);
}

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

const server = createServer((req, res) => {
  let p = join(DIST, decodeURIComponent(req.url.split('?')[0]));
  if (existsSync(p) && statSync(p).isDirectory()) p = join(p, 'index.html');
  if (!existsSync(p)) {
    res.writeHead(404);
    res.end('not found');
    return;
  }
  res.writeHead(200, { 'content-type': MIME[extname(p)] ?? 'application/octet-stream' });
  res.end(readFileSync(p));
});
await new Promise(r => server.listen(0, '127.0.0.1', r));
const serverPort = server.address().port;

// Chromium spawns with --remote-debugging-port=0; parse the chosen port from
// its stderr ("DevTools listening on ws://127.0.0.1:PORT/...").
const userDataDir = mkdtempSync(join(tmpdir(), 't19-lh-'));
const chromeProc = spawn(CHROME, [
  '--headless=new',
  '--no-sandbox',
  '--disable-gpu',
  '--hide-scrollbars',
  '--remote-debugging-port=0',
  `--user-data-dir=${userDataDir}`,
  'about:blank',
], { stdio: ['ignore', 'ignore', 'pipe'] });

const cdpPort = await new Promise((res, rej) => {
  let buf = '';
  const timer = setTimeout(() => rej(new Error('chrome DevTools URL timeout')), 15000);
  chromeProc.stderr.on('data', chunk => {
    buf += String(chunk);
    const m = buf.match(/DevTools listening on ws:\/\/127\.0\.0\.1:(\d+)/);
    if (m) {
      clearTimeout(timer);
      chromeProc.stderr.removeAllListeners('data');
      res(Number(m[1]));
    }
  });
});

const PAGES = [
  { name: 'docs-chapter (/docs/04-types/)', path: '/docs/04-types/' },
  { name: 'home (/)', path: '/' },
];

let failures = 0;
for (const pg of PAGES) {
  const url = `http://127.0.0.1:${serverPort}${pg.path}`;
  const result = await lighthouse(
    url,
    {
      port: cdpPort,
      onlyCategories: ['performance', 'accessibility', 'best-practices', 'seo'],
      output: 'json',
      disableStorageReset: false,
    },
    { extends: 'lighthouse:default' },
  );
  const lhr = result.lhr;
  const cats = lhr.categories;
  const scores = {
    performance: cats.performance.score,
    accessibility: cats.accessibility.score,
    'best-practices': cats['best-practices'].score,
    seo: cats.seo.score,
  };
  const fmt = Object.entries(scores)
    .map(([k, v]) => `${k}=${v === null ? 'n/a' : Math.round(v * 100)}`)
    .join(' ');
  console.log(`${pg.name}: ${fmt}`);
  for (const [k, v] of Object.entries(scores)) {
    if (v === null || v < 0.95) {
      failures++;
      console.error(`   FAIL: ${k} scored ${v} < 0.95`);
    }
  }
  // Top failing audits, for the ticket note.
  const failedAudits = Object.values(lhr.audits)
    .filter(a => a.score !== null && a.score < 1 && a.scoreDisplayMode !== 'manual')
    .sort((a, b) => (a.score ?? 1) - (b.score ?? 1))
    .slice(0, 10);
  for (const a of failedAudits) {
    console.log(`   ! ${a.id}: ${a.displayValue ?? ''} ${a.title}`);
  }
}

chromeProc.kill('SIGKILL');
await new Promise(r => server.close(r));
rmSync(userDataDir, { recursive: true, force: true });

if (failures > 0) {
  console.error(`\nFAIL: ${failures} category score(s) below 95`);
  process.exit(1);
}
console.log('\nOK: all 4 Lighthouse categories >= 95 on both pages');
