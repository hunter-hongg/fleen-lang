// T09 homepage data-layer unit tests (Node stdlib only, no build required).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, mkdirSync, writeFileSync, readFileSync, existsSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { extractFencedBlock, extractFunc, sliceLines, extractHighlights, buildHomepage } from '../scripts/homepage.js';

test('extractFencedBlock pulls verbatim fenced content', () => {
  const md = 'before\n```fleen\nfunc f() = 1\n```\nafter\n```bash\nls\n```';
  assert.equal(extractFencedBlock(md, 'fleen', 0), 'func f() = 1');
  assert.equal(extractFencedBlock(md, 'bash', 0), 'ls');
});

test('extractFunc extracts a complete balanced func', () => {
  const src = 'func fib(n: int): int {\n    if n < 2 { n }\n    else { fib(n - 1) + fib(n - 2) }\n}\n\nfunc x() = 2';
  const out = extractFunc(src, 'fib');
  assert.ok(out.startsWith('func fib'));
  assert.ok(out.endsWith('}'));
  assert.ok(out.includes('fib(n - 1) + fib(n - 2)'));
});

test('sliceLines returns contiguous verbatim lines, dedented, 1-based inclusive', () => {
  const src = 'a\n    b\n    c\nd';
  assert.equal(sliceLines(src, 2, 3), 'b\nc');
});

test('extractHighlights takes first N top-level Highlights bullets as plain text', () => {
  const md = `# T\n\n## Highlights\n\n- **First thing (D1)** — detail here\n  continuation\n- \`Second\` thing\n- third\n- fourth\n\n## Breaking changes\n\n- nope\n`;
  assert.deepEqual(extractHighlights(md, 3), ['First thing (D1)', 'Second thing', 'third']);
});

