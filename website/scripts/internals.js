// T15 — 实现内幕 /internals 三页的构建期数据层（PLAN §7.9, D2, D9）。
//
// D2: 内容以 docs/DESIGN.md、docs/BYTECODE.md、SPEC.md 为源，不手抄第二份。
// 本脚本只抽取“结构化骨架”（八阶段表、字节码版本表），正文全部构建期渲染
// 自仓库 Markdown 原文；模板里的叙述文案是本页唯一的本地内容（与 T09 同口径）。
// D9: 表格解析失败（列数/内容漂移）即构建失败。
//
// 输出 `src/config/internals.js`（生成物，gitignore）。零第三方依赖
// （Markdown 渲染用已依赖的 @astrojs/markdown-remark）。
import { dirname, join, resolve } from 'node:path';
import { existsSync, mkdirSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { readUtf8 as readUtf8Shared, readRepoUrl as readRepoUrlShared } from './lib/repo.js';
import { createMarkdownProcessor } from '@astrojs/markdown-remark';

const LABEL = 'T15';
const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..');
const WEBSITE_DIR = resolve(dirname(fileURLToPath(import.meta.url)), '..');

// 解析 Markdown 表格（| a | b | 行 + 表头分隔行），返回行数组（不含分隔行）。
function parseTable(md, headerMarker) {
  const lines = md.split('\n');
  const start = lines.findIndex((l) => l.includes(headerMarker));
  if (start < 0) throw new Error(`${LABEL}: table header not found: ${headerMarker}`);
  const rows = [];
  for (let i = start; i < lines.length; i += 1) {
    const l = lines[i].trim();
    if (!l.startsWith('|')) break;
    if (/^\|[\s-:|]+\|$/.test(l)) continue; // header separator
    const cells = l.replace(/^\|/, '').replace(/\|$/, '').split('|').map((c) => c.trim());
    rows.push(cells);
  }
  if (rows.length < 2) throw new Error(`${LABEL}: table at ${headerMarker} has no body rows`);
  return rows; // rows[0] = header
}

// SPEC.md §6 的 Phase Naming 表：8 个编译阶段（Lex..Execute），列 Phase/Input/Output/Responsibility。
// fleen-verify 是独立环节（SPEC §1 的九段流水线里单独一环），不计入编译阶段表。
export function extractPhasesTable(opts = {}) {
  const root = opts.root ?? ROOT;
  const spec = readUtf8Shared(join(root, 'SPEC.md'), LABEL);
  const rows = parseTable(spec, '| Phase | Input | Output | Responsibility');
  const header = rows[0];
  if (rows.length !== 9) {
    throw new Error(`${LABEL}: SPEC.md phase table has ${rows.length - 1} rows, expected 8`);
  }
  const names = rows.slice(1).map((r) => r[0]);
  const expected = ['Lex', 'ASI', 'Parse', 'Resolve', 'Typeck', 'Lower', 'Codegen', 'Execute'];
  for (const n of expected) {
    if (!names.includes(n)) throw new Error(`${LABEL}: SPEC.md phase table missing phase ${n}: ${names.join(', ')}`);
  }
  return {
    header,
    rows: rows.slice(1).map((r) => ({ phase: r[0], input: r[1], output: r[2], responsibility: r[3] })),
  };
}

// docs/BYTECODE.md §10 的 Versioning 表：v1..v9，列 Bytecode version / Language version / Contents。
export function extractBytecodeVersionTable(opts = {}) {
  const root = opts.root ?? ROOT;
  const bc = readUtf8Shared(join(root, 'docs', 'BYTECODE.md'), LABEL);
  const rows = parseTable(bc, '| Bytecode version | Language version | Contents');
  if (rows.length - 1 < 2) throw new Error(`${LABEL}: BYTECODE.md versioning table too small`);
  const versions = rows.slice(1).map((r) => Number(r[0]));
  for (let i = 0; i < versions.length; i += 1) {
    if (versions[i] !== i + 1) {
      throw new Error(`${LABEL}: BYTECODE.md versioning table not sequential: ${versions.join(', ')}`);
    }
  }
  // 内容驱动规则的行（v8/v9）必须提到 content-driven（大小写不敏感：BYTECODE.md 里是
  // 加粗的 "**content-driven**"，规则不能静默消失）。
  const contentDriven = rows.slice(1).filter((r) => r[2] && r[2].toLowerCase().includes('content-driven'));
  if (contentDriven.length < 2) {
    throw new Error(`${LABEL}: BYTECODE.md versioning table lost the content-driven rows (v8/v9)`);
  }
  return rows.slice(1).map((r) => ({ version: Number(r[0]), language: r[1], contents: r[2] }));
}

// 从 Markdown 文本里切出一个章节标题行（## 或 ###，按精确标题文本匹配）到下一个同级或更高级标题。
export function extractSection(md, sectionTitle, opts = {}) {
  const esc = (s) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  const re = new RegExp(`^(##|###)\\s+${esc(sectionTitle)}\\s*$`, 'm');
  const m = re.exec(md);
  if (!m) throw new Error(`${LABEL}: section not found in source: ${sectionTitle}`);
  const level = m[1].length; // 2 = ##, 3 = ###
  const start = m.index + m[0].length;
  const rest = md.slice(start);
  // 下一章节：同级别（## 对 ##，### 对 ###）或更高级标题。
  const nextRe = level === 3 ? /\n###\s+|\n##\s+/ : /\n##\s+/;
  const nm = rest.search(nextRe);
  return rest.slice(0, nm < 0 ? undefined : nm);
}

async function renderMarkdown(md) {
  const processor = await createMarkdownProcessor({ syntaxHighlight: false });
  const result = await processor.render(md);
  return String(result.code ?? '');
}

// 渲染三页的正文：每页 = 若干“仓库章节切片 + 本地导读”的 HTML 块。
export async function buildInternals(opts = {}) {
  const root = opts.root ?? ROOT;
  const websiteDir = opts.websiteDir ?? WEBSITE_DIR;
  const repoUrl = readRepoUrlShared(root, LABEL);

  const design = readUtf8Shared(join(root, 'docs', 'DESIGN.md'), LABEL);
  const bytecode = readUtf8Shared(join(root, 'docs', 'BYTECODE.md'), LABEL);

  const phases = extractPhasesTable({ root });
  const bcVersions = extractBytecodeVersionTable({ root });

  const pages = [
    {
      slug: 'pipeline',
      // 编译流水线：八个编译阶段的输入输出（SPEC §6）+ 独立静态校验/执行环节（fleen-verify、fleen-vm）
      // + “为什么不在解析期做类型检查”（SPEC §6 规则 + DESIGN §1）。
      sections: [
        {
          title: 'Eight compiler phases (SPEC.md §6 Phase Naming, verbatim columns)',
          body: [
            `<table class="t15-table t15-phases">${phases.header.map((h) => `<th>${h}</th>`).join('')}${phases.rows
              .map((r) => `<tr><td><code>${r.phase}</code></td><td>${r.input}</td><td>${r.output}</td><td>${r.responsibility}</td></tr>`)
              .join('')}</table>`,
            `<p>The compiler's <code>codegen</code> output is not trusted on sight: it is handed to a
            separate, statically-linked check — <code>fleen-verify</code> recomputes per-instruction
            stack depth, opcode gating, and table consistency from <em>docs/BYTECODE.md §8</em> — and
            only then to execution on <code>fleen-vm</code>. The full pipeline is
            <strong>Lex → ASI → Parse → Resolve → Typeck → Lower → Codegen → Verify → Execute</strong>:
            eight of the nine stages run inside <code>fleen-compiler</code> (Verify is the
            separate <code>fleen-verify</code> pass above; Execute is the VM).</p>`,
            `<p>Rule (SPEC §6): <em>each phase is a pure function with explicit inputs and outputs, shares no mutable
            state, and can be tested in isolation — never skip a phase</em> (no “type-check while parsing” shortcuts).</p>`,
          ],
        },
        {
          title: 'Positioning: why a compiler at all',
          html: await renderMarkdown(extractSection(design, '1. Positioning')),
        },
      ],
      sources: [
        { path: 'SPEC.md', anchor: '#6-Compilation-Phases' },
        { path: 'docs/DESIGN.md', anchor: '#1-Positioning' },
      ],
    },
    {
      slug: 'bytecode',
      // 字节码与校验器：v1→v9 演进表（数据层抽取）+ 内容驱动版本规则（§10 原文渲染）。
      sections: [
        {
          title: 'v1 → v9 evolution (from docs/BYTECODE.md §10)',
          body: [
            `<table class="t15-table t15-bc-versions"><tr><th>Bytecode</th><th>Language</th><th>Contents</th></tr>${bcVersions
              .map((r) => `<tr><td>${r.version}</td><td>${r.language}</td><td>${r.contents}</td></tr>`)
              .join('')}</table>`,
          ],
        },
        {
          title: 'The content-driven version rule (BYTECODE.md §10, verbatim)',
          html: await renderMarkdown(extractSection(bytecode, '10. Versioning')),
        },
        {
          title: 'What fleen-verify guarantees (BYTECODE.md §8)',
          html: await renderMarkdown(extractSection(bytecode, '8. Responsibilities of fleen-verify')),
        },
        {
          // 页面导读承诺了 .flnc 文件布局（T15 review）：正文必须真的渲染 §9。
          title: 'The .flnc binary layout (BYTECODE.md §9, verbatim)',
          html: await renderMarkdown(extractSection(bytecode, '9. Binary Serialization (`.flnc`)')),
        },
      ],
      sources: [
        { path: 'docs/BYTECODE.md', anchor: '#10-Versioning' },
        { path: 'docs/BYTECODE.md', anchor: '#8-Responsibilities-of-fleen-verify' },
        { path: 'docs/BYTECODE.md', anchor: '#9-binary-serialization-flnc' },
      ],
    },
    {
      slug: 'vm',
      // 虚拟机：栈式执行 + 帧布局 + 错误携带行列号（BYTECODE §3 原文渲染）。
      sections: [
        {
          title: 'Stack machine, frames, and values (BYTECODE.md §3.1–§3.2, verbatim)',
          html: await renderMarkdown(
            extractSection(bytecode, '3.1 Stacks') + '\n' + extractSection(bytecode, '3.2 Value Representation'),
          ),
        },
        {
          // 页面导读与 PLAN §7.9 都点名“帧布局”（T15 review）：调用约定/帧布局在 §3.3。
          title: 'Frames and the calling convention (BYTECODE.md §3.3, verbatim)',
          html: await renderMarkdown(extractSection(bytecode, '3.3 Calling Convention')),
        },
        {
          title: 'How runtime errors carry source locations (span_map)',
          body: [
            `<p>From 0.0.2 on, every function body carries a <code>span_map</code>
            (instruction offset → source location, <em>docs/BYTECODE.md §2 Function Table</em>).
            The VM walks it when a runtime error fires, so <code>RuntimeError</code> reports
            <strong>line and column</strong> of the offending bytecode, not just the failing opcode.</p>`,
          ],
        },
        {
          title: 'Runtime errors (BYTECODE.md §3.4, verbatim)',
          html: await renderMarkdown(extractSection(bytecode, '3.4 VM Errors')),
        },
      ],
      sources: [
        { path: 'docs/BYTECODE.md', anchor: '#3-Runtime-Model-VM' },
        { path: 'docs/BYTECODE.md', anchor: '#33-calling-convention' },
        { path: 'docs/BYTECODE.md', anchor: '#34-VM-Errors' },
      ],
    },
  ];

  for (const p of pages) {
    p.repoUrl = repoUrl;
  }

  const data = { pages, repoUrl };
  const outPath = opts.outPath ?? join(websiteDir, 'src', 'config', 'internals.js');
  mkdirSync(dirname(outPath), { recursive: true });
  writeFileSync(
    outPath,
    `// Auto-generated by scripts/internals.js (T15). Do not edit by hand.\nexport const INTERNALS = ${JSON.stringify(data, null, 2)};\n`,
  );
  return data;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const data = await buildInternals();
  console.log(`T15 OK: internals data — ${data.pages.length} page(s) (pipeline/bytecode/vm)`);
}
