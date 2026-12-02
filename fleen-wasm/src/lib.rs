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
}

impl Diagnostic {
    fn new(
        stage: impl Into<String>,
        message: impl Into<String>,
        line: Option<u32>,
        col: Option<u32>,
    ) -> Self {
        Self {
            stage: stage.into(),
            message: message.into(),
            line,
            col,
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
                    vec![Diagnostic::new("runtime", stderr.clone(), Some(l), Some(c))]
                }
                None => vec![Diagnostic::new("runtime", stderr.clone(), None, None)],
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
            Diagnostic::new(stage, e.staged_message(), l, c)
        })
        .collect()
}

/// Build a single diagnostic for a lone stage error.
fn diag_for_stage<T: StagedError>(e: &T, source: &str) -> Vec<Diagnostic> {
    let (l, c) = line_col_of_span(source, e.span());
    let stage = T::stage();
    vec![Diagnostic::new(stage, e.staged_message(), l, c)]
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
        )],
        fleen_compiler::CompileError::StdResolve(err) => vec![Diagnostic::new(
            "std",
            format!("std resolve: {err}"),
            None,
            None,
        )],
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
}
