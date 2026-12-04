// T19 — 链接与锚点检查（含 /zh/ 镜像与旧版本路径）。接入 `npm test`，坏链即失败（PLAN §11, D9）。
//
// 覆盖 static-output.mjs 的既有 local-link 检查之上的“锚点”部分：
//   1. 每个 HTML 里的 href/src 目标文件必须存在于 dist/（static-output.mjs 已查，这里独立重查以便单独跑）；
//   2. 每个带 `#fragment` 的本地链接，fragment 必须命中目标页里真实存在的 id / 命名锚点；
//   3. 跨页锚点（例如 /docs/01-x#section）与 /zh/ 镜像、旧版本页一视同仁——构建产物里的 id 全集即真相。
//
// 策略：先把 dist/ 全部 HTML 读进内存，抽出每个文件的目标 id 集合；再遍历所有链接逐条校验。
// 零第三方依赖；纯 node:test。
import { test } from 'node:test';
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import assert from 'node:assert/strict';

const TESTS_DIR = dirname(fileURLToPath(import.meta.url));
const WEBSITE = dirname(TESTS_DIR); // tests/ 的上一级即 website/

function collectHtml(dir, out = []) {
  for (const e of readdirSync(dir, { withFileTypes: true })) {
    const p = join(dir, e.name);
    if (e.isDirectory()) collectHtml(p, out);
    else if (e.name.endsWith('.html')) out.push(p);
  }
  return out;
}

// dist 存在则直接用；否则提示先 build（测试约定：先 `npm run build` 再 `npm run test-static`）。
let dist;
try {
  dist = join(WEBSITE, 'dist');
} catch {
  console.error('T19 link-anchors: dist/ not found — run `npm run build` first');
  process.exit(1);
}

const htmlFiles = collectHtml(dist);
assert.ok(htmlFiles.length > 0, 'T19: no HTML files under dist/');

// dist 相对路径 -> 该页目标 id 集合（GitHub/Astro 的 heading id、EC 块 id、命名锚点）。
const targets = new Map(); // relPath -> Set(id)
for (const f of htmlFiles) {
  const html = readFileSync(f, 'utf8');
  const ids = new Set();
  for (const [, id] of html.matchAll(/\bid="([^"]+)"/g)) ids.add(id);
  for (const [, name] of html.matchAll(/\bname="([^"]+)"/g)) ids.add(name); // 命名锚点（a name=）
  targets.set(f, ids);
}

const external = /^(https?:)?\/\//;
const broken = [];

for (const f of htmlFiles) {
  const html = readFileSync(f, 'utf8');
  const selfIds = targets.get(f);
  const pageIds = new Set(selfIds);
  // Starlight 惯例：`#_top` 指页顶（Astro 给 body/h1 注入；无对应 id 时视为有效页顶锚点）。
  pageIds.add('_top');

  for (const [, , url] of html.matchAll(/\b(href|src)="([^"]*)"/g)) {
    if (external.test(url) || url.startsWith('mailto:')) continue;
    // Playground 链接的 `#code=…` 片段是 JS 运行时读取的**查询参数**（不是页面锚点），目标页无对应
    // id，豁免；其余 `/play#<页内锚点>` 仍照常校验。
    if (url.includes('/play#code=') || url.includes('/play?') && url.includes('#code=')) continue;
    const hashIdx = url.indexOf('#');
    const fragment = hashIdx >= 0 ? url.slice(hashIdx + 1) : '';
    const path = hashIdx >= 0 ? url.slice(0, hashIdx) : url;
    const rel = path.replace(/^\//, '');

    // 解析目标文件：空 path（纯 #frag）→ 自身；否则 dist/rel 或 dist/rel/index.html。
    let targetFile = null;
    if (rel === '') {
      targetFile = f; // 同页锚点
    } else {
      const direct = join(dist, rel);
      const asIndex = join(direct, 'index.html');
      if (htmlFiles.includes(direct)) targetFile = direct;
      else if (statSync(direct, { throwIfNoEntry: false })?.isDirectory() && htmlFiles.includes(asIndex)) targetFile = asIndex;
      else if (statSync(direct, { throwIfNoEntry: false })?.isFile()) {
        // 非 HTML 资源（css/js/svg/xml/字体…）：文件存在即可，无锚点概念。
        if (fragment === '') continue;
        broken.push(`${f}: asset link ${url} carries a fragment`);
        continue;
      }
    }
    if (!targetFile) {
      broken.push(`${f}: unresolvable link target ${url}`);
      continue;
    }
    if (fragment === '') continue; // 无锚点，文件存在即通过
    // 目标 id 必须存在于目标页（或该页是同页且 _top 特例）。
    const ids = targetFile === f ? pageIds : new Set([...targets.get(targetFile), '_top']);
    if (!ids.has(fragment)) broken.push(`${f}: broken anchor ${url} (target ${targetFile} lacks id="${fragment}")`);
  }
}

test('T19: no broken internal links or anchors in dist/', () => {
  assert.deepEqual(broken, [], `broken links/anchors:\n${broken.join('\n')}`);
});
