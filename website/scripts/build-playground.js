// T16 (D7, D8): build fleen-wasm into website/public/playground/pkg using
// wasm-pack. D2: std is the compile-time embedded copy; no network fetch at
// runtime. The generated pkg/ is gitignored and rebuilt by CI/build.
import { execFileSync } from 'node:child_process';
import { existsSync, rmSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const SCRIPTS_DIR = dirname(fileURLToPath(import.meta.url));
const ROOT = resolve(SCRIPTS_DIR, '..', '..'); // repo root
const CRATE = resolve(ROOT, 'fleen-wasm');
const OUT_DIR = resolve(ROOT, 'website', 'public', 'playground', 'pkg');

function run(cmd, args, opts = {}) {
  execFileSync(cmd, args, { stdio: 'inherit', ...opts });
}

export function buildPlaygroundWasm(opts = {}) {
  const crateDir = opts.crateDir ?? CRATE;
  const outDir = opts.outDir ?? OUT_DIR;
  const release = opts.release ?? true;
  if (!existsSync(crateDir)) throw new Error(`T16: fleen-wasm crate not found: ${crateDir}`);

  // wasm-pack cleanly regenerates the out dir; remove stale files first.
  rmSync(outDir, { recursive: true, force: true });
  const args = ['build', crateDir, '--target', 'web', '--out-dir', outDir];
  if (release) args.push('--release');
  try {
    run('wasm-pack', args, { cwd: ROOT });
  } catch (err) {
    const hint =
      'wasm-pack is required for the T16 playground (PLAN D7). Install: https://rustwasm.github.io/wasm-pack/installer/ and `rustup target add wasm32-unknown-unknown`.';
    throw new Error(`T16: wasm-pack build failed: ${err.message}\n${hint}`);
  }
  const js = resolve(outDir, 'fleen_wasm.js');
  const wasm = resolve(outDir, 'fleen_wasm_bg.wasm');
  if (!existsSync(js) || !existsSync(wasm)) {
    throw new Error(`T16: wasm-pack output missing expected files: ${js}, ${wasm}`);
  }
  return { outDir, js, wasm };
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const r = buildPlaygroundWasm();
  console.log(`T16 OK: playground wasm -> ${r.outDir}`);
}
