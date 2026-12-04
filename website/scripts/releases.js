// T12 — build-time data layer for the /releases and /releases/<version> pages.
//
// D2: repository Markdown is the only content source; the only hand-written data
// allowed is meta.json. List fields come from release/<version>/meta.json; the
// detail body renders release/<version>/RELEASE_NOTES.md.
// D9: versions/facts come from the repo and the build is the check — a missing
// field, a shape mismatch, or an anomalous version directory all throw.
//
// Outputs `src/config/releases.js` (generated, do not hand-edit, see website/.gitignore).
// Zero third-party deps (markdown rendering uses the already-depended-on @astrojs/markdown-remark).
import { createMarkdownProcessor } from '@astrojs/markdown-remark';
import { existsSync, mkdirSync, readdirSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const SCRIPTS_DIR = dirname(fileURLToPath(import.meta.url));
const ROOT = resolve(SCRIPTS_DIR, '..', '..'); // fleen repo root
const WEBSITE_DIR = resolve(SCRIPTS_DIR, '..'); // website/

import { VERSION_RE, semverDesc, readUtf8 as readUtf8Shared, readRepoUrl as readRepoUrlShared, listReleaseVersionDirs } from './lib/repo.js';

export { VERSION_RE, semverDesc };

const STATUS_VALUES = new Set(['released', 'implemented', 'planned']);

function readUtf8(path) {
  return readUtf8Shared(path, 'T12');
}

function readRepoUrl(root) {
  return readRepoUrlShared(root, 'T12');
}

export function rewriteRepoLinks(html, repoUrl) {
  // RELEASE_NOTES are repo Markdown; relative links resolve to repo-root paths.
  // Rewrite to GitHub blob URLs so static-site link checks pass and links work.
  return String(html).replace(/\bhref="([^"]*)"/g, (full, href) => {
    if (/^(https?:)?\/\//.test(href)) return full;
    if (href.startsWith('mailto:') || href.startsWith('#') || href.startsWith('data:')) return full;
    if (href.startsWith('/')) return full; // site-absolute
    const clean = href.replace(/^\.\//, '');
    return `href="${repoUrl}/blob/master/${clean}"`;
  });
}

export function readReleaseVersions(root = ROOT) {
  return listReleaseVersionDirs(root, 'T12');
}

export function validateMeta(meta, versionDir) {
  const required = ['version', 'codename', 'emoji', 'date', 'status', 'bytecode_version', 'artifact_count', 'summary', 'breaking_changes'];
  for (const k of required) {
    if (!(k in meta)) throw new Error(`T12: ${versionDir}/meta.json missing field \`${k}\``);
  }
  if (meta.version !== versionDir) {
    throw new Error(`T12: ${versionDir}/meta.json version=${meta.version} != dir ${versionDir}`);
  }
  if (!VERSION_RE.test(meta.version)) throw new Error(`T12: bad version ${meta.version}`);
  if (typeof meta.codename !== 'string' || !meta.codename.trim()) throw new Error(`T12: ${versionDir} bad codename`);
  if (typeof meta.emoji !== 'string' || !meta.emoji.trim()) throw new Error(`T12: ${versionDir} bad emoji`);
  if (typeof meta.date !== 'string' || !/^\d{4}-\d{2}-\d{2}$/.test(meta.date)) {
    throw new Error(`T12: ${versionDir} bad date ${meta.date}`);
  }
  if (!STATUS_VALUES.has(meta.status)) throw new Error(`T12: ${versionDir} bad status ${meta.status}`);
  if (!Number.isInteger(meta.bytecode_version) || meta.bytecode_version < 1) {
    throw new Error(`T12: ${versionDir} bad bytecode_version ${meta.bytecode_version}`);
  }
  if (!Number.isInteger(meta.artifact_count) || meta.artifact_count < 0) {
    throw new Error(`T12: ${versionDir} bad artifact_count ${meta.artifact_count}`);
  }
  if (typeof meta.summary !== 'string' || !meta.summary.trim()) throw new Error(`T12: ${versionDir} bad summary`);
  if (!Array.isArray(meta.breaking_changes)) throw new Error(`T12: ${versionDir} breaking_changes must be array`);
  for (let i = 0; i < meta.breaking_changes.length; i += 1) {
    const bc = meta.breaking_changes[i];
    if (!bc || typeof bc !== 'object') throw new Error(`T12: ${versionDir} breaking_changes[${i}] not object`);
    if (typeof bc.item !== 'string' || !bc.item.trim()) throw new Error(`T12: ${versionDir} breaking_changes[${i}].item`);
    if (typeof bc.decision_ref !== 'string') throw new Error(`T12: ${versionDir} breaking_changes[${i}].decision_ref`);
  }
  return meta;
}

