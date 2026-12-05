// T16 (D7, D8) + T17 (D8) + T18 (D8): browser playground client. Runs Fleen
// source in a Web Worker; main thread never executes compiler code. Hard 2s
// timeout: on expiry the worker is terminated and recreated so
// `while true {}` cannot wedge the page. T17: results carry structured
// diagnostics (stage/message/line/col) so the /play editor can render
// clickable error locations. T18: multi-file projects — the file bar manages
// an in-memory VFS, runs go through `run_project`, and diagnostics may name
// the source file. Sharing: single file uses `#code=` (T13 format),
// multi-file uses `#p=` with a JSON-encoded file list.
(() => {
  // T18 share cap: hashes above this are not written (page still runs,
  // sharing degrades). Recorded in the T18 ticket note.
  const MAX_SHARE_CHARS = 30000;
  const DEFAULT_PATH = 'src/main.fln';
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
        if (state.current) finishCurrent(failResult(`playground init failed: ${state.initError}`));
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
      if (state.current) finishCurrent(failResult(message));
    };
  }

  function failResult(stderr, exit_code) {
    exit_code = exit_code ?? 1;
    return { stdout: '', stderr: String(stderr), exit_code, diagnostics: [] };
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

  // T18: job is a source string (single-file `run`) or an array of
  // {path, source} objects (project `run_project`).
  function runSource(job) {
    ensureWorker();
    const id = state.nextId++;
    return new Promise((resolve) => {
      const timer = setTimeout(() => {
        // D7: hard timeout — terminate and recreate, page stays usable.
        newWorker();
        finishCurrent(failResult(`Timed out after ${TIMEOUT_MS / 1000}s (worker terminated).`, 124));
      }, TIMEOUT_MS);
      state.current = { resolve, timer, id };
      try {
        if (typeof job === 'string') {
          state.worker.postMessage({ type: 'run', id, source: job });
        } else {
          state.worker.postMessage({ type: 'run_project', id, files: JSON.stringify(job) });
        }
      } catch (err) {
        newWorker();
        finishCurrent(failResult(String(err && err.message ? err.message : err)));
      }
    });
  }

  // Serialize runs so a single worker handles one at a time.
  function enqueue(job) {
    const jobCopy = typeof job === 'string' ? job : job.map((f) => ({ path: f.path, source: f.source }));
    const run = () => runSource(jobCopy);
    const jobPromise = state.queue.then(run, run);
    state.queue = jobPromise.then(() => undefined, () => undefined);
    return jobPromise;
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
    // T17 spec: exit code is always visible when non-zero; show "(no output)"
    // only when both stdout and stderr are empty and exit_code is 0.
    if (result.exit_code !== 0) {
      if (parts.length) parts.push('');
      parts.push(`(exit ${result.exit_code})`);
    } else if (!parts.length) {
      parts.push('(no output)');
    }
    el.textContent = parts.join('\n');
  }

  // T17: render structured diagnostics into a container. Each entry is
  // `{ stage, message, line, col, file }`; clicking an entry with a
  // location scrolls and selects the offending line in the editor. T18:
  // when `file` names a project file, the file bar switches to it first.
  function renderDiagnostics(container, diagnostics) {
    if (!container) return;
    container.innerHTML = '';
    if (!diagnostics || diagnostics.length === 0) return;
    const play = container.closest('[data-t17-play]');
    for (const d of diagnostics) {
      const row = document.createElement('div');
      row.className = 't17-diag';
      row.dataset.stage = String(d.stage || '');
      const lineCol = (d.line != null)
        ? `${d.line}${d.col != null ? ':' + d.col : ''}`
        : '';
      const loc = d.file ? `${d.file}:${lineCol}` : lineCol;
      const locEl = document.createElement('span');
      locEl.className = 't17-diag-loc';
      locEl.textContent = loc;
      const msgEl = document.createElement('span');
      msgEl.className = 't17-diag-msg';
      msgEl.textContent = d.message || '';
      row.append(locEl, msgEl);
      if (d.line != null) {
        row.addEventListener('click', () => {
          // T18: jump to the file the diagnostic points into.
          if (d.file && play && play.__t18) {
            if (!play.__t18.showFile(d.file)) return;
          }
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
    if (!btn || !out) return;
    // Source lives on the button's data-source attribute: the HTML parser
    // entity-decodes attribute values, unlike <script> raw text.
    const source = btn.getAttribute('data-source') || '';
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

  // T18: multi-file project state (in-memory VFS). The file bar renders one
  // tab per file; the editor edits the active file. The root file
  // (`src/main.fln` / `main.fln`) cannot be removed. Runs go through
  // `run_project`; import paths resolve against these file names.
  function wirePlayP3(play) {
    if (play.dataset.t18Wired === '1') return play.__t18 || null;
    play.dataset.t18Wired = '1';
    const editor = play.querySelector('[data-t17-editor]');
    const tabsEl = play.querySelector('[data-t18-tabs]');
    const addBtn = play.querySelector('[data-t18-add]');
    if (!editor || !tabsEl) {
      play.__t18 = null;
      return null;
    }

    let files = [{ path: DEFAULT_PATH, source: editor.value }];
    let active = 0;

    const isRoot = (path) => path === 'src/main.fln' || path === 'main.fln';
    const syncActive = () => {
      if (files[active]) files[active].source = editor.value;
    };

    function renderTabs() {
      tabsEl.innerHTML = '';
      files.forEach((f, i) => {
        const tab = document.createElement('div');
        tab.className = 't18-tab' + (i === active ? ' t18-tab-active' : '');
        tab.setAttribute('role', 'tab');
        const label = document.createElement('span');
        label.className = 't18-tab-label';
        label.textContent = f.path;
        label.addEventListener('click', () => {
          syncActive();
          active = i;
          editor.value = files[i].source;
          renderTabs();
        });
        tab.append(label);
        if (!isRoot(f.path)) {
          const rm = document.createElement('button');
          rm.type = 'button';
          rm.className = 't18-tab-close';
          rm.setAttribute('aria-label', `remove ${f.path}`);
          rm.textContent = '×';
          rm.addEventListener('click', (e) => {
            e.stopPropagation();
            files.splice(i, 1);
            if (active >= files.length) active = files.length - 1;
            if (active < 0) active = 0;
            if (files[active]) editor.value = files[active].source;
            renderTabs();
          });
          tab.append(rm);
        }
        tabsEl.append(tab);
      });
    }

    if (addBtn) {
      addBtn.addEventListener('click', () => {
        syncActive();
        const used = new Set(files.map((f) => f.path));
        let path = 'src/util.fln';
        let n = 2;
        while (used.has(path)) path = `src/file${n++}.fln`;
        files.push({ path, source: '' });
        active = files.length - 1;
        editor.value = '';
        renderTabs();
        editor.focus();
      });
    }

    const controller = {
      // Snapshot for run_project; syncs the editor into the active file.
      getFiles() {
        syncActive();
        return files.map((f) => ({ path: f.path, source: f.source }));
      },
      loadFiles(list) {
        if (!Array.isArray(list) || list.length === 0) return;
        files = list.map((f) => ({ path: String(f.path), source: String(f.source) }));
        active = 0;
        editor.value = files[0].source;
        renderTabs();
      },
      showFile(path) {
        const i = files.findIndex((f) => f.path === path);
        if (i < 0) return false;
        syncActive();
        active = i;
        editor.value = files[i].source;
        renderTabs();
        return true;
      },
      // T18 sharing: single root file keeps `#code=` (T13 format);
      // multi-file uses `#p=` with a JSON-encoded file list. Beyond
      // MAX_SHARE_CHARS: degrade — stop updating the hash (page still
      // runs; sharing is unavailable for huge projects).
      saveHash() {
        syncActive();
        let hash;
        if (files.length === 1 && isRoot(files[0].path)) {
          if (!files[0].source) return;
          hash = '#code=' + encodeURIComponent(files[0].source);
        } else {
          hash = '#p=' + encodeURIComponent(JSON.stringify(files));
        }
        if (hash.length > MAX_SHARE_CHARS) return;
        history.replaceState(null, '', hash);
      },
      applyHash() {
        const pm = location.hash.match(/^#p=(.+)/);
        if (pm) {
          try {
            const parsed = JSON.parse(decodeURIComponent(pm[1]));
            const ok = Array.isArray(parsed)
              && parsed.length > 0
              && parsed.every((f) => f && typeof f.path === 'string' && typeof f.source === 'string');
            if (ok) {
              this.loadFiles(parsed);
              return true;
            }
          } catch {}
        }
        const m = location.hash.match(/^#code=(.+)/);
        if (m) {
          try {
            this.loadFiles([{ path: DEFAULT_PATH, source: decodeURIComponent(m[1]) }]);
            return true;
          } catch {}
        }
        return false;
      },
    };
    play.__t18 = controller;
    controller.applyHash();
    renderTabs();
    return controller;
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

    // Preset examples dropdown (T17). T18: a preset with `data-files`
    // replaces the whole project; a plain preset replaces the root file.
    const presetSel = play.querySelector('[data-t17-presets]');
    if (presetSel && editor) {
      presetSel.addEventListener('change', () => {
        const opt = presetSel.options[presetSel.selectedIndex];
        if (opt && opt.dataset.files && play.__t18) {
          try { play.__t18.loadFiles(JSON.parse(opt.dataset.files)); } catch {}
          return;
        }
        const src = opt?.dataset?.source;
        if (src != null) {
          editor.value = src;
          if (play.__t18) play.__t18.loadFiles([{ path: DEFAULT_PATH, source: src }]);
        }
      });
    }

    // Restore code from the URL hash: `#p=<JSON files>` (T18 multi-file)
    // or `#code=<URL-encoded>` (T13 "Open in playground" links).
    const applyHash = () => {
      if (play.__t18) {
        play.__t18.applyHash();
        return;
      }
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
        if (play.__t18) {
          play.__t18.saveHash();
        } else if (editor && editor.value) {
          history.replaceState(null, '', '#code=' + encodeURIComponent(editor.value));
        }
      }, 800);
    };
    if (editor) editor.addEventListener('input', saveHash);

    runBtn.addEventListener('click', async () => {
      if (runBtn.disabled) return;
      // T18: project mode when the file bar is present, else single file.
      const job = play.__t18 ? play.__t18.getFiles() : (editor ? editor.value : '');
      runBtn.disabled = true;
      runBtn.setAttribute('aria-busy', 'true');
      if (outEl) { outEl.textContent = 'Running...'; outEl.dataset.state = 'running'; }
      if (diagEl) diagEl.innerHTML = '';
      try {
        const result = await enqueue(job);
        setOutput(outEl, result, false);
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
    const scope = root || document;
    // T18 first (file state), then T17 (editor + run wiring use it).
    scope.querySelectorAll('[data-t17-play]').forEach(wirePlayP3);
    wirePlayP2(scope);
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', () => initAll(document));
  } else {
    initAll(document);
  }
  window.FleenPlayground = { initAll, enqueue, TIMEOUT_MS, renderDiagnostics };
})();
