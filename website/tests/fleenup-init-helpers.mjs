// Shared helpers for the fleenup bootstrap tests (T09 `fleenup-init.sh`,
// T10 `fleenup-init.ps1`). Node stdlib only, like the tests themselves.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

export const WEBSITE_DIR = join(dirname(fileURLToPath(import.meta.url)), '..');
export const SHIM_TOOLS = ['fleen-vm', 'fleen-compiler', 'fleen-verify', 'flint-cli'];

export function sha256(bufOrString) {
  return createHash('sha256').update(bufOrString).digest('hex');
}

// Assert a checksum builder writes `<hash>  <scriptName>` for the real script
// and fails closed when the script is missing. Shared by the `.sh` and `.ps1`
// sidecar tests so the sidecar format is asserted once.
export function assertChecksumSidecar({ build, scriptName, scriptPath, tag }) {
  const dir = mkdtempSync(join(tmpdir(), `${tag}-sidecar-`));
  try {
    const root = join(dir, 'website');
    mkdirSync(join(root, 'public'), { recursive: true });
    writeFileSync(join(root, 'public', scriptName), readFileSync(scriptPath));
    const { sha256: hash, outPath } = build({ websiteDir: root, outPath: join(dir, 'out.sha256') });
    assert.equal(hash, sha256(readFileSync(join(root, 'public', scriptName))));
    assert.equal(readFileSync(outPath, 'utf8'), `${hash}  ${scriptName}\n`);
    assert.throws(() => build({ websiteDir: join(dir, 'missing') }), /not found/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}
