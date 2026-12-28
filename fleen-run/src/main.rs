//! `fleen-run` CLI: execute embedded bytecode, or compile and run a `.fln` file.
//!
//! Embedded pipeline (no `<file.fln>`): unpack `EMBEDDED_FLNC` to a temp dir →
//! read back → `from_bytes` → `fleen_verify::verify` → `Vm::run` → clean up.
//! Source pipeline (`<file.fln>`): source → `fleen_compiler::compile` →
//! `fleen_verify::verify` → `Vm::run`.
//!
//! Exit codes (matching `fleen-vm`): 0 success, 1 compile/decode/verify/runtime
//! failure, 2 usage / IO error (including a failed temp-dir unpack or cleanup).

use std::{
    fs,
    path::{Path, PathBuf},
    process,
};

use clap::Parser;
use fleen_compiler::codegen::{Module, from_bytes};
use fleen_compiler::diag;
use fleen_vm::{diag::render_runtime_error_colored, error::RuntimeErrorKind, value::Value, vm::Vm};

/// Command-line arguments for `fleen-run`.
#[derive(clap::Parser)]
#[command(
    name = "fleen-run",
    version,
    about = "Execute embedded Fleen bytecode, or compile and run a .fln file in one step",
    after_help = "Exit codes: 0 success, 1 compile/decode/verify/runtime failure, 2 usage/IO error."
)]
struct Cli {
    /// Input `.fln` source file (omit to run the embedded bytecode).
    file: Option<PathBuf>,
    /// Base directory for unpacking embedded bytecode (ignored with <file.fln>).
    #[arg(long, value_name = "DIR")]
    temp_dir: Option<PathBuf>,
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

#[derive(Clone, Copy)]
struct RunOpts {
    quiet: bool,
    color: bool,
}

fn main() {
    let Cli {
        file,
        temp_dir,
        quiet,
        no_color,
        program_args,
    } = Cli::parse();
    let opts = RunOpts {
        quiet,
        color: diag::color_enabled(no_color),
    };

    match file {
        Some(file) => run_source(&file, opts, program_args),
        None => process::exit(run_embedded(opts, temp_dir.as_deref(), program_args)),
    }
}

fn run_source(file: &Path, opts: RunOpts, program_args: Vec<String>) -> ! {
    if file.extension().and_then(|ext| ext.to_str()) != Some("fln") {
        eprintln!(
            "{}",
            diag::colorize(
                &format!("Unsupported input: {} (expected .fln)", file.display()),
                opts.color
            )
        );
        process::exit(2);
    }

    let source = match fs::read_to_string(file) {
        Ok(source) => source,
        Err(e) => {
            eprintln!(
                "{}",
                diag::colorize(
                    &format!("Error reading {}: {}", file.display(), e),
                    opts.color
                )
            );
            process::exit(2);
        }
    };

    let module = match fleen_compiler::compile(&source) {
        Ok(module) => module,
        Err(e) => {
            eprintln!(
                "{}",
                diag::colorize(&format!("Compile error: {e}"), opts.color)
            );
            process::exit(1);
        }
    };

    process::exit(verify_and_run(
        module,
        file,
        Some(&source),
        opts,
        program_args,
    ));
}

fn run_embedded(opts: RunOpts, temp_dir: Option<&Path>, program_args: Vec<String>) -> i32 {
    let base = temp_dir.map_or_else(std::env::temp_dir, Path::to_path_buf);
    let unpacked = match fleen_run::unpack_embedded_to(&base) {
        Ok(unpacked) => unpacked,
        Err(e) => {
            eprintln!(
                "{}",
                diag::colorize(
                    &format!(
                        "Error unpacking embedded bytecode to {}: {e} (pass a writable --temp-dir <DIR>)",
                        base.display()
                    ),
                    opts.color
                )
            );
            return 2;
        }
    };

    let result = run_unpacked(unpacked.file_path(), opts, program_args);
    let unpack_dir = unpacked.dir_path().to_path_buf();
    match unpacked.cleanup() {
        Ok(()) => result,
        Err(e) => {
            eprintln!(
                "{}",
                diag::colorize(
                    &format!(
                        "Error cleaning up {}: {e} (remove this directory manually)",
                        unpack_dir.display()
                    ),
                    opts.color
                )
            );
            if result == 0 { 2 } else { result }
        }
    }
}

fn run_unpacked(flnc_path: &Path, opts: RunOpts, program_args: Vec<String>) -> i32 {
    let bytes = match fs::read(flnc_path) {
        Ok(bytes) => bytes,
        Err(e) => {
            eprintln!(
                "{}",
                diag::colorize(
                    &format!("Error reading {}: {e}", flnc_path.display()),
                    opts.color
                )
            );
            return 2;
        }
    };
    let module = match from_bytes(&bytes) {
        Ok(module) => module,
        Err(e) => {
            eprintln!(
                "{}",
                diag::colorize(
                    &format!(
                        "Decode error: {e} (rebuild fleen-run to refresh the embedded bytecode)"
                    ),
                    opts.color
                )
            );
            return 1;
        }
    };
    verify_and_run(module, flnc_path, None, opts, program_args)
}

fn verify_and_run(
    module: Module,
    path: &Path,
    source: Option<&str>,
    opts: RunOpts,
    program_args: Vec<String>,
) -> i32 {
    // Bytecode is never executed without passing static verification.
    if let Err(e) = fleen_verify::verify(&module) {
        eprintln!(
            "{}",
            diag::colorize(&format!("verify: FAIL: {e}"), opts.color)
        );
        return 1;
    }

    match Vm::with_args(module, program_args)
        .with_quiet(opts.quiet)
        .run()
    {
        Ok(Value::Err(e)) => {
            eprintln!("{}", diag::colorize(&format!("error: {e}"), opts.color));
            1
        }
        Ok(_) => 0,
        Err(e) => {
            // `std.os.exit(code)` unwinds through the runtime-error channel
            // and exits with `code` without rendering a diagnostic.
            if let RuntimeErrorKind::Exit(code) = e.kind {
                return code as i32;
            }
            eprintln!(
                "{}",
                render_runtime_error_colored(path, source, &e, opts.color)
            );
            1
        }
    }
}
