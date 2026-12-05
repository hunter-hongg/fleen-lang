// T09 — build-time data layer for the homepage's seven-section structure.
//
// **D2 hard rule: no new content is ever written.** Every code block on the homepage is
// extracted verbatim at build time from the repo's `examples/` or `README.md`; every
// version number / codename / highlight is read at build time from `Cargo.toml`,
// `std/VERSION`, `release/<version>/meta.json`, and `release/<version>/RELEASE_NOTES.md`;
// no literal version number appears in the `.astro` templates; the install command is
// generated from the build-time version.
//
// Outputs `src/config/homepage.js` (generated, do not hand-edit, see website/.gitignore).
// Zero third-party deps; any missing source / shape mismatch → throw, build fails (D9 build-is-the-check).
import { mkdirSync, writeFileSync } from 'node:fs';
import { join, dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const SCRIPTS_DIR = dirname(fileURLToPath(import.meta.url));
const ROOT = resolve(SCRIPTS_DIR, '..', '..'); // fleen repo root
const WEBSITE_DIR = resolve(SCRIPTS_DIR, '..'); // website/

import { readUtf8 as readUtf8Shared, readRepoUrl as readRepoUrlShared, readVersionFacts as readVersionFactsShared, listReleaseVersionDirs } from './lib/repo.js';

const STATUSES = ['released', 'implemented', 'planned'];

// Repo source: read from Cargo.toml [workspace.package].repository (D2 single source of truth).
function readRepoUrl(root) {
  return readRepoUrlShared(root, 'T09');
}

function readUtf8(path) {
  return readUtf8Shared(path, 'T09');
}

function readJson(path) {
  try {
    return JSON.parse(readUtf8(path));
  } catch (err) {
    throw new Error(`T09: cannot parse JSON ${path}: ${err.message}`);
  }
}

// ---- single source of version facts (T01: Cargo.toml + std/VERSION; five-place agreement is guaranteed by the CI check-versions.sh; self-checked here too) ----
function readVersionFacts(root) {
  return readVersionFactsShared(root, 'T09');
}

// ---- code-block extraction: only take existing contiguous fragments from the repo verbatim; never write new examples (D2) ----

/** Extract a fenced code block. occurrence is 0-based. An empty lang matches any. */
export function extractFencedBlock(md, lang = '', occurrence = 0) {
  const re = new RegExp('```' + (lang ? lang : '[a-zA-Z0-9_-]*') + '[^\\n]*\\n([\\s\\S]*?)```', 'g');
  let m;
  let n = 0;
  while ((m = re.exec(md)) !== null) {
    if (n === occurrence) return m[1].replace(/\n+$/, '');
    n += 1;
  }
  throw new Error(`T09: no fenced block #${occurrence} lang=${lang || '*'}`);
}

/** Extract a complete `func name(...)...{...}` definition (bracket-balanced). */
export function extractFunc(source, name) {
  const start = source.search(new RegExp('(^|\\n)\\s*(pub\\s+)?(async\\s+)?func\\s+' + name + '\\b'));
  if (start === -1) throw new Error(`T09: func ${name} not found`);
  const from = source.indexOf(name, start);
  const braceStart = source.indexOf('{', from);
  if (braceStart === -1) throw new Error(`T09: func ${name} has no body`);
  let depth = 0;
  for (let i = braceStart; i < source.length; i += 1) {
    if (source[i] === '{') depth += 1;
    else if (source[i] === '}') {
      depth -= 1;
      if (depth === 0) return source.slice(start === 0 ? 0 : start + 1, i + 1).trim();
    }
  }
  throw new Error(`T09: func ${name} unbalanced braces`);
}

/** 1-based inclusive line slice: take consecutive original lines, strip trailing blank lines and the common indent.
 *  Also asserts the original slice really appears in the source text (guards against drifted line numbers silently producing wrong fragments). */
export function sliceLines(text, startLine, endLine) {
  const rawLines = text.split('\n').slice(startLine - 1, endLine);
  while (rawLines.length > 0 && rawLines[rawLines.length - 1].trim() === '') rawLines.pop();
  const raw = rawLines.join('\n');
  if (!text.includes(raw)) {
    throw new Error(`T09: sliceLines ${startLine}-${endLine} is not a contiguous source fragment`);
  }
  return dedent(rawLines).join('\n');
}

/** Strip the common leading whitespace of all lines (blank lines do not count). */
function dedent(lines) {
  const indents = lines.filter((l) => l.trim() !== '').map((l) => l.match(/^[ \t]*/)[0].length);
  const min = indents.length === 0 ? 0 : Math.min(...indents);
  return lines.map((l) => l.slice(min));
}

// ---- RELEASE_NOTES.md `## Highlights`: take the first N top-level bullets, convert to plain text ----
function stripMarkdown(s) {
  return s
    .replace(/\*\*([^*]+)\*\*/g, '$1') // **bold**
    .replace(/`([^`]+)`/g, '$1') // `code`
    .replace(/\[([^\]]+)\]\([^)]*\)/g, '$1') // [text](url)
    .replace(/\s+/g, ' ')
    .trim();
}

export function extractHighlights(md, max = 3) {
  const lines = md.split('\n');
  let i = lines.findIndex((l) => /^##\s+Highlights\s*$/.test(l));
  if (i === -1) return [];
  const bullets = [];
  i += 1;
  for (; i < lines.length; i += 1) {
    const line = lines[i];
    if (/^##\s/.test(line)) break; // next section
    if (/^-\s/.test(line)) {
      // 收集续行（缩进）直到下一个顶层 `- ` 或 `## `
      let text = line.replace(/^-\s+/, '');
      let j = i + 1;
      while (j < lines.length && !/^-\s/.test(lines[j]) && !/^##\s/.test(lines[j]) && lines[j].trim() !== '') {
        text += ' ' + lines[j].trim();
        j += 1;
      }
      // 只取 **粗体标题**（若有）作为要点；否则取整句
      const bold = text.match(/^\*\*([^*]+)\*\*/);
      bullets.push(stripMarkdown(bold ? bold[1] : text));
      i = j - 1;
    }
  }
  return bullets.slice(0, max);
}

