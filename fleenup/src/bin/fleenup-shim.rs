//! fleenup-shim — the per-invocation version dispatcher (D3, T06).
//!
//! Installed as four hard links / symlinks named after the toolchain binaries.
//! `argv[0]` selects the tool; the D4 resolver selects the version; the real
//! binary is then executed with `FLINT_STD_PATH` injected. Resolution errors
//! exit 2 (usage/IO); the target's own exit code is forwarded unchanged.

use std::ffi::OsString;
use std::process;

use fleenup::color_enabled;
use fleenup::report_error;
use fleenup::resolve::SelectionContext;
use fleenup::shim;

fn main() {
    let mut argv = std::env::args_os();
    let argv0 = argv.next().unwrap_or_else(|| OsString::from(""));
    let args: Vec<OsString> = argv.collect();
    // The shim has no CLI flags of its own; still honour NO_COLOR.
    let color = color_enabled(false);
    process::exit(run(&argv0, &args, color));
}

fn run(argv0: &OsString, args: &[OsString], color: bool) -> i32 {
    let ctx = match SelectionContext::from_env() {
        Ok(ctx) => ctx,
        Err(err) => {
            report_error(color, &format!("cannot resolve environment: {err}"));
            return 2;
        }
    };
    let plan = match shim::plan(&ctx, &argv0.to_string_lossy()) {
        Ok(plan) => plan,
        Err(err) => {
            report_error(color, &err.to_string());
            return 2;
        }
    };
    match shim::dispatch(&plan, args) {
        Ok(code) => code,
        Err(err) => {
            report_error(
                color,
                &format!("cannot execute {}: {err}", plan.binary.display()),
            );
            2
        }
    }
}
