//! Shim dispatch (D3, T06).
//!
//! A single binary is linked into the four tool names under
//! `$FLEENUP_HOME/shims/`. On every invocation it resolves the effective
//! toolchain version through the shared D4 resolver, verifies the requested
//! binary exists, injects `FLINT_STD_PATH` and executes the real tool.
//!
//! Resolution/preparation is pure and injectable (`plan` takes a
//! `SelectionContext`), so unit tests never touch the process cwd/environment.
//! Only `dispatch` spawns/replaces the process, and it lives in the thin binary
//! entry point.

use std::ffi::OsString;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::resolve::{self, ResolveError, SelectionContext};
use crate::settings::FleenupHome;

/// The four toolchain binaries a shim may dispatch to (D3).
pub const TOOL_NAMES: [&str; 4] = ["fleen-vm", "fleen-compiler", "fleen-verify", "flint-cli"];

/// A failure while preparing or executing a shim dispatch.
#[derive(Debug)]
pub enum ShimError {
    /// `argv[0]` is not one of the four known tool names.
    UnknownToolName(String),
    /// The resolved version came from configuration but is not a safe path
    /// component (the pin file is validated on read; `default` is not).
    InvalidVersion(String),
    /// No pin and no default: nothing to dispatch to.
    NoActiveToolchain,
    Resolve(ResolveError),
    /// The resolved version's toolchain directory is absent (uninstalled).
    MissingToolchain {
        version: String,
    },
    /// The toolchain is present but lacks the requested binary.
    MissingBinary {
        version: String,
        tool: String,
        path: PathBuf,
    },
}

impl fmt::Display for ShimError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownToolName(name) => write!(
                f,
                "unknown shim name `{name}`; expected one of {}",
                TOOL_NAMES.join(", ")
            ),
            Self::InvalidVersion(version) => {
                write!(f, "invalid toolchain version `{version}` in configuration")
            }
            Self::NoActiveToolchain => write!(
                f,
                "no active toolchain: no fleen-toolchain found and no default set; run `fleenup install <version>` and `fleenup use <version>`"
            ),
            Self::Resolve(err) => err.fmt(f),
            Self::MissingToolchain { version } => write!(
                f,
                "toolchain {version} is not installed; run `fleenup install {version}`"
            ),
            Self::MissingBinary {
                version,
                tool,
                path,
            } => write!(
                f,
                "toolchain {version} has no `{tool}` binary at {}; run `fleenup install {version}`",
                path.display()
            ),
        }
    }
}

impl std::error::Error for ShimError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Resolve(err) => Some(err),
            _ => None,
        }
    }
}

impl From<ResolveError> for ShimError {
    fn from(err: ResolveError) -> Self {
        Self::Resolve(err)
    }
}

/// Extract the tool name from `argv[0]`: take the file name (invocation may
/// use a full path), strip a known executable extension, then whitelist it.
/// An unknown name is an error instead of an invitation to exec arbitrary
/// binaries through the shim.
pub fn tool_name_from_argv0(argv0: &str) -> Result<String, ShimError> {
    // Split on both separators: argv[0] may be a Windows-style path even when
    // the shim itself is compiled on Unix (wrappers, cross-platform tooling).
    let file = argv0.rsplit(['/', '\\']).next().unwrap_or(argv0);
    let base = match file.rsplit_once('.') {
        Some((stem, ext))
            if ext.eq_ignore_ascii_case("exe")
                || ext.eq_ignore_ascii_case("cmd")
                || ext.eq_ignore_ascii_case("bat") =>
        {
            stem
        }
        _ => file,
    };
    if TOOL_NAMES.contains(&base) {
        Ok(base.to_string())
    } else {
        Err(ShimError::UnknownToolName(argv0.to_string()))
    }
}

/// The on-disk file name for a tool binary: a `.exe` suffix on Windows, the
/// bare tool name elsewhere. Shared by `plan` (locating the target) and
/// `create_shim_entries` (naming the shim entry for the same tool).
pub fn tool_file_name(tool: &str) -> String {
    #[cfg(windows)]
    {
        format!("{tool}.exe")
    }
    #[cfg(not(windows))]
    {
        tool.to_string()
    }
}

/// Everything needed to execute the real tool, prepared by `plan`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecPlan {
    pub tool: String,
    pub version: String,
    pub binary: PathBuf,
    pub std_path: PathBuf,
}

/// Resolve the effective version, validate it, and locate the target binary.
/// The version comes from T05's single resolver: a valid pin wins outright,
/// then the global default; neither is re-read here.
pub fn plan(ctx: &SelectionContext, argv0: &str) -> Result<ExecPlan, ShimError> {
    let tool = tool_name_from_argv0(argv0)?;
    let resolved = ctx.resolve()?.ok_or(ShimError::NoActiveToolchain)?;
    let version = resolved.version;
    // A pin file is validated on read, but `settings.toml`'s default is not:
    // re-check before interpolating the version into a filesystem path.
    if !resolve::validate_version(&version) {
        return Err(ShimError::InvalidVersion(version));
    }
    let toolchain = ctx.toolchains_root.join(&version);
    if !toolchain.is_dir() {
        return Err(ShimError::MissingToolchain { version });
    }
    let binary = toolchain.join("bin").join(tool_file_name(&tool));
    if !binary.is_file() {
        return Err(ShimError::MissingBinary {
            version: version.clone(),
            tool: tool.clone(),
            path: binary,
        });
    }
    Ok(ExecPlan {
        tool,
        version,
        binary,
        // D5: inject the toolchain's own std, not the compat link under
        // $FLINT_HOME/std/<v>, so a broken link cannot break resolution.
        std_path: toolchain.join("std"),
    })
}

