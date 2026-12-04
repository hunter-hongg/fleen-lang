// T11 download data-layer unit tests (Node stdlib only, no build required).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, mkdirSync, writeFileSync, readFileSync, existsSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { createHash } from 'node:crypto';
import {
  TARGETS,
  buildDownload,
  downloadCommandFor,
  expectedArtifactName,
  humanSize,
  sha256File,
  verifyCommandFor,
} from '../scripts/download.js';

function sha256(bufOrString) {
  return createHash('sha256').update(bufOrString).digest('hex');
}

function mkRepo(version = '0.0.11') {
  const dir = mkdtempSync(join(tmpdir(), 't11-'));
  mkdirSync(join(dir, 'release', version), { recursive: true });
  mkdirSync(join(dir, 'std'), { recursive: true });
  writeFileSync(
    join(dir, 'Cargo.toml'),
    `[workspace]\n[workspace.package]\nversion = "${version}"\nrepository = "https://github.com/example/fleen"\n`,
  );
  writeFileSync(join(dir, 'std', 'VERSION'), version);
  return dir;
}

function writeArtifacts(dir, version, contentsByTarget = {}) {
  for (const t of TARGETS) {
    const name = expectedArtifactName(version, t.id, t.ext);
    const content = contentsByTarget[t.id] ?? `artifact:${t.id}\n`;
    writeFileSync(join(dir, 'release', version, name), content);
  }
}

test('expectedArtifactName follows release naming', () => {
  assert.equal(expectedArtifactName('0.0.11', 'x86_64-linux-gnu', 'tar.gz'), 'fleen-0.0.11-x86_64-linux-gnu.tar.gz');
  assert.equal(expectedArtifactName('0.0.11', 'x86_64-windows', 'zip'), 'fleen-0.0.11-x86_64-windows.zip');
});

test('humanSize formats bytes', () => {
  assert.equal(humanSize(0), '0 B');
  assert.equal(humanSize(512), '512 B');
  assert.equal(humanSize(1024), '1.00 KB');
  assert.equal(humanSize(1536), '1.50 KB');
  assert.equal(humanSize(10 * 1024 * 1024), '10.0 MB');
});

test('sha256File matches node:crypto', () => {
  const dir = mkdtempSync(join(tmpdir(), 't11-sha-'));
  try {
    const p = join(dir, 'a.bin');
    const content = 'hello fleen\n';
    writeFileSync(p, content);
    assert.equal(sha256File(p), sha256(content));
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('buildDownload scans release dir, computes sha256/size, writes config', () => {
  const dir = mkRepo('0.0.11');
  try {
    writeArtifacts(dir, '0.0.11');
    const out = join(dir, 'out.js');
    const data = buildDownload({ root: dir, websiteDir: dir, outPath: out });

    assert.equal(data.version, '0.0.11');
    assert.equal(data.repoUrl, 'https://github.com/example/fleen');
    assert.deepEqual(data.targets, TARGETS.map((t) => t.id));
    assert.equal(data.artifacts.length, 6);
    assert.deepEqual(data.stdResolution, [
      'FLINT_STD_PATH',
      '$FLINT_HOME/std/<version>/',
      'embedded at compile time',
    ]);

    for (const a of data.artifacts) {
      const expected = `artifact:${a.target}\n`;
      assert.equal(a.file, `fleen-0.0.11-${a.target}.${a.target === 'x86_64-windows' ? 'zip' : 'tar.gz'}`);
      assert.equal(a.sizeBytes, Buffer.byteLength(expected));
      assert.equal(a.sha256, sha256(expected));
      assert.equal(a.downloadUrl, `https://github.com/example/fleen/releases/download/v0.0.11/${a.file}`);
      assert.equal(a.downloadCommand, downloadCommandFor(a.downloadUrl));
      assert.equal(a.verifyCommand, verifyCommandFor(a.file, a.sha256, a.target));
      assert.ok(a.sizeHuman.length > 0);
    }

    // Spec c1: Windows verify command must be PowerShell/Get-FileHash, not sha256sum.
    const win = data.artifacts.find((a) => a.target === 'x86_64-windows');
    assert.match(win.verifyCommand, /Get-FileHash/);
    assert.doesNotMatch(win.verifyCommand, /sha256sum/);
    const linux = data.artifacts.find((a) => a.target === 'x86_64-linux-gnu');
    assert.match(linux.verifyCommand, /sha256sum -c -/);

    assert.ok(existsSync(out));
    const src = readFileSync(out, 'utf8');
    assert.ok(src.includes('export const DOWNLOAD'));
    assert.ok(src.includes('"version": "0.0.11"'));
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('buildDownload fails loudly when any target is missing', () => {
  const dir = mkRepo('0.0.11');
  try {
    writeArtifacts(dir, '0.0.11');
    const missing = join(dir, 'release', '0.0.11', 'fleen-0.0.11-aarch64-macos.tar.gz');
    rmSync(missing);
    assert.throws(
      () => buildDownload({ root: dir, websiteDir: dir, outPath: join(dir, 'out.js') }),
      /missing release artifact for target aarch64-macos/,
    );
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('buildDownload fails on version disagreement', () => {
  const dir = mkRepo('0.0.11');
  try {
    writeFileSync(join(dir, 'std', 'VERSION'), '0.0.10');
    writeArtifacts(dir, '0.0.11');
    assert.throws(
      () => buildDownload({ root: dir, websiteDir: dir, outPath: join(dir, 'out.js') }),
      /version disagreement/,
    );
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('buildDownload fails when release dir for version is missing', () => {
  const dir = mkRepo('0.0.11');
  try {
    rmSync(join(dir, 'release', '0.0.11'), { recursive: true, force: true });
    assert.throws(
      () => buildDownload({ root: dir, websiteDir: dir, outPath: join(dir, 'out.js') }),
      /release\/0\.0\.11\/ not found/,
    );
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
