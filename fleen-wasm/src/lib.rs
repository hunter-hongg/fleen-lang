//! WebAssembly entry point for the Fleen browser playground (T16, D7/D8).
//!
//! Compiles and executes a single `.fln` source in the browser. The worker
//! owns this module; the main thread never runs compiler code. Std is the
//! compile-time embedded copy (no network fetch at runtime).
//!
//! T17 (D8): `run` additionally returns structured diagnostics
//! (`RunOutput::diagnostics`), so the `/play` editor can render clickable
//! error locations (line/col/message). P1 callers that only need
//! `stdout`/`stderr`/`exit_code` are unaffected.

use std::path::Path;

use wasm_bindgen::prelude::*;

use fleen_vm::diag::render_runtime_error_colored;
use fleen_vm::value::Value;
use fleen_vm::vm::Vm;

/// A structured diagnostic: a stage name, a human-readable message, and a
/// 1-based line/col location into the source (None when the stage has no
/// location, e.g. synthetic spans or codegen/verify stages).
#[wasm_bindgen]
#[derive(Clone)]
pub struct Diagnostic {
    /// The failing stage: "lex", "parse", "resolve", "typeck", "lower",
    /// "codegen", "verify", or "runtime".
    stage: String,
    /// The error message (stage-prefixed for compile stages).
    message: String,
    /// 1-based line number, when the diagnostic carries a source location.
    line: Option<u32>,
    /// 1-based column, when the diagnostic carries a source location.
    col: Option<u32>,
    /// The registered file name (e.g. `src/util.fln`), when the diagnostic
    /// points into a specific source file of a multi-file project (T18).
    /// `None` for single-file runs and for runtime errors in project mode
    /// (the bytecode span map does not carry file context — see T18 note).
    file: Option<String>,
}

impl Diagnostic {
    fn new(
        stage: impl Into<String>,
        message: impl Into<String>,
        line: Option<u32>,
        col: Option<u32>,
        file: Option<String>,
    ) -> Self {
        Self {
            stage: stage.into(),
            message: message.into(),
            line,
            col,
            file,
        }
    }
}

