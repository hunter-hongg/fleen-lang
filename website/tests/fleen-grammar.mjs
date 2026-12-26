// T10 (PLAN D5, D9 assertion 4) — Fleen TextMate grammar keyword-set == lexer.
//
// Run: node --test tests/fleen-grammar.mjs
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, mkdtempSync, rmSync, existsSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

import {
  extractLexerKeywords,
  crossCheckIsKeyword,
  classify,
  buildGrammar,
  extractGrammarKeywords,
  validateGrammar,
  run,
  TOKEN_RS,
  DEFAULT_OUT,
} from '../scripts/fleen-grammar.js';

const REPO_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..');
const tokenRs = readFileSync(TOKEN_RS, 'utf8');

test('extractLexerKeywords reads keyword_str() from token.rs', () => {
  const kws = extractLexerKeywords(tokenRs);
  assert.ok(kws.length >= 40, `expected >=40 keywords, got ${kws.length}`);
  // spot-check stable keywords that must exist
  for (const k of ['func', 'if', 'else', 'while', 'for', 'choose', 'when', 'otherwise',
    'struct', 'enum', 'map', 'async', 'await', 'unsafe', 'trusted', 'break', 'continue',
    'true', 'false', 'int', 'string', 'Result', 'move', 'clone', 'deref']) {
    assert.ok(kws.includes(k), `missing keyword ${k}`);
  }
  assert.equal(new Set(kws).size, kws.length, 'keywords must be unique');
});

test('crossCheckIsKeyword agrees with keyword_str()', () => {
  const kws = extractLexerKeywords(tokenRs);
  crossCheckIsKeyword(tokenRs, kws); // throws on mismatch
});

test('classify covers every lexer keyword exactly once', () => {
  const kws = extractLexerKeywords(tokenRs);
  const groups = classify(kws);
  const all = Object.values(groups).flat();
  assert.equal(all.length, kws.length);
  assert.deepEqual(new Set(all), new Set(kws));
  // no group is empty in a real grammar
  for (const [scope, words] of Object.entries(groups)) {
    assert.ok(words.length > 0, `empty group ${scope}`);
  }
});

test('D9 assertion 4: generated grammar keyword set == lexer keyword table', () => {
  const kws = extractLexerKeywords(tokenRs);
  const grammar = buildGrammar(kws);
  const grammarKws = extractGrammarKeywords(grammar);
  assert.deepEqual(new Set(grammarKws), new Set(kws));
  assert.equal(grammarKws.length, kws.length);
});

test('validateGrammar catches drift (extra keyword)', () => {
  const kws = extractLexerKeywords(tokenRs);
  const grammar = buildGrammar(kws);
  // inject a bogus keyword into a keyword pattern
  grammar.repository.keywords.patterns[0].match =
    grammar.repository.keywords.patterns[0].match.replace('\\b(?:', '\\b(?:bogus|');
  const errors = validateGrammar(grammar, kws);
  assert.ok(errors.some((e) => e.includes('extra keyword')), errors.join('\n'));
});

test('validateGrammar catches drift (missing keyword)', () => {
  const kws = extractLexerKeywords(tokenRs);
  const grammar = buildGrammar(kws);
  // remove one keyword from the grammar
  const target = kws[0];
  for (const p of grammar.repository.keywords.patterns) {
    p.match = p.match.replace(new RegExp(`\\b${target}\\|?`), '').replace(/\|\\b/, '\\b');
  }
  const errors = validateGrammar(grammar, kws);
  assert.ok(errors.some((e) => e.includes('missing from grammar')), errors.join('\n'));
});

