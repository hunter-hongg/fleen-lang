// T16 (D7) + T17 (D8) + T18 (D8): Fleen playground executor.
// Runs entirely inside a Web Worker; the main thread never executes
// compiler code. The worker is terminated and recreated on timeout
// (2s hard limit) so `while true {}` cannot wedge the page.
// T17: results carry structured diagnostics (stage / message / line / col)
// so the /play editor can render clickable error locations.
// T18: multi-file project execution via `run_project`; diagnostics gain
// a `file` field for source-file awareness.
// P1 callers ignore `diagnostics`; P2 callers ignore `file`.
import init, { run as runFleen, run_project as runProject } from './pkg/fleen_wasm.js';

let ready = false;
let initError = null;
const initPromise = init()
  .then(() => {
    ready = true;
    self.postMessage({ type: 'ready' });
  })
  .catch((err) => {
    initError = String(err && err.stack ? err.stack : err);
    self.postMessage({ type: 'init-error', error: initError });
  });

// T17/T18: normalize a wasm Diagnostics array to plain objects. Each entry
// is { stage, message, line, col, file } where line/col are 1-based or null;
// file is the source path (project mode) or null (single-file / runtime).
function normalizeDiagnostics(raw) {
  if (!Array.isArray(raw) || raw.length === 0) return [];
  return raw.map((d) => ({
    stage: d.stage,
    message: d.message,
    line: d.line,
    col: d.col,
    file: d.file ?? null,
  }));
}

self.onmessage = async (event) => {
  const msg = event.data || {};
  if (msg.type !== 'run' && msg.type !== 'run_project') return;
  await initPromise;
  if (initError) {
    self.postMessage({
      type: 'result',
      id: msg.id,
      stdout: '',
      stderr: `playground init failed: ${initError}`,
      exit_code: 1,
      diagnostics: [],
    });
    return;
  }
  try {
    if (msg.type === 'run') {
      const out = runFleen(String(msg.source ?? ''));
      self.postMessage({
        type: 'result',
        id: msg.id,
        stdout: out.stdout,
        stderr: out.stderr,
        exit_code: out.exit_code,
        diagnostics: normalizeDiagnostics(out.diagnostics),
      });
    } else {
      // T18: run_project - files is a JSON string of [{path, source}]
      const out = runProject(String(msg.files ?? ''));
      self.postMessage({
        type: 'result',
        id: msg.id,
        stdout: out.stdout,
        stderr: out.stderr,
        exit_code: out.exit_code,
        diagnostics: normalizeDiagnostics(out.diagnostics),
      });
    }
  } catch (err) {
    self.postMessage({
      type: 'result',
      id: msg.id,
      stdout: '',
      stderr: `playground internal error: ${String(err && err.stack ? err.stack : err)}`,
      exit_code: 1,
      diagnostics: [],
    });
  }
};
