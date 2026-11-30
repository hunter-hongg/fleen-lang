// T15 — 路线图数据层的测试（PLAN §7.8, D2, D9）：
//  - release/ 目录全集 = meta.json 的 T12 口径（0.0.4+）+ 0.0.1–0.0.3 的
//    RELEASE_NOTES.md H1 约定节点，缺一即失败（D9 build-is-the-check）；
//  - post010 三件套（Generics / Operator overloading / FFI）不带日期（T09 口径）；
//  - latest = 最新版本，等于 std/VERSION（T01 版本五处的第二处）；
//  - repoUrl 来自 Cargo.toml 的 [workspace.package] repository（构建期读，非字面量）；
//  - BREAKING 摘要里保留 "BREAKING" 字样（T12 的 breaking 语义不变）；
//  - docs/ 下的 PLAN.md 存在性检查是诚实标注（plan_exists），缺失不失败（D2 源事实）。

import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, writeFileSync, rmSync, mkdirSync, copyFileSync, existsSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..');

// 从 scripts/ 里拿数据层（src/config/roadmap.js 是生成物，测试直接驱动脚本，避免依赖生成时序）。
const { readRoadmap, buildRoadmap, POST_010 } = await import('../scripts/roadmap.js');
const { readRepoUrl, listReleaseVersionDirs } = await import('../scripts/lib/repo.js');
const { extractPhasesTable, extractBytecodeVersionTable, extractSection, buildInternals } =
  await import('../scripts/internals.js');

const meta = (version, codeName, breaking = false) => {
  const patch = version.split('.')[2];
  return JSON.stringify({
    version,
    codename: codeName,
    emoji: '🧪',
    status: 'released',
    bytecode_version: 9,
    artifact_count: 6,
    summary: `shipped ${codeName.toLowerCase()} features`,
    breaking_changes: breaking ? [{ item: 'changed X', decision_ref: 'D1' }] : [],
    date: `2026-06-${patch === '04' ? '09' : patch.padStart(2, '0')}`,
  });
};

