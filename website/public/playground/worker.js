// T16 (D7): Fleen playground executor. Runs entirely inside a Web Worker;
// the main thread never executes compiler code. The worker is terminated and
// recreated on timeout (2s hard limit) so `while true {}` cannot wedge the page.
import init, { run as runFleen } from './pkg/fleen_wasm.js';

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

self.onmessage = async (event) => {
  const msg = event.data || {};
  if (msg.type !== 'run') return;
  await initPromise;
  if (initError) {
    self.postMessage({
      type: 'result',
      id: msg.id,
      stdout: '',
      stderr: `playground init failed: ${initError}`,
      exit_code: 1,
    });
    return;
  }
  try {
    const out = runFleen(String(msg.source ?? ''));
    self.postMessage({
      type: 'result',
      id: msg.id,
      stdout: out.stdout,
      stderr: out.stderr,
      exit_code: out.exit_code,
    });
  } catch (err) {
    self.postMessage({
      type: 'result',
      id: msg.id,
      stdout: '',
      stderr: `playground internal error: ${String(err && err.stack ? err.stack : err)}`,
      exit_code: 1,
    });
  }
};
