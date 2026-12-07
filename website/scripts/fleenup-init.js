// T09 (fleenup D7) — build-time generation of the fleenup-init.sh checksum
// sidecar. The two-step bootstrap (download the script, verify it against its
// `.sha256`, then execute) needs the sidecar served next to the script, and D2
// discipline says checksums are always computed from the actual file — never
// hand-written. The script itself is hand-maintained at
// `website/public/fleenup-init.sh`; this step re-hashes it on every build so a
// stale sidecar cannot ship.
//
// T10 (fleenup D7): the same discipline for the Windows bootstrap script
// `fleenup-init.ps1` → `fleenup-init.ps1.sha256`, via `buildPs1InitChecksum`.
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const SCRIPTS_DIR = dirname(fileURLToPath(import.meta.url));
const WEBSITE_DIR = resolve(SCRIPTS_DIR, '..');

// Same `<hash>  <bare-file-name>` sidecar format as scripts/package-release.sh
// (T01): lowercase hex, two spaces, bare file name — directly consumable by
// `sha256sum -c`.
//
// Shared by the `.sh` (T09) and `.ps1` (T10) bootstraps: hash the actual script
// on every build so a stale sidecar cannot ship (D2). `scriptName` is both the
// public file name and the sidecar's bare file name.
function buildScriptChecksum(scriptName, opts) {
  const root = opts.websiteDir ?? WEBSITE_DIR;
  const scriptPath = join(root, 'public', scriptName);
  if (!existsSync(scriptPath)) {
    throw new Error(`bootstrap script not found: ${scriptPath}`);
  }
  const content = readFileSync(scriptPath);
  if (content.length === 0) {
    throw new Error(`bootstrap script is empty: ${scriptPath}`);
  }
  const sha256 = createHash('sha256').update(content).digest('hex');
  const outPath = opts.outPath ?? join(root, 'public', `${scriptName}.sha256`);
  mkdirSync(dirname(outPath), { recursive: true });
  writeFileSync(outPath, `${sha256}  ${scriptName}\n`);
  return { sha256, outPath };
}

// T09: `fleenup-init.sh.sha256` (verified with `sha256sum -c`).
export function buildInitChecksum(opts = {}) {
  return buildScriptChecksum('fleenup-init.sh', opts);
}

// T10: `fleenup-init.ps1.sha256` (Windows verifies with Get-FileHash +
// ToLowerInvariant; no sha256sum).
export function buildPs1InitChecksum(opts = {}) {
  return buildScriptChecksum('fleenup-init.ps1', opts);
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const { sha256, outPath } = buildInitChecksum();
  console.log(`T09 OK: fleenup-init.sh.sha256 — ${sha256} (${outPath})`);
  const ps1 = buildPs1InitChecksum();
  console.log(`T10 OK: fleenup-init.ps1.sha256 — ${ps1.sha256} (${ps1.outPath})`);
}
