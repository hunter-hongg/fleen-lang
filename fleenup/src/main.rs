//! fleenup — the Fleen toolchain manager.
//!
//! Manages installed Fleen toolchains (`fleen-vm`, `fleen-compiler`,
//! `fleen-verify`, `flint-cli` + matching `std`) and selects which one is
//! active (D1, D2). This crate is the manager itself; the per-invocation
//! version dispatcher lives in the shim binary (T06).
//!
//! Exit codes: 0 success, 1 operation failure, 2 usage / IO error.

use std::process;

use clap::{CommandFactory, Parser};

#[derive(Parser, Debug)]
#[command(
    name = "fleenup",
    version,
    about = "Fleen toolchain manager",
    after_help = "Exit codes: 0 success, 1 operation failure, 2 usage/IO error."
)]
struct Cli {
    /// Suppress informational output.
    ///
    /// Consumed by the command implementations added in T04/T05/T08; the
    /// skeleton has no informational output yet.
    #[arg(long, global = true)]
    quiet: bool,
    /// Disable ANSI color in diagnostics.
    ///
    /// Consumed from T04 onward together with the `NO_COLOR` environment
    /// variable, following the 0.0.5 D6 pattern (`diag::color_enabled`).
    #[arg(long, global = true)]
    no_color: bool,
    // Subcommands are added by T04 (install/uninstall), T05 (use/pin/list/current),
    // T08 (update/self update). The skeleton only owns the entry + global flags.
}

fn main() {
    let cli = Cli::parse();
    let code = match run(cli) {
        Ok(code) => code,
        Err(AppError::Usage(msg)) => {
            eprintln!("error: {msg}");
            2
        }
    };
    process::exit(code);
}

#[derive(Debug)]
enum AppError {
    /// Usage / IO errors (exit code 2, per the 0.0.5 CLI standard).
    /// Operation-failure errors (exit code 1) come with the first real
    /// command in T04.
    Usage(String),
}

/// Run the parsed CLI. The T03 skeleton has no subcommands yet; invoking the
/// binary with no arguments prints help and returns exit code 2 (usage).
fn run(_cli: Cli) -> Result<i32, AppError> {
    let mut cmd = Cli::command();
    cmd.print_help()
        .map_err(|e| AppError::Usage(format!("failed to print help: {e}")))?;
    println!();
    Ok(2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[test]
    fn version_matches_cargo_pkg_version() {
        let cmd = Cli::command();
        let version = cmd.get_version().expect("version is set");
        assert_eq!(version, env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn help_mentions_exit_codes() {
        let mut cmd = Cli::command();
        let mut buf = Vec::new();
        cmd.write_long_help(&mut buf).expect("write help");
        let help = String::from_utf8(buf).expect("utf8");
        assert!(help.contains("Exit codes: 0 success, 1 operation failure, 2 usage/IO error."));
    }

    #[test]
    fn help_mentions_global_flags() {
        let mut cmd = Cli::command();
        let mut buf = Vec::new();
        cmd.write_long_help(&mut buf).expect("write help");
        let help = String::from_utf8(buf).expect("utf8");
        assert!(help.contains("--quiet"));
        assert!(help.contains("--no-color"));
    }

    #[test]
    fn parses_global_flags() {
        let cli = Cli::try_parse_from(["fleenup", "--quiet", "--no-color"]).expect("parse");
        assert!(cli.quiet);
        assert!(cli.no_color);
    }

    #[test]
    fn no_args_parses_to_defaults() {
        let cli = Cli::try_parse_from(["fleenup"]).expect("parse");
        assert!(!cli.quiet);
        assert!(!cli.no_color);
    }

    #[test]
    fn unknown_flag_is_usage_error() {
        let err = Cli::try_parse_from(["fleenup", "--bogus"]).expect_err("should fail");
        assert_eq!(err.kind(), clap::error::ErrorKind::UnknownArgument);
        // Clap renders unknown-argument errors as usage failures (exit code 2).
        assert_eq!(err.exit_code(), 2);
    }

    #[test]
    fn help_flag_is_display_help() {
        let err = Cli::try_parse_from(["fleenup", "--help"]).expect_err("help exits via clap");
        assert_eq!(err.kind(), clap::error::ErrorKind::DisplayHelp);
        assert_eq!(err.exit_code(), 0);
    }

    #[test]
    fn version_flag_is_display_version() {
        let err =
            Cli::try_parse_from(["fleenup", "--version"]).expect_err("version exits via clap");
        assert_eq!(err.kind(), clap::error::ErrorKind::DisplayVersion);
        assert_eq!(err.exit_code(), 0);
    }

    #[test]
    fn run_without_command_returns_usage_exit_code() {
        let cli = Cli::try_parse_from(["fleenup"]).expect("parse");
        let code = run(cli).expect("run");
        assert_eq!(code, 2);
    }
}
