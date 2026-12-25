// T14 — build-time data layer for the standard library reference /docs/std.
//
// D2: std/*.fln sources + std/VERSION + CHANGELOG.md are the only content source;
// signatures are parsed from the sources, never hand-copied (PLAN §7.3). One page per
// module (io / str / num / arr / collection / os / time / async / concurrent / map).
//
// Parsing strategy (a parse failure = build failure, D2 "build-is-the-check"):
//
//   (a) Fleen source exports: `pub func f(p: t): r = ...` (e.g. from_int in str/num)
//       — matched line by line against `pub (async|unsafe|trusted)* func name(params): ret`.
//   (b) intrinsic doc exports: comment blocks listing fully-qualified names + call shapes
//       (io / os / time / arr / collection / map, etc.) —
//       matching the `std.<module>.<export>` token (`[\w.]+` stops after the dot, so it
//       does not swallow an `import std.x` prefix); de-duplicated per block, with the
//       parameter list that follows extracted.
//   (c) type exports: `pub enum E<T, ...> { ... }` (result, 0.0.10 D1) —
//       the result page is covered by language reference chapter 13; not parsed here.
//
// Completion table (INLINE_EXPORTS):
//   Only for modules whose comment header declares builtins/inline behavior without a
//   per-item fully-qualified call shape (async / concurrent / collection iter + range).
//   Signatures match BuiltinSig in fleen-compiler/src/typeck/builtins.rs. It fires only
//   when a module parses 0 entries; when entries parse, it never overrides them (to avoid
//   masking a parsing gap).
//
// "New in 0.0.x" comes from CHANGELOG.md: version entries are matched by
// fully-qualified name (a hit records the version); no hit records baseline
// (pre-existing items of the first 0.0.3 std batch; dates are never fabricated).
//
// Version facts: std/VERSION must equal the Cargo.toml [workspace.package] version
// (reuses readVersionFacts from lib/repo.js, the T01 assertion; a mismatch throws).
//
// Outputs `src/config/std.js` (generated, do not hand-edit, see website/.gitignore).
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import {
  readVersionFacts as readVersionFactsShared,
  readRepoUrl as readRepoUrlShared,
  readUtf8 as readUtf8Shared,
} from './lib/repo.js';

const SCRIPTS_DIR = dirname(fileURLToPath(import.meta.url));
const ROOT = resolve(SCRIPTS_DIR, '..', '..'); // fleen repo root
const WEBSITE_DIR = resolve(SCRIPTS_DIR, '..'); // website/

// T14 scope (docs/website/TICKETS.md): reference pages for these modules.
// std/mod.fln (the root module, pure documentation with no exports) gets no page.
// The `collection` page is made of two leaf module files: iter (schematic iterator helpers)
// and range (MakeRange constructors); collection/mod.fln is import documentation only, not a source file.
// `result`'s Ok/Err/Result are prelude builtins (0.0.10 D2, covered by language reference chapter 13);
// std/result.fln is not parsed.
const MODULES = ['io', 'str', 'num', 'arr', 'collection', 'os', 'time', 'async', 'concurrent', 'map'];

// The collection page = the two leaf modules iter + range; every other module is a single file.
const MODULE_FILES = {
  io: ['io.fln'],
  str: ['str.fln'],
  num: ['num.fln'],
  arr: ['arr.fln'],
  collection: ['collection/iter.fln', 'collection/range.fln'],
  os: ['os.fln'],
  time: ['time.fln'],
  async: ['async.fln'],
  concurrent: ['concurrent.fln'],
  map: ['map.fln'],
};

