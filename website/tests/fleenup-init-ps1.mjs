// T10 (fleenup D7) — fleenup-init.ps1 acceptance tests (Node stdlib only).
//
// Static: Windows x86_64 target, user-level PATH registration (no profile
// edits), `.exe` + `.cmd` shims matching D3, env-var alignment with T09,
// SHA256-before-extract, releases.json `manager` consumption, no hardcoded
// versions (D6), and the `.ps1.sha256` two-step sidecar.
// Dynamic sidecar test mirrors T09's buildInitChecksum.
// (Execution of the PowerShell itself runs on the Windows CI job; see ci.yml.)
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { TARGETS } from '../scripts/download.js';
import { buildPs1InitChecksum } from '../scripts/fleenup-init.js';
import { WEBSITE_DIR, SHIM_TOOLS, assertChecksumSidecar } from './fleenup-init-helpers.mjs';

const SCRIPT_PATH = join(WEBSITE_DIR, 'public', 'fleenup-init.ps1');
const script = readFileSync(SCRIPT_PATH, 'utf8');

test('static: Windows x86_64 target, releases.json `manager`, zip + SHA256 before extract', () => {
  // x86_64-windows is THE Windows release target (D7).
  assert.ok(TARGETS.some((t) => t.id === 'x86_64-windows' && t.ext === 'zip'));
  assert.ok(script.includes('x86_64-windows'), 'target shortname must be x86_64-windows');
  assert.ok(script.includes('AMD64'), 'must verify Windows x86_64 architecture');
  assert.ok(script.includes('fleenup-init.sh'), 'non-Windows must be pointed at fleenup-init.sh');
  // D6/T08 manager artifact consumption.
  assert.ok(script.includes('manager artifact for'), 'must read the `manager` artifact entry');
  assert.ok(script.includes('not published yet'), 'must fail clearly when manager is not published (T08 wording)');
  // sha256 verified BEFORE Expand-Archive (D6: verify, then extract).
  const shaIdx = script.indexOf('Get-FileHash');
  const extractIdx = script.indexOf('Expand-Archive');
  assert.ok(shaIdx >= 0, 'must verify SHA256 with Get-FileHash');
  assert.ok(extractIdx > shaIdx, 'SHA256 verification must precede extraction');
  assert.ok(script.includes('SHA256'), 'Get-FileHash -Algorithm SHA256');
  assert.ok(script.includes('ToLowerInvariant'), 'lowercase hex hash');
  assert.ok(script.includes('sha256 mismatch'), 'clear mismatch error');
  assert.ok(script.includes('Expand-Archive'), 'extract the .zip');
});

test('static: no half-installed artifacts — scratch dir + rollback + cleanup', () => {
  assert.ok(script.includes('fleenup-init.'), 'scratch temp dir');
  assert.ok(script.includes('Rollback'), 'rollback on failure');
  assert.ok(script.includes('Remove-Item'), 'cleanup');
  assert.ok(/nothing was installed/.test(script), 'mismatch message notes nothing was installed');
});

test('static: env-var alignment with T09 + no profile edits', () => {
  for (const key of ['FLEENUP_HOME', 'FLEENUP_VERSION', 'FLEENUP_TOOLCHAIN', 'FLEENUP_NO_MODIFY_PATH', 'FLEENUP_RELEASES_URL']) {
    assert.ok(script.includes(key), `script must honor ${key}`);
  }
  assert.ok(script.includes('FLEENUP_RELEASES_JSON'), 'must pass the cached index to child fleenup calls');
  assert.ok(script.includes('releases.json'), 'default releases URL / cache');
  assert.ok(script.includes('https://fleen-lang.github.io/releases.json'), 'default releases URL must be site-hosted');
  assert.ok(script.includes('FLEENUP_NO_MODIFY_PATH -eq \'1\''), 'FLEENUP_NO_MODIFY_PATH=1 escape hatch');
  // T10: user-level PATH, NOT profile editing.
  assert.ok(script.includes('[Environment]::SetEnvironmentVariable'), 'set env var');
  assert.ok(script.includes("'User'"), 'user-level PATH scope');
  assert.ok(/'PATH'/.test(script), 'PATH variable');
  assert.ok(!script.includes('# >>> fleenup >>>'), 'no profile anchor on Windows (user PATH instead)');
});

test('static: shims — `.exe` + `.cmd` wrapper, argv[0] dispatch, D3 names', () => {
  for (const tool of SHIM_TOOLS) {
    assert.ok(script.includes(tool), `shim names must include ${tool}`);
  }
  assert.ok(script.includes('fleenup-shim.exe'), 'shim binary name');
  assert.ok(script.includes('Exe = Join-Path $ShimsDir "$Tool.exe"'), '`.exe` shim entry');
  assert.ok(script.includes('Cmd = Join-Path $ShimsDir "$Tool.cmd"'), '`.cmd` wrapper entry');
  assert.ok(script.includes('@ECHO OFF'), 'cmd wrapper preamble');
  // `.cmd` re-invokes the sibling `.exe`, preserving argv[0] dispatch.
  assert.ok(script.includes('""%~dp0$tool.exe"" %*'), 'wrapper re-invokes the sibling `.exe` with all args');
  assert.ok(script.includes('fleenup.exe'), 'manager binary name');
});

test('static: `fleenup install` + `fleenup use` toolchain flow, semver check, no hardcoded versions', () => {
  assert.ok(script.includes('install $toolchain'), 'fleenup install');
  assert.ok(script.includes('use $toolchain'), 'fleenup use');
  assert.ok(script.includes('Test-SemVer'), 'semver validation');
  assert.ok(script.includes('invalid FLEENUP_TOOLCHAIN'), 'FLEENUP_TOOLCHAIN validation');
  // no hardcoded toolchain/manager version (D6)
  const versions = script.match(/0\.0\.\d+/g);
  assert.equal(versions, null, `no version may be hardcoded (D6), found: ${versions}`);
  // `latest` default comes from the index, not a literal
  assert.ok(script.includes("'latest'") || script.includes('latest'), 'version facts from releases.json');
});

test('static: idempotent + `-Force`, two-step verified download documented', () => {
  assert.ok(script.includes('already installed'), 'already-installed hint');
  assert.ok(script.includes('fleenup self update'), 'points at self update');
  assert.ok(script.includes('Force'), '-Force reinstall');
  assert.ok(script.includes('fleenup-init.ps1.sha256'), 'two-step sidecar documented');
  assert.ok(script.includes('irm https://fleen-lang.github.io/fleenup-init.ps1'), 'one-step irm|iex documented');
});

test('sidecar: buildPs1InitChecksum writes <hash>  fleenup-init.ps1 matching the script file', () => {
  assertChecksumSidecar({
    build: buildPs1InitChecksum,
    scriptName: 'fleenup-init.ps1',
    scriptPath: SCRIPT_PATH,
    tag: 't10',
  });
});

test('static: usage/rollback hardening (T10 review)', () => {
  assert.ok(script.includes('unknown argument'), 'unknown arguments are usage errors (exit 2)');
  assert.ok(script.includes('Test-AbsolutePath'), 'FLEENUP_HOME must be fully qualified, not drive-relative');
  assert.ok(script.includes('PathRegistered'), 'the PATH write participates in rollback');
  assert.ok(script.includes('Get-ShimEntryPaths'), 'shim entry names are shared by install and rollback');
});