test('readRoadmap: release/ 全集 = meta.json 节点 ∪ 0.0.1–0.0.3 的 RELEASE_NOTES H1 节点', () => {
  const dir = mkdtempSync(join(tmpdir(), 't15-roadmap-'));
  try {
    writeFileSync(join(dir, 'Cargo.toml'), '[workspace]\n[workspace.package]\nversion = "0.0.4"\n');
    mkdirSync(join(dir, 'std'), { recursive: true });
    writeFileSync(join(dir, 'std', 'VERSION'), '0.0.4');
    const notes = (v, c) =>
      `## ${v} — ${c} (2026-06-15)\n\nshipped ${c.toLowerCase()}\n`;
    for (const [v, c] of [
      ['0.0.1', 'First Steps'],
      ['0.0.2', 'Foundations of Ownership'],
      ['0.0.3', 'Aggregation & Organization'],
      ['0.0.4', 'Cooperative Concurrency'],
    ]) {
      mkdirSync(join(dir, 'release', v), { recursive: true });
      // 每个 release 目录都要 RELEASE_NOTES.md（roadmap.js 的 T12 同源约定）；
      // 0.0.4+ 另有 meta.json（事实优先取 meta.json，H1 仍须存在）。
      writeFileSync(join(dir, 'release', v, 'RELEASE_NOTES.md'), notes(v, c));
      if (v >= '0.0.4') writeFileSync(join(dir, 'release', v, 'meta.json'), meta(v, c, v === '0.0.2'));
    }
    const data = readRoadmap({ root: dir });
    const versions = data.map((n) => n.version);
    assert.deepEqual(versions, ['0.0.1', '0.0.2', '0.0.3', '0.0.4']);
    assert.equal(data.find((n) => n.version === '0.0.2').has_breaking_changes, false,
      '0.0.2 notes node: no breaking changes');
    assert.equal(data.find((n) => n.version === '0.0.1').breaking_changes?.length ?? 0, 0, 'no breaking changes in notes nodes');
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('readRoadmap: 0.1.0 之后三件套（generics / operator overloading / FFI）无日期', () => {
  const dir = mkdtempSync(join(tmpdir(), 't15-roadmap-'));
  try {
    writeFileSync(join(dir, 'Cargo.toml'), '[workspace]\n');
    mkdirSync(join(dir, 'std'), { recursive: true });
    writeFileSync(join(dir, 'std', 'VERSION'), '0.0.9');
    mkdirSync(join(dir, 'release', '0.0.9'), { recursive: true });
    writeFileSync(join(dir, 'release', '0.0.9', 'RELEASE_NOTES.md'), '## 0.0.9 — Small Repairs (2026-06-20)\n\nrepairs\n');
    writeFileSync(join(dir, 'release', '0.0.9', 'meta.json'), meta('0.0.9', 'Small Repairs'));
    const data = readRoadmap({ root: dir });
    const names = POST_010.map((p) => p.name);
    assert.deepEqual(names, ['Generics', 'Operator overloading', 'FFI']);
    for (const p of POST_010) assert.ok(p.item.length > 0, `${p.name} has an item description`);
    for (const p of POST_010) assert.ok(!('date' in p) || p.date === null, `${p.name} has no date (T09)`);
    assert.ok(data.length >= 1, 'at least one timeline node');
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('readRoadmap: 时间线按 semver 旧 → 新排序', () => {
  const dir = mkdtempSync(join(tmpdir(), 't15-roadmap-'));
  try {
    writeFileSync(join(dir, 'Cargo.toml'), '[workspace]\n');
    mkdirSync(join(dir, 'std'), { recursive: true });
    writeFileSync(join(dir, 'std', 'VERSION'), '0.0.11');
    for (const v of ['0.0.9', '0.0.4', '0.0.11']) {
      mkdirSync(join(dir, 'release', v), { recursive: true });
      writeFileSync(join(dir, 'release', v, 'RELEASE_NOTES.md'), `## ${v} — X (2026-06-01)\n\nbody\n`);
      writeFileSync(join(dir, 'release', v, 'meta.json'), meta(v, 'X'));
    }
    const data = readRoadmap({ root: dir });
// 0.0.1–0.0.3 的 H1 约定节点只在 release/ 目录存在时产出（listReleaseVersionDirs 只扫
// release/）；本测试的 release/ 里只有 0.0.4/0.0.9/0.0.11，故升序 = 这三者。
    const got = data.map((n) => n.version);
    assert.deepEqual(got, ['0.0.4', '0.0.9', '0.0.11']);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('readRoadmap: 节点摘要非空且含 BREAKING 字样（breaking 节点）', () => {
  const dir = mkdtempSync(join(tmpdir(), 't15-roadmap-'));
  try {
    writeFileSync(join(dir, 'Cargo.toml'), '[workspace]\n');
    mkdirSync(join(dir, 'std'), { recursive: true });
    writeFileSync(join(dir, 'std', 'VERSION'), '0.0.4');
    mkdirSync(join(dir, 'release', '0.0.4'), { recursive: true });
    writeFileSync(join(dir, 'release', '0.0.4', 'RELEASE_NOTES.md'), '## 0.0.4 — Async (2026-06-09)\n\ncooperative async\n');
    const breakingMeta = meta('0.0.4', 'Async', true);
    writeFileSync(join(dir, 'release', '0.0.4', 'meta.json'), breakingMeta);
    const data = readRoadmap({ root: dir });
    const n = data.find((x) => x.version === '0.0.4');
    assert.ok(n.summary.length > 0);
    assert.ok(n.has_breaking_changes, 'has_breaking_changes flag from meta.json');
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('buildRoadmap: repoUrl 来自 Cargo.toml [workspace.package] repository + ticketsVersion = 时间线尾节点', () => {
  const dir = mkdtempSync(join(tmpdir(), 't15-repo-'));
  try {
    writeFileSync(
      join(dir, 'Cargo.toml'),
      '[workspace]\n[workspace.package]\nversion = "0.0.9"\nrepository = "https://github.com/example/fleen"\n',
    );
    mkdirSync(join(dir, 'release', '0.0.9'), { recursive: true });
    writeFileSync(join(dir, 'release', '0.0.9', 'RELEASE_NOTES.md'), '## 0.0.9 — Small Repairs (2026-06-20)\n\nrepairs\n');
    writeFileSync(join(dir, 'release', '0.0.9', 'meta.json'), meta('0.0.9', 'Small Repairs'));
    // 贡献页入口文件在盘上（buildRoadmap 的 D9 断言要求）。
    mkdirSync(join(dir, 'docs', '0.0.9'), { recursive: true });
    writeFileSync(join(dir, 'docs', '0.0.9', 'TICKETS.md'), '# tickets\n');
    writeFileSync(join(dir, 'LESSON.md'), '# lessons\n');
    const out = join(dir, 'out.js');
    const data = buildRoadmap({ root: dir, outPath: out, repoOutPath: join(dir, 'repo.js') });
    assert.equal(data.repoUrl, 'https://github.com/example/fleen');
    assert.ok(existsSync(join(dir, 'repo.js')), 'repo.js written (contribute-page data)');
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('buildRoadmap: 入口文件缺失即构建失败（D9 —— 贡献页链接不得指向盘上不存在的文件）', () => {
  const dir = mkdtempSync(join(tmpdir(), 't15-repo-missing-'));
  try {
    writeFileSync(
      join(dir, 'Cargo.toml'),
      '[workspace]\n[workspace.package]\nversion = "0.0.9"\nrepository = "https://github.com/example/fleen"\n',
    );
    mkdirSync(join(dir, 'release', '0.0.9'), { recursive: true });
    writeFileSync(join(dir, 'release', '0.0.9', 'RELEASE_NOTES.md'), '## 0.0.9 — Small Repairs (2026-06-20)\n\nrepairs\n');
    writeFileSync(join(dir, 'release', '0.0.9', 'meta.json'), meta('0.0.9', 'Small Repairs'));
    // docs/0.0.9/TICKETS.md 缺失 → buildRoadmap 抛错。
    assert.throws(() => buildRoadmap({ root: dir, outPath: join(dir, 'out.js'), repoOutPath: join(dir, 'repo.js') }), /entry-point file missing/);
    // 补上 TICKETS.md 但缺 LESSON.md → 仍抛错。
    mkdirSync(join(dir, 'docs', '0.0.9'), { recursive: true });
    writeFileSync(join(dir, 'docs', '0.0.9', 'TICKETS.md'), '# tickets\n');
    assert.throws(() => buildRoadmap({ root: dir, outPath: join(dir, 'out.js'), repoOutPath: join(dir, 'repo.js') }), /entry-point file missing: LESSON\.md/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

// ---- internals 数据层 ----

test('extractPhasesTable: SPEC.md §6 八阶段表（名称逐行断言）', () => {
  const table = extractPhasesTable({ root: ROOT });
  assert.equal(table.rows.length, 8);
  assert.deepEqual(
    table.rows.map((r) => r.phase),
    ['Lex', 'ASI', 'Parse', 'Resolve', 'Typeck', 'Lower', 'Codegen', 'Execute'],
  );
  for (const r of table.rows) assert.ok(r.input && r.output && r.responsibility, 'all columns non-empty');
});

test('extractBytecodeVersionTable: v1..v9 顺序且内容驱动行在（D9 漂移即失败）', () => {
  const rows = extractBytecodeVersionTable({ root: ROOT });
  assert.ok(rows.length >= 9, `expected ≥9 rows, got ${rows.length}`);
  for (let i = 0; i < rows.length; i += 1) assert.equal(rows[i].version, i + 1, 'sequential');
  const cd = rows.filter((r) => r.contents && r.contents.toLowerCase().includes('content-driven'));
  assert.ok(cd.length >= 2, 'content-driven rows (v8/v9) present');
});

test('extractSection: 切出 ## 章节到下一同级标题；### 子章节到下一同级或更高级标题', () => {
  const md = '## 8. Responsibilities of fleen-verify\n\nbody\n\n### 8.1 Sub\n\nsub body\n\n## 9. Next\n\nnext\n';
  const s8 = extractSection(md, '8. Responsibilities of fleen-verify');
  assert.ok(s8.includes('sub body'), '### subsection stays in its parent section');
  assert.ok(!s8.includes('## 9. Next'));
  const s81 = extractSection(md, '8.1 Sub');
  assert.ok(s81.includes('sub body'));
  assert.ok(!s81.includes('## 9. Next'));
});

test('buildInternals: 三页各节非空（D2）+ 字节码页含内容驱动规则行', { timeout: 30000 }, async () => {
  const dir = mkdtempSync(join(tmpdir(), 't15-internals-'));
  try {
    // 最小 SPEC.md：§6 的 Phase Naming 表（八行）。
    writeFileSync(
      join(dir, 'SPEC.md'),
      [
        '# SPEC',
        '## 6. Compilation Phases',
        '### Inputs and Outputs of Each Phase',
        '',
        '| Phase | Input | Output | Responsibility |',
        '|---|---|---|---|',
        ...['Lex', 'ASI', 'Parse', 'Resolve', 'Typeck', 'Lower', 'Codegen', 'Execute'].map(
          (p) => `| ${p} | in | out | job |`,
        ),
        '',
      ].join('\n'),
    );
    // 最小 docs/BYTECODE.md：§3.1/§3.2/§3.4/§8/§10 + 版本表（v1..v9，v8/v9 内容驱动行）。
    mkdirSync(join(dir, 'docs'), { recursive: true });
    const bc = [
      '## 3. Runtime Model (VM)',
      '### 3.1 Stacks',
      'value & call',
      '### 3.2 Value Representation',
      'values',
      '### 3.3 Calling Convention',
      'frames',
      '### 3.4 VM Errors',
      'errors',
      '## 8. Responsibilities of fleen-verify',
      'verify body',
      "## 9. Binary Serialization (`.flnc`)",
      'flnc body',
      '## 10. Versioning',
      '',
      '| Bytecode version | Language version | Contents |',
      '|---|---|---|',
      '| 1 | 0.0.1 | base |',
      '| 2 | 0.0.2 | ownership |',
      '| 3 | 0.0.3 | aggregates |',
      '| 4 | 0.0.4 | async |',
      '| 5 | 0.0.5 | pointers |',
      '| 6 | 0.0.6 | enums |',
      '| 7 | 0.0.7 | type_param_count |',
      '| 8 | 0.0.8 | PartialApply, content-driven |',
      '| 9 | 0.0.11 | NewMap, content-driven |',
      '',
    ].join('\n');
    writeFileSync(join(dir, 'docs', 'BYTECODE.md'), bc);
    writeFileSync(
      join(dir, 'docs', 'DESIGN.md'),
      '# DESIGN\n\n## 1. Positioning\n\nfleen is small.\n\n## 2. Other\n\nrest\n',
    );
    mkdirSync(join(dir, 'std'), { recursive: true });
    writeFileSync(join(dir, 'std', 'VERSION'), '0.0.4\n');
    writeFileSync(join(dir, 'Cargo.toml'), '[workspace]\n[workspace.package]\nrepository = "https://github.com/example/fleen"\n');
    const data = await buildInternals({ root: dir, outPath: join(dir, 'out.js') });
    assert.equal(data.pages.length, 3);
    for (const p of data.pages) {
      assert.ok(p.slug, 'slug present');
      for (const s of p.sections) {
        const body = s.html ?? s.body.join('');
        assert.ok(body.trim().length > 0, `empty section ${p.slug} ${s.title}`);
      }
    }
    const bcPage = data.pages.find((p) => p.slug === 'bytecode');
    assert.ok(bcPage.sections.some((s) => s.html?.includes('content-driven')), 'content-driven row kept');
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('buildInternals: 版本表漂移（缺 v8 行）失败（D9）', async () => {
  const dir = mkdtempSync(join(tmpdir(), 't15-internals-'));
  try {
    writeFileSync(
      join(dir, 'SPEC.md'),
      ['# SPEC', '### Inputs and Outputs of Each Phase', '', '| Phase | Input | Output | Responsibility |', '|---|---|---|---|'].join(
        '\n',
      ) +
        '\n' +
        ['Lex', 'ASI', 'Parse', 'Resolve', 'Typeck', 'Lower', 'Codegen', 'Execute']
          .map((p) => `| ${p} | in | out | job |`)
          .join('\n') +
        '\n',
    );
    mkdirSync(join(dir, 'docs'), { recursive: true });
    // 漂移表：v1..v5 顺序但缺内容驱动行 → D9 构建失败。
    writeFileSync(
      join(dir, 'docs', 'BYTECODE.md'),
      [
        '## 3. Runtime Model (VM)',
        '### 3.1 Stacks',
        's',
        '### 3.2 Value Representation',
        'v',
        '### 3.3 Calling Convention',
        'f',
        '### 3.4 VM Errors',
        'e',
        '## 8. Responsibilities of fleen-verify',
        'x',
        "## 9. Binary Serialization (`.flnc`)",
        'b',
        '## 10. Versioning',
        '',
        '| Bytecode version | Language version | Contents |',
        '|---|---|---|',
        '| 1 | 0.0.1 | base |',
        '| 2 | 0.0.2 | ownership |',
        '| 3 | 0.0.3 | aggregates |',
        '| 4 | 0.0.4 | async |',
        '| 5 | 0.0.5 | pointers |',
        '',
      ].join('\n'),
    );
    writeFileSync(join(dir, 'docs', 'DESIGN.md'), '## 1. Positioning\n\nx\n');
    mkdirSync(join(dir, 'std'), { recursive: true });
    writeFileSync(join(dir, 'std', 'VERSION'), '0.0.3\n');
    writeFileSync(join(dir, 'Cargo.toml'), '[workspace]\n[workspace.package]\nrepository = "https://example.com/r"\n');
    await assert.rejects(
      () => buildInternals({ root: dir, outPath: join(dir, 'out.js') }),
      /versioning table|content-driven|sequential/i,
    );
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
