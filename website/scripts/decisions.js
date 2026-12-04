// T19 — 决策交叉链接的数据层（PLAN §11/§12 M4, D2, D9）。
//
// 解析 docs/<版本>/PLAN.md 里的决策标题 `### D<n> — <title>`，为每条决策派生
// 它在 GitHub 上渲染后的锚点，建成一张注册表。语言参考章节里的
// `<!-- decision: <版本> D<n> -->` 标记（T19 在 build-docs.js 里重写为链接）按
// 这张注册表解析目标 URL；目标不存在即构建失败（D9）。
//
// 为什么目标是 GitHub blob：docs/<版本>/PLAN.md 不由站点渲染（站点只渲染
// lang_docs/，D2），因此决策正文的“真身”是仓库里的 PLAN.md。链到 GitHub blob
// 锚点既满足“指向对应决策”，又不引入第二份内容基线（与 T15 贡献页同一口径）。
// 锚点由标题在盘上派生并对照 PLAN.md 原文校验，避免手抄锚点漂移。
//
// D2：只读 docs/<版本>/PLAN.md，不改写文案。零第三方依赖。
import { readdirSync, existsSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { resolve, dirname } from 'node:path';
import { readUtf8, VERSION_RE, semverDesc } from './lib/repo.js';

const LABEL = 'T19';
const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..');

// GitHub 自动锚点算法：小写；去掉**非词字符**（保留 unicode 字母/数字/标记 + 下划线 + 连字符 +
// 空格），空格 → 连字符。关键：`—` / `…` / `?` 这类是**标点/符号**，即使非 ASCII 也被删
// （所以 `D1 — …` → `d1--…`，em-dash 两侧各一个空格各成一个连字符）；而 CJK 是字母，被保留。
// 决策标题常含 `**bold**` / 反引号，先剥离行内 Markdown 标记。
export function githubAnchor(heading) {
  const text = heading
    .replace(/`/g, '') // 行内代码
    .replace(/\*\*/g, '') // 粗体
    .replace(/\*/g, '') // 斜体
    .trim()
    .toLowerCase();
  return text
    .split('')
    .filter((ch) => /[\p{L}\p{N}\p{M}_ -]/u.test(ch)) // unicode 字母/数字/标记 + 下划线 + 空格 + 连字符
    .join('')
    .replace(/ /g, '-');
}

// 解析单个 PLAN.md 的决策标题，返回 [{ d, title, anchor }]。
// 两种历史标题格式都接受：新版 `### D<n> — Title`（em-dash）与旧版
// `### D<n>: Title` / `### D<n> — Title?`（冒号）。两者锚点都由 `D<n> Title` 派生。
export function decisionsInPlan(planMd, version, label = LABEL) {
  const out = [];
  const re = /^###\s+D(\d+)\s*[—:\-]\s*(.+)$/gm;
  for (const m of planMd.matchAll(re)) {
    const d = Number(m[1]);
    const title = m[2].trim();
    out.push({ d, title, anchor: githubAnchor(`D${d} ${title}`) });
  }
  if (out.length === 0) {
    throw new Error(`${label}: docs/${version}/PLAN.md has no "### D<n>" decision headings`);
  }
  return out;
}

// 构建整张注册表：{ versions: { <version>: { decisions: [...], planPath, planAnchorBase } },
//                    flat: Map key "<version>:D<n>" -> decision }。
// 锚点在盘上校验：把派生锚点与同 PLAN 里其它标题的锚点比对，重名即失败（GitHub 遇重名会加 -1 后缀，
// 这里直接拒绝重名，保证链接唯一可点）。
export function buildDecisions(opts = {}) {
  const root = opts.root ?? ROOT;
  const docsDir = join(root, 'docs');
  const versions = readdirSync(docsDir, { withFileTypes: true })
    .filter((e) => e.isDirectory() && VERSION_RE.test(e.name))
    .map((e) => e.name)
    .filter((v) => existsSync(join(docsDir, v, 'PLAN.md')))
    .sort(semverDesc);
  if (versions.length === 0) {
    throw new Error(`${LABEL}: no docs/<version>/PLAN.md found under ${docsDir}`);
  }

  const byVersion = {};
  const flat = new Map();
  for (const version of versions) {
    const planPath = join(docsDir, version, 'PLAN.md');
    const planMd = readUtf8(planPath, LABEL);
    const decisions = decisionsInPlan(planMd, version);
    // 唯一性：同一版本内锚点不得重名（否则 GitHub 会加 -1，链接会指偏）。
    const seen = new Set();
    for (const dec of decisions) {
      if (seen.has(dec.anchor)) {
        throw new Error(`${LABEL}: docs/${version}/PLAN.md duplicate decision anchor #${dec.anchor}`);
      }
      seen.add(dec.anchor);
      const key = `${version}:D${dec.d}`;
      if (flat.has(key)) {
        throw new Error(`${LABEL}: duplicate decision key ${key}`);
      }
      flat.set(key, { version, d: dec.d, title: dec.title, anchor: dec.anchor });
    }
    byVersion[version] = { decisions, planPath: `docs/${version}/PLAN.md` };
  }
  return { byVersion, flat, versions };
}

// 解析语言参考里的 decision 标记 `<!-- decision: 0.0.7 D1 -->`（或 `D1 D2` 多条）。
// 返回 { keys: ["0.0.7:D1", ...], raw: "<!-- decision: 0.0.7 D1 -->" } 或 null。
export function parseDecisionMarker(comment) {
  const m = comment.match(/decision:\s*(.+?)\s*-->/);
  if (!m) return null;
  const keys = [];
  const re = /(\d+\.\d+\.\d+)\s+D(\d+)/g;
  for (const k of m[1].matchAll(re)) keys.push(`${k[1]}:D${k[2]}`);
  return keys.length > 0 ? { keys } : null;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const { byVersion, flat, versions } = buildDecisions();
  console.log(`T19 OK: decisions registry — ${versions.length} version PLAN(s), ${flat.size} decision(s)`);
  for (const v of versions) {
    console.log(`  ${v}: ${byVersion[v].decisions.length} decision(s)`);
  }
}
