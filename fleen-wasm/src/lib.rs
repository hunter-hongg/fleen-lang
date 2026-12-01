//! WebAssembly entry point for the Fleen browser playground (T16, D7/D8).
//!
//! Compiles and executes a single `.fln` source in the browser. The worker
//! owns this module; the main thread never runs compiler code. Std is the
//! compile-time embedded copy (no network fetch at runtime).

use std::path::Path;

use wasm_bindgen::prelude::*;

use fleen_vm::diag::render_runtime_error_colored;
use fleen_vm::value::Value;
use fleen_vm::vm::Vm;

/// Result of running a Fleen source in the playground.
#[wasm_bindgen]
pub struct RunOutput {
    stdout: String,
    stderr: String,
    exit_code: i32,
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
}

fn err_output(stderr: String, stdout: String) -> RunOutput {
    RunOutput {
        stdout,
        stderr,
        exit_code: 1,
    }
}

/// Compile, verify and execute a single Fleen source file.
///
/// Returns `{ stdout, stderr, exit_code }`. Execution is synchronous; the
/// caller (a Web Worker) is responsible for the hard timeout (D7).
#[wasm_bindgen]
pub fn run(source: &str) -> RunOutput {
    let module = match fleen_compiler::compile(source) {
        Ok(m) => m,
        Err(e) => return err_output(format!("Compile error: {e}"), String::new()),
    };

    if let Err(e) = fleen_verify::verify(&module) {
        return err_output(format!("verify: FAIL: {e}"), String::new());
    }

    let mut vm = Vm::new(module).with_capture_output();
    match vm.run() {
        // 0.0.2 U09 (D8): an entry Result::Err propagates out of execution.
        Ok(Value::Err(e)) => {
            let stdout = vm.take_output();
            err_output(format!("error: {e}"), stdout)
        }
        Ok(_) => RunOutput {
            stdout: vm.take_output(),
            stderr: String::new(),
            exit_code: 0,
        },
        Err(e) => {
            if let fleen_vm::error::RuntimeErrorKind::Exit(code) = e.kind {
                let stdout = vm.take_output();
                return RunOutput {
                    stdout,
                    stderr: String::new(),
                    exit_code: code as i32,
                };
            }
            let stderr =
                render_runtime_error_colored(Path::new("playground.fln"), Some(source), &e, false);
            let stdout = vm.take_output();
            err_output(stderr, stdout)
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
    }

    #[test]
    fn run_compile_error() {
        let out = run("func main() {");
        assert_eq!(out.exit_code(), 1);
        assert!(out.stderr().contains("Compile error"));
    }

    #[test]
    fn run_runtime_error() {
        let out = run("func main() { x = 1 / 0; print(x as string) }");
        assert_eq!(out.exit_code(), 1);
        assert!(
            out.stderr().contains("division by zero") || out.stderr().contains("runtime error")
        );
    }

    #[test]
    fn run_captures_stdout() {
        let out = run(
            "func fib(n: int): int {\n    if n < 2 { n }\n    elif n == 2 { 1 }\n    else { fib(n - 1) + fib(n - 2) }\n}\nfunc main() { print(fib(10) as string) }",
        );
        assert_eq!(out.exit_code(), 0);
        assert_eq!(out.stdout(), "55\n");
    }

    #[test]
    fn run_while_true_acceptance_smoke() {
        // T16 acceptance: "while true {}" must be terminable by the 2s worker
        // timeout. The Rust run() itself is synchronous and would loop forever;
        // this test only verifies the timeout case is a valid, compilable program
        // by compiling+verifying (not executing). The worker terminate path is
        // enforced by the browser P1 and static checks.
        let src = "func main() {\n    while true { }\n}\n";
        let module = fleen_compiler::compile(src).expect("while true compiles");
        fleen_verify::verify(&module).expect("while true verifies");
    }
}
