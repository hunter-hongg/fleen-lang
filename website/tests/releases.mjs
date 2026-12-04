// T12 releases data-layer unit tests (Node stdlib only, no build required).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, mkdirSync, writeFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import {
  buildReleases,
  demoteHeadings,
  readReleaseMeta,
  semverDesc,
  validateMeta,
} from '../scripts/releases.js';

function mkRepo() {
  const dir = mkdtempSync(join(tmpdir(), 't12-'));
  mkdirSync(join(dir, 'release'), { recursive: true });
  writeFileSync(
    join(dir, 'Cargo.toml'),
    `[workspace]\n[workspace.package]\nversion = "0.0.11"\nrepository = "https://github.com/example/fleen"\n`,
  );
  return dir;
}

function writeRelease(dir, version, meta, notes = `# Fleen ${version}\n\nSummary paragraph.\n`) {
  const rdir = join(dir, 'release', version);
  mkdirSync(rdir, { recursive: true });
  writeFileSync(join(rdir, 'meta.json'), JSON.stringify(meta, null, 2));
  writeFileSync(join(rdir, 'RELEASE_NOTES.md'), notes);
  const count = meta.artifact_count ?? 0;
  for (let i = 0; i < count; i += 1) {
    const ext = i % 2 === 0 ? 'tar.gz' : 'zip';
    writeFileSync(join(rdir, `artifact-${i}.${ext}`), '');
  }
}

function baseMeta(version, overrides = {}) {
  return {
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
  };
}

test('semverDesc sorts newest first', () => {
  assert.deepEqual(['0.0.2', '0.0.10', '0.0.1'].sort(semverDesc), ['0.0.10', '0.0.2', '0.0.1']);
});

test('demoteHeadings shifts h1-h5 down by one', () => {
  assert.equal(demoteHeadings('<h1 id="a">A</h1><h5>B</h5><h6>C</h6>'), '<h2 id="a">A</h2><h6>B</h6><h6>C</h6>');
});

test('buildReleases reads meta, renders notes, sorts desc, writes config', async () => {
  const dir = mkRepo();
  try {
    writeRelease(dir, '0.0.4', baseMeta('0.0.4', { bytecode_version: 4, artifact_count: 1 }));
    writeRelease(dir, '0.0.5', baseMeta('0.0.5', {
      bytecode_version: 5,
      breaking_changes: [{ item: 'broke', decision_ref: 'D1' }],
    }), '# Fleen 0.0.5\n\nHello **world**.\n\n## Details\n\n- item\n');
    const out = join(dir, 'out.js');
    const data = await buildReleases({ root: dir, websiteDir: dir, outPath: out });

    assert.equal(data.latest, '0.0.5');
    assert.equal(data.releases.length, 2);
    assert.deepEqual(data.releases.map((r) => r.version), ['0.0.5', '0.0.4']);

    const r5 = data.releases[0];
    assert.equal(r5.codename, 'Test Ant');
    assert.equal(r5.emoji, '🐜');
    assert.equal(r5.date, '2026-11-01');
    assert.equal(r5.status, 'released');
    assert.equal(r5.bytecode_version, 5);
    assert.equal(r5.artifact_count, 6);
    assert.equal(r5.has_breaking_changes, true);
    assert.equal(r5.breaking_changes.length, 1);
    assert.match(r5.releaseNotesHtml, /<h2[^>]*>Fleen 0\.0\.5<\/h2>/);
    assert.match(r5.releaseNotesHtml, /<strong>world<\/strong>/);
    assert.match(r5.releaseNotesHtml, /<h3[^>]*>Details<\/h3>/);
    assert.doesNotMatch(r5.releaseNotesHtml, /<h1\b/);

    const r4 = data.releases[1];
    assert.equal(r4.has_breaking_changes, false);
    assert.equal(r4.artifact_count, 1);

    const src = await import(`file://${out}?t=${Date.now()}`);
    assert.equal(src.RELEASES.latest, '0.0.5');
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('buildReleases skips dirs without meta.json', async () => {
  const dir = mkRepo();
  try {
    writeRelease(dir, '0.0.4', baseMeta('0.0.4'));
    mkdirSync(join(dir, 'release', '0.0.3'), { recursive: true });
    writeFileSync(join(dir, 'release', '0.0.3', 'RELEASE_NOTES.md'), '# old\n');
    const out = join(dir, 'out.js');
    const data = await buildReleases({ root: dir, websiteDir: dir, outPath: out });
    assert.deepEqual(data.releases.map((r) => r.version), ['0.0.4']);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('buildReleases fails when RELEASE_NOTES.md missing', async () => {
  const dir = mkRepo();
  try {
    const rdir = join(dir, 'release', '0.0.4');
    mkdirSync(rdir, { recursive: true });
    writeFileSync(join(rdir, 'meta.json'), JSON.stringify(baseMeta('0.0.4')));
    await assert.rejects(
      () => buildReleases({ root: dir, websiteDir: dir, outPath: join(dir, 'out.js') }),
      /missing RELEASE_NOTES\.md for 0\.0\.4/,
    );
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('validateMeta rejects bad fields', () => {
  assert.throws(() => validateMeta(baseMeta('0.0.4', { date: 'bad' }), '0.0.4'), /bad date/);
  assert.throws(() => validateMeta(baseMeta('0.0.4', { status: 'nope' }), '0.0.4'), /bad status/);
  assert.throws(() => validateMeta(baseMeta('0.0.4', { breaking_changes: 'no' }), '0.0.4'), /breaking_changes must be array/);
  assert.throws(() => validateMeta(baseMeta('0.0.4', { version: '0.0.5' }), '0.0.4'), /version=0\.0\.5/);
});

test('readReleaseMeta reads and validates from disk', () => {
  const dir = mkRepo();
  try {
    writeRelease(dir, '0.0.4', baseMeta('0.0.4'));
    const meta = readReleaseMeta(dir, '0.0.4');
    assert.equal(meta.version, '0.0.4');
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('buildReleases fails when no meta.json releases exist', async () => {
  const dir = mkRepo();
  try {
    await assert.rejects(
      () => buildReleases({ root: dir, websiteDir: dir, outPath: join(dir, 'out.js') }),
      /no releases found/,
    );
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('buildReleases fails when present artifact count does not match meta.artifact_count', async () => {
  const dir = mkRepo();
  try {
    const version = '0.0.4';
    const rdir = join(dir, 'release', version);
    mkdirSync(rdir, { recursive: true });
    writeFileSync(join(rdir, 'meta.json'), JSON.stringify(baseMeta(version, { artifact_count: 2 }), null, 2));
    writeFileSync(join(rdir, 'RELEASE_NOTES.md'), `# Fleen ${version}\n\nSummary paragraph.\n`);
    writeFileSync(join(rdir, 'artifact-0.tar.gz'), '');
    await assert.rejects(
      () => buildReleases({ root: dir, websiteDir: dir, outPath: join(dir, 'out.js') }),
      /artifact_count=2 but release dir has 1 artifact\(s\)/,
    );
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
