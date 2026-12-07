//! Fleenup library — home/settings resolution plus install/uninstall/select/update.
//!
//! Manages installed Fleen toolchains (`fleen-vm`, `fleen-compiler`, `flint-cli`,
//! `fleen-verify` + matching `std`) and selects which one is active (D1, D2).
//! `settings` exposes the home/settings API for all commands; `install`
//! implements the T04 install/uninstall commands; `resolve` implements the T05
//! version-selection commands (`use` / `pin` / `list` / `current`) shared with
//! the T06 shim; `shim` prepares and dispatches a tool invocation; `update`
//! implements the T08 `update` (toolchain) and `self update` (manager binary)
//! commands; `self_uninstall` implements the T11 PATH-anchor rollback and
//! manager/shim removal (`self uninstall`).

pub mod install;
pub mod resolve;
pub mod self_uninstall;
pub mod settings;
pub mod shim;
pub mod update;

/// Shared test helpers (pid + unix-epoch-nanos unique temp roots).
/// `#[doc(hidden)]` and test-only by convention (integration tests are
/// separate crates and cannot see `#[cfg(test)]` items, so the gate is off);
/// not part of the supported API.
#[doc(hidden)]
pub mod testutil {
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    /// Unique temp directory for one test (pid + unix-epoch nanos).
    pub fn temp_root(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir().join(format!("fleenup-{tag}-{}-{nanos}", std::process::id()))
    }
}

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
