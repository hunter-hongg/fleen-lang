// T15 — build-time data layer for the /roadmap page (PLAN §7.8, D2, D9).
//
// D2: timeline facts come from release/<version>/meta.json (the T03 hand-written scope)
// and release/<version>/RELEASE_NOTES.md; whether docs/<version>/PLAN.md exists is a
// fact check (present → the link works; missing → an honest "no PLAN.md on disk" note).
// D9: all versions/facts come from the repo; a missing RELEASE_NOTES.md or a meta
// field shape mismatch fails the build. No dates are hard-coded; the post-0.1.0
// trio (Generics / Operator overloading / FFI) is only labeled "0.1.0 or later",
// with no date (PLAN §7.8).
//
// Outputs `src/config/roadmap.js` + `src/config/repo.js` (generated, gitignored).
// repo.js: the contribute page's repo links (repoUrl + the version of the latest
// TICKETS.md), emitted once by the same data layer.
import { dirname, join, resolve } from 'node:path';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import {
  VERSION_RE,
  semverDesc,
  readUtf8 as readUtf8Shared,
  readRepoUrl as readRepoUrlShared,
  listReleaseVersionDirs,
} from './lib/repo.js';
import { validateMeta } from './releases.js';

export { VERSION_RE, semverDesc };

const LABEL = 'T15';

export const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..'); // fleen repo root
const WEBSITE_DIR = resolve(dirname(fileURLToPath(import.meta.url)), '..'); // website/

// Timeline node: one per release directory.
// With meta.json (T03 scope, 0.0.4+) → facts come from meta.json (validated against the same source as T12).
// Without meta.json (0.0.1–0.0.3 exempt) → facts come from the RELEASE_NOTES.md H1 line
// convention `## <version> — <codename> (<YYYY-MM-DD>) <emoji>`; missing fails the build (D9).
// A version with a release/ directory and RELEASE_NOTES.md is released (status = released).
const NOTES_H1 = /^##\s+(\d+\.\d+\.\d+)\s+—\s+([^(]+?)\s*\((\d{4}-\d{2}-\d{2})\)\s*(\S{1,8})?\s*$/;

// The single construction point for timeline nodes: the meta.json branch and the
// RELEASE_NOTES H1 branch share one shape (the same 11-field type is never hand-built twice).
function buildNode({ version, codename, emoji, date, status, summary, breakingChanges = [], hasMeta }) {
  return {
    version,
    codename,
    emoji,
    date,
    status,
    summary,
    breaking_changes: breakingChanges,
    has_breaking_changes: breakingChanges.length > 0,
    has_meta: hasMeta,
  };
}

