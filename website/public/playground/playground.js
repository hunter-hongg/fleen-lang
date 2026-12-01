// T16 (D7, D8) + T17 (D8): browser playground client. Runs Fleen source in a
// Web Worker; main thread never executes compiler code. Hard 2s timeout: on
// expiry the worker is terminated and recreated so `while true {}` cannot
// wedge the page. T17: results carry structured diagnostics (stage/message/
// line/col) so the /play editor can render clickable error locations.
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
          diagnostics: [],
        });
        return;
      }
      if (msg.type === 'result' && state.current && msg.id === state.current.id) {
        finishCurrent({
          stdout: String(msg.stdout ?? ''),
          stderr: String(msg.stderr ?? ''),
          exit_code: Number(msg.exit_code ?? 1),
          // T17: structured diagnostics — empty array when the run succeeded.
          diagnostics: Array.isArray(msg.diagnostics) ? msg.diagnostics : [],
        });
      }
    };
    w.onerror = (err) => {
      const message = err && err.message ? err.message : 'worker error';
      state.initError = message;
      if (state.current) finishCurrent({ stdout: '', stderr: message, exit_code: 1, diagnostics: [] });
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
          diagnostics: [],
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
          diagnostics: [],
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

  // T17: render structured diagnostics into a container. Each entry is
  // `{ stage, message, line, col }`. Lines that carry a diagnostic get a
  // gutter marker; the full list is shown below the editor.
  function renderDiagnostics(container, diagnostics) {
    if (!container) return;
    container.innerHTML = '';
    if (!diagnostics || diagnostics.length === 0) return;
    for (const d of diagnostics) {
      const row = document.createElement('div');
      row.className = 't17-diag';
      row.dataset.stage = String(d.stage || '');
      const loc = (d.line != null)
        ? `${d.line}${d.col != null ? ':' + d.col : ''}`
        : '';
      const locEl = document.createElement('span');
      locEl.className = 't17-diag-loc';
      locEl.textContent = loc;
      const msgEl = document.createElement('span');
      msgEl.className = 't17-diag-msg';
      msgEl.textContent = d.message || '';
      row.append(locEl, msgEl);
      if (d.line != null) {
        row.addEventListener('click', () => {
          // Scroll the editor to the diagnostic line.
          const editor = container.closest('[data-t17-editor]') || document.querySelector('[data-t17-editor]');
          if (editor) {
            const lines = editor.value.split('\n');
            const target = Math.max(0, (Number(d.line) || 1) - 1);
            const pos = lines.slice(0, target).join('\n').length + (target > 0 ? 1 : 0);
            editor.focus();
            editor.setSelectionRange(pos, pos + (lines[target] || '').length);
          }
        });
      }
      container.append(row);
    }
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

  // T17: wire the /play P2 editor + run button + diagnostics panel.
  function wirePlayP2(root) {
    const play = (root || document).querySelector('[data-t17-play]');
    if (!play) return;
    if (play.dataset.t17Wired === '1') return;
    play.dataset.t17Wired = '1';

    const editor = play.querySelector('[data-t17-editor]');
    const runBtn = play.querySelector('[data-t17-run]');
    const outEl = play.querySelector('[data-t17-output]');
    const diagEl = play.querySelector('[data-t17-diags]');
    if (!editor || !runBtn || !outEl) return;

    // Preset examples dropdown (T17).
    const presetSel = play.querySelector('[data-t17-presets]');
    if (presetSel && editor) {
      presetSel.addEventListener('change', () => {
        const src = presetSel.options[presetSel.selectedIndex]?.dataset?.source;
        if (src != null) editor.value = src;
      });
    }

    // Restore code from URL hash (#code=<URL-encoded>) — T13 "Open in
    // playground" links carry code this way.
    const applyHash = () => {
      const m = location.hash.match(/^#code=(.+)/);
      if (m && editor) {
        try { editor.value = decodeURIComponent(m[1]); } catch {}
      }
    };
    applyHash();
    window.addEventListener('hashchange', applyHash);

    // Debounced auto-save to the URL hash so the page is shareable.
    let hashTimer = null;
    const saveHash = () => {
      clearTimeout(hashTimer);
      hashTimer = setTimeout(() => {
        if (editor && editor.value) {
          history.replaceState(null, '', '#code=' + encodeURIComponent(editor.value));
        }
      }, 800);
    };
    if (editor) editor.addEventListener('input', saveHash);

    runBtn.addEventListener('click', async () => {
      if (runBtn.disabled) return;
      const source = editor ? editor.value : '';
      runBtn.disabled = true;
      runBtn.setAttribute('aria-busy', 'true');
      if (outEl) { outEl.textContent = 'Running...'; outEl.dataset.state = 'running'; }
      if (diagEl) diagEl.innerHTML = '';
      try {
        const result = await enqueue(source);
        if (outEl) {
          const parts = [];
          if (result.stdout) parts.push(result.stdout.replace(/\n$/, ''));
          if (result.stderr) { if (parts.length) parts.push(''); parts.push(result.stderr.replace(/\n$/, '')); }
          if (!parts.length) parts.push(result.exit_code === 0 ? '(no output)' : `(exit ${result.exit_code})`);
          outEl.textContent = parts.join('\n');
          outEl.dataset.state = result.exit_code === 0 ? 'ok' : 'error';
        }
        if (diagEl) renderDiagnostics(diagEl, result.diagnostics || []);
      } finally {
        runBtn.disabled = false;
        runBtn.removeAttribute('aria-busy');
      }
    });

    // "import" hint (T17: single-file scope — import gives a clear message).
    const importHint = play.querySelector('[data-t17-import-hint]');
    if (importHint && editor) {
      const checkImports = () => {
        const hasImport = /\bimport\s/.test(editor.value);
        importHint.hidden = !hasImport;
      };
      checkImports();
      editor.addEventListener('input', checkImports);
    }
  }

  function initAll(root) {
    (root || document).querySelectorAll('[data-playground]').forEach(wireBlock);
    wirePlayP2(root || document);
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', () => initAll(document));
  } else {
    initAll(document);
  }
  window.FleenPlayground = { initAll, enqueue, TIMEOUT_MS, renderDiagnostics };
})();
