//! `fleen-run` CLI: execute embedded bytecode, or compile and run a `.fln` file.
//!
//! Embedded pipeline (`--embedded`): unpack `EMBEDDED_FLNC` to a temp dir →
//! read back → `from_bytes` → `fleen_verify::verify` → `Vm::run` → clean up.
//! Source pipeline (`<file.fln>`): source → `fleen_compiler::compile` →
//! `fleen_verify::verify` → `Vm::run`.
//!
//! Exit codes (matching `fleen-vm`): 0 success, 1 compile/decode/verify/runtime
//! failure, 2 usage / IO error (including failed temp-dir unpack or read).
//! A cleanup IO failure after execution only prints a warning with the leftover
//! directory path; it never overrides the program's exit code.

mod unpack;

use std::{
    fs,
    path::{Path, PathBuf},
    process,
};

use clap::Parser;
use fleen_compiler::codegen::{Module, from_bytes};
use fleen_compiler::diag;
use fleen_vm::{diag::render_runtime_error_colored, error::RuntimeErrorKind, value::Value, vm::Vm};
use unpack::UnpackedBytecode;

/// Command-line arguments for `fleen-run`.
#[derive(clap::Parser)]
#[command(
    name = "fleen-run",
    version,
    about = "Execute embedded Fleen bytecode (--embedded) or compile and run a .fln file",
    after_help = "Exit codes: 0 success, 1 compile/decode/verify/runtime failure, 2 usage/IO error."
)]
struct Cli {
    /// Input `.fln` source file (required unless `--embedded` is given).
    file: Option<PathBuf>,
    /// Unpack and execute the embedded bytecode instead of a `.fln` file.
    #[arg(long, conflicts_with = "file")]
    embedded: bool,
    /// Base directory for unpacking embedded bytecode (requires `--embedded`).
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
        embedded,
        temp_dir,
        quiet,
        no_color,
        program_args,
    } = Cli::parse();
    let opts = RunOpts {
        quiet,
        color: diag::color_enabled(no_color),
    };

    if !embedded && (file.is_none() || temp_dir.is_some()) {
        eprintln!(
            "{}",
            diag::colorize(
                "usage error: pass a <file.fln> or --embedded; --temp-dir requires --embedded",
                opts.color
            )
        );
        process::exit(2);
    }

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
    let mut unpacked = match unpack::unpack_embedded_to(&base) {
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
    finish_embedded(&mut unpacked, result, opts.color)
}

fn finish_embedded(unpacked: &mut UnpackedBytecode, result: i32, color: bool) -> i32 {
    let unpack_dir = unpacked.dir_path().to_path_buf();
    if let Err(e) = unpacked.cleanup() {
        // Drop retries once more because `cleaned` is still false; keep exit code.
        eprintln!(
            "{}",
            diag::colorize(
                &format!(
                    "Warning: failed to clean up {}: {e} (remove this directory manually)",
                    unpack_dir.display()
                ),
                color
            )
        );
    }
    result
}