/// Build the command with the mandatory `FLINT_STD_PATH` injection. Kept
/// separate from `dispatch` so tests can assert program/args/env without
/// spawning a process.
pub fn build_command(plan: &ExecPlan, args: &[OsString]) -> Command {
    let mut cmd = Command::new(&plan.binary);
    cmd.args(args);
    cmd.env("FLINT_STD_PATH", &plan.std_path);
    cmd
}

/// Execute the prepared plan. On Unix `exec` replaces the process and only
/// returns on failure; Windows has no exec, so wait and forward the exit code.
pub fn dispatch(plan: &ExecPlan, args: &[OsString]) -> io::Result<i32> {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        Err(build_command(plan, args).exec())
    }
    #[cfg(windows)]
    {
        let status = build_command(plan, args).status()?;
        Ok(status.code().unwrap_or(1))
    }
}

/// Default directory holding the four shim entry points (D5).
pub fn shims_dir() -> PathBuf {
    FleenupHome::from_env().home.join("shims")
}

/// Create the four shim entry points in `shims_dir`, each pointing at
/// `shim_binary`. Hard links are preferred (one binary, invoked under four
/// names); symlinks are the Unix fallback, copies the Windows fallback.
pub fn create_shim_entries(shims_dir: &Path, shim_binary: &Path) -> io::Result<Vec<PathBuf>> {
    fs::create_dir_all(shims_dir)?;
    let mut created = Vec::with_capacity(TOOL_NAMES.len());
    for name in TOOL_NAMES {
        let entry = shims_dir.join(tool_file_name(name));
        remove_entry(&entry)?;
        match fs::hard_link(shim_binary, &entry) {
            Ok(()) => {}
            Err(_) => link_fallback(shim_binary, &entry)?,
        }
        created.push(entry);
    }
    Ok(created)
}

/// Remove an existing shim entry, without following a symlink to its target.
fn remove_entry(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() && !meta.file_type().is_symlink() => fs::remove_dir_all(path),
        Ok(_) => fs::remove_file(path),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err),
    }
}

#[cfg(unix)]
fn link_fallback(shim_binary: &Path, entry: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(shim_binary, entry)
}