#[wasm_bindgen]
impl Diagnostic {
    #[wasm_bindgen(getter)]
    pub fn stage(&self) -> String {
        self.stage.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn message(&self) -> String {
        self.message.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn line(&self) -> Option<u32> {
        self.line
    }

    #[wasm_bindgen(getter)]
    pub fn col(&self) -> Option<u32> {
        self.col
    }

    /// The source file this diagnostic points into (T18 multi-file projects).
    /// `None` for single-file runs and for runtime errors in project mode.
    #[wasm_bindgen(getter)]
    pub fn file(&self) -> Option<String> {
        self.file.clone()
    }
}

/// Result of running a Fleen source in the playground.
#[wasm_bindgen]
pub struct RunOutput {
    stdout: String,
    stderr: String,
    exit_code: i32,
    diagnostics: Vec<Diagnostic>,
}

#[wasm_bindgen]
impl RunOutput {
    /// Captured stdout (`print` / `std.io.println`).
    #[wasm_bindgen(getter)]
    pub fn stdout(&self) -> String {
        self.stdout.clone()
    }

    /// Captured stderr (compile/verify/runtime diagnostics).
    #[wasm_bindgen(getter)]
    pub fn stderr(&self) -> String {
        self.stderr.clone()
    }

    /// Process-like exit code: 0 success, 1 compile/verify/runtime failure.
    #[wasm_bindgen(getter)]
    pub fn exit_code(&self) -> i32 {
        self.exit_code
    }

    /// Structured diagnostics (empty when the run succeeded; at least one
    /// entry when it failed). P1 callers that only need `stdout`/`stderr`/
    /// `exit_code` are unaffected.
    #[wasm_bindgen(getter)]
    pub fn diagnostics(&self) -> Vec<Diagnostic> {
        self.diagnostics.clone()
    }
}

fn err_output(stderr: String, stdout: String, diagnostics: Vec<Diagnostic>) -> RunOutput {
    RunOutput {
        stdout,
        stderr,
        diagnostics,
        exit_code: 1,
    }
}

/// Compile, verify and execute a single Fleen source file.
///
/// Returns `{ stdout, stderr, exit_code, diagnostics }`. Execution is
/// synchronous; the caller (a Web Worker) is responsible for the hard
/// timeout (D7).
#[wasm_bindgen]
pub fn run(source: &str) -> RunOutput {
    match fleen_compiler::compile(source) {
        Ok(module) => run_after_codegen(module, source),
        Err(e) => {
            let diags = summarize_compile_err(&e, source);
            let rendered = format!("Compile error: {e}");
            err_output(rendered, String::new(), diags)
        }
    }
}

/// After successful codegen: verify + execute, returning a `RunOutput` with
/// any runtime diagnostics.
fn run_after_codegen(module: fleen_compiler::codegen::Bytecode, source: &str) -> RunOutput {
    if let Err(e) = fleen_verify::verify(&module) {
        return err_output(
            format!("verify: FAIL: {e}"),
            String::new(),
            vec![Diagnostic::new(
                "verify",
                format!("verify: FAIL: {e}"),
                None,
                None,
                None,
            )],
        );
    }

    let mut vm = Vm::new(module).with_capture_output();
    match vm.run() {
        Ok(Value::Err(e)) => {
            let stdout = vm.take_output();
            err_output(format!("error: {e}"), stdout, Vec::new())
        }
        Ok(_) => RunOutput {
            stdout: vm.take_output(),
            stderr: String::new(),
            diagnostics: Vec::new(),
            exit_code: 0,
        },
        Err(e) => {
            if let fleen_vm::error::RuntimeErrorKind::Exit(code) = e.kind {
                let stdout = vm.take_output();
                return RunOutput {
                    stdout,
                    stderr: String::new(),
                    diagnostics: Vec::new(),
                    exit_code: code as i32,
                };
            }
            let stderr =
                render_runtime_error_colored(Path::new("playground.fln"), Some(source), &e, false);
            let stdout = vm.take_output();
            let diags = match e.span {
                Some((start, _end)) => {
                    let (l, c) = fleen_compiler::diag::line_col(source, start);
                    vec![Diagnostic::new(
                        "runtime",
                        stderr.clone(),
                        Some(l),
                        Some(c),
                        None,
                    )]
                }
                None => vec![Diagnostic::new("runtime", stderr.clone(), None, None, None)],
            };
            err_output(stderr, stdout, diags)
        }
    }
}

/// Convert a span into 1-based (line, col) into `source`, or (None, None)
/// when the span is synthetic (no source position).
fn line_col_of_span(
    source: &str,
    span: &fleen_compiler::lexer::Span,
) -> (Option<u32>, Option<u32>) {
    if span.is_synthetic() {
        return (None, None);
    }
    let (l, c) = fleen_compiler::diag::line_col(source, span.start);
    (Some(l), Some(c))
}

/// A compile-stage error that carries a source span and a message. The
/// `span` is the user file's location; the stage prefix is added to the
/// message so the rendered diagnostic reads `lex: …` / `parse: …` / …
trait StagedError {
    fn stage() -> &'static str;
    fn span(&self) -> &fleen_compiler::lexer::Span;
    fn staged_message(&self) -> String;
}

impl StagedError for fleen_compiler::lexer::LexError {
    fn stage() -> &'static str {
        "lex"
    }
    fn span(&self) -> &fleen_compiler::lexer::Span {
        &self.span
    }
    fn staged_message(&self) -> String {
        format!("lex: {self}")
    }
}

impl StagedError for fleen_compiler::parser::ParseError {
    fn stage() -> &'static str {
        "parse"
    }
    fn span(&self) -> &fleen_compiler::lexer::Span {
        &self.span
    }
    fn staged_message(&self) -> String {
        format!("parse: {self}")
    }
}

impl StagedError for fleen_compiler::resolver::error::ResolveError {
    fn stage() -> &'static str {
        "resolve"
    }
    fn span(&self) -> &fleen_compiler::lexer::Span {
        &self.span
    }
    fn staged_message(&self) -> String {
        format!("resolve: {self}")
    }
}