fn run_unpacked(flnc_path: &Path, opts: RunOpts, program_args: Vec<String>) -> i32 {
    let bytes = match fs::read(flnc_path) {
        Ok(bytes) => bytes,
        Err(e) => {
            eprintln!(
                "{}",
                diag::colorize(
                    &format!(
                        "Error reading unpacked bytecode {}: {e} (check --temp-dir permissions or re-run without it)",
                        flnc_path.display()
                    ),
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

#[cfg(test)]
mod tests {
    use super::*;

    fn base_for(tag: &str) -> PathBuf {
        let base =
            std::env::temp_dir().join(format!("fleen-run-main-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        base
    }

    #[test]
    fn run_embedded_executes_from_unpacked_file_under_custom_base() {
        let base = base_for("run");
        let opts = RunOpts {
            quiet: true,
            color: false,
        };
        let mut unpacked = unpack::unpack_embedded_to(&base).expect("unpack embedded");
        let file = unpacked.file_path().to_path_buf();

        assert!(file.starts_with(&base) && file.is_file());
        assert_eq!(run_unpacked(&file, opts, Vec::new()), 0);

        assert_eq!(finish_embedded(&mut unpacked, 0, false), 0);
        assert!(!file.exists(), "unpacked file must be cleaned after run");
        assert_eq!(fs::read_dir(&base).expect("read base").count(), 0);
        fs::remove_dir(&base).expect("remove base");
    }

    #[test]
    fn finish_embedded_cleans_up_and_preserves_all_exit_codes() {
        for code in [0, 1, 3, 42] {
            let base = base_for(&format!("code-{code}"));
            let mut unpacked = unpack::unpack_embedded_to(&base).expect("unpack embedded");
            let dir = unpacked.dir_path().to_path_buf();

            assert_eq!(finish_embedded(&mut unpacked, code, false), code);
            assert!(!dir.exists(), "cleanup must run for result {code}");
            assert_eq!(fs::read_dir(&base).expect("read base").count(), 0);
            fs::remove_dir(&base).expect("remove base");
        }
    }

    #[cfg(unix)]
    #[test]
    fn finish_embedded_cleanup_failure_keeps_program_exit_code() {
        use std::os::unix::fs::PermissionsExt;

        let base = base_for("cleanup-fail");
        let mut unpacked = unpack::unpack_embedded_to(&base).expect("unpack embedded");
        let dir = unpacked.dir_path().to_path_buf();

        fs::set_permissions(&base, fs::Permissions::from_mode(0o555)).expect("chmod base 0555");
        let code = finish_embedded(&mut unpacked, 3, false);
        assert_eq!(code, 3, "cleanup failure must not override exit code");
        assert!(dir.exists(), "leftover remains while base is read-only");

        fs::set_permissions(&base, fs::Permissions::from_mode(0o755)).expect("chmod base 0755");
        drop(unpacked);
        assert!(!dir.exists(), "Drop retries cleanup after failed finish");
        fs::remove_dir(&base).expect("remove base");
    }

    #[test]
    fn run_embedded_path_cleans_up_on_runtime_error_and_std_os_exit() {
        for (tag, source, expected_code) in [
            ("exit3", "import std.os; func main() { std.os.exit(3); }", 3),
            ("rt-err", "func main() { x = 1; y = x / 0; }", 1),
        ] {
            let base = base_for(tag);
            let mut unpacked = unpack::unpack_embedded_to(&base).expect("unpack embedded");
            let file = unpacked.file_path().to_path_buf();
            let module = fleen_compiler::compile(source).expect("compile test source");
            fs::write(&file, fleen_compiler::codegen::to_bytes(&module))
                .expect("write custom .flnc into unpack dir");

            let opts = RunOpts {
                quiet: true,
                color: false,
            };
            let result = run_unpacked(&file, opts, Vec::new());
            assert_eq!(result, expected_code);
            assert_eq!(finish_embedded(&mut unpacked, result, false), expected_code);
            assert!(
                !file.exists(),
                "unpacked file must be removed on exit {expected_code}"
            );
            assert_eq!(fs::read_dir(&base).expect("read base").count(), 0);
            fs::remove_dir(&base).expect("remove base");
        }
    }

    #[test]
    fn run_unpacked_rejects_missing_and_corrupt_flnc_files() {
        let base = base_for("bad-flnc");
        fs::create_dir_all(&base).expect("create base");
        let opts = RunOpts {
            quiet: true,
            color: false,
        };

        assert_eq!(
            run_unpacked(&base.join("missing.flnc"), opts, Vec::new()),
            2
        );

        let corrupt = base.join("corrupt.flnc");
        fs::write(&corrupt, b"FLNC-garbage").expect("write corrupt flnc");
        assert_eq!(run_unpacked(&corrupt, opts, Vec::new()), 1);

        fs::remove_dir_all(&base).expect("remove base");
    }
}
