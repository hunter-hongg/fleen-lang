//! fleenup — the Fleen toolchain manager.
//!
//! Manages installed Fleen toolchains (`fleen-vm`, `fleen-compiler`,
//! `fleen-verify`, `flint-cli` + matching `std`) and selects which one is
//! active (D1, D2). This crate is the manager itself; the per-invocation
//! version dispatcher lives in the shim binary (T06).
//!
//! Exit codes: 0 success, 1 operation failure, 2 usage / IO error.

use std::process;

use clap::{CommandFactory, Parser, Subcommand};

use fleenup::color_enabled;
use fleenup::install::{run_install, run_uninstall};
use fleenup::resolve::{SelectionContext, run_current, run_list, run_pin, run_use};
use fleenup::update::{run_self_update, run_update};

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
    /// Consumed by the command implementations (install/uninstall since T04;
    /// use/pin/list/current in T05, update in T08).
    #[arg(long, global = true)]
    quiet: bool,
    /// Disable ANSI color in diagnostics.
    ///
    /// Combined with the `NO_COLOR` environment variable via
    /// `fleenup::color_enabled` (0.0.5 D6 pattern).
    #[arg(long, global = true)]
    no_color: bool,
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Install a toolchain version.
    Install {
        /// Version to install (default: latest).
        version: Option<String>,
    },
    /// Uninstall a toolchain version.
    Uninstall {
        version: String,
        #[arg(long)]
        force: bool,
    },
    /// Set the global default toolchain version.
    Use {
        /// Version to make the default.
        version: String,
    },
    /// Pin a toolchain version in the current directory.
    Pin {
        /// Version to write to `fleen-toolchain`.
        version: String,
    },
    /// List installed toolchain versions and their sources.
    List,
    /// Show the currently effective toolchain version and its source.
    Current,
    /// Upgrade or reinstall a toolchain version (default: latest).
    Update {
        /// Version to upgrade to (default: latest). Naming an installed
        /// version reinstalls/repairs it.
        version: Option<String>,
    },
    /// Update the fleenup manager binary itself (not the toolchains).
    #[command(name = "self", subcommand)]
    SelfCommand(SelfCommands),
}

#[derive(Subcommand, Debug)]
enum SelfCommands {
    /// Replace the manager binary with the latest published version.
    ///
    /// Toolchains, the default, and project pins are left untouched.
    Update,
    /// Remove the manager and shims, and undo the bootstrap PATH edit.
    ///
    /// Installed toolchains, the default and project pins are left untouched.
    Uninstall,
}

#[derive(Debug)]
enum AppError {
    /// Usage / IO errors (exit code 2, per the 0.0.5 CLI standard).
    /// Operation-failure errors (exit code 1) come with the command
    /// implementations themselves.
    Usage(String),
}