impl StagedError for fleen_compiler::typeck::error::TypeckError {
    fn stage() -> &'static str {
        "typeck"
    }
    fn span(&self) -> &fleen_compiler::lexer::Span {
        &self.span
    }
    fn staged_message(&self) -> String {
        format!("typeck: {self}")
    }
}

impl StagedError for fleen_compiler::lower::LowerError {
    fn stage() -> &'static str {
        "lower"
    }
    fn span(&self) -> &fleen_compiler::lexer::Span {
        &self.span
    }
    fn staged_message(&self) -> String {
        format!("lower: {self}")
    }
}

/// Build structured diagnostics from a list of same-type stage errors.
fn diags_for_stage<T: StagedError>(errors: &[T], source: &str) -> Vec<Diagnostic> {
    errors
        .iter()
        .map(|e| {
            let (l, c) = line_col_of_span(source, e.span());
            let stage = T::stage();
            Diagnostic::new(stage, e.staged_message(), l, c, None)
        })
        .collect()
}

/// Build a single diagnostic for a lone stage error.
fn diag_for_stage<T: StagedError>(e: &T, source: &str) -> Vec<Diagnostic> {
    let (l, c) = line_col_of_span(source, e.span());
    let stage = T::stage();
    vec![Diagnostic::new(stage, e.staged_message(), l, c, None)]
}

/// For a `CompileError` from `fleen_compiler::compile`, build the structured
/// diagnostics (spans point into the user file).
fn summarize_compile_err(e: &fleen_compiler::CompileError, source: &str) -> Vec<Diagnostic> {
    match e {
        fleen_compiler::CompileError::Lex(errors) => diags_for_stage(errors, source),
        fleen_compiler::CompileError::Parse(err) => diag_for_stage(err, source),
        fleen_compiler::CompileError::Resolve(errors) => diags_for_stage(errors, source),
        fleen_compiler::CompileError::Typeck(errors) => diags_for_stage(errors, source),
        fleen_compiler::CompileError::Lower(err) => diag_for_stage(err, source),
        fleen_compiler::CompileError::Codegen(err) => vec![Diagnostic::new(
            "codegen",
            format!("codegen: {err}"),
            None,
            None,
            None,
        )],
        fleen_compiler::CompileError::StdResolve(err) => vec![Diagnostic::new(
            "std",
            format!("std resolve: {err}"),
            None,
            None,
            None,
        )],
    }
}

/// A single file in a multi-file playground project (T18).
struct PlayFile {
    path: String,
    source: String,
}

