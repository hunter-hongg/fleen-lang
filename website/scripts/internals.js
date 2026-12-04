// T15 — build-time data layer for the three /internals pages (PLAN §7.9, D2, D9).
//
// D2: content is sourced from docs/DESIGN.md, docs/BYTECODE.md, and SPEC.md; nothing
// is hand-copied a second time. This script extracts only the "structured skeleton"
// (the eight-phase table, the bytecode version table); all body prose is rendered at
// build time from the repository Markdown itself; the narrative copy in the templates
// is the only local content on the page (same posture as T09).
// D9: a table parse failure (column count / content drift) fails the build.
//
// Outputs `src/config/internals.js` (generated, gitignored). Zero third-party deps
// (Markdown rendering uses the already-depended-on @astrojs/markdown-remark).
import { dirname, join, resolve } from 'node:path';
import { existsSync, mkdirSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { readUtf8 as readUtf8Shared, readRepoUrl as readRepoUrlShared } from './lib/repo.js';
import { createMarkdownProcessor } from '@astrojs/markdown-remark';

const LABEL = 'T15';
const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..');
const WEBSITE_DIR = resolve(dirname(fileURLToPath(import.meta.url)), '..');

// Parse a Markdown table (| a | b | lines + the header separator row); returns the rows without the separator.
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

// The Phase Naming table in SPEC.md §6: the 8 compile phases (Lex..Execute), columns Phase/Input/Output/Responsibility.
// fleen-verify is a separate stage (its own link in the SPEC §1 nine-stage pipeline) and is not counted in the compile-phase table.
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

// The Versioning table in docs/BYTECODE.md §10: v1..v9, columns Bytecode version / Language version / Contents.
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
  // The content-driven rule rows (v8/v9) must mention content-driven (case-insensitive: BYTECODE.md
  // uses the bold "**content-driven**"; the rule may not silently disappear).
  const contentDriven = rows.slice(1).filter((r) => r[2] && r[2].toLowerCase().includes('content-driven'));
  if (contentDriven.length < 2) {
    throw new Error(`${LABEL}: BYTECODE.md versioning table lost the content-driven rows (v8/v9)`);
  }
  return rows.slice(1).map((r) => ({ version: Number(r[0]), language: r[1], contents: r[2] }));
}

// Slice a section out of Markdown text: from a heading line (## or ###, matched on the exact heading text) to the next same-or-higher-level heading.
export function extractSection(md, sectionTitle, opts = {}) {
  const esc = (s) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  const re = new RegExp(`^(##|###)\\s+${esc(sectionTitle)}\\s*$`, 'm');
  const m = re.exec(md);
  if (!m) throw new Error(`${LABEL}: section not found in source: ${sectionTitle}`);
  const level = m[1].length; // 2 = ##, 3 = ###
  const start = m.index + m[0].length;
  const rest = md.slice(start);
  // Next section: a heading of the same level (## vs ##, ### vs ###) or a higher one.
  const nextRe = level === 3 ? /\n###\s+|\n##\s+/ : /\n##\s+/;
  const nm = rest.search(nextRe);
  return rest.slice(0, nm < 0 ? undefined : nm);
}

async function renderMarkdown(md) {
  const processor = await createMarkdownProcessor({ syntaxHighlight: false });
  const result = await processor.render(md);
  return String(result.code ?? '');
}

// Render the bodies of the three pages: each page = several HTML blocks of "repo section slice + local lead-in".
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
      // Compile pipeline: the eight compile phases' inputs/outputs (SPEC §6) + the separate static-verification/
      // execution stages (fleen-verify, fleen-vm) + "why type-checking is not done during parsing" (SPEC §6 rule + DESIGN §1).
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
      // Bytecode & verifier: the v1→v9 evolution table (extracted by the data layer) + the content-driven version rule (§10 rendered verbatim).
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
          // The page lead-in promises the .flnc file layout (T15 review): the body must actually render §9.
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
      // VM: stack-based execution + frame layout + errors carrying line/column numbers (BYTECODE §3 rendered verbatim).
      sections: [
        {
          title: 'Stack machine, frames, and values (BYTECODE.md §3.1–§3.2, verbatim)',
          html: await renderMarkdown(
            extractSection(bytecode, '3.1 Stacks') + '\n' + extractSection(bytecode, '3.2 Value Representation'),
          ),
        },
        {
          // Both the page lead-in and PLAN §7.9 name-check "frame layout" (T15 review): the calling convention/frame layout lives in §3.3.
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