test('buildHomepage injects version facts and verbatim snippets; fails loudly', () => {
  const dir = mkdtempSync(join(tmpdir(), 't09-'));
  try {
    // minimal repo skeleton
    mkdirSync(join(dir, 'release', '0.0.9'), { recursive: true });
    mkdirSync(join(dir, 'release', '0.0.8'), { recursive: true });
    mkdirSync(join(dir, 'std'), { recursive: true });
    writeFileSync(join(dir, 'Cargo.toml'), '[workspace]\n[workspace.package]\nversion = "0.0.9"\nrepository = "https://github.com/example/fleen"\n');
    writeFileSync(join(dir, 'std', 'VERSION'), '0.0.9');
    const meta = (v) => JSON.stringify({ version: v, codename: 'X', emoji: '🦊', status: 'released', bytecode_version: 8, breaking_changes: [] });
    writeFileSync(join(dir, 'release', '0.0.9', 'meta.json'), meta('0.0.9'));
    writeFileSync(join(dir, 'release', '0.0.8', 'meta.json'), meta('0.0.8'));
    writeFileSync(
      join(dir, 'release', '0.0.9', 'RELEASE_NOTES.md'),
      '# Fleen 0.0.9\n\n## Highlights\n\n- **A**\n- **B**\n- **C**\n- **D**\n',
    );
    // README with fib + examples sources used by buildHomepage
    writeFileSync(join(dir, 'README.md'), '# Fleen\n\n```fleen\nfunc fib(n: int): int {\n    n\n}\n```\n');
    const tour02 = join(dir, 'examples', '0.0.2');
    mkdirSync(tour02, { recursive: true });
    // build a tour.fln with anchors at the line numbers buildHomepage slices
    const tour02Lines = Array.from({ length: 60 }, (_, i) => `line ${i + 1}`);
    tour02Lines[20] = 'func div(a: int, b: int): Result<int, string> {';
    tour02Lines[21] = '    if b == 0 { Err("division by zero") } else { Ok(a / b) }';
    tour02Lines[22] = '}';
    tour02Lines[42] = '    owner = "vm"';
    tour02Lines[43] = '    keeper = move owner        // transfer';
    tour02Lines[44] = '    twin = clone keeper        // deep copy';
    tour02Lines[45] = '    print("moved: ", keeper, " / cloned: ", twin)';
    writeFileSync(join(tour02, 'tour.fln'), tour02Lines.join('\n'));
    const e6 = join(dir, 'examples', '0.0.6', 'tour', 'tests');
    mkdirSync(e6, { recursive: true });
    const enumLines = Array.from({ length: 30 }, (_, i) => `e ${i + 1}`);
    enumLines[4] = 'enum Signal {';
    enumLines[5] = '    Stop,';
    enumLines[6] = '    Note(int),';
    enumLines[7] = '}';
    enumLines[8] = '';
    enumLines[9] = 'func describe(s: Signal): string {';
    enumLines[10] = '    choose s {';
    enumLines[11] = '        when Stop { "stop" }';
    enumLines[12] = '        when Note(n) { n as string }';
    enumLines[13] = '    }';
    enumLines[14] = '}';
    writeFileSync(join(e6, 'enum_case.fln'), enumLines.join('\n'));
    const e4 = join(dir, 'examples', '0.0.4', 'tour', 'src');
    mkdirSync(e4, { recursive: true });
    const pipeLines = Array.from({ length: 30 }, (_, i) => `p ${i + 1}`);
    pipeLines[4] = 'pub async func half(n: int): Result<int, string> {';
    pipeLines[5] = '    if n == 0 { Err("cannot halve zero") } else { Ok(n / 2) }';
    pipeLines[6] = '}';
    writeFileSync(join(e4, 'pipeline.fln'), pipeLines.join('\n'));
    const e11 = join(dir, 'examples', '0.0.11');
    mkdirSync(e11, { recursive: true });
    const mapLines = Array.from({ length: 30 }, (_, i) => `m ${i + 1}`);
    mapLines[14] = '    m = map { 1 -> "one", 2 -> "two", 3 -> "three" };';
    mapLines[15] = '    print("len:", std.map.len(m) as string);  // 3';
    writeFileSync(join(e11, 'map_demo.fln'), mapLines.join('\n'));
    const e3 = join(dir, 'examples', '0.0.3', 'tour', 'src', 'shapes');
    mkdirSync(e3, { recursive: true });
    const modLines = Array.from({ length: 30 }, (_, i) => `s ${i + 1}`);
    modLines[10] = 'pub struct Point { x: int, y: int }';
    modLines[11] = '';
    modLines[12] = '/// The origin point.';
    modLines[13] = 'pub func origin(): Point = Point { x: 0, y: 0 }';
    writeFileSync(join(e3, 'mod.fln'), modLines.join('\n'));

    const out = join(dir, 'out.js');
    const data = buildHomepage({ root: dir, websiteDir: dir, outPath: out });
    assert.equal(data.version, '0.0.9');
    assert.equal(data.previous.version, '0.0.8');
    assert.equal(data.versionStage, '0.0.x');
    assert.ok(data.installCommand.includes('v0.0.9'));
    assert.equal(data.quickstartCommands.length, 3);
    assert.deepEqual(data.highlights, ['A', 'B', 'C']);
    assert.ok(data.snippets.hero.includes('func fib'));
    assert.ok(existsSync(out));
    assert.ok(readFileSync(out, 'utf8').includes('export const HOME'));

    // version disagreement → loud failure
    writeFileSync(join(dir, 'std', 'VERSION'), '0.0.8');
    assert.throws(() => buildHomepage({ root: dir, websiteDir: dir, outPath: out }), /version disagreement/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('no literal 0.0.x version in T09 homepage and stub templates', () => {
  const files = [
    '../src/components/Home.astro',
    '../src/pages/index.astro',
    '../src/pages/zh/index.astro',
    ...['contribute', 'download', 'examples', 'play', 'releases', 'roadmap'].flatMap((p) => [
      `../src/pages/${p}.astro`,
      `../src/pages/zh/${p}.astro`,
    ]),
  ];
  for (const rel of files) {
    const src = readFileSync(new URL(rel, import.meta.url), 'utf8');
    assert.ok(!/\b0\.0\.\d+\b/.test(src), `literal 0.0.x in ${rel}`);
  }
});
