// T19 — link and anchor checks (including /zh/ mirrors and old-version paths). Wired into `npm test`; a bad link fails (PLAN §11, D9).
//
// Covers the "anchor" part beyond static-output.mjs's existing local-link checks:
//   1. every href/src target file in each HTML must exist under dist/ (static-output.mjs already checks; re-checked here independently so it can run standalone);
//   2. for every local link with a `#fragment`, the fragment must hit a real id / named anchor on the target page;
//   3. cross-page anchors (e.g. /docs/01-x#section) are treated the same as /zh/ mirrors and old-version pages — the full set of ids in the build output is the truth.
//
// Strategy: first read all HTML under dist/ into memory and extract each file's target id set; then walk every link and validate one by one.
// Zero third-party deps; plain node:test.
import { test } from 'node:test';
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';

const TESTS_DIR = dirname(fileURLToPath(import.meta.url));
const WEBSITE = dirname(TESTS_DIR); // the parent of tests/ is website/

function collectHtml(dir, out = []) {
  for (const e of readdirSync(dir, { withFileTypes: true })) {
    const p = join(dir, e.name);
    if (e.isDirectory()) collectHtml(p, out);
    else if (e.name.endsWith('.html')) out.push(p);
  }
  return out;
}

// Use dist/ as-is if it exists; otherwise prompt to build first (test convention: `npm run build` before `npm run test-static`).
let dist;
try {
  dist = join(WEBSITE, 'dist');
} catch {
  console.error('T19 link-anchors: dist/ not found — run `npm run build` first');
  process.exit(1);
}

const htmlFiles = collectHtml(dist);
assert.ok(htmlFiles.length > 0, 'T19: no HTML files under dist/');

// dist-relative path → that page's target id set (GitHub/Astro heading ids, EC block ids, named anchors).
const targets = new Map(); // relPath -> Set(id)
for (const f of htmlFiles) {
  const html = readFileSync(f, 'utf8');
  const ids = new Set();
  for (const [, id] of html.matchAll(/\bid="([^"]+)"/g)) ids.add(id);
  for (const [, name] of html.matchAll(/\bname="([^"]+)"/g)) ids.add(name); // named anchors (a name=)
  targets.set(f, ids);
}

const external = /^(https?:)?\/\//;
const broken = [];

for (const f of htmlFiles) {
  const html = readFileSync(f, 'utf8');
  const selfIds = targets.get(f);
  const pageIds = new Set(selfIds);
  // Starlight convention: `#_top` means the top of the page (Astro injects it on body/h1; without a matching id it counts as a valid top anchor).
  pageIds.add('_top');

  for (const [, , url] of html.matchAll(/\b(href|src)="([^"]*)"/g)) {
    if (external.test(url) || url.startsWith('mailto:')) continue;
    // A Playground link's `#code=...` fragment is a **query parameter** read at JS runtime (not a page anchor); the target page has no
    // matching id, so it is exempted; other `/play#<in-page anchor>` links are validated as usual.
    if (url.includes('/play#code=') || url.includes('/play?') && url.includes('#code=')) continue;
    const hashIdx = url.indexOf('#');
    const fragment = hashIdx >= 0 ? url.slice(hashIdx + 1) : '';
    const path = hashIdx >= 0 ? url.slice(0, hashIdx) : url;
    const rel = path.replace(/^\//, '');

    // Resolve the target file: an empty path (pure #frag) → itself; otherwise dist/rel or dist/rel/index.html.
    let targetFile = null;
    if (rel === '') {
      targetFile = f; // same-page anchor
    } else {
      const direct = join(dist, rel);
      const asIndex = join(direct, 'index.html');
      if (htmlFiles.includes(direct)) targetFile = direct;
      else if (statSync(direct, { throwIfNoEntry: false })?.isDirectory() && htmlFiles.includes(asIndex)) targetFile = asIndex;
      else if (statSync(direct, { throwIfNoEntry: false })?.isFile()) {
        // non-HTML assets (css/js/svg/xml/fonts...): file existence is enough; there is no anchor concept.
        if (fragment === '') continue;
        broken.push(`${f}: asset link ${url} carries a fragment`);
        continue;
      }
    }
    if (!targetFile) {
      broken.push(`${f}: unresolvable link target ${url}`);
      continue;
    }
    if (fragment === '') continue; // no anchor; file existence passes
    // The target id must exist on the target page (or the page is the same page and _top is the special case).
    const ids = targetFile === f ? pageIds : new Set([...targets.get(targetFile), '_top']);
    if (!ids.has(fragment)) broken.push(`${f}: broken anchor ${url} (target ${targetFile} lacks id="${fragment}")`);
  }
}

test('T19: no broken internal links or anchors in dist/', () => {
  assert.deepEqual(broken, [], `broken links/anchors:\n${broken.join('\n')}`);
});