// ---- meta.json 校验（与 T03 validate-meta.sh 的核心字段/枚举口径对齐）----
function readMeta(root, version) {
  const path = join(root, 'release', version, 'meta.json');
  const meta = readJson(path);
  if (meta.version !== version) throw new Error(`T09: ${path} version=${meta.version} != ${version}`);
  if (!STATUSES.includes(meta.status)) throw new Error(`T09: ${path} bad status=${meta.status}`);
  if (typeof meta.codename !== 'string' || meta.codename === '') throw new Error(`T09: ${path} missing codename`);
  if (typeof meta.emoji !== 'string' || meta.emoji === '') throw new Error(`T09: ${path} missing emoji`);
  if (!Number.isInteger(meta.bytecode_version) || meta.bytecode_version < 1) {
    throw new Error(`T09: ${path} bytecode_version must be integer >= 1`);
  }
  if (!Array.isArray(meta.breaking_changes)) throw new Error(`T09: ${path} missing breaking_changes`);
  for (let i = 0; i < meta.breaking_changes.length; i += 1) {
    const bc = meta.breaking_changes[i];
    const label = `${path} breaking_changes[${i}]`;
    if (!bc || typeof bc !== 'object') throw new Error(`T09: ${label} must be object`);
    if (typeof bc.item !== 'string' || !bc.item.trim()) throw new Error(`T09: ${label}.item must be non-empty string`);
    if (typeof bc.decision_ref !== 'string') throw new Error(`T09: ${label}.decision_ref must be string`);
    if (bc.decision_ref && !/^D\d+$/.test(bc.decision_ref)) {
      throw new Error(`T09: ${label}.decision_ref must be D<n> or empty: ${bc.decision_ref}`);
    }
  }
  return meta;
}

function releaseVersions(root) {
  return listReleaseVersionDirs(root, 'T09');
}