// Inline intrinsic completion table (only for modules whose comment header declares
// builtins/inline behavior but no per-item fully-qualified call shape):
// signatures match BuiltinSig in fleen-compiler/src/typeck/builtins.rs.
// It fires only when a module parses 0 entries; when entries parse, it never overrides them (to avoid
// masking a parsing gap).
const INLINE_EXPORTS = {
  arr: [
    { name: 'concat', kind: 'func', signature: '([T], [T]) -> [T]', qualified: 'std.arr.concat', intrinsic: true, source: 'intrinsic' },
    { name: 'flatten', kind: 'func', signature: '([[T]]) -> [T]', qualified: 'std.arr.flatten', intrinsic: true, source: 'intrinsic' },
  ],
  collection: [
    { name: 'map', kind: 'func', signature: '([T0], (T0) -> T1) -> [T1]', qualified: 'std.collection.iter.map', intrinsic: true, source: 'intrinsic' },
    { name: 'filter', kind: 'func', signature: '([T0], (T0) -> bool) -> [T0]', qualified: 'std.collection.iter.filter', intrinsic: true, source: 'intrinsic' },
    { name: 'foldl', kind: 'func', signature: '([T], init, (acc, T) -> acc) -> init', qualified: 'std.collection.iter.foldl', intrinsic: true, source: 'intrinsic' },
    { name: 'foldr', kind: 'func', signature: '([T], init, (T, acc) -> acc) -> init', qualified: 'std.collection.iter.foldr', intrinsic: true, source: 'intrinsic' },
    { name: 'take', kind: 'func', signature: '([T], int) -> [T]', qualified: 'std.collection.iter.take', intrinsic: true, source: 'intrinsic' },
    { name: 'range', kind: 'func', signature: '(int) -> Range', qualified: 'std.collection.range.range', intrinsic: true, source: 'intrinsic' },
    { name: 'range_from', kind: 'func', signature: '(int, int) -> Range', qualified: 'std.collection.range.range_from', intrinsic: true, source: 'intrinsic' },
  ],
  async: [
    { name: 'run', kind: 'func', signature: '([Future<unit>]) -> unit', qualified: 'std.async.run', intrinsic: true, source: 'intrinsic' },
    { name: 'yield_now', kind: 'func', signature: '() -> unit', qualified: 'std.async.yield_now', intrinsic: true, source: 'intrinsic' },
  ],
  concurrent: [
    { name: 'split', kind: 'func', signature: '(channel<T>) -> channel<T>', qualified: 'std.concurrent.split', intrinsic: true, source: 'intrinsic' },
    { name: 'close', kind: 'func', signature: '(channel<T>) -> unit', qualified: 'std.concurrent.close', intrinsic: true, source: 'intrinsic' },
  ],
};

const LABEL = 'T14';

function readUtf8(path) {
  return readUtf8Shared(path, LABEL);
}

function readVersionFacts(root) {
  return readVersionFactsShared(root, LABEL);
}

function readRepoUrl(root) {
  return readRepoUrlShared(root, LABEL);
}

// ---------------------------------------------------------------------------
// CHANGELOG: the source of "new in 0.0.x" (D2: never hand-copied).
// Two entry heading forms: `## [0.0.11] - ...` and `## 0.0.5 — ...`. Matching is by
// fully-qualified name, avoiding bare-name false hits (e.g. the `map` reserved-word entry in 0.0.11).
// ---------------------------------------------------------------------------

const CHANGELOG_HEADER_RE = /^##\s+\[?(\d+\.\d+\.\d+)\]?/;

/** Returns [{version, lines}] in descending version order; the first hit is the "new-in" version. */
export function changelogEntries(root = ROOT) {
  const text = readUtf8(join(root, 'CHANGELOG.md'));
  const lines = text.split('\n');
  const entries = [];
  let current = null;
  for (const line of lines) {
    const m = line.match(CHANGELOG_HEADER_RE);
    if (m) {
      current = { version: m[1], lines: [] };
      entries.push(current);
      continue;
    }
    if (current) current.lines.push(line);
  }
  entries.sort((a, b) => semverDesc(a.version, b.version));
  return entries;
}

function semverDesc(a, b) {
  const pa = a.split('.').map(Number);
  const pb = b.split('.').map(Number);
  for (let i = 0; i < 3; i += 1) if (pa[i] !== pb[i]) return pb[i] - pa[i];
  return 0;
}

/** In which CHANGELOG version entry a fully-qualified name (e.g. `std.str.parse_int`) is mentioned. */
export function firstMentionVersion(qualifiedName, entries) {
  for (const e of entries) {
    const blob = e.lines.join('\n');
    if (blob.includes(qualifiedName)) return e.version;
  }
  return null;
}

// ---------------------------------------------------------------------------
// Source parsing
// ---------------------------------------------------------------------------