test('grammar has required T10 categories (comments, strings, interpolation, $ escape)', () => {
  const kws = extractLexerKeywords(tokenRs);
  const grammar = buildGrammar(kws);
  const errors = validateGrammar(grammar, kws);
  assert.deepEqual(errors, [], errors.join('\n'));
  assert.equal(grammar.scopeName, 'source.fleen');
  assert.equal(grammar.name, 'fleen');
  assert.ok(grammar.aliases.includes('fln'));
  // comments
  const commentNames = grammar.repository.comments.patterns.map((p) => p.name);
  assert.ok(commentNames.includes('comment.line.double-slash.fleen'));
  assert.ok(commentNames.includes('comment.block.fleen'));
  // string interpolation
  const interp = grammar.repository.string_interpolation.patterns[0];
  assert.ok(interp.begin.includes('\\$\\{') || interp.begin.includes('${'));
  assert.equal(interp.end, '\\}');
  // $ escape
  const esc = grammar.repository.string_escape.patterns[0].match;
  assert.ok(esc.includes('$'), 'escape pattern must include $');
  // #feature directive
  assert.ok(grammar.repository.feature_directive);
});

test('0.1.1 generics: `<...>` declaration heads and `[...]` type args highlight', () => {
  const kws = extractLexerKeywords(tokenRs);
  const grammar = buildGrammar(kws);
  const funcHead = grammar.repository.function_def.patterns[0];
  const typeHead = grammar.repository.function_def.patterns[1];
  const typeArgs = grammar.repository.generic_args.patterns[0];
  assert.equal(funcHead.captures[4].name, 'entity.name.type.parameter.fleen');
  assert.equal(typeHead.captures[4].name, 'entity.name.type.parameter.fleen');
  assert.equal(typeArgs.captures[2].name, 'entity.name.type.fleen');
  assert.match('func id<T>(x: T): T = x', new RegExp(funcHead.match));
  assert.match('func f<A,>(x: A): A = x', new RegExp(funcHead.match)); // D1 trailing comma
  assert.match('struct Pair<A, B> { first: A }', new RegExp(typeHead.match));
  assert.match('enum Option<T> { Some(T) }', new RegExp(typeHead.match));
  assert.match('id[int](42)', new RegExp(typeArgs.match));
  assert.match('Pair[int, string] { first: 1, second: "a" }', new RegExp(typeArgs.match));
  assert.match('Pair[int, string,] { first: 1, second: "a" }', new RegExp(typeArgs.match)); // D1 trailing comma
  assert.match('show[(int, string)]((1, "x"))', new RegExp(typeArgs.match));
  assert.match('id[Option[int]](Option.Some(1))', new RegExp(typeArgs.match));
  // Array indexing with a lowercase variable must not be captured as generic args.
  assert.doesNotMatch('arr[i]', new RegExp(typeArgs.match));
  assert.ok(grammar.patterns.some((p) => p.include === '#generic_args'));
});

test('run() writes grammar and is idempotent', () => {
  const dir = mkdtempSync(join(tmpdir(), 'fleen-grammar-'));
  try {
    const out = join(dir, 'fleen.tmLanguage.json');
    const r1 = run({ tokenRsPath: TOKEN_RS, outPath: out });
    assert.ok(existsSync(out));
    const r2 = run({ tokenRsPath: TOKEN_RS, outPath: out });
    assert.deepEqual(r1.keywords, r2.keywords);
    const g = JSON.parse(readFileSync(out, 'utf8'));
    assert.equal(g.scopeName, 'source.fleen');
    assert.deepEqual(new Set(extractGrammarKeywords(g)), new Set(r1.keywords));
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test('run() writes grammar whose keyword set matches lexer', () => {
  // The build generates this file; in a clean tree we regenerate to assert.
  const dir = mkdtempSync(join(tmpdir(), 'fleen-grammar-disk-'));
  try {
    const out = join(dir, 'fleen.tmLanguage.json');
    run({ tokenRsPath: TOKEN_RS, outPath: out });
    const grammar = JSON.parse(readFileSync(out, 'utf8'));
    const lexerKws = extractLexerKeywords(tokenRs);
    assert.deepEqual(new Set(extractGrammarKeywords(grammar)), new Set(lexerKws));
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});