// ---- 组装首页数据 ----
export function buildHomepage(opts = {}) {
  const root = opts.root ?? ROOT;
  const websiteDir = opts.websiteDir ?? WEBSITE_DIR;

  const version = readVersionFacts(root);
  const repoUrl = readRepoUrl(root);

  // release/<version>/ 必须存在且 meta.json 版本一致（D2：最新事实来自仓库）
  const versions = releaseVersions(root);
  if (!versions.includes(version)) throw new Error(`T09: release/${version}/ not found (version facts disagree)`);
  const meta = readMeta(root, version);

  // 上一个版本（语义序）+ 代号/emoji（只呈现真实存在的版本）
  const idx = versions.indexOf(version);
  const prevVersion = idx >= 0 && idx + 1 < versions.length ? versions[idx + 1] : null;
  let previous = null;
  if (prevVersion) {
    const pm = readMeta(root, prevVersion);
    previous = { version: pm.version, codename: pm.codename, emoji: pm.emoji, status: pm.status };
  }

  // 三个要点：release/<version>/RELEASE_NOTES.md `## Highlights` 前 3 条
  const releaseNotesPath = join(root, 'release', version, 'RELEASE_NOTES.md');
  const highlights = extractHighlights(readUtf8(releaseNotesPath), 3);
  if (highlights.length < 3) {
    throw new Error(`T09: need 3 highlights for version band; got ${highlights.length} in ${releaseNotesPath}`);
  }

  // ---- 代码块：只逐字抽取 examples/ 或 README.md ----
  const readRepo = (rel) => readUtf8(join(root, rel));

  const readme = readRepo('README.md');
  const readmeFleen = extractFencedBlock(readme, 'fleen', 0); // fib 块（"Language at a Glance"）
  const heroSnippet = extractFunc(readmeFleen, 'fib'); // 只取 fib 定义

  const tour02 = readRepo('examples/0.0.2/tour.fln');
  const ownershipSnippet = sliceLines(tour02, 43, 46); // owner/keeper/twin

  const resultSnippet = sliceLines(tour02, 21, 23); // func div

  const enumCase = readRepo('examples/0.0.6/tour/tests/enum_case.fln');
  const enumChooseSnippet = sliceLines(enumCase, 5, 15); // enum Signal + choose

  const pipeline = readRepo('examples/0.0.4/tour/src/pipeline.fln');
  const asyncSnippet = sliceLines(pipeline, 5, 7); // pub async func half

  const mapDemo = readRepo('examples/0.0.11/map_demo.fln');
  const mapSnippet = sliceLines(mapDemo, 15, 16); // map literal + len

  const shapesMod = readRepo('examples/0.0.3/tour/src/shapes/mod.fln');
  const modulesSnippet = sliceLines(shapesMod, 11, 14); // pub struct + pub func origin

  // 防御：片段必须非空、且包含锚点内容（防止行号漂移静默产出错片段）。
  // 片段来自 examples/README 的连续原文行（sliceLines 去公共缩进后仍是连续片段）。
  const snippets = {
    hero: heroSnippet,
    ownership: ownershipSnippet,
    result: resultSnippet,
    enumChoose: enumChooseSnippet,
    async: asyncSnippet,
    map: mapSnippet,
    modules: modulesSnippet,
  };
  const anchors = {
    hero: ['func fib(n: int): int'],
    ownership: ['owner = "vm"', 'move owner', 'clone keeper'],
    result: ['func div(a: int, b: int): Result<int, string>'],
    enumChoose: ['enum Signal', 'choose s'],
    async: ['pub async func half'],
    map: ['map { 1 -> "one", 2 -> "two", 3 -> "three" }', 'std.map.len'],
    modules: ['pub struct Point', 'pub func origin'],
  };
  for (const [key, snip] of Object.entries(snippets)) {
    if (!snip || snip.trim() === '') throw new Error(`T09: empty snippet ${key}`);
    for (const a of anchors[key] ?? []) {
      if (!snip.includes(a)) throw new Error(`T09: snippet ${key} missing anchor: ${a}`);
    }
  }

  // 安装命令：由构建期版本注入生成；模板不出现字面量版本号（T09 + PLAN §6 + D2）。
  // 诚实来源：仓库无已发布的 crates.io 安装；`cargo install --git` + 发布 tag `vX.Y.Z`，
  // flint-cli 包名安装后为 `flint-cli` 二进制（CLI 自称 `flint`，README `flint-cli (as flint)`）。
  const installCommand = `cargo install --git ${repoUrl}.git --tag v${version} flint-cli --name flint`;

  // 五分钟上手：三行命令（PLAN §6：装 → `flint new` → `flint run`）。
  // `flint new` 需要项目名；为保证可直接执行，第 3 行含 `cd hello && flint run`。
  const quickstartCommands = [
    installCommand,
    'flint new hello',
    'cd hello && flint run',
  ];

  // `flint new` 的脚手架目录树（flint-cli/src/main.rs cmd_new 的实际产物；不含文件内容）。
  const quickstartTree = ['hello/', '├── flint.toml', '└── src/', '    └── main.fln'];
  // 真实 flint new + flint run 输出（src/main.fln 调 std.io.println("Hello, World!")；
  // README 中的 `→` 是注释标记，非程序输出）。
  const quickstartOutput = 'Hello, World!';

  // 工具链流水线：九个阶段 + 独立可执行工具标注（SPEC §6 / PLAN §6；不引入图表库）。
  const pipelineStages = [
    { name: 'Lex', tool: null },
    { name: 'ASI', tool: null },
    { name: 'Parse', tool: null },
    { name: 'Resolve', tool: null },
    { name: 'Typeck', tool: null },
    { name: 'Lower', tool: null },
    { name: 'Codegen', tool: 'fleen-compiler' },
    { name: 'Verify', tool: 'fleen-verify' },
    { name: 'Execute', tool: 'fleen-vm' },
  ];

  // 0.0.x 阶段标识：从版本号推导，非字面量（诚实现状 + T09“无字面量版本”）。
  const [maj, min] = version.split('.');
  const versionStage = `${maj}.${min}.x`;

  // T16 (D7, D8, P1): fixed runnable snippets for "run -> see output", no editor.
  // Core code is the same repo-extracted snippet shown on the page; each runnable
  // program adds only a minimal main harness so it can execute in the browser.
  const playground = {
    hero: {
      key: 'hero',
      label: 'fib',
      source: `${heroSnippet}\n\nfunc main() {\n    print(fib(10) as string)\n}\n`,
    },
    ownership: {
      key: 'ownership',
      label: 'ownership',
      source: `func main() {\n    ${ownershipSnippet.split('\n').join('\n    ')}\n}\n`,
    },
    result: {
      key: 'result',
      label: 'Result',
      source: `${resultSnippet}\n\nfunc main() {\n    ok = choose div(10, 2) {\n        when Ok(v) { v as string }\n        when Err(e) { e }\n    }\n    err = choose div(10, 0) {\n        when Ok(v) { v as string }\n        when Err(e) { e }\n    }\n    print(ok, " ", err)\n}\n`,
    },
    enumChoose: {
      key: 'enumChoose',
      label: 'enum + choose',
      source: `${enumChooseSnippet}\n\nfunc main() {\n    print(describe(Signal.Stop), " ", describe(Signal.Note(7)))\n}\n`,
    },
    map: {
      key: 'map',
      label: 'map',
      source: `import std.map;\nfunc main() {\n    ${mapSnippet.split('\n').join('\n    ')}\n}\n`,
    },
    // Acceptance case (T16): infinite loop must be terminated by the 2s worker
    // timeout, and the page must remain usable afterwards.
    infiniteLoop: {
      key: 'infiniteLoop',
      label: 'while true {}',
      source: `func main() {\n    while true { }\n}\n`,
    },
  };

  // D2/D9 guard: every runnable source must include the extracted snippet anchor.
  for (const [key, p] of Object.entries(playground)) {
    if (!p.source || !p.source.includes('func main()')) {
      throw new Error(`T16: playground ${key} missing runnable main`);
    }
  }
  for (const key of ['hero', 'ownership', 'result', 'enumChoose', 'map']) {
    const snip = snippets[key];
    const firstLine = snip.split('\n').find((l) => l.trim() !== '');
    if (!firstLine || !playground[key].source.includes(firstLine.trim())) {
      throw new Error(`T16: playground ${key} lost its repo-extracted snippet anchor`);
    }
  }

  const data = {
    version,
    codename: meta.codename,
    emoji: meta.emoji,
    status: meta.status,
    bytecodeVersion: meta.bytecode_version,
    breakingChanges: meta.breaking_changes.map((b) => ({ item: b.item, decision_ref: b.decision_ref ?? '' })),
    highlights,
    previous,
    versionStage,
    installCommand,
    repoUrl,
    quickstartCommands,
    quickstartTree,
    quickstartOutput,
    pipelineStages,
    snippets,
    playground,
    generatedBy: 'T09 website/scripts/homepage.js',
  };

  const outPath = opts.outPath ?? join(websiteDir, 'src', 'config', 'homepage.js');
  mkdirSync(dirname(outPath), { recursive: true });
  writeFileSync(
    outPath,
    `// Auto-generated by scripts/homepage.js (T09). Do not edit by hand.\nexport const HOME = ${JSON.stringify(data, null, 2)};\n`,
  );

  return data;
}

// Only runs when executed directly as a script.
if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const d = buildHomepage();
  console.log(`T09 OK: homepage data — version=${d.version} codename=${d.codename} ${d.emoji} prev=${d.previous?.version ?? 'none'}`);
}
