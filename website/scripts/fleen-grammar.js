// T10 (PLAN D5) — Fleen TextMate grammar, generated from the lexer keyword table.
//
// D5: "The keyword section is generated from the compiler's keyword table and
// checked in CI, so a new reserved word never silently renders as plain text."
// D9 assertion 4: generated grammar keyword set == lexer keyword table.
//
// The grammar FILE is authored here (structure, scopes, string/interpolation/
// comment/number rules); the KEYWORD LIST is never hand-written — it is
// extracted from `fleen-compiler/src/lexer/token.rs::keyword_str()` on every
// run. New reserved word → regenerate (`npm run grammar`) → D9 catches drift.
//
// Output: website/src/grammars/fleen.tmLanguage.json (gitignored, generated).
// Zero third-party deps; Node stdlib only.
import { readFileSync, writeFileSync, mkdirSync, existsSync } from 'node:fs';
import { join, dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const SCRIPTS_DIR = dirname(fileURLToPath(import.meta.url));
const ROOT = resolve(SCRIPTS_DIR, '..', '..'); // repo root
const WEBSITE_DIR = resolve(SCRIPTS_DIR, '..');
export const DEFAULT_OUT = join(WEBSITE_DIR, 'src', 'grammars', 'fleen.tmLanguage.json');
export const TOKEN_RS = join(ROOT, 'fleen-compiler', 'src', 'lexer', 'token.rs');

function readUtf8(path) {
  if (!existsSync(path)) throw new Error(`T10: source not found: ${path}`);
  return readFileSync(path, 'utf8');
}

// ---- Keyword extraction (single source of truth: TokenKind::keyword_str) ----

/**
 * Extract the lexer keyword strings from token.rs.
 *
 * We parse `fn keyword_str(&self) -> Option<&'static str> { ... }` and collect
 * every `TokenKind::Xxx => "yyy"` arm. This is the canonical list the lexer
 * itself uses; `is_keyword()` must agree (cross-checked below).
 */
export function extractLexerKeywords(tokenRsSource) {
  const fnMatch = tokenRsSource.match(
    /fn\s+keyword_str\s*\(&self\)\s*->\s*Option<&'static str>\s*\{([\s\S]*?)\n\s*\}/,
  );
  if (!fnMatch) throw new Error('T10: cannot locate keyword_str() in token.rs');
  const body = fnMatch[1];
  const kws = [];
  for (const m of body.matchAll(/TokenKind::[A-Za-z0-9_]+\s*=>\s*"([^"]+)"/g)) {
    kws.push(m[1]);
  }
  if (kws.length === 0) throw new Error('T10: keyword_str() in token.rs yielded no keywords');
  // Sanity: unique
  const uniq = new Set(kws);
  if (uniq.size !== kws.length) throw new Error('T10: duplicate keywords in keyword_str()');
  return kws;
}

/**
 * Cross-check: every keyword_str() keyword's TokenKind must appear in is_keyword(),
 * and every TokenKind listed in is_keyword() must have a keyword_str(). This guards
 * against a lexer change that adds a variant to one but not the other.
 */
export function crossCheckIsKeyword(tokenRsSource, keywords) {
  const isKwMatch = tokenRsSource.match(/fn\s+is_keyword\s*\(&self\)\s*->\s*bool\s*\{([\s\S]*?)\n\s*\}/);
  if (!isKwMatch) throw new Error('T10: cannot locate is_keyword() in token.rs');
  const body = isKwMatch[1];
  const variants = [...body.matchAll(/TokenKind::([A-Za-z0-9_]+)/g)].map((m) => m[1]);
  if (variants.length === 0) throw new Error('T10: is_keyword() yielded no variants');
  // Each is_keyword variant must map to a keyword_str
  const kwSet = new Set(keywords);
  // Build reverse map by scanning keyword_str arms for variant->string
  const fnMatch = tokenRsSource.match(
    /fn\s+keyword_str\s*\(&self\)\s*->\s*Option<&'static str>\s*\{([\s\S]*?)\n\s*\}/,
  );
  const variantToStr = new Map();
  for (const m of fnMatch[1].matchAll(/TokenKind::([A-Za-z0-9_]+)\s*=>\s*"([^"]+)"/g)) {
    variantToStr.set(m[1], m[2]);
  }
  for (const v of variants) {
    if (!variantToStr.has(v)) {
      throw new Error(`T10: TokenKind::${v} is in is_keyword() but missing from keyword_str()`);
    }
  }
  for (const [v, s] of variantToStr) {
    if (!variants.includes(v)) {
      throw new Error(`T10: TokenKind::${v} ("${s}") is in keyword_str() but missing from is_keyword()`);
    }
  }
  // counts must match
  if (variants.length !== kwSet.size) {
    throw new Error(`T10: is_keyword() has ${variants.length} variants but keyword_str() has ${kwSet.size} keywords`);
  }
}