/// Minimal JSON parser for the closed shape `[{path: string, source: string}]`.
///
/// Only handles the exact structure produced by `JSON.stringify` on the JS
/// side: a top-level array of objects with exactly two string fields.
/// No nested structures, no numbers, no booleans, no null.
fn parse_play_files(json: &str) -> Result<Vec<PlayFile>, String> {
    let s = json.trim();
    if !s.starts_with('[') || !s.ends_with(']') {
        return Err("expected a JSON array".into());
    }
    let inner = &s[1..s.len() - 1];

    let mut files = Vec::new();
    let mut rest = inner.trim_start();

    loop {
        // skip whitespace
        while rest.starts_with(' ') || rest.starts_with('\n') || rest.starts_with('\t') {
            rest = &rest[1..];
        }
        if rest.is_empty() {
            break;
        }
        // expect `{`
        if !rest.starts_with('{') {
            return Err("expected object in JSON array".into());
        }
        rest = &rest[1..];

        // parse object fields
        let mut path = String::new();
        let mut source = String::new();
        let mut seen_path = false;
        let mut seen_source = false;

        loop {
            while rest.starts_with(' ') || rest.starts_with('\n') || rest.starts_with('\t') {
                rest = &rest[1..];
            }
            if rest.is_empty() {
                return Err("unterminated JSON object".into());
            }
            if rest.starts_with('}') {
                break;
            }
            // expect a string key
            if !rest.starts_with('"') {
                return Err("expected string key in JSON object".into());
            }
            let (key, remaining) = parse_json_string(rest)?;
            rest = remaining;

            while rest.starts_with(' ') {
                rest = &rest[1..];
            }
            if !rest.starts_with(':') {
                return Err("expected `:` after JSON key".into());
            }
            rest = &rest[1..];

            while rest.starts_with(' ') {
                rest = &rest[1..];
            }
            if !rest.starts_with('"') {
                return Err("expected string value in JSON object".into());
            }
            let (val, remaining) = parse_json_string(rest)?;
            rest = remaining;

            if key == "path" {
                path = val;
                seen_path = true;
            } else if key == "source" {
                source = val;
                seen_source = true;
            } else {
                return Err(format!("unexpected key in JSON object: `{key}`"));
            }

            while rest.starts_with(' ') {
                rest = &rest[1..];
            }
            if rest.starts_with(',') {
                rest = &rest[1..];
            } else {
                break;
            }
        }

        // If the field loop exited without consuming `}`, do it now.
        while rest.starts_with(' ') || rest.starts_with('\n') || rest.starts_with('\t') {
            rest = &rest[1..];
        }
        if rest.starts_with('}') {
            rest = &rest[1..];
        }

        if !seen_path || !seen_source {
            return Err("each object must have `path` and `source` fields".into());
        }
        files.push(PlayFile { path, source });

        // skip whitespace after `}`
        while rest.starts_with(' ') || rest.starts_with('\n') || rest.starts_with('\t') {
            rest = &rest[1..];
        }
        if rest.starts_with(',') {
            rest = &rest[1..];
        } else if rest.is_empty() {
            break;
        } else {
            return Err("expected `,` or `]` in JSON array".into());
        }
    }

    if files.is_empty() {
        Err("empty file list".into())
    } else {
        Ok(files)
    }
}

/// Parse a JSON string value starting at `s` (which must begin with `"`).
/// Returns the unescaped value and the remaining input after the closing `"`.
fn parse_json_string(s: &str) -> Result<(String, &str), String> {
    let bytes = s.as_bytes();
    debug_assert_eq!(bytes[0], b'"');
    let mut out = String::new();
    let mut i = 1;
    while i < bytes.len() {
        match bytes[i] {
            b'"' => {
                return Ok((out, &s[i + 1..]));
            }
            b'\\' => {
                i += 1;
                if i >= bytes.len() {
                    return Err("dangling escape in JSON string".into());
                }
                match bytes[i] {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'n' => out.push('\n'),
                    b't' => out.push('\t'),
                    b'r' => out.push('\r'),
                    b'b' => out.push('\u{0008}'),
                    b'f' => out.push('\u{000C}'),
                    b'u' => {
                        if i + 4 >= bytes.len() {
                            return Err("truncated \\u escape".into());
                        }
                        let hex = std::str::from_utf8(&bytes[i + 1..i + 5])
                            .map_err(|_| "invalid \\u escape".to_string())?;
                        let cp = u32::from_str_radix(hex, 16)
                            .map_err(|_| "invalid \\u escape".to_string())?;
                        // Handle surrogate pairs
                        if (0xD800..=0xDBFF).contains(&cp) {
                            // high surrogate; expect a low surrogate
                            if i + 7 < bytes.len() && bytes[i + 5] == b'\\' && bytes[i + 6] == b'u'
                            {
                                let low_hex = std::str::from_utf8(&bytes[i + 7..i + 11])
                                    .map_err(|_| "invalid low surrogate".to_string())?;
                                let low = u32::from_str_radix(low_hex, 16)
                                    .map_err(|_| "invalid low surrogate".to_string())?;
                                if !(0xDC00..=0xDFFF).contains(&low) {
                                    return Err("invalid low surrogate".to_string());
                                }
                                let combined = 0x10000 + ((cp - 0xD800) << 10) + (low - 0xDC00);
                                out.push(
                                    char::from_u32(combined).unwrap_or(char::REPLACEMENT_CHARACTER),
                                );
                                i += 6;
                            } else {
                                out.push(char::REPLACEMENT_CHARACTER);
                            }
                        } else {
                            out.push(char::from_u32(cp).unwrap_or(char::REPLACEMENT_CHARACTER));
                            i += 4;
                        }
                    }
                    _ => {
                        return Err("invalid escape in JSON string".into());
                    }
                }
                i += 1;
            }
            _ => {
                // UTF-8: advance by the full character
                let ch: char = s[i..].chars().next().ok_or("invalid UTF-8")?;
                out.push(ch);
                i += ch.len_utf8();
            }
        }
    }
    Err("unterminated JSON string".into())
}

