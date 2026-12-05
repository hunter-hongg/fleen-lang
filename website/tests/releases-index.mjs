// T02 (fleenup D6) — releases.json data-layer unit tests (Node stdlib only, no build required).
//
// Verifies buildReleasesIndex against release/<v>/:
//   - `latest` comes from repo version facts (Cargo.toml + std/VERSION), never hand-picked
//   - the latest version's six targets carry file / url / sha256 / size derived from the
//     actual archive files (D2); .sha256 sidecars must agree with the recomputed hash
//   - older versions get codename/date entries without targets; dirs without meta.json
//     are skipped
//   - a missing target or a missing sidecar fails the build, naming the missing file (D9)
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, mkdirSync, writeFileSync, readFileSync, statSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { createHash } from 'node:crypto';
import {
  TARGETS,
  buildReleasesIndex,
  expectedArtifactName,
  sha256File,
} from '../scripts/releases.js';

function sha256(bufOrString) {
  return createHash('sha256').update(bufOrString).digest('hex');
}

function mkRepo(version = '0.0.11') {
  const dir = mkdtempSync(join(tmpdir(), 't02-'));
  mkdirSync(join(dir, 'release', version), { recursive: true });
  mkdirSync(join(dir, 'std'), { recursive: true });
  writeFileSync(
    join(dir, 'Cargo.toml'),
    `[workspace]\n[workspace.package]\nversion = "${version}"\nrepository = "https://github.com/example/fleen"\n`,
  );
  writeFileSync(join(dir, 'std', 'VERSION'), version);
  return dir;
}

function writeMeta(dir, version, overrides = {}) {
  const rdir = join(dir, 'release', version);
  mkdirSync(rdir, { recursive: true });
  writeFileSync(join(rdir, 'meta.json'), JSON.stringify({
    version,
    codename: 'Test Ant',
    emoji: '🐜',
    date: '2026-11-01',
    status: 'released',
    bytecode_version: 9,
    artifact_count: 6,
    summary: 'A test release.',
    breaking_changes: [],
    ...overrides,
  }, null, 2));
}

function writeSidecar(dir, version, targetId, hash, file) {
  // Same `<hash>  <bare-file-name>` format as scripts/package-release.sh/.ps1 (T01).
  const ext = targetId === 'x86_64-windows' ? 'zip' : 'tar.gz';
  const name = `fleen-${version}-${targetId}.${ext}`;
  writeFileSync(join(dir, 'release', version, `${name}.sha256`), `${hash}  ${file ?? name}\n`);
}

function writeArtifacts(dir, version, withSidecars = true) {
  for (const t of TARGETS) {
    const name = expectedArtifactName(version, t.id, t.ext);
    const content = `artifact:${version}:${t.id}\n`;
    writeFileSync(join(dir, 'release', version, name), content);
    if (withSidecars) {
      writeSidecar(dir, version, t.id, sha256(content), name);
    }
  }
}

const REL = '../scripts/releases.js';

test('expectedArtifactName follows release naming (shared helper from scripts/lib/repo.js)', () => {
  assert.equal(expectedArtifactName('0.0.11', 'x86_64-linux-gnu', 'tar.gz'), 'fleen-0.0.11-x86_64-linux-gnu.tar.gz');
  assert.equal(expectedArtifactName('0.0.11', 'x86_64-windows', 'zip'), 'fleen-0.0.11-x86_64-windows.zip');
});

