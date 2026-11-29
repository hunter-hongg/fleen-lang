// T14 — 标准库参考 /docs/std 的构建期数据层。
//
// D2: std/*.fln 源码 + std/VERSION + CHANGELOG.md 是唯一内容源；签名从源码
// 解析生成，不手抄（PLAN §7.3）。每模块一个页面（io / str / num / arr /
// collection / os / time / async / concurrent / map）。
//
// 解析策略（解析失败 = 构建失败，D2「build-is-the-check」）：
//
//   (a) Fleen 源码导出：`pub func f(p: t): r = …`（str/num 的 from_int 等）
//       —— 逐行匹配 `pub (async|unsafe|trusted)* func name(params): ret`。
//   (b) intrinsic 文档导出：注释块里逐条给出全限定名 + 调用形态
//       （io / os / time / arr / collection / map 等）——
//       匹配 `std.<module>.<export>` 字样（`[\w.]+` 在点号后停止，不误吞
//       `import std.x` 的前缀），同一块去重，提取其后的参数列表。
//   (c) 类型导出：`pub enum E<T, …> { … }`（result，0.0.10 D1）——
//       result 页由语言参考第 13 章覆盖，不在此解析。
//
// 补全表（INLINE_EXPORTS）：
//   仅用于注释头声明内置/内联但无逐条全限定名调用形态的模块（async /
//   concurrent / collection iter + range）。签名与 fleen-compiler/src/
//   typeck/builtins.rs 的 BuiltinSig 一致。只在模块解析出 0 条时触发；
//   有解析出条目时绝不覆盖（避免掩盖解析缺口）。
//
// "新增于 0.0.x" 取自 CHANGELOG.md：按全限定名匹配版本条目（命中即记版本），
// 未命中记 baseline（0.0.3 首批 std 的既有项，不伪造日期）。
//
// 版本事实：std/VERSION 必须与 Cargo.toml [workspace.package] version 一致
// （复用 lib/repo.js 的 readVersionFacts，即 T01 断言；不一致直接抛错）。
//
// 输出 `src/config/std.js`（生成物，勿手改，见 website/.gitignore）。
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import {
  readVersionFacts as readVersionFactsShared,
  readRepoUrl as readRepoUrlShared,
  readUtf8 as readUtf8Shared,
} from './lib/repo.js';

const SCRIPTS_DIR = dirname(fileURLToPath(import.meta.url));
const ROOT = resolve(SCRIPTS_DIR, '..', '..'); // fleen 仓库根
const WEBSITE_DIR = resolve(SCRIPTS_DIR, '..'); // website/

// T14 scope（docs/website/TICKETS.md）：生成这些模块的参考页。
// std/mod.fln（根模块，纯文档无导出）不生成页面。
// `collection` 页由两个叶子模块文件组成：iter（schematic 迭代器 helper）与
// range（MakeRange 构造器）；collection/mod.fln 只是 import 文档，不作为源文件。
// `result` 的 Ok/Err/Result 是 prelude 内置（0.0.10 D2，由语言参考第 13 章覆盖），
// 不解析 std/result.fln。
const MODULES = ['io', 'str', 'num', 'arr', 'collection', 'os', 'time', 'async', 'concurrent', 'map'];

// collection 页 = iter + range 两个叶子模块；其余模块单文件。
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

// 内联 intrinsic 补全表（仅用于注释头声明内置/内联但无逐条全限定名调用形态
// 的模块）：签名与 fleen-compiler/src/typeck/builtins.rs 的 BuiltinSig 一致。
// 只在模块解析出 0 条时触发；有解析出条目时绝不覆盖（避免掩盖解析缺口）。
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
// CHANGELOG: "新增于 0.0.x" 的来源（D2：不手抄）。
// 两种条目头：`## [0.0.11] - …` 与 `## 0.0.5 — …`。按全限定名匹配，
// 避免 `map`/`len` 之类的裸名误报（例如 0.0.11 的 `map` 保留字条目）。
// ---------------------------------------------------------------------------

const CHANGELOG_HEADER_RE = /^##\s+\[?(\d+\.\d+\.\d+)\]?/;

/** 返回 [{version, lines}]，按版本号降序；第一个命中的版本即"新增版本"。 */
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

/** 全限定名（`std.str.parse_int`）在哪个 CHANGELOG 版本条目中被提及。 */
export function firstMentionVersion(qualifiedName, entries) {
  for (const e of entries) {
    const blob = e.lines.join('\n');
    if (blob.includes(qualifiedName)) return e.version;
  }
  return null;
}

// ---------------------------------------------------------------------------
// 源码解析
// ---------------------------------------------------------------------------