#[cfg(windows)]
fn link_fallback(shim_binary: &Path, entry: &Path) -> io::Result<()> {
    fs::copy(shim_binary, entry).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resolve::{PIN_FILE_NAME, write_pin_file};
    use crate::settings::Settings;
    use std::ffi::OsString;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_root(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir().join(format!("fleenup-shim-{tag}-{}-{nanos}", std::process::id()))
    }

    fn make_ctx(root: &Path, version: &str) -> SelectionContext {
        fs::create_dir_all(ctx_settings_dir(root)).expect("mkdir home");
        fs::create_dir_all(root.join("proj")).expect("mkdir proj");
        Settings {
            default: Some(version.to_string()),
        }
        .save(&root.join("home").join("settings.toml"))
        .expect("save settings");
        SelectionContext {
            cwd: root.join("proj"),
            settings_path: root.join("home").join("settings.toml"),
            toolchains_root: root.join("flint").join("toolchains"),
        }
    }

    fn ctx_settings_dir(root: &Path) -> PathBuf {
        root.join("home")
    }

    fn install_fake_toolchain(ctx: &SelectionContext, version: &str) -> PathBuf {
        let root = ctx.toolchains_root.join(version);
        fs::create_dir_all(root.join("bin")).expect("mkdir bin");
        fs::create_dir_all(root.join("std")).expect("mkdir std");
        let mut binary = root.join("bin").join("fleen-vm");
        if cfg!(windows) {
            binary.set_extension("exe");
        }
        fs::write(&binary, b"fake tool").expect("write binary");
        root
    }

    #[test]
    fn argv0_accepts_names_paths_and_extensions() {
        for (raw, expected) in [
            ("fleen-vm", "fleen-vm"),
            ("/home/u/.fleenup/shims/fleen-vm", "fleen-vm"),
            (r"C:\Users\u\.fleenup\shims\fleen-vm.exe", "fleen-vm"),
            ("flint-cli.cmd", "flint-cli"),
            ("fleen-compiler.bat", "fleen-compiler"),
        ] {
            let name = tool_name_from_argv0(raw).unwrap_or_else(|_| panic!("rejected {raw}"));
            assert_eq!(name, expected, "for {raw}");
        }
        for bad in ["", "fleenup", "ls", "fleen-vm.exe.exe", "../evil"] {
            assert!(
                tool_name_from_argv0(bad).is_err(),
                "accepted unknown shim name {bad}"
            );
        }
    }

    #[test]
    fn plan_uses_global_default_when_no_pin() {
        let root = temp_root("default");
        let ctx = make_ctx(&root, "0.0.11");
        install_fake_toolchain(&ctx, "0.0.11");
        let plan = plan(&ctx, "fleen-vm").expect("plan");
        assert_eq!(plan.version, "0.0.11");
        assert_eq!(plan.tool, "fleen-vm");
        assert_eq!(
            plan.std_path,
            ctx.toolchains_root.join("0.0.11").join("std")
        );
        assert!(plan.binary.starts_with(&ctx.toolchains_root));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn plan_prefers_pin_over_default_and_follows_default_after_removal() {
        let root = temp_root("precedence");
        let ctx = make_ctx(&root, "0.0.10");
        install_fake_toolchain(&ctx, "0.0.10");
        install_fake_toolchain(&ctx, "0.0.11");
        let pin = ctx.cwd.join(PIN_FILE_NAME);
        write_pin_file(&pin, "0.0.11").expect("write pin");
        assert_eq!(plan(&ctx, "fleen-vm").expect("plan").version, "0.0.11");

        fs::remove_file(&pin).expect("remove pin");
        assert_eq!(plan(&ctx, "fleen-vm").expect("plan").version, "0.0.10");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn plan_without_pin_or_default_names_both_remedies() {
        let root = temp_root("no-config");
        let ctx = make_ctx(&root, "0.0.11");
        Settings::default()
            .save(&ctx.settings_path)
            .expect("clear default");
        let err = plan(&ctx, "fleen-vm").expect_err("no effective version");
        let msg = err.to_string();
        assert!(msg.contains("fleenup install"), "{msg}");
        assert!(msg.contains("fleenup use"), "{msg}");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn plan_rejects_uninstalled_version_without_falling_back() {
        let root = temp_root("missing");
        let ctx = make_ctx(&root, "0.0.11");
        install_fake_toolchain(&ctx, "0.0.10"); // only the default is installed
        write_pin_file(&ctx.cwd.join(PIN_FILE_NAME), "0.0.11").expect("write pin");
        let err = plan(&ctx, "fleen-vm").expect_err("pinned toolchain missing");
        assert!(matches!(err, ShimError::MissingToolchain { .. }));
        let msg = err.to_string();
        assert!(msg.contains("0.0.11"), "{msg}");
        assert!(msg.contains("fleenup install 0.0.11"), "{msg}");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn plan_rejects_missing_binary_and_unsafe_default() {
        let root = temp_root("bad-default");
        let ctx = make_ctx(&root, "../evil");
        let err = plan(&ctx, "fleen-vm").expect_err("path traversal default");
        assert!(matches!(err, ShimError::InvalidVersion(v) if v == "../evil"));

        let ctx = make_ctx(&root, "0.0.11");
        fs::create_dir_all(ctx.toolchains_root.join("0.0.11")).expect("mkdir toolchain");
        let err = plan(&ctx, "fleen-compiler").expect_err("missing binary");
        assert!(matches!(
            err,
            ShimError::MissingBinary { ref tool, .. } if tool == "fleen-compiler"
        ));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn build_command_injects_std_path_and_forwards_args() {
        let root = temp_root("command");
        let ctx = make_ctx(&root, "0.0.11");
        install_fake_toolchain(&ctx, "0.0.11");
        let plan = plan(&ctx, "fleen-vm").expect("plan");
        let args: Vec<OsString> = [OsString::from("--flag"), OsString::from("a b")].to_vec();
        let cmd = build_command(&plan, &args);
        assert_eq!(cmd.get_program(), plan.binary.as_os_str());
        assert_eq!(cmd.get_args().collect::<Vec<_>>(), args);
        assert_eq!(
            cmd.get_envs()
                .find(|(key, _)| *key == "FLINT_STD_PATH")
                .and_then(|(_, value)| value),
            Some(plan.std_path.as_os_str())
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn create_shim_entries_links_all_four_tools() {
        let root = temp_root("entries");
        let shims = root.join("shims");
        let binary = root.join("bin").join("fleenup-shim");
        fs::create_dir_all(binary.parent().unwrap()).expect("mkdir bin");
        fs::write(&binary, b"shim").expect("write shim");

        let entries = create_shim_entries(&shims, &binary).expect("create shims");
        assert_eq!(entries.len(), TOOL_NAMES.len());
        for (name, entry) in TOOL_NAMES.iter().zip(entries.iter()) {
            #[cfg(windows)]
            let expected = shims.join(format!("{name}.exe"));
            #[cfg(not(windows))]
            let expected = shims.join(name);
            assert_eq!(entry, &expected);
            assert!(entry.exists(), "missing shim entry for {name}");
        }
        // Re-running is idempotent: existing entries are replaced, not merged.
        create_shim_entries(&shims, &binary).expect("recreate shims");
        for entry in entries {
            assert!(entry.exists());
        }
        let _ = fs::remove_dir_all(&root);
    }
}