export function readReleaseMeta(root, versionDir) {
  const metaPath = join(root, 'release', versionDir, 'meta.json');
  const meta = JSON.parse(readUtf8(metaPath));
  return validateMeta(meta, versionDir);
}

export function demoteHeadings(html) {
  // StarlightPage renders the page title as H1; demote release note headings by 1
  // to avoid duplicate H1s. h6 stays h6.
  return String(html)
    .replace(/<h([1-5])(\b[^>]*)>/g, (_, n, attrs) => `<h${Number(n) + 1}${attrs}>`)
    .replace(/<\/h([1-5])>/g, (_, n) => `</h${Number(n) + 1}>`);
}

export async function renderReleaseNotes(md) {
  const processor = await createMarkdownProcessor({ syntaxHighlight: false });
  const result = await processor.render(md);
  return demoteHeadings(String(result.code ?? ''));
}

export function countArtifacts(root, versionDir) {
  const dir = join(root, 'release', versionDir);
  if (!existsSync(dir)) return 0;
  return readdirSync(dir).filter((f) => f.endsWith('.tar.gz') || f.endsWith('.zip')).length;
}

export async function buildReleases(opts = {}) {
  const root = opts.root ?? ROOT;
  const websiteDir = opts.websiteDir ?? WEBSITE_DIR;
  const versions = opts.versions ?? readReleaseVersions(root);
  const repoUrl = readRepoUrl(root);

  const releases = [];
  for (const versionDir of versions) {
    const metaPath = join(root, 'release', versionDir, 'meta.json');
    const notesPath = join(root, 'release', versionDir, 'RELEASE_NOTES.md');
    if (!existsSync(metaPath)) continue; // 0.0.1-0.0.3 exempt by T03 scope
    if (!existsSync(notesPath)) throw new Error(`T12: missing RELEASE_NOTES.md for ${versionDir}`);
    const meta = readReleaseMeta(root, versionDir);
    const actualArtifactCount = countArtifacts(root, versionDir);
    if (actualArtifactCount > 0 && actualArtifactCount !== meta.artifact_count) {
      throw new Error(
        `T12: ${versionDir} meta artifact_count=${meta.artifact_count} but release dir has ${actualArtifactCount} artifact(s)`,
      );
    }
    const md = readUtf8(notesPath);
    const releaseNotesHtml = rewriteRepoLinks(await renderReleaseNotes(md), repoUrl);
    releases.push({
      version: meta.version,
      codename: meta.codename,
      emoji: meta.emoji,
      date: meta.date,
      status: meta.status,
      bytecode_version: meta.bytecode_version,
      artifact_count: meta.artifact_count,
      summary: meta.summary,
      breaking_changes: meta.breaking_changes,
      has_breaking_changes: meta.breaking_changes.length > 0,
      releaseNotesHtml,
    });
  }

  releases.sort((a, b) => semverDesc(a.version, b.version));
  if (releases.length === 0) throw new Error('T12: no releases found (expected meta.json in release/*/)');

  const data = {
    releases,
    latest: releases[0].version,
  };

  const outPath = opts.outPath ?? join(websiteDir, 'src', 'config', 'releases.js');
  mkdirSync(dirname(outPath), { recursive: true });
  writeFileSync(
    outPath,
    `// Auto-generated by scripts/releases.js (T12). Do not edit by hand.\nexport const RELEASES = ${JSON.stringify(data, null, 2)};\n`,
  );
  return data;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const data = await buildReleases();
  console.log(`T12 OK: releases data — ${data.releases.length} release(s), latest=${data.latest}`);
  for (const r of data.releases) {
    console.log(`  - ${r.version} ${r.emoji} ${r.codename} [${r.status}] breaking=${r.has_breaking_changes}`);
  }
}