// ---- Keyword classification (scopes) ----
// The classification is stable code, NOT a hand-written keyword list: every
// keyword string comes from token.rs. The assertion verifies the union equals
// the lexer set, so a new keyword that lands in token.rs but is not classified
// here fails the build until the generator is updated.

const CONTROL_FLOW = new Set([
  'if', 'elif', 'else', 'while', 'for', 'in', 'choose', 'when', 'otherwise', 'select',
  'break', 'continue', 'return', // return not a lexer keyword in Fleen, but keep set honest; filtered below
]);
const DECLARATION = new Set([
  'func', 'const', 'import', 'struct', 'pub', 'async', 'unsafe', 'trusted', 'enum',
  'shape', 'conform',
]);
const OPERATOR_WORD = new Set([
  'or', 'and', 'not', 'as', 'move', 'clone', 'deref', 'await', 'addr', 'deref_ptr',
]);
const TYPE_KW = new Set([
  'int', 'float', 'bool', 'string', 'unit', 'Result', 'box', 'ref', 'ptr', 'channel', 'map',
]);
const CONSTANT_KW = new Set(['true', 'false']);

// Note: 'return' is not a Fleen keyword (Fleen uses expression-final value),
// so it will never appear in lexer keywords. We keep the classification honest
// by only emitting groups for keywords that actually exist.

export function classify(keywords) {
  const groups = {
    'keyword.control.fleen': [],
    'keyword.declaration.fleen': [],
    'keyword.operator.word.fleen': [],
    'storage.type.fleen': [],
    'constant.language.boolean.fleen': [],
  };
  const unknown = [];
  for (const kw of keywords) {
    if (CONSTANT_KW.has(kw)) groups['constant.language.boolean.fleen'].push(kw);
    else if (TYPE_KW.has(kw)) groups['storage.type.fleen'].push(kw);
    else if (OPERATOR_WORD.has(kw)) groups['keyword.operator.word.fleen'].push(kw);
    else if (DECLARATION.has(kw)) groups['keyword.declaration.fleen'].push(kw);
    else if (CONTROL_FLOW.has(kw)) groups['keyword.control.fleen'].push(kw);
    else unknown.push(kw);
  }
  if (unknown.length > 0) {
    throw new Error(
      `T10: lexer keyword(s) not classified for grammar highlighting: ${unknown.join(', ')}. ` +
      `Add them to the classification map in scripts/fleen-grammar.js (no hand-writing in the grammar file).`,
    );
  }
  // stable order within each group: keep lexer order for determinism
  for (const k of Object.keys(groups)) {
    const order = new Map(keywords.map((kw, i) => [kw, i]));
    groups[k].sort((a, b) => order.get(a) - order.get(b));
  }
  return groups;
}