fn main() {
    // D8: on Windows a running manager's old binary can't be deleted, so it's
    // marked and swept at the start of each later invocation. A no-op on Unix
    // (no marker) and harmless on every command.
    fleenup::update::sweep_pending_update(&fleenup::settings::FleenupHome::from_env());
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

/// Run the parsed CLI. Invoking the binary with no arguments prints help and
/// returns exit code 2 (usage).
fn run(cli: Cli) -> Result<i32, AppError> {
    let color = color_enabled(cli.no_color);
    match cli.command {
        None => {
            let mut cmd = Cli::command();
            cmd.print_help()
                .map_err(|e| AppError::Usage(format!("failed to print help: {e}")))?;
            println!();
            Ok(2)
        }
        Some(Commands::Install { version }) => Ok(run_install(version, cli.quiet, color)),
        Some(Commands::Uninstall { version, force }) => {
            Ok(run_uninstall(&version, force, cli.quiet, color))
        }
        Some(Commands::Use { version }) => {
            let ctx = selection_ctx()?;
            Ok(run_use(&ctx, &version, cli.quiet, color))
        }
        Some(Commands::Pin { version }) => {
            let ctx = selection_ctx()?;
            Ok(run_pin(&ctx, &version, cli.quiet, color))
        }
        Some(Commands::List) => {
            let ctx = selection_ctx()?;
            Ok(run_list(&ctx, cli.quiet, color))
        }
        Some(Commands::Current) => {
            let ctx = selection_ctx()?;
            Ok(run_current(&ctx, cli.quiet, color))
        }
        Some(Commands::Update { version }) => Ok(run_update(version, cli.quiet, color)),
        Some(Commands::SelfCommand(SelfCommands::Update)) => Ok(run_self_update(cli.quiet, color)),
        Some(Commands::SelfCommand(SelfCommands::Uninstall)) => Ok(
            fleenup::self_uninstall::run_self_uninstall(cli.quiet, color),
        ),
    }
}

/// Build the selection context lazily, only for the T05 selection commands. The
/// T04 install/uninstall paths do not need cwd and must not be gated on it.
fn selection_ctx() -> Result<SelectionContext, AppError> {
    SelectionContext::from_env()
        .map_err(|e| AppError::Usage(format!("cannot resolve current directory: {e}")))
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

    #[test]
    fn subcommand_install_parses() {
        let cli = Cli::try_parse_from(["fleenup", "install", "0.0.11"]).expect("parse");
        assert!(matches!(cli.command, Some(Commands::Install { .. })));
    }

    #[test]
    fn subcommand_uninstall_parses_with_force() {
        let cli =
            Cli::try_parse_from(["fleenup", "uninstall", "0.0.10", "--force"]).expect("parse");
        match cli.command {
            Some(Commands::Uninstall { version, force }) => {
                assert_eq!(version, "0.0.10");
                assert!(force);
            }
            other => panic!("expected uninstall, got {other:?}"),
        }
    }

    #[test]
    fn selection_subcommands_parse() {
        let cli = Cli::try_parse_from(["fleenup", "use", "0.0.11"]).expect("parse");
        assert!(matches!(
            cli.command,
            Some(Commands::Use { ref version }) if version == "0.0.11"
        ));

        let cli = Cli::try_parse_from(["fleenup", "pin", "0.0.10"]).expect("parse");
        assert!(matches!(
            cli.command,
            Some(Commands::Pin { ref version }) if version == "0.0.10"
        ));

        let cli = Cli::try_parse_from(["fleenup", "list"]).expect("parse");
        assert!(matches!(cli.command, Some(Commands::List)));

        let cli = Cli::try_parse_from(["fleenup", "current"]).expect("parse");
        assert!(matches!(cli.command, Some(Commands::Current)));
    }

    #[test]
    fn self_subcommands_parse() {
        let cli = Cli::try_parse_from(["fleenup", "self", "update"]).expect("parse");
        assert!(matches!(
            cli.command,
            Some(Commands::SelfCommand(SelfCommands::Update))
        ));
        let cli = Cli::try_parse_from(["fleenup", "self", "uninstall"]).expect("parse");
        assert!(matches!(
            cli.command,
            Some(Commands::SelfCommand(SelfCommands::Uninstall))
        ));
    }

    #[test]
    fn help_mentions_self_uninstall() {
        let cmd = Cli::command();
        let self_cmd = cmd
            .get_subcommands()
            .find(|sub| sub.get_name() == "self")
            .expect("`self` subcommand");
        assert!(
            self_cmd
                .get_subcommands()
                .any(|sub| sub.get_name() == "uninstall"),
            "`self` is missing the `uninstall` subcommand"
        );
    }

    #[test]
    fn help_mentions_selection_subcommands() {
        let mut cmd = Cli::command();
        let mut buf = Vec::new();
        cmd.write_long_help(&mut buf).expect("write help");
        let help = String::from_utf8(buf).expect("utf8");
        for name in ["use", "pin", "list", "current"] {
            assert!(help.contains(name), "help is missing `{name}`");
        }
    }
}
