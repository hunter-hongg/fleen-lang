// Shared helpers for website build scripts (T12 refactor: dedupe common helpers).
// Zero third-party dependencies; keep error messages prefixed with the caller label
// so existing tests and diagnostics stay stable.
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';

export const VERSION_RE = /^\d+\.\d+\.\d+$/;

export function semverDesc(a, b) {
  const pa = a.split('.').map(Number);
  const pb = b.split('.').map(Number);
  for (let i = 0; i < 3; i += 1) if (pa[i] !== pb[i]) return pb[i] - pa[i];
  return 0;
}

export function readUtf8(path, label) {
  if (!existsSync(path)) throw new Error(`${label}: source not found: ${path}`);
  return readFileSync(path, 'utf8');
}

export function readRepoUrl(root, label) {
  const cargoToml = readUtf8(join(root, 'Cargo.toml'), label);
  const m = cargoToml.match(/\[workspace\.package\][\s\S]*?\nrepository\s*=\s*"([^"]+)"/);
  if (!m) throw new Error(`${label}: cannot read repository from Cargo.toml [workspace.package]`);
  return m[1].replace(/\/+$/, '');
}

export function readVersionFacts(root, label) {
  const cargoToml = readUtf8(join(root, 'Cargo.toml'), label);
  const cargoMatch = cargoToml.match(/\[workspace\.package\][\s\S]*?\nversion\s*=\s*"([^"]+)"/);
  if (!cargoMatch) throw new Error(`${label}: cannot read version from Cargo.toml [workspace.package]`);
  const cargoVersion = cargoMatch[1];
  const stdVersion = readUtf8(join(root, 'std', 'VERSION'), label).trim();
  if (!VERSION_RE.test(cargoVersion)) throw new Error(`${label}: bad version in Cargo.toml: ${cargoVersion}`);
  if (cargoVersion !== stdVersion) {
    throw new Error(`${label}: version disagreement — Cargo.toml=${cargoVersion} std/VERSION=${stdVersion}`);
  }
  return cargoVersion;
}

export function listReleaseVersionDirs(root, label) {
  const dir = join(root, 'release');
  if (!existsSync(dir)) throw new Error(`${label}: release dir not found: ${dir}`);
  return readdirSync(dir).filter((d) => VERSION_RE.test(d)).sort(semverDesc);
}

// Shared artifact naming (T11 download.js rule, PLAN D6: fleenup 归档命名沿用此规则).
// Single canonical location: consumers re-export instead of re-implementing.
export function expectedArtifactName(version, targetId, ext) {
  return `fleen-${version}-${targetId}.${ext}`;
}
