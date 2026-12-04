// T13 examples data-layer unit tests (Node stdlib only, no build required).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, mkdirSync, writeFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { buildExamples } from '../scripts/examples.js';

function mkRepo() {
  const dir = mkdtempSync(join(tmpdir(), 't13-'));
  mkdirSync(join(dir, 'examples'), { recursive: true });
  mkdirSync(join(dir, 'tests', 'e2e', 'valid'), { recursive: true });
  writeFileSync(
    join(dir, 'Cargo.toml'),
    `[workspace]\n[workspace.package]\nversion = "0.0.11"\nrepository = "https://github.com/example/fleen"\n`,
  );
  return dir;
}

function writeFileExample(dir, version, name, src, opts = {}) {
  const vdir = join(dir, 'examples', version);
  mkdirSync(vdir, { recursive: true });
  writeFileSync(join(vdir, `${name}.fln`), src);
  if (opts.expected !== undefined) writeFileSync(join(vdir, `${name}.expected`), opts.expected);
  if (opts.stderr !== undefined) writeFileSync(join(vdir, `${name}.stderr`), opts.stderr);
  if (opts.exit !== undefined) writeFileSync(join(vdir, `${name}.exit`), opts.exit);
}

function writeProjectExample(dir, version, name, files) {
  const pdir = join(dir, 'examples', version, name);
  mkdirSync(pdir, { recursive: true });
  for (const [rel, content] of Object.entries(files)) {
    const abs = join(pdir, rel);
    mkdirSync(join(abs, '..'), { recursive: true });
    writeFileSync(abs, content);
  }
}

test('buildExamples groups versions desc and scans file + project examples', async () => {
  const dir = mkRepo();
  try {
    writeFileExample(dir, '0.0.1', 'hello', 'print("hi")\n', { expected: 'hi\n' });
    writeProjectExample(dir, '0.0.11', 'tour', {
      'flint.toml': '[package]\nname="tour"\nversion="0.0.11"\n',
      'src/main.fln': 'import util;\nfunc main() { util.greet(); }\n',
      'src/util.fln': 'pub func greet() { print("ok"); }\n',
      'tests/tour_case.expected': 'ok\n',
    });
    const out = join(dir, 'out.js');
    const data = buildExamples({ root: dir, websiteDir: dir, outPath: out });

    assert.deepEqual(data.versions, ['0.0.11', '0.0.1']);
    assert.equal(data.total, 2);
    assert.deepEqual(data.featured, { version: '0.0.11', name: 'tour' });

    const tour = data.groups[0].examples.find((e) => e.name === 'tour');
    assert.equal(tour.kind, 'project');
    assert.equal(tour.playgroundSupported, false);
    assert.match(tour.flintToml, /name="tour"/);
    assert.ok(tour.srcTreeLines.some((l) => l.includes('main.fln')));
    assert.ok(tour.crossModuleSnippet);
    assert.equal(tour.crossModuleSnippet.path, 'src/main.fln');
    assert.match(tour.crossModuleSnippet.text, /import util/);
    assert.equal(tour.expectedOutput.kind, 'stdout');
    assert.equal(tour.expectedOutput.text, 'ok\n');

    const hello = data.groups[1].examples.find((e) => e.name === 'hello');
    assert.equal(hello.kind, 'file');
    assert.equal(hello.playgroundSupported, true);
    assert.equal(hello.expectedOutput.kind, 'stdout');
    assert.equal(hello.expectedOutput.text, 'hi\n');
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('buildExamples resolves expected output from sibling, e2e, or stderr/exit', async () => {
  const dir = mkRepo();
  try {
    writeProjectExample(dir, '0.0.11', 'tour', {
      'flint.toml': '[package]\nname="tour"\nversion="0.0.11"\n',
      'src/main.fln': 'func main() { print("x"); }\n',
    });
    writeFileExample(dir, '0.0.2', 'cast', 'print(42 as string);\n');
    writeFileSync(join(dir, 'tests/e2e/valid/cast.fln'), 'print(42 as string);\n');
    writeFileSync(join(dir, 'tests/e2e/valid/cast.expected'), '42\n');
    writeFileExample(dir, '0.0.2', 'err_exit', 'func main() { panic(); }\n', { stderr: 'boom\n', exit: '1\n' });
    const data = buildExamples({ root: dir, websiteDir: dir, outPath: join(dir, 'out.js') });

    const g02 = data.groups.find((g) => g.version === '0.0.2');
    const cast = g02.examples.find((e) => e.name === 'cast');
    assert.equal(cast.expectedOutput.kind, 'stdout');
    assert.equal(cast.expectedOutput.source, 'e2e');
    assert.equal(cast.e2e.expectedPath, 'tests/e2e/valid/cast.expected');

    const err = g02.examples.find((e) => e.name === 'err_exit');
    assert.equal(err.expectedOutput.kind, 'error');
    assert.equal(err.expectedOutput.stderr, 'boom\n');
    assert.equal(err.expectedOutput.exitCode, '1');
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('buildExamples fails when featured 0.0.11/tour is missing', () => {
  const dir = mkRepo();
  try {
    writeFileExample(dir, '0.0.1', 'hello', 'print("hi")\n');
    assert.throws(
      () => buildExamples({ root: dir, websiteDir: dir, outPath: join(dir, 'out.js') }),
      /featured example examples\/0\.0\.11\/tour not found/,
    );
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('buildExamples on real repo has 0.0.11 tour featured with required fields', () => {
  const dir = mkdtempSync(join(tmpdir(), 't13-real-'));
  try {
    const data = buildExamples({ outPath: join(dir, 'examples.js') });
    assert.ok(data.total >= 18);
    assert.deepEqual(data.featured, { version: '0.0.11', name: 'tour' });
    const tour = data.groups.flatMap((g) => g.examples).find((e) => e.version === '0.0.11' && e.name === 'tour');
    assert.equal(tour.kind, 'project');
    assert.match(tour.flintToml, /\[package\]/);
    assert.ok(tour.srcTreeLines.length > 0);
    assert.ok(tour.crossModuleSnippet);
    assert.match(tour.crossModuleSnippet.text, /import\s+|[A-Za-z_][A-Za-z0-9_]*\./);
    assert.equal(tour.playgroundSupported, false);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});