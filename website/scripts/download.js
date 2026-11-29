// T11 — 下载页 /download 的构建期数据层。
//
// **D2 硬规则：文件名与哈希不手写。** 构建期扫描 `release/<最新版本>/` 目录，
// 逐文件计算 SHA256 与字节大小，生成六目标表；任一目标缺失则构建失败（D9）。
//
// 输出 `src/config/download.js`（生成物，勿手改，见 website/.gitignore）。
// 零第三方依赖；任何源缺失/形状不符 → 抛错，构建失败（D9 build-is-the-check）。
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const SCRIPTS_DIR = dirname(fileURLToPath(import.meta.url));
const ROOT = resolve(SCRIPTS_DIR, '..', '..'); // fleen 仓库根
const WEBSITE_DIR = resolve(SCRIPTS_DIR, '..'); // website/

const VERSION_RE = /^\d+\.\d+\.\d+$/;

// T11/D9: 六目标齐全；缺任一目标则构建失败。顺序即页面展示顺序。
export const TARGETS = [
  { id: 'x86_64-linux-gnu', label: 'Linux x86_64 (glibc)', ext: 'tar.gz' },
  { id: 'x86_64-linux-musl', label: 'Linux x86_64 (musl)', ext: 'tar.gz' },
  { id: 'aarch64-linux', label: 'Linux aarch64 (glibc)', ext: 'tar.gz' },
  { id: 'x86_64-macos', label: 'macOS Intel', ext: 'tar.gz' },
  { id: 'aarch64-macos', label: 'macOS Apple Silicon', ext: 'tar.gz' },
  { id: 'x86_64-windows', label: 'Windows x86_64', ext: 'zip' },
];

function semverDesc(a, b) {
  const pa = a.split('.').map(Number);
  const pb = b.split('.').map(Number);
  for (let i = 0; i < 3; i += 1) if (pa[i] !== pb[i]) return pb[i] - pa[i];
  return 0;
}

function readUtf8(path) {
  if (!existsSync(path)) throw new Error(`T11: source not found: ${path}`);
  return readFileSync(path, 'utf8');
}

export function readVersionFacts(root) {
  const cargoToml = readUtf8(join(root, 'Cargo.toml'));
  const cargoMatch = cargoToml.match(/\[workspace\.package\][\s\S]*?\nversion\s*=\s*"([^"]+)"/);
  if (!cargoMatch) throw new Error('T11: cannot read version from Cargo.toml [workspace.package]');
  const cargoVersion = cargoMatch[1];
  const stdVersion = readUtf8(join(root, 'std', 'VERSION')).trim();
  if (!VERSION_RE.test(cargoVersion)) throw new Error(`T11: bad version in Cargo.toml: ${cargoVersion}`);
  if (cargoVersion !== stdVersion) {
    throw new Error(`T11: version disagreement — Cargo.toml=${cargoVersion} std/VERSION=${stdVersion}`);
  }
  return cargoVersion;
}

function readRepoUrl(root) {
  const cargoToml = readUtf8(join(root, 'Cargo.toml'));
  const m = cargoToml.match(/\[workspace\.package\][\s\S]*?\nrepository\s*=\s*"([^"]+)"/);
  if (!m) throw new Error('T11: cannot read repository from Cargo.toml [workspace.package]');
  return m[1].replace(/\/+$/, '');
}

function releaseVersions(root) {
  const dir = join(root, 'release');
  if (!existsSync(dir)) throw new Error(`T11: release dir not found: ${dir}`);
  return readdirSync(dir).filter((d) => VERSION_RE.test(d)).sort(semverDesc);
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
