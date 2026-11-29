// T15 — 路线图 /roadmap 的构建期数据层（PLAN §7.8, D2, D9）。
//
// D2: 时间线事实来自 release/<version>/meta.json（T03 手写范围）与
// release/<version>/RELEASE_NOTES.md；docs/<version>/PLAN.md 是否存在作为
// 事实检查项（存在 → 链接可点；缺失 → 诚实的 "no PLAN.md on disk" 注记）。
// D9: 版本/事实全部来自仓库，缺 RELEASE_NOTES.md、meta 字段不符即构建失败。
// 不写死任何日期；"0.1.0 之后" 三件套（Generics / Operator overloading / FFI）
// 只标 "0.1.0 or later"，不给日期（PLAN §7.8）。
//
// 输出 `src/config/roadmap.js` + `src/config/repo.js`（生成物，gitignore）。
// repo.js：贡献页的仓库链接（repoUrl + 最新 TICKETS.md 所在版本），同一数据层一次生成。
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

function readUtf8(path) {
  return readUtf8Shared(path, LABEL);
}

function readRepoUrl(root) {
  return readRepoUrlShared(root, LABEL);
}

export const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..'); // fleen 仓库根
const WEBSITE_DIR = resolve(dirname(fileURLToPath(import.meta.url)), '..'); // website/

// 时间线节点：每个 release 目录一行。
// 有 meta.json（T03 范围 0.0.4+）→ 事实取 meta.json（与 T12 同源校验）。
// 无 meta.json（0.0.1–0.0.3 豁免）→ 事实取 RELEASE_NOTES.md 的 H1 行约定
// `## <版本> — <代号> (<YYYY-MM-DD>) <emoji>`，缺则构建失败（D9）。
// 有 release/ 目录与 RELEASE_NOTES.md 的版本即已发布（status = released）。
const NOTES_H1 = /^##\s+(\d+\.\d+\.\d+)\s+—\s+([^(]+?)\s*\((\d{4}-\d{2}-\d{2})\)\s*(\S{1,8})?\s*$/;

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
  // 摘要：紧接 H1 后的第一个非空段落行（跳过空行；遇到下一个章节则无简介段）。
  let summary = '';
  for (let i = headingIdx + 1; i < lines.length; i += 1) {
    const l = lines[i].trim();
    if (l === '') continue;
    if (/^#{1,6}\s/.test(l)) break;
    summary = l.replace(/\*\*/g, '').replace(/`/g, '');
    break;
  }
  return {
    version: versionDir,
    codename: codename.trim(),
    emoji: (emoji || '').trim(),
    date,
    status: 'released',
    summary,
    breaking_changes: [],
    has_breaking_changes: false,
    has_meta: false,
  };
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
          const meta = validateMeta(JSON.parse(readUtf8(metaPath)), versionDir);
          const n = {
            version: meta.version,
            codename: meta.codename,
            emoji: meta.emoji,
            date: meta.date,
            status: meta.status,
            summary: meta.summary,
            breaking_changes: meta.breaking_changes,
            has_breaking_changes: meta.breaking_changes.length > 0,
            has_meta: true,
          };
          return n;
        })()
      : nodeFromNotes(versionDir, readUtf8(notesPath));
    node.plan_exists = existsSync(join(root, 'docs', versionDir, 'PLAN.md'));
    nodes.push(node);
  }
  // 时间线旧 → 新：semverDesc 比较器在 a<b 时返回负值（T12 的降序用法），反转 (b,a) 即升序。
  return nodes.sort((a, b) => semverDesc(b.version, a.version));
}

// 诚实现状（PLAN §7.8）：0.1.0 之后的三件套，只标 "0.1.0 之后"，不给日期。
export const POST_010 = [
  { name: 'Generics', item: 'user-defined type constructors with unconstrained parameters' },
  { name: 'Operator overloading', item: 'operator overloading for user-defined types' },
  { name: 'FFI', item: 'foreign function interface' },
];

export function buildRoadmap(opts = {}) {
  const root = opts.root ?? ROOT;
  const websiteDir = opts.websiteDir ?? WEBSITE_DIR;
  const repoUrl = readRepoUrl(root);
  const nodes = readRoadmap(opts);
  if (nodes.length === 0) throw new Error(`${LABEL}: no release versions found under release/`);

  const data = {
    nodes,
    repoUrl,
    post010: POST_010,
    // 时间线第一个节点 = 最新版本（升序）。latest / era 由此推导，不写死。
    latest: nodes[nodes.length - 1].version,
    era: `${nodes[nodes.length - 1].version.split('.').slice(0, 2).join('.')}.x`,
  };

  const outPath = opts.outPath ?? join(websiteDir, 'src', 'config', 'roadmap.js');
  mkdirSync(dirname(outPath), { recursive: true });
  writeFileSync(outPath, `// Auto-generated by scripts/roadmap.js (T15). Do not edit by hand.\nexport const ROADMAP = ${JSON.stringify(data, null, 2)};\n`);

  // 贡献页入口（src/config/repo.js）：仓库 URL + 最新 TICKETS.md 所在版本（时间线尾节点）。
  const repoConfig = {
    repoUrl,
    ticketsVersion: nodes[nodes.length - 1].version,
  };
  const repoOut = opts.repoOutPath ?? join(websiteDir, 'src', 'config', 'repo.js');
  writeFileSync(repoOut, `// Auto-generated by scripts/roadmap.js (T15). Do not edit by hand.\nexport const REPO = ${JSON.stringify(repoConfig, null, 2)};\n`);

  return data;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const data = buildRoadmap();
  console.log(`T15 OK: roadmap data — ${data.nodes.length} timeline node(s), era=${data.era}`);
  for (const n of data.nodes) {
    console.log(`  - ${n.version} ${n.emoji || '·'} ${n.codename} [${n.status}] plan=${n.plan_exists ? 'yes' : 'no'} meta=${n.has_meta}`);
  }
}