/** Collect the comment block immediately above a line (bottom-up, until a blank line or a non-comment line). */
function commentBlockAbove(lines, idx) {
  const block = [];
  let i = idx - 1;
  for (; i >= 0; i -= 1) {
    const t = lines[i].trim();
    if (t === '') {
      // Blank lines inside a comment block are allowed (io.fln's sleep section), but consecutive blank lines end the block.
      if (i - 1 < 0 || lines[i - 1].trim() === '') break;
      block.unshift('');
      continue;
    }
    if (t.startsWith('//')) {
      block.unshift(t);
      continue;
    }
    break;
  }
  return block;
}

// Fleen source exports (form a): `pub func name(params): ret ...`
// The return type is captured up to `=` / `{` / end of line, so the function body (e.g. `= v as string`) is not swallowed into the signature;
// a single-line expression function's `= <body>` is consumed by the trailing `(?:=|\{|$).*` and never enters the signature.
const FUNC_LINE_RE =
  /^pub\s+(?:async\s+|unsafe\s+|trusted\s+)*func\s+([a-z_]\w*)\s*\(([^)]*)\)\s*(?::\s*([^={]*))?\s*(?:=|\{|$).*/;

// Fleen type exports (form c): `pub enum Name<...> {`
const ENUM_LINE_RE = /^pub\s+enum\s+([A-Z]\w*)\s*(<[^>]+>)?\s*\{$/;

function parseFuncLine(line) {
  const m = line.match(FUNC_LINE_RE);
  if (!m) return null;
  const [, name, paramsRaw, retRaw] = m;
  const params = paramsRaw
    .split(',')
    .map((s) => s.trim())
    .filter(Boolean)
    .join(', ');
  const ret = retRaw ? retRaw.trim() : 'unit';
  const paramsStr = params === '' ? '()' : `(${params})`;
  return {
    name,
    kind: 'func',
    signature: `${paramsStr} -> ${ret}`,
    source: 'fleen',
  };
}

function parseEnumLine(line) {
  const m = line.match(ENUM_LINE_RE);
  if (!m) return null;
  const [, name, typeParams] = m;
  return {
    name,
    kind: 'enum',
    signature: typeParams ? `enum ${name}${typeParams} { … }` : `enum ${name} { … }`,
    source: 'fleen',
  };
}

/** Extract a return-type note from a comment block: a `-> T` token (the first meaningful match). */
function returnTypeFromComment(blockLines) {
  // `-> T` form (preferred); falls back to `Returns T` / `returns T`.
  const patterns = [
    /->\s*([A-Za-z_]\w*(?:<[^>]*>)?(?:\[\])?)/,
    /Returns\s+an?\s+([A-Za-z_]\w*(?:<[^>]*>)?(?:\[\])?)/i,
    /returns\s+([A-Za-z_]\w*(?:<[^>]*>)?(?:\[\])?)/i,
  ];
  // 常见的无效匹配（说明文本里的 "the" / "a" / 多词短语）
  const stopWords = new Set(['the', 'a', 'an', 'it', 'this', 'that']);
  for (const raw of blockLines) {
    const line = raw.replace(/^\/\/\s?/, '');
    for (const re of patterns) {
      const m = line.match(re);
      if (m && m[1] && !stopWords.has(m[1].toLowerCase())) return m[1].trim();
    }
  }
  return null;
}

/**
 * Parse one std module file's exports.
 * Returns { module, qualifiedPrefix, exports, docCount };
 * throws when the module has neither recognizable Fleen exports nor an intrinsic doc block (D2).
 */
export function parseStdModule(relPath, source) {
  const lines = source.replace(/\r\n/g, '\n').split('\n');
  const modulePath = relPath.replace(/\.fln$/, '').split('/').pop() ?? relPath;
  const qualifiedPrefix = `std.${modulePath}`;

  const exports = [];
  let docCount = 0;
  // Fully-qualified names are de-duplicated within a module (str.fln's 10 intrinsics recur in growing blocks).
  const seenQualified = new Set();

  for (let i = 0; i < lines.length; i += 1) {
    const line = lines[i].trim();
    if (line === '') continue;

    // Forms a/c: Fleen source export lines.
    const fn = parseFuncLine(line) ?? parseEnumLine(line);
    if (fn) {
      const block = commentBlockAbove(lines, i);
      const isDocIntrinsic = block.some((b) => /VM intrinsic/i.test(b));
      const qualified = `${qualifiedPrefix}.${fn.name}`;
      if (!seenQualified.has(qualified)) {
        seenQualified.add(qualified);
        exports.push({
          name: fn.name,
          kind: fn.kind,
          signature: fn.signature,
          qualified,
          intrinsic: isDocIntrinsic,
          source: isDocIntrinsic ? 'intrinsic' : fn.source,
          docs: stripCommentMarkers(block),
          file: relPath,
        });
      }
      continue;
    }

    // Form b: exports described by intrinsic comment blocks.
    // Fully-qualified name `std.<module>.<export>` (`[\w.]+` stops after the dot); de-duplicated per block.
    if (line.startsWith('//')) {
      const block = commentBlockAbove(lines, i);
      // Extend downward from the current line: pull consecutive comments into the block.
      let j = i;
      while (j + 1 < lines.length && lines[j + 1].trim().startsWith('//')) j += 1;
      const full = block.concat(lines.slice(i, j + 1).map((l) => l.trim()));
      const joined = full.join('\n');
      i = j;
      // Blocks without the "VM intrinsic" token are skipped (e.g. the `import std.async;` example block).
      if (!/VM intrinsic/i.test(joined)) continue;

      // Extract the fully-qualified name: the `std.<modulePath>.<export>` form.
      // Match where `std.` is immediately followed by this module's name, then take the export name after the dot.
      const modulePattern =
        'std\\.' +
        modulePath.replace(/[.*+?^${}()|[\]\\]/g, '\\$&') +
        '\\.([a-z_]\\w*)';
      const moduleRe = new RegExp(modulePattern, 'g');
      let m;
      while ((m = moduleRe.exec(joined)) !== null) {
        const exportName = m[1];
        const fullName = `std.${modulePath}.${exportName}`;
        if (seenQualified.has(fullName)) continue;
        seenQualified.add(fullName);
        // Parameter list: the nearest `(...)` after the fully-qualified name (gap ≤ 2 chars, params ≤ 40 chars,
        // so multi-line example text or prose is never swallowed).
        const after = joined.slice(m.index + m[0].length);
        const argsM = after.match(/^\s*\(([^)]{1,40})\)/);
        const args = argsM ? argsM[1].trim() : '';
        // Return type: a `-> T` token on the fully-qualified name's line (or the next one);
        // a repeated "the" / multi-word prose in the comment block is not a type.
        const lineStart = joined.lastIndexOf('\n', m.index) + 1;
        const lineEnd = joined.indexOf('\n', m.index + m[0].length);
        const context = joined.slice(lineStart, lineEnd < 0 ? undefined : lineEnd + 1);
        const retMatch = context.match(/->\s*([A-Za-z_]\w*(?:<[^>]*>)?(?:\[\])?)/);
        const ret = retMatch && !/^(the|a|an|it|this|that)$/i.test(retMatch[1]) ? retMatch[1] : null;
        const argsStr = args === '' ? '()' : `(${args})`;
        exports.push({
          name: exportName,
          kind: 'func',
          signature: `${argsStr} -> ${ret ?? 'unit'}`,
          qualified: fullName,
          intrinsic: true,
          source: 'intrinsic',
          docs: stripCommentMarkers(full),
          file: relPath,
        });
        docCount += 1;
      }
      continue;
    }
  }

  // D2 hard rule: no recognizable export form → the build fails (never silently skipped).
  // 例外：模块在补全表（INLINE_EXPORTS）内且注释头声明了这些导出是
  // 表驱动内置/内联的（"VM intrinsic" / "schematic" / "builtins" /
  // "builtin table" / "MakeRange" / "table entries"）——此时逐条调用
  // 形态不存在，由 buildStd 的补全表提供导出项（签名与 typeck/builtins.rs 一致）。
  const header = lines.slice(0, 40).join('\n');
  const inlineDeclared =
    /VM intrinsic|schematic|builtins|builtin table|MakeRange|table entries/i.test(header);
  if (exports.length === 0 && !inlineDeclared) {
    throw new Error(
      `${LABEL}: no recognizable exports in std/${relPath} — either a Fleen declaration or a "VM intrinsic" doc block; refusing to silently skip`,
    );
  }
  return { module: modulePath, qualifiedPrefix, exports, docCount };
}

/** Strip comment markers, keep the readable doc text (multiple sentences merged across line breaks). */
function stripCommentMarkers(blockLines) {
  const text = blockLines
    .map((l) => l.replace(/^\/\/\s?/, '').trim())
    .filter((l) => l !== '')
    .join(' ')
    .replace(/\s+/g, ' ')
    .trim();
  // Take the first 200 characters as a summary (avoid shoving a whole 12-line comment block into the docs field).
  return text.length > 200 ? text.slice(0, 197) + '…' : text;
}

// ---------------------------------------------------------------------------
// Build
// ---------------------------------------------------------------------------

export function buildStd(opts = {}) {
  const root = opts.root ?? ROOT;
  const websiteDir = opts.websiteDir ?? WEBSITE_DIR;

  // Version facts (T01 assertion): Cargo.toml and std/VERSION disagree → throw.
  const version = readVersionFacts(root);
  const repoUrl = readRepoUrl(root);
  const changelog = changelogEntries(root);

  const modules = [];
  for (const modName of MODULES) {
    const files = MODULE_FILES[modName];
    const parsedFiles = files.map((relPath) => {
      const source = readUtf8(join(root, 'std', relPath));
      return parseStdModule(relPath, source);
    });
    const items = parsedFiles.flatMap((p) =>
      p.exports.map((e) => {
        const addedIn = firstMentionVersion(e.qualified, changelog);
        return {
          ...e,
          file: e.file ?? files[0],
          added_in: addedIn, // null → rendered as "baseline" (pre-existing items of the first 0.0.3 std batch)
        };
      }),
    );
    // Inline intrinsic completion table: std.arr / std.collection / std.async /
    // std.concurrent exports are compiler-embedded schematic builtins — the comment header does not
    // list per-item fully-qualified call forms; the table-driven completion supplies them (signatures match typeck/builtins.rs).
    // It fires only when a module parses 0 entries; when entries parse, it never overrides them.
    const inlineTable = INLINE_EXPORTS[modName];
    const inlineItems =
      inlineTable && items.length === 0
        ? inlineTable.map((e) => ({
            ...e,
            file: files[0],
            added_in: firstMentionVersion(e.qualified, changelog),
          }))
        : [];
    const allItems = [...items, ...inlineItems];
    // The D2 hard rule lands at export level: neither parsable entries nor a completion-table entry → the build fails.
    if (allItems.length === 0) {
      throw new Error(
        `${LABEL}: std module \`${modName}\` parsed zero exports from [${files.join(', ')}] and has no inline table; build fails instead of silently skipping`,
      );
    }
    modules.push({
      name: modName,
      files,
      qualifiedPrefix: parsedFiles.map((p) => p.qualifiedPrefix),
      items: allItems,
      sourceUrl: files.map((f) => `${repoUrl}/blob/master/std/${f}`),
    });
  }

  const data = { version, modules };
  const outPath = opts.outPath ?? join(websiteDir, 'src', 'config', 'std.js');
  mkdirSync(dirname(outPath), { recursive: true });
  writeFileSync(
    outPath,
    `// Auto-generated by scripts/std.js (T14). Do not edit by hand.\nexport const STD = ${JSON.stringify(data, null, 2)};\n`,
  );
  return data;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const data = await buildStd();
  console.log(`T14 OK: std data — version=${data.version} (Cargo.toml ≡ std/VERSION)`);
  for (const m of data.modules) {
    const intrinsics = m.items.filter((i) => i.intrinsic).length;
    console.log(`  - std.${m.name} (${m.files.join(', ')}): ${m.items.length} export(s), ${intrinsics} intrinsic`);
    for (const i of m.items) {
      const added = i.added_in ? ` new in ${i.added_in}` : ' baseline';
      const intr = i.intrinsic ? ' [intrinsic]' : '';
      console.log(`      ${i.qualified} ${i.signature}${intr}${added}`);
    }
  }
}