function altPattern(words) {
  // Longer alternatives first to be safe (though \b handles most). Escape just in case.
  const sorted = [...words].sort((a, b) => b.length - a.length || a.localeCompare(b));
  return sorted.map((w) => w.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('|');
}

// 0.1.1 generics: shared declaration/type-argument fragments (PLAN D1 permits
// a trailing comma in both lists).
const IDENT = '[a-zA-Z_][a-zA-Z0-9_]*';
const TYPE_PARAM_LIST = `${IDENT}(?:\\s*,\\s*${IDENT})*`;
const GENERIC_DECL_HEAD = `(?:\\s*(<)\\s*(${TYPE_PARAM_LIST})\\s*(,?)\\s*(>))?`;
const TYPE_HEAD = `(?:int|float|bool|string|unit|box|ref|ptr|channel|map|[A-Z][a-zA-Z0-9_]*)`;
const TYPE_ATOM = `(?:${TYPE_HEAD}(?:\\s*\\[[^\\]]*\\])?|\\([^\\]]*\\)|\\[[^\\]]*\\])`;
const TYPE_ARG_LIST = `${TYPE_ATOM}(?:\\s*,\\s*${TYPE_ATOM})*`;

// ---- Grammar construction ----

export function buildGrammar(keywords) {
  const groups = classify(keywords);
  // D9 assertion 4: the grammar's keyword set is the union of these groups.
  // We embed the groups as match patterns; no keyword is hand-written here.
  const keywordPatterns = Object.entries(groups)
    .filter(([, ws]) => ws.length > 0)
    .map(([scope, ws]) => ({
      name: scope,
      match: `\\b(?:${altPattern(ws)})\\b`,
    }));

  const grammar = {
    $schema: 'https://raw.githubusercontent.com/martinring/tmlanguage/master/tmlanguage.json',
    name: 'fleen',
    scopeName: 'source.fleen',
    aliases: ['fln'],
    fileTypes: ['fln'],
    patterns: [
      { include: '#comments' },
      { include: '#feature_directive' },
      { include: '#strings' },
      { include: '#numbers' },
      { include: '#function_def' },
      { include: '#generic_args' },
      { include: '#keywords' },
      { include: '#operators' },
      { include: '#punctuation' },
    ],
    repository: {
      comments: {
        patterns: [
          {
            name: 'comment.line.double-slash.fleen',
            match: '//.*$',
          },
          {
            name: 'comment.block.fleen',
            begin: '/\\*',
            end: '\\*/',
            beginCaptures: { 0: { name: 'punctuation.definition.comment.begin.fleen' } },
            endCaptures: { 0: { name: 'punctuation.definition.comment.end.fleen' } },
          },
        ],
      },

      // 0.0.8 T01: `#feature curry` header directive. `#` is punctuation, not a comment.
      feature_directive: {
        patterns: [
          {
            name: 'meta.directive.feature.fleen',
            match: '^\\s*(#)(feature)\\b\\s*([a-zA-Z_][a-zA-Z0-9_]*)?',
            captures: {
              1: { name: 'punctuation.definition.directive.fleen' },
              2: { name: 'keyword.directive.feature.fleen' },
              3: { name: 'entity.name.type.feature.fleen' },
            },
          },
        ],
      },

      strings: {
        patterns: [
          {
            name: 'string.quoted.double.fleen',
            begin: '"',
            end: '"',
            beginCaptures: { 0: { name: 'punctuation.definition.string.begin.fleen' } },
            endCaptures: { 0: { name: 'punctuation.definition.string.end.fleen' } },
            patterns: [
              { include: '#string_escape' },
              { include: '#string_interpolation' },
              { include: '#string_invalid_escape' },
            ],
          },
        ],
      },

      string_escape: {
        patterns: [
          {
            // Valid escapes per lexer: \n \t \r \\ \" \' \$ (0.0.10 D4: \$ is a literal $)
            name: 'constant.character.escape.fleen',
            match: '\\\\[ntr\\\\\\"\'$]',
          },
        ],
      },

      string_invalid_escape: {
        patterns: [
          {
            name: 'invalid.illegal.escape.fleen',
            match: '\\\\.',
          },
        ],
      },

      // 0.0.10 D4: ${expr} embeds a full expression. $ is special only before {.
      string_interpolation: {
        patterns: [
          {
            name: 'meta.interpolation.fleen',
            begin: '\\$\\{',
            end: '\\}',
            beginCaptures: { 0: { name: 'punctuation.section.interpolation.begin.fleen' } },
            endCaptures: { 0: { name: 'punctuation.section.interpolation.end.fleen' } },
            contentName: 'meta.embedded.expression.fleen',
            patterns: [
              { include: '#interp_balanced_braces' },
              { include: '#comments' },
              { include: '#strings' },
              { include: '#numbers' },
              { include: '#keywords' },
              { include: '#function_def' },
              { include: '#generic_args' },
              { include: '#operators' },
              { include: '#punctuation' },
            ],
          },
        ],
      },

      // Best-effort brace balancing inside ${...} so nested { } in expressions
      // (e.g. struct literals, choose blocks) don't prematurely close interpolation.
      interp_balanced_braces: {
        patterns: [
          {
            begin: '\\{',
            end: '\\}',
            beginCaptures: { 0: { name: 'punctuation.section.block.begin.fleen' } },
            endCaptures: { 0: { name: 'punctuation.section.block.end.fleen' } },
            patterns: [
              { include: '#interp_balanced_braces' },
              { include: '#comments' },
              { include: '#strings' },
              { include: '#numbers' },
              { include: '#keywords' },
              { include: '#function_def' },
              { include: '#generic_args' },
              { include: '#operators' },
              { include: '#punctuation' },
            ],
          },
        ],
      },

      numbers: {
        patterns: [
          {
            // Float: digits '.' digits (simple; matches Fleen lexer)
            name: 'constant.numeric.float.fleen',
            match: '\\b[0-9]+\\.[0-9]+\\b',
          },
          {
            name: 'constant.numeric.integer.fleen',
            match: '\\b[0-9]+\\b',
          },
        ],
      },

      keywords: {
        patterns: keywordPatterns,
      },

      function_def: {
        patterns: [
          {
            // 0.1.1: `func id<T>(x: T): T = x` — optional `<...>` type
            // parameter list highlighted before `<` / `>` become comparisons.
            match: `\\b(func)\\s+(${IDENT})${GENERIC_DECL_HEAD}`,
            captures: {
              1: { name: 'keyword.declaration.fleen' },
              2: { name: 'entity.name.function.fleen' },
              3: { name: 'punctuation.definition.typeparams.begin.fleen' },
              4: { name: 'entity.name.type.parameter.fleen' },
              5: { name: 'punctuation.separator.comma.fleen' },
              6: { name: 'punctuation.definition.typeparams.end.fleen' },
            },
          },
          {
            // 0.1.1: `struct Pair<A, B>` / `enum Option<T>`
            match: `\\b(struct|enum)\\s+(${IDENT})${GENERIC_DECL_HEAD}`,
            captures: {
              1: { name: 'keyword.declaration.fleen' },
              2: { name: 'entity.name.type.fleen' },
              3: { name: 'punctuation.definition.typeparams.begin.fleen' },
              4: { name: 'entity.name.type.parameter.fleen' },
              5: { name: 'punctuation.separator.comma.fleen' },
              6: { name: 'punctuation.definition.typeparams.end.fleen' },
            },
          },
        ],
      },

      // 0.1.1: `id[int](42)`, `id[int]`, `Pair[int, string] { ... }`,
      // `show[(int, string)](...)`, `id[Option[int]]`.
      generic_args: {
        patterns: [
          {
            // Require a type-shaped head so `arr[i]` stays indexing.
            match: `(\\[)\\s*(${TYPE_ARG_LIST})\\s*(,?)\\s*(\\])`,
            captures: {
              1: { name: 'punctuation.definition.typeargs.begin.fleen' },
              2: { name: 'entity.name.type.fleen' },
              3: { name: 'punctuation.separator.comma.fleen' },
              4: { name: 'punctuation.definition.typeargs.end.fleen' },
            },
          },
        ],
      },

      operators: {
        patterns: [
          { name: 'keyword.operator.arrow.fleen', match: '->' },
          { name: 'keyword.operator.comparison.fleen', match: '==|!=|<=|>=|<|>' },
          { name: 'keyword.operator.assignment.fleen', match: '=' },
          { name: 'keyword.operator.arithmetic.fleen', match: '[+\\-*/%]' },
          { name: 'keyword.operator.logical.fleen', match: '!' },
          { name: 'keyword.operator.question.fleen', match: '\\?' },
          { name: 'keyword.operator.pipe.fleen', match: '\\|' },
        ],
      },

      punctuation: {
        patterns: [
          { name: 'punctuation.separator.comma.fleen', match: ',' },
          { name: 'punctuation.separator.colon.fleen', match: ':' },
          { name: 'punctuation.terminator.semicolon.fleen', match: ';' },
          { name: 'punctuation.accessor.dot.fleen', match: '\\.' },
          { name: 'punctuation.section.parens.begin.fleen', match: '\\(' },
          { name: 'punctuation.section.parens.end.fleen', match: '\\)' },
          { name: 'punctuation.section.braces.begin.fleen', match: '\\{' },
          { name: 'punctuation.section.braces.end.fleen', match: '\\}' },
          { name: 'punctuation.section.brackets.begin.fleen', match: '\\[' },
          { name: 'punctuation.section.brackets.end.fleen', match: '\\]' },
        ],
      },
    },
  };

  return grammar;
}

// ---- Grammar keyword extraction (D9 assertion 4) ----

/**
 * Extract the keyword set from a generated fleen tmLanguage grammar.
 *
 * D9 assertion 4: "generated grammar file keyword set == lexer keyword table".
 * We define the grammar's keyword set as the union of all alternations in
 * `repository.keywords.patterns[*].match` (the keyword-classification section
 * that this script generates). This is the "keyword section" the ticket says
 * must be generated from the compiler's keyword table.
 */
export function extractGrammarKeywords(grammar) {
  const patterns = grammar?.repository?.keywords?.patterns;
  if (!Array.isArray(patterns) || patterns.length === 0) {
    throw new Error('T10: grammar.repository.keywords.patterns missing or empty');
  }
  const kws = [];
  for (const p of patterns) {
    const m = String(p.match ?? '').match(/^\\b\(\?:([\s\S]*)\)\\b$/);
    if (!m) {
      throw new Error(`T10: keyword pattern is not a \\b(?:...)\\b alternation: ${p.match}`);
    }
    // split on unescaped | — our keywords contain no | or \, but be safe
    const alts = m[1].split('|').map((s) => s.replace(/\\([.*+?^${}()|[\]\\])/g, '$1'));
    for (const a of alts) {
      if (a.length === 0) throw new Error('T10: empty keyword alternative in grammar');
      kws.push(a);
    }
  }
  return kws;
}

/** Structural checks the ticket calls out explicitly. */
export function validateGrammar(grammar, keywords) {
  const errors = [];
  const scope = grammar?.scopeName;
  if (scope !== 'source.fleen') errors.push(`scopeName=${scope}`);
  if (grammar?.name !== 'fleen') errors.push(`name=${grammar?.name}`);
  const aliases = grammar?.aliases ?? [];
  if (!aliases.includes('fln')) errors.push('aliases missing fln');
  const repo = grammar?.repository ?? {};

  // Comments
  if (!repo.comments) errors.push('missing repository.comments');
  const commentPats = repo.comments?.patterns ?? [];
  if (!commentPats.some((p) => p.name === 'comment.line.double-slash.fleen')) errors.push('missing // comment');
  if (!commentPats.some((p) => p.name === 'comment.block.fleen')) errors.push('missing /* */ comment');

  // Strings
  if (!repo.strings) errors.push('missing repository.strings');
  // Interpolation ${...}
  if (!repo.string_interpolation) errors.push('missing repository.string_interpolation');
  const interpBegin = repo.string_interpolation?.patterns?.[0]?.begin ?? '';
  if (!interpBegin.includes('\\$\\{')) errors.push('string_interpolation missing ${ begin');
  // \$ escape (0.0.10 D4)
  const escMatch = repo.string_escape?.patterns?.[0]?.match ?? '';
  if (!escMatch.includes('$')) errors.push('string_escape missing \\$');

  // Keywords/types/literals present
  if (!repo.keywords) errors.push('missing repository.keywords');
  const kwNames = new Set((repo.keywords?.patterns ?? []).map((p) => p.name));
  for (const need of ['keyword.control.fleen', 'keyword.declaration.fleen', 'keyword.operator.word.fleen', 'storage.type.fleen', 'constant.language.boolean.fleen']) {
    if (!kwNames.has(need)) errors.push(`missing keyword scope ${need}`);
  }

  // Numbers/literals
  if (!repo.numbers) errors.push('missing repository.numbers');

  // #feature directive
  if (!repo.feature_directive) errors.push('missing repository.feature_directive');

  // D9 assertion 4: keyword set equality
  const grammarKws = extractGrammarKeywords(grammar);
  const gSet = new Set(grammarKws);
  const lSet = new Set(keywords);
  if (gSet.size !== grammarKws.length) errors.push('duplicate keywords in grammar');
  for (const k of lSet) if (!gSet.has(k)) errors.push(`lexer keyword missing from grammar: ${k}`);
  for (const k of gSet) if (!lSet.has(k)) errors.push(`grammar has extra keyword not in lexer: ${k}`);

  return errors;
}

export function run(opts = {}) {
  const tokenRsPath = opts.tokenRsPath ?? TOKEN_RS;
  const outPath = opts.outPath ?? DEFAULT_OUT;
  const tokenRs = readUtf8(tokenRsPath);
  const keywords = extractLexerKeywords(tokenRs);
  crossCheckIsKeyword(tokenRs, keywords);
  const grammar = buildGrammar(keywords);

  const errors = validateGrammar(grammar, keywords);
  if (errors.length > 0) {
    throw new Error(`T10: grammar validation failed:\n- ${errors.join('\n- ')}`);
  }

  mkdirSync(dirname(outPath), { recursive: true });
  writeFileSync(outPath, JSON.stringify(grammar, null, 2) + '\n');
  return { keywords, outPath, grammar };
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const { keywords, outPath } = run();
  console.log(`T10 OK: wrote ${outPath} (${keywords.length} keywords from token.rs)`);
}