test('sha256File matches node:crypto (re-export from download.js)', () => {
  const dir = mkdtempSync(join(tmpdir(), 't02-sha-'));
  try {
    const p = join(dir, 'a.bin');
    writeFileSync(p, 'hello fleen\n');
    assert.equal(sha256File(p), sha256('hello fleen\n'));
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('buildReleasesIndex: latest gets six targets with file/url/sha256/size', () => {
  const dir = mkRepo('0.0.11');
  try {
    writeArtifacts(dir, '0.0.11');
    writeMeta(dir, '0.0.11');
    writeMeta(dir, '0.0.5', { codename: 'Older', date: '2026-10-01' });
    const out = join(dir, 'releases.json');
    const data = buildReleasesIndex({ root: dir, websiteDir: dir, outPath: out });

    assert.equal(data.latest, '0.0.11');
    assert.equal(data.versions.length, 2);
    assert.deepEqual(data.versions.map((v) => v.version), ['0.0.11', '0.0.5']);

    const latest = data.versions[0];
    assert.deepEqual(latest.targets.map((t) => t.target), TARGETS.map((t) => t.id));
    for (const t of latest.targets) {
      const ext = t.target === 'x86_64-windows' ? 'zip' : 'tar.gz';
      const file = `fleen-0.0.11-${t.target}.${ext}`;
      const content = `artifact:0.0.11:${t.target}\n`;
      assert.equal(t.file, file);
      assert.equal(t.url, `https://github.com/example/fleen/releases/download/v0.0.11/${file}`);
      assert.equal(t.sha256, sha256(content));
      assert.equal(t.size, Buffer.byteLength(content));
    }

    // Older version: codename/date from meta.json, no targets.
    const older = data.versions[1];
    assert.equal(older.codename, 'Older');
    assert.equal(older.date, '2026-10-01');
    assert.equal('targets' in older, false);

    const raw = readFileSync(out, 'utf8');
    const parsed = JSON.parse(raw.replace(/^\/\/.*\n/, ''));
    assert.equal(parsed.latest, '0.0.11');
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('buildReleasesIndex fails naming the missing target archive', () => {
  const dir = mkRepo('0.0.11');
  try {
    writeMeta(dir, '0.0.11');
    writeArtifacts(dir, '0.0.11');
    rmSync(join(dir, 'release', '0.0.11', 'fleen-0.0.11-aarch64-macos.tar.gz'));
    assert.throws(
      () => buildReleasesIndex({ root: dir, websiteDir: dir, outPath: join(dir, 'releases.json') }),
      /missing release artifact for target aarch64-macos/,
    );
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('buildReleasesIndex fails naming the missing .sha256 sidecar', () => {
  const dir = mkRepo('0.0.11');
  try {
    writeMeta(dir, '0.0.11');
    writeArtifacts(dir, '0.0.11');
    rmSync(join(dir, 'release', '0.0.11', 'fleen-0.0.11-x86_64-linux-musl.tar.gz.sha256'));
    assert.throws(
      () => buildReleasesIndex({ root: dir, websiteDir: dir, outPath: join(dir, 'releases.json') }),
      /missing .sha256 sidecar for x86_64-linux-musl/,
    );
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('buildReleasesIndex fails when a sidecar disagrees with the recomputed hash', () => {
  const dir = mkRepo('0.0.11');
  try {
    writeMeta(dir, '0.0.11');
    writeArtifacts(dir, '0.0.11');
    const bad = '0'.repeat(64);
    writeSidecar(dir, '0.0.11', 'x86_64-linux-gnu', bad);
    assert.throws(
      () => buildReleasesIndex({ root: dir, websiteDir: dir, outPath: join(dir, 'releases.json') }),
      /sha256 mismatch for fleen-0\.0\.11-x86_64-linux-gnu\.tar\.gz/,
    );
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('buildReleasesIndex fails when the latest version has no meta.json', () => {
  const dir = mkRepo('0.0.11');
  try {
    writeArtifacts(dir, '0.0.11');
    writeMeta(dir, '0.0.5', { codename: 'Older' });
    assert.throws(
      () => buildReleasesIndex({ root: dir, websiteDir: dir, outPath: join(dir, 'releases.json') }),
      /latest version 0\.0\.11 missing from release\/\*\/meta\.json/,
    );
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('buildReleasesIndex fails on version-facts disagreement (Cargo.toml vs std/VERSION)', () => {
  const dir = mkRepo('0.0.11');
  try {
    writeArtifacts(dir, '0.0.11');
    writeMeta(dir, '0.0.11');
    writeFileSync(join(dir, 'std', 'VERSION'), '0.0.10');
    assert.throws(
      () => buildReleasesIndex({ root: dir, websiteDir: dir, outPath: join(dir, 'releases.json') }),
      /version disagreement/,
    );
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
