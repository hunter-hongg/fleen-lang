//! Fleenup library — home/settings resolution plus install/uninstall/select.
//!
//! Manages installed Fleen toolchains (`fleen-vm`, `fleen-compiler`, `flint-cli`,
//! `fleen-verify` + matching `std`) and selects which one is active (D1, D2).
//! `settings` exposes the home/settings API for all commands; `install`
//! implements the T04 install/uninstall commands; `resolve` implements the T05
//! version-selection commands (`use` / `pin` / `list` / `current`) shared with
//! the T06 shim; `shim` prepares and dispatches a tool invocation.

pub mod install;
pub mod resolve;
pub mod settings;
pub mod shim;

/// Print an error line with the shared `error:` prefix, optionally colored.
pub fn report_error(color: bool, message: &str) {
    if color {
        eprintln!("\x1b[31merror:\x1b[0m {message}");
    } else {
        eprintln!("error: {message}");
    }
}

/// Whether diagnostics may use ANSI color: the `--no-color` flag disables it,
/// and the `NO_COLOR` environment variable disables it too (0.0.5 D6
/// `diag::color_enabled` pattern).
pub fn color_enabled(no_color: bool) -> bool {
    color_enabled_with(no_color, std::env::var_os("NO_COLOR"))
}

/// Pure core of `color_enabled`, injectable for tests (no env mutation).
fn color_enabled_with(no_color: bool, no_color_env: Option<std::ffi::OsString>) -> bool {
    !no_color && no_color_env.is_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn color_enabled_honors_no_color_flag() {
        assert!(!color_enabled_with(true, None));
        assert!(color_enabled_with(false, None));
    }

    #[test]
    fn color_enabled_honors_no_color_env() {
        use std::ffi::OsString;
        assert!(!color_enabled_with(false, Some(OsString::from("1"))));
        assert!(!color_enabled_with(false, Some(OsString::from(""))));
        // NO_COLOR set wins over the flag being unset; flag set wins over env.
        assert!(!color_enabled_with(true, Some(OsString::from("1"))));
    }
}