/** 收集某行之前紧邻的注释块（自下而上，直到遇到空行或非注释行）。 */
function commentBlockAbove(lines, idx) {
  const block = [];
  let i = idx - 1;
  for (; i >= 0; i -= 1) {
    const t = lines[i].trim();
    if (t === '') {
      // 注释块内部允许空行分隔（io.fln 的 sleep 段），但连续空行结束块。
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

// Fleen 源码导出（形态 a）：`pub func name(params): ret …`
// 返回类型捕获到 `=` / `{` / 行尾为止，避免把函数体（如 `= v as string`）吞进签名；
// 单行表达式函数的 `= <body>` 被后续 `(?:=|\{|$).*` 消耗掉，不进入签名。
const FUNC_LINE_RE =
  /^pub\s+(?:async\s+|unsafe\s+|trusted\s+)*func\s+([a-z_]\w*)\s*\(([^)]*)\)\s*(?::\s*([^={]*))?\s*(?:=|\{|$).*/;

// Fleen 类型导出（形态 c）：`pub enum Name<…> {`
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

/** 从注释块里提取返回类型说明：`-> T` 字样（取第一个有意义的匹配）。 */
function returnTypeFromComment(blockLines) {
  // `-> T` 形态（优先）；退化为 `Returns T` / `returns T`。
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
 * 解析单个 std 模块文件的导出。
 * 返回 { module, qualifiedPrefix, exports, docCount }；
 * 模块既没有可识别的 Fleen 导出、也没有 intrinsic 文档块时抛错（D2）。
 */
export function parseStdModule(relPath, source) {
  const lines = source.replace(/\r\n/g, '\n').split('\n');
  const modulePath = relPath.replace(/\.fln$/, '').split('/').pop() ?? relPath;
  const qualifiedPrefix = `std.${modulePath}`;

  const exports = [];
  let docCount = 0;
  // 同一模块内全限定名去重（str.fln 的 10 个 intrinsic 在递增块里反复出现）。
  const seenQualified = new Set();

  for (let i = 0; i < lines.length; i += 1) {
    const line = lines[i].trim();
    if (line === '') continue;

    // 形态 a/c：Fleen 源码导出行。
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

    // 形态 b：intrinsic 注释块描述的导出。
    // 全限定名 `std.<module>.<export>`（`[\w.]+` 在点号后停止），同一块去重。
    if (line.startsWith('//')) {
      const block = commentBlockAbove(lines, i);
      // 自当前行向下扩展：把连续注释全部收进块。
      let j = i;
      while (j + 1 < lines.length && lines[j + 1].trim().startsWith('//')) j += 1;
      const full = block.concat(lines.slice(i, j + 1).map((l) => l.trim()));
      const joined = full.join('\n');
      i = j;
      // 没有 "VM intrinsic" 字样的块跳过（如 `import std.async;` 示例块）。
      if (!/VM intrinsic/i.test(joined)) continue;

      // 提取全限定名：`std.<modulePath>.<export>` 形式。
      // 匹配 `std.` 后紧跟本模块名的位置，再取点号后的导出名。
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
        // 参数列表：取全限定名后面最近的 `(…)`（≤2 字符间隔，参数 ≤40 字符，
        // 避免误吞示例里的多行文本或说明性文字）。
        const after = joined.slice(m.index + m[0].length);
        const argsM = after.match(/^\s*\(([^)]{1,40})\)/);
        const args = argsM ? argsM[1].trim() : '';
        // 返回类型：取全限定名所在行（含下一行）里的 `-> T` 字样；
        // 注释块里反复出现的 "the" / 多词说明不算类型。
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

  // D2 硬规则：没有可识别导出形式 → 构建失败（不静默跳过）。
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

/** 去掉注释标记，保留可读的文档文字（多个句子换行合并）。 */
function stripCommentMarkers(blockLines) {
  const text = blockLines
    .map((l) => l.replace(/^\/\/\s?/, '').trim())
    .filter((l) => l !== '')
    .join(' ')
    .replace(/\s+/g, ' ')
    .trim();
  // 截取前 200 字符作为摘要（避免整块 12 行注释全塞进 docs 字段）。
  return text.length > 200 ? text.slice(0, 197) + '…' : text;
}

// ---------------------------------------------------------------------------
// 构建
// ---------------------------------------------------------------------------

export function buildStd(opts = {}) {
  const root = opts.root ?? ROOT;
  const websiteDir = opts.websiteDir ?? WEBSITE_DIR;

  // 版本事实（T01 断言）：Cargo.toml 与 std/VERSION 不一致 → 抛错。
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
          added_in: addedIn, // null → 渲染为 "baseline"（0.0.3 首批 std 既有项）
        };
      }),
    );
    // 内联 intrinsic 补全表：std.arr / std.collection / std.async /
    // std.concurrent 的导出是编译器内联 schematic 内置——注释头不逐条
    // 给出全限定名调用形态，由表驱动补全（签名与 typeck/builtins.rs 一致）。
    // 只在模块解析出 0 条时触发；有解析出条目时绝不覆盖。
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
    // D2 硬规则落在导出级别：既解析不出条目、又不在补全表内 → 构建失败。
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