/// Build structured diagnostics for a multi-file project compile error (T18).
///
/// Spans are resolved through the session's source map, so `line`/`col` point
/// into the specific file the error occurred in, and `file` carries the
/// registered name (e.g. `src/util.fln`).
fn project_diags_for_stage<T: StagedError>(
    errors: &[T],
    sources: &fleen_compiler::source_map::SourceMap,
) -> Vec<Diagnostic> {
    errors
        .iter()
        .map(|e| {
            let span = e.span();
            if span.is_synthetic() {
                return Diagnostic::new(T::stage(), e.staged_message(), None, None, None);
            }
            let file_name = sources.get(span.file).name.clone();
            let file_source = sources.get(span.file).source.clone();
            let (l, c) = fleen_compiler::diag::line_col(&file_source, span.start);
            Diagnostic::new(
                T::stage(),
                e.staged_message(),
                Some(l),
                Some(c),
                Some(file_name),
            )
        })
        .collect()
}

/// T18 (D8): compile and run a multi-file project from a JSON-encoded VFS.
///
/// The JSON is a flat array of objects: `[{path: string, source: string}]`.
/// The root file is detected the same way as `flint build_project`:
/// `src/main.fln` or `main.fln`.
///
/// Std sources are appended automatically when any file imports `std.*`.
/// No external std resolution, no `flint.toml` dependency graph, no
/// `FLINT_HOME` caching (ticket D8 scope).
#[wasm_bindgen]
pub fn run_project(files_json: &str) -> RunOutput {
    let files = match parse_play_files(files_json) {
        Ok(f) => f,
        Err(msg) => {
            return err_output(
                format!("project: {msg}"),
                String::new(),
                vec![Diagnostic::new(
                    "project",
                    format!("project: {msg}"),
                    None,
                    None,
                    None,
                )],
            );
        }
    };

    // Detect the root file: same rule as `flint build_project`.
    let root_idx = files
        .iter()
        .position(|f| f.path == "src/main.fln" || f.path == "main.fln");

    let root_i = match root_idx {
        Some(i) => i,
        None => {
            return err_output(
                "project: no root file found (expected src/main.fln or main.fln)".into(),
                String::new(),
                vec![Diagnostic::new(
                    "project",
                    "no root file found (expected src/main.fln or main.fln)",
                    None,
                    None,
                    None,
                )],
            );
        }
    };

    let mut session = fleen_compiler::Session::new();
    let root_id = session.add_file(&files[root_i].path, &files[root_i].source);

    for (i, f) in files.iter().enumerate() {
        if i == root_i {
            continue;
        }
        session.add_file(&f.path, &f.source);
    }

    let result = session.compile_project(root_id);
    let sources = session.sources();

    let module = match result {
        Ok(m) => m,
        Err(e) => {
            // Build per-file diagnostics using the session's source map.
            let diags = match &e {
                fleen_compiler::CompileError::Lex(errors) => {
                    project_diags_for_stage(errors, sources)
                }
                fleen_compiler::CompileError::Parse(err) => {
                    let span = err.span();
                    if span.is_synthetic() {
                        vec![Diagnostic::new(
                            "parse",
                            format!("parse: {err}"),
                            None,
                            None,
                            None,
                        )]
                    } else {
                        let file_name = sources.get(span.file).name.clone();
                        let file_source = sources.get(span.file).source.clone();
                        let (l, c) = fleen_compiler::diag::line_col(&file_source, span.start);
                        vec![Diagnostic::new(
                            "parse",
                            format!("parse: {err}"),
                            Some(l),
                            Some(c),
                            Some(file_name),
                        )]
                    }
                }
                fleen_compiler::CompileError::Resolve(errors) => {
                    project_diags_for_stage(errors, sources)
                }
                fleen_compiler::CompileError::Typeck(errors) => {
                    project_diags_for_stage(errors, sources)
                }
                fleen_compiler::CompileError::Lower(err) => {
                    let span = err.span();
                    if span.is_synthetic() {
                        vec![Diagnostic::new(
                            "lower",
                            format!("lower: {err}"),
                            None,
                            None,
                            None,
                        )]
                    } else {
                        let file_name = sources.get(span.file).name.clone();
                        let file_source = sources.get(span.file).source.clone();
                        let (l, c) = fleen_compiler::diag::line_col(&file_source, span.start);
                        vec![Diagnostic::new(
                            "lower",
                            format!("lower: {err}"),
                            Some(l),
                            Some(c),
                            Some(file_name),
                        )]
                    }
                }
                fleen_compiler::CompileError::Codegen(err) => vec![Diagnostic::new(
                    "codegen",
                    format!("codegen: {err}"),
                    None,
                    None,
                    None,
                )],
                fleen_compiler::CompileError::StdResolve(err) => vec![Diagnostic::new(
                    "std",
                    format!("std resolve: {err}"),
                    None,
                    None,
                    None,
                )],
            };
            let stderr = format!("Compile error: {e}");
            return err_output(stderr, String::new(), diags);
        }
    };

    if let Err(e) = fleen_verify::verify(&module) {
        let msg = format!("verify: FAIL: {e}");
        return err_output(
            msg.clone(),
            String::new(),
            vec![Diagnostic::new("verify", msg, None, None, None)],
        );
    }

    let mut vm = fleen_vm::vm::Vm::new(module).with_capture_output();
    match vm.run() {
        Ok(v) => {
            let stdout = vm.take_output();
            match v {
                Value::Err(e) => {
                    let inner: &Value = e.as_ref();
                    let msg = format!("{inner}");
                    err_output(
                        format!("error: {msg}"),
                        String::new(),
                        vec![Diagnostic::new("runtime", msg, None, None, None)],
                    )
                }
                _ => RunOutput {
                    stdout,
                    stderr: String::new(),
                    exit_code: 0,
                    diagnostics: Vec::new(),
                },
            }
        }
        Err(e) => {
            let stderr = format!("runtime error: {e}");
            // Runtime errors in project mode: no file context (T18 limitation).
            let diags = vec![Diagnostic::new("runtime", stderr.clone(), None, None, None)];
            let stdout = vm.take_output();
            err_output(stderr, stdout, diags)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_simple_program() {
        let out = run("func main() { print(\"hello\") }");
        assert_eq!(out.exit_code(), 0);
        assert_eq!(out.stdout(), "hello\n");
        assert_eq!(out.stderr(), "");
        assert!(out.diagnostics().is_empty());
    }

    #[test]
    fn run_compile_error_has_parse_diagnostic() {
        let out = run("func main() {");
        assert_eq!(out.exit_code(), 1);
        assert!(out.stderr().contains("Compile error"));
        let diags = out.diagnostics();
        assert!(!diags.is_empty());
        assert_eq!(diags[0].stage(), "parse");
        assert!(diags[0].message().contains("parse"));
        assert!(diags[0].line().is_some());
        assert!(diags[0].col().is_some());
    }

    #[test]
    fn run_runtime_error_has_runtime_diagnostic() {
        let out = run("func main() { x = 1 / 0; print(x as string) }");
        assert_eq!(out.exit_code(), 1);
        assert!(
            out.stderr().contains("division by zero") || out.stderr().contains("runtime error")
        );
        let diags = out.diagnostics();
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].stage(), "runtime");
    }

    #[test]
    fn run_captures_stdout() {
        let out = run(
            "func fib(n: int): int {\n    if n < 2 { n }\n    elif n == 2 { 1 }\n    else { fib(n - 1) + fib(n - 2) }\n}\nfunc main() { print(fib(10) as string) }",
        );
        assert_eq!(out.exit_code(), 0);
        assert_eq!(out.stdout(), "55\n");
        assert!(out.diagnostics().is_empty());
    }

    #[test]
    fn run_typeck_error_has_typeck_diagnostic() {
        let out = run("func main() { print(1 + \"x\") }");
        assert_eq!(out.exit_code(), 1);
        let diags = out.diagnostics();
        assert!(!diags.is_empty());
        assert_eq!(diags[0].stage(), "typeck");
        assert!(diags[0].line().is_some());
    }

    #[test]
    fn while_true_is_a_valid_program() {
        // T16 acceptance: `while true {}` is a valid, compilable program
        // (the worker's 2s hard timeout is what stops it, not the compiler).
        let src = "func main() {\n    while true { }\n}\n";
        let module = fleen_compiler::compile(src).expect("while true compiles");
        fleen_verify::verify(&module).expect("while true verifies");
    }

    #[test]
    fn run_project_simple_two_files() {
        // Two-file project: main.fln imports util, calls util.square(3)
        // main.fln source: import util;\nfunc main() {\n    print(util.square(3) as string)\n}
        // util.fln source:  pub func square(n: int): int = n * n
        //
        // In JSON, backslash-n is an escape for newline.
        // In a Rust raw string, \n is two literal chars: backslash + n.
        // So r#"..."# with \n in it gives the JSON decoder the right input.
        let json = r#"[{"path":"src/main.fln","source":"import util;\nfunc main() {\n    print(util.square(3) as string)\n}"}, {"path":"src/util.fln","source":"pub func square(n: int): int = n * n"}]"#;
        let out = run_project(json);
        assert_eq!(out.exit_code(), 0, "stderr: {}", out.stderr());
        assert_eq!(out.stdout(), "9\n");
        assert!(out.diagnostics().is_empty());
    }

    #[test]
    fn run_project_missing_root() {
        let json = r#"[{"path":"src/foo.fln","source":"func main() {}"}]"#;
        let out = run_project(json);
        assert_eq!(out.exit_code(), 1);
        assert!(out.stderr().contains("no root file"));
        let diags = out.diagnostics();
        assert_eq!(diags[0].stage(), "project");
    }

    #[test]
    fn run_project_bad_json() {
        let out = run_project("not json");
        assert_eq!(out.exit_code(), 1);
        assert!(out.stderr().contains("project"));
    }

    #[test]
    fn parse_play_files_simple() {
        let json = r#"[{"path":"src/main.fln","source":"func main() {}"}, {"path":"src/util.fln","source":"pub func f() {}"}]"#;
        let files = parse_play_files(json).expect("parse");
        assert_eq!(files.len(), 2);
        assert_eq!(files[0].path, "src/main.fln");
        assert_eq!(files[0].source, "func main() {}");
        assert_eq!(files[1].path, "src/util.fln");
    }

    #[test]
    fn parse_play_files_with_escapes() {
        // \n in the JSON source string is a JSON escape for newline
        let json = r#"[{"path":"src/main.fln","source":"line1\nline2"}]"#;
        let files = parse_play_files(json).expect("parse");
        assert_eq!(
            files[0].source,
            "line1
line2"
        );
    }

    #[test]
    fn parse_play_files_multiline() {
        let json = "[
            {\"path\":\"src/main.fln\",\"source\":\"func main() {}\"},
            {\"path\":\"src/util.fln\",\"source\":\"pub func f() {}\"}
        ]";
        let files = parse_play_files(json).expect("parse");
        assert_eq!(files.len(), 2);
    }

    #[test]
    fn run_project_compile_error_has_file() {
        // `src/util.fln` has a parse error; the diagnostic should name the file.
        let json = r#"[
            {"path":"src/main.fln","source":"func main() {}"},
            {"path":"src/util.fln","source":"func broken( {\n}"}
        ]"#;
        let out = run_project(json);
        assert_eq!(out.exit_code(), 1);
        let diags = out.diagnostics();
        assert!(!diags.is_empty());
        // The parse error should carry file = Some("src/util.fln")
        let parse_diag = diags
            .iter()
            .find(|d| d.stage() == "parse")
            .expect("a parse diagnostic");
        assert_eq!(parse_diag.file(), Some("src/util.fln".into()));
    }
}
