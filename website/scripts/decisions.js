// T19 — data layer for decision cross-links (PLAN §11/§12 M4, D2, D9).
//
// Parses the decision headings `### D<n> — <title>` in docs/<version>/PLAN.md, derives
// each decision's rendered GitHub anchor, and builds a registry. The
// `<!-- decision: <version> D<n> -->` markers in the language-reference chapters
// (rewritten into links by T19 in build-docs.js) resolve their target URLs through
// this registry; a missing target fails the build (D9).
//
// Why the target is a GitHub blob: docs/<version>/PLAN.md is not rendered by the site
// (the site renders lang_docs/ only, D2), so the decision bodies' "real home" is the
// PLAN.md in the repo. A GitHub blob anchor both satisfies "point to the corresponding
// decision" and introduces no second content baseline (same posture as the T15 contribute page).
// Anchors are derived from the on-disk headings and validated against the PLAN.md source
// to avoid hand-copied anchor drift.
//
// D2: read-only on docs/<version>/PLAN.md; no copy is rewritten. Zero third-party deps.
import { readdirSync, existsSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { resolve, dirname } from 'node:path';
import { readUtf8, VERSION_RE, semverDesc } from './lib/repo.js';

const LABEL = 'T19';
const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..');

// GitHub's automatic anchor algorithm: lowercase; strip **non-word characters** (keep unicode
// letters/digits/markers + underscore + hyphen + space); spaces become hyphens. Key point:
// symbols like `—` / `…` / `?` are **punctuation** and are removed even when non-ASCII
// (so `D1 — …` → `d1--…`: each space around the em-dash becomes one hyphen); CJK characters
// are letters and are kept.
// Decision headings often contain `**bold**` / backticks; inline Markdown markers are stripped first.
export function githubAnchor(heading) {
  const text = heading
    .replace(/`/g, '') // inline code
    .replace(/\*\*/g, '') // bold
    .replace(/\*/g, '') // italic
    .trim()
    .toLowerCase();
  return text
    .split('')
    .filter((ch) => /[\p{L}\p{N}\p{M}_ -]/u.test(ch)) // unicode letters/digits/markers + underscore + space + hyphen
    .join('')
    .replace(/ /g, '-');
}

// Parse one PLAN.md's decision headings; returns [{ d, title, anchor }].
// Both historical heading formats are accepted: the new `### D<n> — Title` (em-dash) and the old
// `### D<n>: Title` / `### D<n> — Title?` (colon). Both anchors derive from `D<n> Title`.
export function decisionsInPlan(planMd, version, label = LABEL) {
  const out = [];
  const re = /^###\s+D(\d+)\s*[—:\-]\s*(.+)$/gm;
  for (const m of planMd.matchAll(re)) {
    const d = Number(m[1]);
    const title = m[2].trim();
    out.push({ d, title, anchor: githubAnchor(`D${d} ${title}`) });
  }
  if (out.length === 0) {
    throw new Error(`${label}: docs/${version}/PLAN.md has no "### D<n>" decision headings`);
  }
  return out;
}

// Build the whole registry: { versions: { <version>: { decisions: [...], planPath, planAnchorBase } },
//                    flat: Map key "<version>:D<n>" -> decision }.
// Anchors are validated on disk: the derived anchor is compared against the other headings' anchors in
// the same PLAN; a duplicate fails (GitHub appends a -1 suffix on collision; we simply reject
// duplicates to keep links uniquely clickable).
export function buildDecisions(opts = {}) {
  const root = opts.root ?? ROOT;
  const docsDir = join(root, 'docs');
  const versions = readdirSync(docsDir, { withFileTypes: true })
    .filter((e) => e.isDirectory() && VERSION_RE.test(e.name))
    .map((e) => e.name)
    .filter((v) => existsSync(join(docsDir, v, 'PLAN.md')))
    .sort(semverDesc);
  if (versions.length === 0) {
    throw new Error(`${LABEL}: no docs/<version>/PLAN.md found under ${docsDir}`);
  }

  const byVersion = {};
  const flat = new Map();
  for (const version of versions) {
    const planPath = join(docsDir, version, 'PLAN.md');
    const planMd = readUtf8(planPath, LABEL);
    const decisions = decisionsInPlan(planMd, version);
    // Uniqueness: within one version, anchors must not collide (otherwise GitHub appends -1 and links point astray).
    const seen = new Set();
    for (const dec of decisions) {
      if (seen.has(dec.anchor)) {
        throw new Error(`${LABEL}: docs/${version}/PLAN.md duplicate decision anchor #${dec.anchor}`);
      }
      seen.add(dec.anchor);
      const key = `${version}:D${dec.d}`;
      if (flat.has(key)) {
        throw new Error(`${LABEL}: duplicate decision key ${key}`);
      }
      flat.set(key, { version, d: dec.d, title: dec.title, anchor: dec.anchor });
    }
    byVersion[version] = { decisions, planPath: `docs/${version}/PLAN.md` };
  }
  return { byVersion, flat, versions };
}

// Parse the decision markers in the language reference `<!-- decision: 0.0.7 D1 -->` (or several like `D1 D2`).
// Returns { keys: ["0.0.7:D1", ...], raw: "<!-- decision: 0.0.7 D1 -->" } or null.
export function parseDecisionMarker(comment) {
  const m = comment.match(/decision:\s*(.+?)\s*-->/);
  if (!m) return null;
  const keys = [];
  const re = /(\d+\.\d+\.\d+)\s+D(\d+)/g;
  for (const k of m[1].matchAll(re)) keys.push(`${k[1]}:D${k[2]}`);
  return keys.length > 0 ? { keys } : null;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const { byVersion, flat, versions } = buildDecisions();
  console.log(`T19 OK: decisions registry — ${versions.length} version PLAN(s), ${flat.size} decision(s)`);
  for (const v of versions) {
    console.log(`  ${v}: ${byVersion[v].decisions.length} decision(s)`);
  }
}
