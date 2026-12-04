// T11 — build-time data layer for the /download page.
//
// **D2 hard rule: file names and hashes are never hand-written.** At build time the
// `release/<latest-version>/` directory is scanned, SHA256 and byte size are computed
// per file, and the six-target table is generated; a missing target fails the build (D9).
//
// Outputs `src/config/download.js` (generated, do not hand-edit, see website/.gitignore).
// Zero third-party deps; any missing source / shape mismatch → throw, build fails (D9 build-is-the-check).
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const SCRIPTS_DIR = dirname(fileURLToPath(import.meta.url));
const ROOT = resolve(SCRIPTS_DIR, '..', '..'); // fleen repo root
const WEBSITE_DIR = resolve(SCRIPTS_DIR, '..'); // website/

import { readUtf8 as readUtf8Shared, readRepoUrl as readRepoUrlShared, readVersionFacts as readVersionFactsShared, listReleaseVersionDirs } from './lib/repo.js';

// T11/D9: all six targets present; a missing one fails the build. The order is the page display order.
export const TARGETS = [
  { id: 'x86_64-linux-gnu', label: 'Linux x86_64 (glibc)', ext: 'tar.gz' },
  { id: 'x86_64-linux-musl', label: 'Linux x86_64 (musl)', ext: 'tar.gz' },
  { id: 'aarch64-linux', label: 'Linux aarch64 (glibc)', ext: 'tar.gz' },
  { id: 'x86_64-macos', label: 'macOS Intel', ext: 'tar.gz' },
  { id: 'aarch64-macos', label: 'macOS Apple Silicon', ext: 'tar.gz' },
  { id: 'x86_64-windows', label: 'Windows x86_64', ext: 'zip' },
];

function readUtf8(path) {
  return readUtf8Shared(path, 'T11');
}

export function readVersionFacts(root) {
  return readVersionFactsShared(root, 'T11');
}

function readRepoUrl(root) {
  return readRepoUrlShared(root, 'T11');
}

function releaseVersions(root) {
  return listReleaseVersionDirs(root, 'T11');
}

export function sha256File(path) {
  const buf = readFileSync(path);
  return createHash('sha256').update(buf).digest('hex');
}

export function humanSize(bytes) {
  if (!Number.isInteger(bytes) || bytes < 0) throw new Error(`T11: bad size: ${bytes}`);
  if (bytes < 1024) return `${bytes} B`;
  const units = ['KB', 'MB', 'GB'];
  let value = bytes / 1024;
  let unit = units[0];
  for (let i = 1; i < units.length && value >= 1024; i += 1) {
    value /= 1024;
    unit = units[i];
  }
  const rounded = value >= 10 ? value.toFixed(1) : value.toFixed(2);
  return `${rounded} ${unit}`;
}

export function expectedArtifactName(version, targetId, ext) {
  return `fleen-${version}-${targetId}.${ext}`;
}

export function verifyCommandFor(file, sha256, targetId) {
  if (targetId === 'x86_64-windows') {
    // Native Windows PowerShell: verifies hash and exits non-zero on mismatch.
    return `powershell -NoProfile -Command "$f='${file}';$e='${sha256}';$a=(Get-FileHash $f -Algorithm SHA256).Hash.ToLower();if($a -eq $e){Write-Output \\"OK: $f\\"}else{Write-Error \\"SHA256 mismatch: $a\\";exit 1}"`;
  }
  return `echo "${sha256}  ${file}" | sha256sum -c -`;
}

export function downloadCommandFor(url) {
  return `curl -LO ${url}`;
}

export function buildDownload(opts = {}) {
  const root = opts.root ?? ROOT;
  const websiteDir = opts.websiteDir ?? WEBSITE_DIR;

  const version = readVersionFacts(root);
  const repoUrl = readRepoUrl(root);

  const versions = releaseVersions(root);
  if (!versions.includes(version)) throw new Error(`T11: release/${version}/ not found (version facts disagree)`);

  const releaseDir = join(root, 'release', version);
  if (!existsSync(releaseDir)) throw new Error(`T11: release dir missing: ${releaseDir}`);

  const artifacts = TARGETS.map((target) => {
    const file = expectedArtifactName(version, target.id, target.ext);
    const filePath = join(releaseDir, file);
    if (!existsSync(filePath)) {
      throw new Error(
        `T11: missing release artifact for target ${target.id}: ${filePath}\n` +
          `Expected six targets: ${TARGETS.map((t) => t.id).join(', ')}.\n` +
          `If building in CI without gitignored release binaries, fetch them first, e.g.:\n` +
          `  gh release download v${version} -R ${repoUrl.replace('https://github.com/', '')} -D release/${version} -p '*.tar.gz' -p '*.zip' --clobber`,
      );
    }
    const st = statSync(filePath);
    if (!st.isFile()) throw new Error(`T11: release artifact is not a file: ${filePath}`);
    const sizeBytes = st.size;
    if (sizeBytes <= 0) throw new Error(`T11: release artifact is empty: ${filePath}`);
    const sha256 = sha256File(filePath);
    const downloadUrl = `${repoUrl}/releases/download/v${version}/${file}`;
    return {
      target: target.id,
      label: target.label,
      file,
      sizeBytes,
      sizeHuman: humanSize(sizeBytes),
      sha256,
      downloadUrl,
      downloadCommand: downloadCommandFor(downloadUrl),
      verifyCommand: verifyCommandFor(file, sha256, target.id),
    };
  });

  // D9: six targets complete — artifacts are built from TARGETS in order, so a
  // length mismatch here means TARGETS itself was edited.
  if (artifacts.length !== TARGETS.length) {
    throw new Error(
      `T11: expected ${TARGETS.length} targets, got ${artifacts.length}`,
    );
  }

  const data = {
    version,
    repoUrl,
    releaseDir: `release/${version}`,
    targets: TARGETS.map((t) => t.id),
    artifacts,
    // D2: canonical names; component supplies localized descriptions.
    stdResolution: [
      'FLINT_STD_PATH',
      '$FLINT_HOME/std/<version>/',
      'embedded at compile time',
    ],
  };

  const outPath = opts.outPath ?? join(websiteDir, 'src', 'config', 'download.js');
  mkdirSync(dirname(outPath), { recursive: true });
  writeFileSync(
    outPath,
    `// Auto-generated by scripts/download.js (T11). Do not edit by hand.\nexport const DOWNLOAD = ${JSON.stringify(data, null, 2)};\n`,
  );

  return data;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const d = buildDownload();
  console.log(`T11 OK: download data — version=${d.version} targets=${d.artifacts.length}`);
  for (const a of d.artifacts) {
    console.log(`  - ${a.target}: ${a.file} (${a.sizeHuman}) ${a.sha256.slice(0, 12)}...`);
  }
}
