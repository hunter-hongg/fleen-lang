// T16 (D7, D8): browser playground client. Runs Fleen source in a Web Worker;
// main thread never executes compiler code. Hard 2s timeout: on expiry the
// worker is terminated and recreated so `while true {}` cannot wedge the page.
(() => {
  // Resolve worker URL relative to this script so non-root BASE_URL deployments work.
  const WORKER_URL = new URL(
    'worker.js',
    (document.currentScript && document.currentScript.src) || `${location.origin}/playground/playground.js`,
  ).toString();
  const TIMEOUT_MS = 2000;
  const state = {
    worker: null,
    ready: false,
    initError: null,
    queue: Promise.resolve(),
    current: null, // { resolve, timer, id }
    nextId: 1,
  };

  function newWorker() {
    if (state.worker) {
      try { state.worker.terminate(); } catch {}
    }
    state.ready = false;
    state.initError = null;
    const w = new Worker(WORKER_URL, { type: 'module' });
    state.worker = w;
    w.onmessage = (event) => {
      const msg = event.data || {};
      if (msg.type === 'ready') {
        state.ready = true;
        return;
      }
      if (msg.type === 'init-error') {
        state.initError = String(msg.error || 'init failed');
        if (state.current) finishCurrent({
          stdout: '',
          stderr: `playground init failed: ${state.initError}`,
          exit_code: 1,
        });
        return;
      }
      if (msg.type === 'result' && state.current && msg.id === state.current.id) {
        finishCurrent({
          stdout: String(msg.stdout ?? ''),
          stderr: String(msg.stderr ?? ''),
          exit_code: Number(msg.exit_code ?? 1),
        });
      }
    };
    w.onerror = (err) => {
      const message = err && err.message ? err.message : 'worker error';
      state.initError = message;
      if (state.current) finishCurrent({ stdout: '', stderr: message, exit_code: 1 });
    };
  }

  function finishCurrent(result) {
    const cur = state.current;
    if (!cur) return;
    clearTimeout(cur.timer);
    state.current = null;
    cur.resolve(result);
  }

  function ensureWorker() {
    if (!state.worker) newWorker();
    return state.worker;
  }

  function runSource(source) {
    ensureWorker();
    const id = state.nextId++;
    return new Promise((resolve) => {
      const timer = setTimeout(() => {
        // D7: hard timeout — terminate and recreate, page stays usable.
        newWorker();
        finishCurrent({
          stdout: '',
          stderr: `Timed out after ${TIMEOUT_MS / 1000}s (worker terminated).`,
          exit_code: 124,
        });
      }, TIMEOUT_MS);
      state.current = { resolve, timer, id };
      try {
        state.worker.postMessage({ type: 'run', id, source: String(source) });
      } catch (err) {
        newWorker();
        finishCurrent({
          stdout: '',
          stderr: String(err && err.message ? err.message : err),
          exit_code: 1,
        });
      }
    });
  }

  // Serialize runs so a single worker handles one at a time.
  function enqueue(source) {
    const job = state.queue.then(() => runSource(source), () => runSource(source));
    state.queue = job.then(() => undefined, () => undefined);
    return job;
  }

  function setOutput(el, result, running) {
    if (!el) return;
    el.dataset.state = running ? 'running' : (result.exit_code === 0 ? 'ok' : 'error');
    if (running) {
      el.textContent = el.dataset.runningText || 'Running...';
      return;
    }
    const parts = [];
    if (result.stdout) parts.push(result.stdout.replace(/\n$/, ''));
    if (result.stderr) {
      if (parts.length) parts.push('');
      parts.push(result.stderr.replace(/\n$/, ''));
    }
    if (!parts.length) parts.push(result.exit_code === 0 ? '(no output)' : `(exit ${result.exit_code})`);
    el.textContent = parts.join('\n');
  }

  function wireBlock(block) {
    if (block.dataset.playgroundWired === '1') return;
    block.dataset.playgroundWired = '1';
    const btn = block.querySelector('[data-playground-run]');
    const out = block.querySelector('[data-playground-output]');
    const sourceEl = block.querySelector('[data-playground-source]');
    if (!btn || !out) return;
    const source = sourceEl ? sourceEl.textContent : (btn.getAttribute('data-source') || '');
    btn.addEventListener('click', async () => {
      if (btn.disabled) return;
      btn.disabled = true;
      btn.setAttribute('aria-busy', 'true');
      setOutput(out, null, true);
      try {
        const result = await enqueue(source);
        setOutput(out, result, false);
      } finally {
        btn.disabled = false;
        btn.removeAttribute('aria-busy');
      }
    });
  }

  function initAll(root) {
    (root || document).querySelectorAll('[data-playground]').forEach(wireBlock);
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', () => initAll(document));
  } else {
    initAll(document);
  }
  window.FleenPlayground = { initAll, enqueue, TIMEOUT_MS };
})();
