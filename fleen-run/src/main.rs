//! `fleen-run` CLI: compile a `.fln` source file and execute it in one step.
//!
//! Pipeline: source → `fleen_compiler::compile` → `fleen_verify::verify` → `Vm::run`.
//!
//! Exit codes (matching `fleen-vm`): 0 success, 1 compile/verify/runtime
//! failure, 2 usage / IO error.

use std::{fs, path::PathBuf, process};

use clap::Parser;
use fleen_compiler::{codegen::Module, diag};
use fleen_vm::{diag::render_runtime_error_colored, error::RuntimeErrorKind, value::Value, vm::Vm};

/// Command-line arguments for `fleen-run`.
#[derive(clap::Parser)]
#[command(
    name = "fleen-run",
    version,
    about = "Compile a .fln source file and execute it on the Fleen VM in one step",
    after_help = "Exit codes: 0 success, 1 compile/verify/runtime failure, 2 usage/IO error."
)]
struct Cli {
    /// Input `.fln` source file.
    file: PathBuf,
    /// Suppress program stdout.
    #[arg(long)]
    quiet: bool,
    /// Disable ANSI color in diagnostics.
    #[arg(long)]
    no_color: bool,
    /// Arguments passed through to the Fleen program (after `--`).
    #[arg(last = true)]
    program_args: Vec<String>,
}

fn main() {
    let Cli {
        file,
        quiet,
        no_color,
        program_args,
    } = Cli::parse();
    let color = diag::color_enabled(no_color);

    // S-T06: the build script's compiled payload is linked into this binary;
    // the runtime unpack/execute path for it lands in S-T07.
    if !fleen_run::EMBEDDED_FLNC.starts_with(b"FLNC") {
        eprintln!("fleen-run: embedded bytecode is missing or corrupted");
        process::exit(1);
    }

    if file.extension().and_then(|ext| ext.to_str()) != Some("fln") {
        eprintln!(
            "{}",
            diag::colorize(
                &format!("Unsupported input: {} (expected .fln)", file.display()),
                color
            )
        );
        process::exit(2);
    }

    let source = match fs::read_to_string(&file) {
        Ok(source) => source,
        Err(e) => {
            eprintln!(
                "{}",
                diag::colorize(&format!("Error reading {}: {}", file.display(), e), color)
            );
            process::exit(2);
        }
    };

    let module: Module = match fleen_compiler::compile(&source) {
        Ok(module) => module,
        Err(e) => {
            eprintln!("{}", diag::colorize(&format!("Compile error: {e}"), color));
            process::exit(1);
        }
    };

    // Bytecode is never executed without passing static verification.
    if let Err(e) = fleen_verify::verify(&module) {
        eprintln!("{}", diag::colorize(&format!("verify: FAIL: {e}"), color));
        process::exit(1);
    }

    match Vm::with_args(module, program_args).with_quiet(quiet).run() {
        Ok(Value::Err(e)) => {
            eprintln!("{}", diag::colorize(&format!("error: {e}"), color));
            process::exit(1);
        }
        Ok(_) => {}
        Err(e) => {
            // `std.os.exit(code)` unwinds through the runtime-error channel
            // and exits with `code` without rendering a diagnostic.
            if let RuntimeErrorKind::Exit(code) = e.kind {
                process::exit(code as i32);
            }
            eprintln!(
                "{}",
                render_runtime_error_colored(&file, Some(&source), &e, color)
            );
            process::exit(1);
        }
    }
}