export function nodeFromNotes(versionDir, md) {
  const lines = md.split('\n');
  const headingIdx = lines.findIndex((l) => l.startsWith('## '));
  if (headingIdx < 0) throw new Error(`${LABEL}: ${versionDir}/RELEASE_NOTES.md missing its "## " heading`);
  const m = NOTES_H1.exec(lines[headingIdx]);
  if (!m) {
    throw new Error(`${LABEL}: ${versionDir}/RELEASE_NOTES.md heading not parseable: ${lines[headingIdx]}`);
  }
  const [, v, codename, date, emoji] = m;
  if (v !== versionDir) throw new Error(`${LABEL}: ${versionDir} notes heading says ${v}`);
  // Summary: the first non-empty paragraph line right after the H1 (blank lines skipped; if the next section comes first there is no intro paragraph).
  let summary = '';
  for (let i = headingIdx + 1; i < lines.length; i += 1) {
    const l = lines[i].trim();
    if (l === '') continue;
    if (/^#{1,6}\s/.test(l)) break;
    summary = l.replace(/\*\*/g, '').replace(/`/g, '');
    break;
  }
  return buildNode({
    version: versionDir,
    codename: codename.trim(),
    emoji: (emoji || '').trim(),
    date,
    status: 'released',
    summary,
    hasMeta: false,
  });
}

export function readRoadmap(opts = {}) {
  const root = opts.root ?? ROOT;
  const versions = listReleaseVersionDirs(root, LABEL);
  const nodes = [];
  for (const versionDir of versions) {
    const metaPath = join(root, 'release', versionDir, 'meta.json');
    const notesPath = join(root, 'release', versionDir, 'RELEASE_NOTES.md');
    if (!existsSync(notesPath)) throw new Error(`${LABEL}: missing ${versionDir}/RELEASE_NOTES.md`);
    const node = existsSync(metaPath)
      ? (() => {
          const meta = validateMeta(JSON.parse(readUtf8Shared(metaPath, LABEL)), versionDir);
          return buildNode({
            version: meta.version,
            codename: meta.codename,
            emoji: meta.emoji,
            date: meta.date,
            status: meta.status,
            summary: meta.summary,
            breakingChanges: meta.breaking_changes,
            hasMeta: true,
          });
        })()
      : nodeFromNotes(versionDir, readUtf8Shared(notesPath, LABEL));
    node.plan_exists = existsSync(join(root, 'docs', versionDir, 'PLAN.md'));
    nodes.push(node);
  }
  // 时间线旧 → 新：semverDesc 比较器在 a<b 时返回负值（T12 的降序用法），反转 (b,a) 即升序。
  return nodes.sort((a, b) => semverDesc(b.version, a.version));
}

// 诚实现状（0.1.0 PLAN §0.1）：Generics / Operator overloading 需要 abstraction
// machinery，已从历史上的 "0.1.0" label 移到 0.1.1；FFI 排在 0.1.1 之后。
// 0.1.0 本身是 feature-completion（tuples / map write / string escapes /
// channel close+select）。三件套只标 "0.1.1 之后"，不给日期。
export const POST_011 = [
  { name: 'Generics', item: 'user-defined type constructors with unconstrained parameters' },
  { name: 'Operator overloading', item: 'operator overloading for user-defined types' },
  { name: 'FFI', item: 'foreign function interface' },
];

export function buildRoadmap(opts = {}) {
  const root = opts.root ?? ROOT;
  const websiteDir = opts.websiteDir ?? WEBSITE_DIR;
  const repoUrl = readRepoUrlShared(root, LABEL);
  const nodes = readRoadmap(opts);
  if (nodes.length === 0) throw new Error(`${LABEL}: no release versions found under release/`);

  // meta.json 覆盖起点：首个带 meta 的节点版本（当前 0.0.4）。供页面文案引用，
  // 不手写进模板（T15 review）。
  const metaSince = nodes.find((n) => n.has_meta).version;

  const data = {
    nodes,
    repoUrl,
    post010: POST_011,
    metaSince,
    // 时间线第一个节点 = 最新版本（升序）。latest / era 由此推导，不写死。
    latest: nodes[nodes.length - 1].version,
    era: `${nodes[nodes.length - 1].version.split('.').slice(0, 2).join('.')}.x`,
  };

  const outPath = opts.outPath ?? join(websiteDir, 'src', 'config', 'roadmap.js');
  mkdirSync(dirname(outPath), { recursive: true });
  writeFileSync(outPath, `// Auto-generated by scripts/roadmap.js (T15). Do not edit by hand.\nexport const ROADMAP = ${JSON.stringify(data, null, 2)};\n`);

  // Contribute-page entry points (src/config/repo.js): repo URL + the version holding the latest TICKETS.md (the tail node of the timeline).
  const repoConfig = {
    repoUrl,
    ticketsVersion: nodes[nodes.length - 1].version,
  };
  const repoOut = opts.repoOutPath ?? join(websiteDir, 'src', 'config', 'repo.js');
  writeFileSync(repoOut, `// Auto-generated by scripts/roadmap.js (T15). Do not edit by hand.\nexport const REPO = ${JSON.stringify(repoConfig, null, 2)};\n`);

  // D9: the entry-point files must actually exist on disk. Entry hrefs point at GitHub blob
  // (T15 review: repo-relative hrefs are 404s on a static site); these are validated against the checked-out content, and a drifted path fails the build.
  if (!existsSync(join(root, 'docs', repoConfig.ticketsVersion, 'TICKETS.md'))) {
    throw new Error(`${LABEL}: entry-point file missing: docs/${repoConfig.ticketsVersion}/TICKETS.md`);
  }
  if (!existsSync(join(root, 'LESSON.md'))) {
    throw new Error(`${LABEL}: entry-point file missing: LESSON.md`);
  }

  return data;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const data = buildRoadmap();
  console.log(`T15 OK: roadmap data — ${data.nodes.length} timeline node(s), era=${data.era}`);
  for (const n of data.nodes) {
    console.log(`  - ${n.version} ${n.emoji || '·'} ${n.codename} [${n.status}] plan=${n.plan_exists ? 'yes' : 'no'} meta=${n.has_meta}`);
  }
}
