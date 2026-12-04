// T13 — build-time data layer for the /examples library.
//
// D2: repository files are the only content source; examples/<version>/ is scanned at
// build time to produce the page data.
// D9: a shape mismatch or missing critical file throws immediately — never silently skipped.
//
// Outputs `src/config/examples.js` (generated, do not hand-edit, see website/.gitignore).
import { existsSync, mkdirSync, readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { VERSION_RE, semverDesc, readRepoUrl, readUtf8 } from './lib/repo.js';

const SCRIPTS_DIR = dirname(fileURLToPath(import.meta.url));
const ROOT = resolve(SCRIPTS_DIR, '..', '..'); // fleen repo root
const WEBSITE_DIR = resolve(SCRIPTS_DIR, '..'); // website/

export { VERSION_RE, semverDesc };

function listVersionDirs(root) {
  const dir = join(root, 'examples');
  if (!existsSync(dir)) throw new Error(`T13: examples dir not found: ${dir}`);
  return readdirSync(dir).filter((d) => VERSION_RE.test(d)).sort(semverDesc);
}

function readText(path, label = 'T13') {
  return readUtf8(path, label);
}

function posix(p) {
  return p.split('\\').join('/');
}

function repoBlob(repoUrl, repoPath) {
  return `${repoUrl}/blob/master/${posix(repoPath)}`;
}

function repoTree(repoUrl, repoPath) {
  return `${repoUrl}/tree/master/${posix(repoPath)}`;
}

function detectE2e(root, name) {
  const base = join(root, 'tests', 'e2e', 'valid', name);
  const fln = `${base}.fln`;
  const expected = `${base}.expected`;
  return {
    flnExists: existsSync(fln),
    expectedExists: existsSync(expected),
    flnPath: existsSync(fln) ? posix(relative(root, fln)) : null,
    expectedPath: existsSync(expected) ? posix(relative(root, expected)) : null,
  };
}

function resolveExpectedOutput(root, exampleDir, name, e2e) {
  const sibling = join(exampleDir, `${name}.expected`);
  if (existsSync(sibling)) {
    return { kind: 'stdout', text: readFileSync(sibling, 'utf8'), source: 'sibling' };
  }
  if (e2e.expectedExists) {
    return {
      kind: 'stdout',
      text: readFileSync(join(root, e2e.expectedPath), 'utf8'),
      source: 'e2e',
    };
  }
  const stderrPath = join(exampleDir, `${name}.stderr`);
  const exitPath = join(exampleDir, `${name}.exit`);
  if (existsSync(stderrPath) || existsSync(exitPath)) {
    return {
      kind: 'error',
      stderr: existsSync(stderrPath) ? readFileSync(stderrPath, 'utf8') : '',
      exitCode: existsSync(exitPath) ? readFileSync(exitPath, 'utf8').trim() : '',
      source: 'sibling',
    };
  }
  return null;
}

function buildFileTree(dir, base = dir) {
  const entries = readdirSync(dir).sort((a, b) => a.localeCompare(b));
  const out = [];
  for (const entry of entries) {
    if (entry === '.git' || entry === 'target') continue;
    const abs = join(dir, entry);
    const st = statSync(abs);
    const rel = posix(relative(base, abs));
    if (st.isDirectory()) {
      out.push({ name: entry, rel, kind: 'dir', children: buildFileTree(abs, base) });
    } else if (st.isFile()) {
      out.push({ name: entry, rel, kind: 'file' });
    }
  }
  return out;
}

function flattenTree(nodes, prefix = '') {
  const lines = [];
  for (let i = 0; i < nodes.length; i += 1) {
    const node = nodes[i];
    const last = i === nodes.length - 1;
    const branch = last ? '└── ' : '├── ';
    const nextPrefix = prefix + (last ? '    ' : '│   ');
    lines.push(prefix + branch + node.name + (node.kind === 'dir' ? '/' : ''));
    if (node.kind === 'dir' && node.children) {
      lines.push(...flattenTree(node.children, nextPrefix));
    }
  }
  return lines;
}

function pickCrossModuleSnippet(projectDir) {
  // Heuristic: prefer main.fln, else the largest .fln in src/ that imports another module.
  const srcDir = join(projectDir, 'src');
  const candidates = [];
  function walk(dir) {
    if (!existsSync(dir)) return;
    for (const entry of readdirSync(dir).sort()) {
      const abs = join(dir, entry);
      const st = statSync(abs);
      if (st.isDirectory()) walk(abs);
      else if (st.isFile() && entry.endsWith('.fln')) candidates.push(abs);
    }
  }
  walk(srcDir);
  if (candidates.length === 0) return null;

  const scored = candidates.map((abs) => {
    const text = readFileSync(abs, 'utf8');
    const imports = (text.match(/^import\s+[A-Za-z0-9_.]+/gm) || []).length;
    const calls = (text.match(/[A-Za-z_][A-Za-z0-9_]*\.[A-Za-z_][A-Za-z0-9_]*\s*\(/g) || []).length;
    const isMain = /(?:^|\/)main\.fln$/.test(posix(abs));
    return { abs, text, score: (isMain ? 1000 : 0) + imports * 10 + calls, imports, calls };
  }).sort((a, b) => b.score - a.score || a.abs.localeCompare(b.abs));

  const best = scored[0];
  const rel = posix(relative(projectDir, best.abs));
  const lines = best.text.replace(/\r\n/g, '\n').split('\n');
  // Pick a compact snippet: first import block + first cross-module call window.
  let start = 0;
  let end = Math.min(lines.length, 40);
  const importIdx = lines.findIndex((l) => /^import\s+/.test(l));
  if (importIdx >= 0) {
    start = Math.max(0, importIdx - 1);
    end = Math.min(lines.length, start + 40);
  }
  const snippet = lines.slice(start, end).join('\n').trimEnd();
  return { path: rel, text: snippet, truncated: end < lines.length };
}

function buildProjectExample(root, repoUrl, version, dirName) {
  const projectDir = join(root, 'examples', version, dirName);
  const flintTomlPath = join(projectDir, 'flint.toml');
  if (!existsSync(flintTomlPath)) throw new Error(`T13: project example missing flint.toml: ${projectDir}`);
  const flintToml = readText(flintTomlPath);
  const treeNodes = buildFileTree(projectDir, projectDir);
  const treeLines = flattenTree(treeNodes);
  const srcDir = join(projectDir, 'src');
  const srcTreeLines = existsSync(srcDir) ? flattenTree(buildFileTree(srcDir, srcDir)) : [];

  const files = [];
  function walk(dir) {
    for (const entry of readdirSync(dir).sort()) {
      const abs = join(dir, entry);
      const st = statSync(abs);
      if (st.isDirectory()) walk(abs);
      else if (st.isFile()) {
        const rel = posix(relative(projectDir, abs));
        if (/\.(fln|toml|md|expected|exit|stderr)$/.test(entry) || entry === 'flint.toml') {
          files.push({ path: rel, text: readFileSync(abs, 'utf8') });
        }
      }
    }
  }
  walk(projectDir);

  const crossModuleSnippet = pickCrossModuleSnippet(projectDir);
  const readmePath = join(projectDir, 'README.md');
  const readme = existsSync(readmePath) ? readText(readmePath) : '';

  // Expected output: look for tests/*.expected in the project, else none.
  let expectedOutput = null;
  const testsDir = join(projectDir, 'tests');
  if (existsSync(testsDir)) {
    const expectedFiles = readdirSync(testsDir).filter((f) => f.endsWith('.expected')).sort();
    if (expectedFiles.length > 0) {
      expectedOutput = {
        kind: 'stdout',
        text: readFileSync(join(testsDir, expectedFiles[0]), 'utf8'),
        source: posix(relative(join(root), join(testsDir, expectedFiles[0]))),
      };
    }
  }

  return {
    name: dirName,
    version,
    kind: 'project',
    title: dirName,
    summary: readme ? firstParagraph(readme) : `${dirName} — multi-file Fleen project`,
    repoPath: posix(relative(root, projectDir)),
    repoUrl: repoTree(repoUrl, posix(relative(root, projectDir))),
    flintToml,
    treeLines,
    srcTreeLines,
    files,
    crossModuleSnippet,
    expectedOutput,
    e2e: null,
    playgroundSupported: false,
  };
}

function firstParagraph(md) {
  const lines = md.replace(/\r\n/g, '\n').split('\n');
  const paras = [];
  let cur = [];
  for (const line of lines) {
    if (/^#/.test(line)) {
      if (cur.length) { paras.push(cur.join(' ').trim()); cur = []; }
      continue;
    }
    if (!line.trim()) {
      if (cur.length) { paras.push(cur.join(' ').trim()); cur = []; }
      continue;
    }
    cur.push(line.trim());
  }
  if (cur.length) paras.push(cur.join(' ').trim());
  const p = paras.find((x) => x && !/^```/.test(x));
  return p ? p.slice(0, 280) : '';
}

function buildFileExample(root, repoUrl, version, fileName) {
  const abs = join(root, 'examples', version, fileName);
  const name = fileName.replace(/\.fln$/, '');
  const text = readText(abs);
  const e2e = detectE2e(root, name);
  const exampleDir = dirname(abs);
  const expectedOutput = resolveExpectedOutput(root, exampleDir, name, e2e);

  return {
    name,
    version,
    kind: 'file',
    title: name,
    summary: firstLineSummary(text),
    repoPath: posix(relative(root, abs)),
    repoUrl: repoBlob(repoUrl, posix(relative(root, abs))),
    source: text,
    expectedOutput,
    e2e: (e2e.flnExists || e2e.expectedExists) ? e2e : null,
    playgroundSupported: true,
  };
}

function firstLineSummary(text) {
  const lines = text.replace(/\r\n/g, '\n').split('\n');
  for (const line of lines) {
    const t = line.trim();
    if (!t) continue;
    if (t.startsWith('//')) {
      const c = t.replace(/^\/\/\s?/, '').trim();
      if (c && !/^[-=]+$/.test(c)) return c.slice(0, 200);
      continue;
    }
    break;
  }
  return '';
}

export function buildExamples(opts = {}) {
  const root = opts.root ?? ROOT;
  const websiteDir = opts.websiteDir ?? WEBSITE_DIR;
  const repoUrl = readRepoUrl(root, 'T13');
  const versions = opts.versions ?? listVersionDirs(root);
  if (versions.length === 0) throw new Error('T13: no example versions found under examples/');

  const groups = [];
  for (const version of versions) {
    const vdir = join(root, 'examples', version);
    const entries = readdirSync(vdir).sort((a, b) => a.localeCompare(b));
    const examples = [];
    for (const entry of entries) {
      const abs = join(vdir, entry);
      const st = statSync(abs);
      if (st.isFile() && entry.endsWith('.fln')) {
        examples.push(buildFileExample(root, repoUrl, version, entry));
      } else if (st.isDirectory()) {
        // Treat directory with flint.toml as project example. Also allow tour-like dirs
        // that have flint.toml.
        const hasFlint = existsSync(join(abs, 'flint.toml'));
        if (hasFlint) {
          examples.push(buildProjectExample(root, repoUrl, version, entry));
        }
      }
    }
    if (examples.length === 0) {
      throw new Error(`T13: examples/${version}/ has no .fln files or project examples`);
    }
    groups.push({ version, examples });
  }

  // Featured: examples/0.0.11/tour (explicit ticket requirement)
  const featured = groups
    .flatMap((g) => g.examples)
    .find((e) => e.version === '0.0.11' && e.name === 'tour' && e.kind === 'project');
  if (!featured) throw new Error('T13: featured example examples/0.0.11/tour not found');

  const data = {
    groups,
    versions: groups.map((g) => g.version),
    featured: { version: featured.version, name: featured.name },
    total: groups.reduce((n, g) => n + g.examples.length, 0),
  };

  const outPath = opts.outPath ?? join(websiteDir, 'src', 'config', 'examples.js');
  mkdirSync(dirname(outPath), { recursive: true });
  writeFileSync(
    outPath,
    `// Auto-generated by scripts/examples.js (T13). Do not edit by hand.\nexport const EXAMPLES = ${JSON.stringify(data, null, 2)};\n`,
  );
  return data;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const data = buildExamples();
  console.log(`T13 OK: examples data — ${data.groups.length} version(s), ${data.total} example(s)`);
  for (const g of data.groups) {
    console.log(`  - ${g.version}: ${g.examples.map((e) => e.kind === 'project' ? e.name + '/' : e.name + '.fln').join(', ')}`);
  }
}
