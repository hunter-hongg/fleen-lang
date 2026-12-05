//! Version selection and project-level pinning (D4, T05).
//!
//! Resolution order: `fleen-toolchain` searched upward from the current
//! directory, then `settings.toml`'s `default`. Both the `fleenup` commands
//! here and the T06 shim consume `SelectionContext::resolve` /
//! `resolve_from_env`, so the precedence lives in exactly one place.

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::install;
use crate::report_error;
use crate::settings::{FleenupHome, Settings, SettingsError};

/// Project-level lock file name (D4: plain text, one version per line).
pub const PIN_FILE_NAME: &str = "fleen-toolchain";

/// A version name is used as a path component under `$FLINT_HOME/toolchains`.
/// Reject path separators, traversal and control characters so a pin file (or
/// a CLI argument) can never redirect an install/uninstall to another path.
pub fn validate_version(version: &str) -> bool {
    let bytes = version.as_bytes();
    !version.is_empty()
        && version.len() <= 64
        && bytes[0].is_ascii_digit()
        && version.contains('.')
        && !version.contains("..")
        && version
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '+'))
}

/// Error reading or writing a `fleen-toolchain` file.
#[derive(Debug)]
pub enum PinError {
    Io {
        path: PathBuf,
        source: io::Error,
    },
    /// The file exists but is not a single plain-text version line.
    Malformed {
        path: PathBuf,
        reason: String,
    },
    /// The line is not a usable version name.
    InvalidVersion {
        path: PathBuf,
        version: String,
    },
}

impl fmt::Display for PinError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => write!(f, "{}: {source}", path.display()),
            Self::Malformed { path, reason } => {
                write!(f, "malformed {}: {reason}", path.display())
            }
            Self::InvalidVersion { path, version } => {
                write!(f, "invalid version `{version}` in {}", path.display())
            }
        }
    }
}

impl std::error::Error for PinError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

/// A failure while resolving the effective version.
#[derive(Debug)]
pub enum ResolveError {
    Pin(PinError),
    Settings(SettingsError),
    Io(io::Error),
}

impl From<PinError> for ResolveError {
    fn from(err: PinError) -> Self {
        Self::Pin(err)
    }
}

impl From<SettingsError> for ResolveError {
    fn from(err: SettingsError) -> Self {
        Self::Settings(err)
    }
}

impl From<io::Error> for ResolveError {
    fn from(err: io::Error) -> Self {
        Self::Io(err)
    }
}

impl fmt::Display for ResolveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Pin(err) => err.fmt(f),
            Self::Settings(err) => err.fmt(f),
            Self::Io(err) => err.fmt(f),
        }
    }
}

impl std::error::Error for ResolveError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Pin(err) => Some(err),
            Self::Settings(err) => Some(err),
            Self::Io(err) => Some(err),
        }
    }
}

/// A `fleen-toolchain` lock discovered for a project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pin {
    pub version: String,
    pub file: PathBuf,
}

/// Both configured sources, read separately for `fleenup list`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Selection {
    pub pinned: Option<Pin>,
    pub default: Option<String>,
}

/// Where the effective version came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VersionSource {
    Pin { file: PathBuf },
    Default,
}

impl VersionSource {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Pin { .. } => "pinned",
            Self::Default => "default",
        }
    }

    /// Human-readable source, including the lock file location for a pin.
    pub fn display(&self) -> String {
        match self {
            Self::Pin { file } => format!("pinned: {}", file.display()),
            Self::Default => "default".to_string(),
        }
    }
}

/// The effective version and where it came from (the result of `resolve`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedVersion {
    pub version: String,
    pub source: VersionSource,
}

/// All paths the selection commands need. Tests inject these directly; the
/// binary builds one from the environment via `from_env`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectionContext {
    pub cwd: PathBuf,
    pub settings_path: PathBuf,
    pub toolchains_root: PathBuf,
}

impl SelectionContext {
    pub fn from_env() -> io::Result<Self> {
        Ok(Self {
            cwd: std::env::current_dir()?,
            settings_path: FleenupHome::from_env().settings_path(),
            toolchains_root: install::toolchains_dir(),
        })
    }

    /// Resolve the effective version. A valid pin wins outright: a broken
    /// settings file must not block a project that pinned its toolchain.
    pub fn resolve(&self) -> Result<Option<ResolvedVersion>, ResolveError> {
        if let Some(file) = find_pin_file(&self.cwd)?
            && let Some(version) = read_pin_file(&file)?
        {
            return Ok(Some(ResolvedVersion {
                version,
                source: VersionSource::Pin { file },
            }));
        }
        let default = Settings::load(&self.settings_path)?.default;
        Ok(default.map(|version| ResolvedVersion {
            version,
            source: VersionSource::Default,
        }))
    }

    /// Read both sources (used by `list` to annotate installed versions).
    /// A malformed or unreadable source is an error: resolution fail-fast.
    pub fn read_selection(&self) -> Result<Selection, ResolveError> {
        let pinned = match find_pin_file(&self.cwd)? {
            Some(file) => read_pin_file(&file)?.map(|version| Pin { version, file }),
            None => None,
        };
        let default = Settings::load(&self.settings_path)?.default;
        Ok(Selection { pinned, default })
    }

    /// Tolerant read of both sources, for `list` only: an unreadable source
    /// yields no marker for that source but never blocks listing the installed
    /// versions. `resolve` / `read_selection` stay fail-fast for resolution.
    pub fn read_selection_tolerant(&self) -> Selection {
        let pinned = match find_pin_file(&self.cwd) {
            Ok(Some(file)) => read_pin_file(&file)
                .ok()
                .flatten()
                .map(|version| Pin { version, file }),
            _ => None,
        };
        let default = Settings::load(&self.settings_path)
            .ok()
            .and_then(|settings| settings.default);
        Selection { pinned, default }
    }
}

/// Environment-based entry point for the T06 shim.
pub fn resolve_from_env() -> Result<Option<ResolvedVersion>, ResolveError> {
    SelectionContext::from_env()?.resolve()
}

/// Find the nearest `fleen-toolchain` from `start` walking up through parents.
/// A lock-shaped entry that exists but is not a regular file is an error, not
/// a signal to keep walking (otherwise a broken lock silently disappears).
pub fn find_pin_file(start: &Path) -> Result<Option<PathBuf>, ResolveError> {
    let mut current = start.to_path_buf();
    if !current.is_absolute() {
        current = std::env::current_dir()?.join(current);
    }
    for dir in current.ancestors() {
        let candidate = dir.join(PIN_FILE_NAME);
        match fs::symlink_metadata(&candidate) {
            Ok(meta) if meta.is_file() => return Ok(Some(candidate)),
            Ok(meta) if meta.file_type().is_symlink() => match fs::metadata(&candidate) {
                Ok(target) if target.is_file() => return Ok(Some(candidate)),
                _ => {
                    return Err(PinError::Malformed {
                        path: candidate,
                        reason: "dangling or non-file symlink".to_string(),
                    }
                    .into());
                }
            },
            Ok(_) => {
                return Err(PinError::Malformed {
                    path: candidate,
                    reason: "not a regular file".to_string(),
                }
                .into());
            }
            Err(err) if err.kind() == io::ErrorKind::NotFound => {}
            Err(err) => {
                return Err(PinError::Io {
                    path: candidate,
                    source: err,
                }
                .into());
            }
        }
    }
    Ok(None)
}

/// Read a pin file. `None` means the file is absent; any existing file must
/// contain exactly one version line (a trailing newline is fine).
pub fn read_pin_file(path: &Path) -> Result<Option<String>, PinError> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(err) => {
            return Err(PinError::Io {
                path: path.to_path_buf(),
                source: err,
            });
        }
    };
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    match lines.as_slice() {
        [] => Err(PinError::Malformed {
            path: path.to_path_buf(),
            reason: "empty version file".to_string(),
        }),
        [version] => {
            if !validate_version(version) {
                return Err(PinError::InvalidVersion {
                    path: path.to_path_buf(),
                    version: (*version).to_string(),
                });
            }
            Ok(Some((*version).to_string()))
        }
        _ => Err(PinError::Malformed {
            path: path.to_path_buf(),
            reason: "expected exactly one version line".to_string(),
        }),
    }
}

/// Write the project lock file (overwriting any existing pin).
pub fn write_pin_file(path: &Path, version: &str) -> Result<(), PinError> {
    if !validate_version(version) {
        return Err(PinError::InvalidVersion {
            path: path.to_path_buf(),
            version: version.to_string(),
        });
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|err| PinError::Io {
            path: parent.to_path_buf(),
            source: err,
        })?;
    }
    fs::write(path, format!("{version}\n")).map_err(|err| PinError::Io {
        path: path.to_path_buf(),
        source: err,
    })
}

/// Installed versions are version-named directories directly under
/// `$FLINT_HOME/toolchains`; staging directories like `.install-*` are not
/// installed versions. A missing root means an empty list, not an error.
pub fn installed_versions(root: &Path) -> io::Result<Vec<String>> {
    let entries = match fs::read_dir(root) {
        Ok(entries) => entries,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => return Err(err),
    };
    let mut versions = Vec::new();
    for entry in entries {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if validate_version(&name) {
            versions.push(name);
        }
    }
    versions.sort();
    Ok(versions)
}

/// Lines printed by `fleenup list`, kept pure for exact-output tests.
pub fn list_lines(versions: &[String], selection: &Selection) -> Vec<String> {
    if versions.is_empty() {
        return vec!["(none)".to_string()];
    }
    let default = selection.default.as_deref();
    let pinned = selection.pinned.as_ref().map(|p| p.version.as_str());
    versions
        .iter()
        .map(|version| {
            let mut markers = Vec::new();
            if Some(version.as_str()) == default {
                markers.push("default");
            }
            if Some(version.as_str()) == pinned {
                markers.push("pinned");
            }
            if markers.is_empty() {
                version.clone()
            } else {
                format!("{version} ({})", markers.join(", "))
            }
        })
        .collect()
}

/// `fleenup use <version>` — write `settings.toml`'s `default`.
pub fn run_use(ctx: &SelectionContext, version: &str, quiet: bool, color: bool) -> i32 {
    if !validate_version(version) {
        report_error(color, &format!("invalid version name `{version}`"));
        return 2;
    }
    let mut settings = match Settings::load(&ctx.settings_path) {
        Ok(settings) => settings,
        Err(err) => {
            report_error(color, &err.to_string());
            return 2;
        }
    };
    settings.default = Some(version.to_string());
    if let Err(err) = settings.save(&ctx.settings_path) {
        report_error(color, &err.to_string());
        return 2;
    }
    if !quiet {
        println!("default toolchain set to {version}");
    }
    0
}

/// `fleenup pin <version>` — write `fleen-toolchain` in the current directory.
pub fn run_pin(ctx: &SelectionContext, version: &str, quiet: bool, color: bool) -> i32 {
    let path = ctx.cwd.join(PIN_FILE_NAME);
    if let Err(err) = write_pin_file(&path, version) {
        report_error(color, &err.to_string());
        return 2;
    }
    if !quiet {
        println!("pinned {version} in {}", path.display());
    }
    0
}

/// `fleenup list` — installed versions annotated with `default` / `pinned`.
pub fn run_list(ctx: &SelectionContext, quiet: bool, color: bool) -> i32 {
    let installed = match installed_versions(&ctx.toolchains_root) {
        Ok(versions) => versions,
        Err(err) => {
            report_error(color, &format!("cannot list installed toolchains: {err}"));
            return 2;
        }
    };
    let selection = ctx.read_selection_tolerant();
    if !quiet {
        println!("installed toolchains:");
    }
    for line in list_lines(&installed, &selection) {
        println!("{line}");
    }
    0
}

/// `fleenup current` — the effective version and its source. The data line is
/// always printed; `--quiet` has nothing decorative to suppress here.
pub fn run_current(ctx: &SelectionContext, _quiet: bool, color: bool) -> i32 {
    match ctx.resolve() {
        Ok(Some(resolved)) => {
            println!("{} ({})", resolved.version, resolved.source.display());
            0
        }
        Ok(None) => {
            report_error(
                color,
                "no active toolchain: no fleen-toolchain found and no default set; run `fleenup install <version>` and `fleenup use <version>`",
            );
            2
        }
        Err(err) => {
            report_error(color, &err.to_string());
            2
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_root(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir().join(format!("fleenup-{tag}-{}-{nanos}", std::process::id()))
    }

    fn make_ctx(root: &Path) -> SelectionContext {
        SelectionContext {
            cwd: root.join("proj"),
            settings_path: root.join("home").join("settings.toml"),
            toolchains_root: root.join("flint").join("toolchains"),
        }
    }

    #[test]
    fn resolve_prefers_pin_over_default() {
        let root = temp_root("pin-wins");
        let ctx = make_ctx(&root);
        fs::create_dir_all(ctx.settings_path.parent().unwrap()).expect("mkdir home");
        fs::create_dir_all(&ctx.cwd).expect("mkdir proj");
        Settings {
            default: Some("0.0.10".to_string()),
        }
        .save(&ctx.settings_path)
        .expect("save settings");
        write_pin_file(&ctx.cwd.join(PIN_FILE_NAME), "0.0.11").expect("write pin");

        let resolved = ctx.resolve().expect("resolve").expect("effective version");
        assert_eq!(resolved.version, "0.0.11");
        assert_eq!(
            resolved.source,
            VersionSource::Pin {
                file: ctx.cwd.join(PIN_FILE_NAME)
            }
        );
        assert_eq!(resolved.source.label(), "pinned");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn resolve_falls_back_to_default_after_pin_removed() {
        let root = temp_root("fallback");
        let ctx = make_ctx(&root);
        fs::create_dir_all(ctx.settings_path.parent().unwrap()).expect("mkdir home");
        fs::create_dir_all(&ctx.cwd).expect("mkdir proj");
        Settings {
            default: Some("0.0.10".to_string()),
        }
        .save(&ctx.settings_path)
        .expect("save settings");
        let pin = ctx.cwd.join(PIN_FILE_NAME);
        write_pin_file(&pin, "0.0.11").expect("write pin");

        fs::remove_file(&pin).expect("remove pin");
        let resolved = ctx.resolve().expect("resolve").expect("effective version");
        assert_eq!(resolved.version, "0.0.10");
        assert_eq!(resolved.source, VersionSource::Default);
        assert_eq!(resolved.source.display(), "default");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn resolve_without_pin_or_default_has_no_effective_version() {
        let root = temp_root("no-config");
        let ctx = make_ctx(&root);
        assert_eq!(ctx.resolve().expect("resolve"), None);
        assert_eq!(run_current(&ctx, true, false), 2);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn valid_pin_wins_even_when_settings_are_malformed() {
        let root = temp_root("pin-over-bad-settings");
        let ctx = make_ctx(&root);
        fs::create_dir_all(ctx.settings_path.parent().unwrap()).expect("mkdir home");
        fs::create_dir_all(&ctx.cwd).expect("mkdir proj");
        fs::write(&ctx.settings_path, "default 0.0.10\n").expect("malformed settings");
        write_pin_file(&ctx.cwd.join(PIN_FILE_NAME), "0.0.11").expect("write pin");

        let resolved = ctx.resolve().expect("resolve").expect("effective version");
        assert_eq!(resolved.version, "0.0.11");
        // `list` reads both sources and must still surface the bad settings.
        assert!(ctx.read_selection().is_err());
        // but the tolerant read used by `list` still annotates the valid pin.
        let tolerant = ctx.read_selection_tolerant();
        assert_eq!(
            tolerant.pinned.as_ref().map(|p| p.version.clone()),
            Some("0.0.11".to_string())
        );
        assert!(
            tolerant.default.is_none(),
            "broken settings yield no default marker"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn find_pin_walks_up_from_nested_cwd() {
        let root = temp_root("walk-up");
        write_pin_file(&root.join(PIN_FILE_NAME), "0.0.11").expect("write pin");
        let nested = root.join("a").join("b");
        fs::create_dir_all(&nested).expect("mkdir nested");
        assert_eq!(
            find_pin_file(&nested).expect("find"),
            Some(root.join(PIN_FILE_NAME))
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn malformed_nearby_lock_does_not_fall_back_to_parent_or_default() {
        let root = temp_root("malformed-near");
        let ctx = make_ctx(&root);
        fs::create_dir_all(&ctx.cwd).expect("mkdir cwd");
        fs::create_dir_all(ctx.settings_path.parent().unwrap()).expect("mkdir home");
        fs::write(ctx.cwd.join(PIN_FILE_NAME), "0.0.11\n0.0.10\n").expect("write bad pin");
        write_pin_file(&root.join(PIN_FILE_NAME), "0.0.10").expect("write good pin");
        Settings {
            default: Some("0.0.9".to_string()),
        }
        .save(&ctx.settings_path)
        .expect("save settings");

        assert!(ctx.resolve().is_err());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn pin_file_is_one_plain_version_line() {
        let root = temp_root("pin-format");
        let path = root.join(PIN_FILE_NAME);
        write_pin_file(&path, "0.0.11").expect("write pin");
        assert_eq!(fs::read_to_string(&path).expect("read"), "0.0.11\n");
        assert_eq!(
            read_pin_file(&path).expect("read").as_deref(),
            Some("0.0.11")
        );

        for bad in [
            "",
            "0.0.10\n0.0.11\n",
            "../etc/passwd\n",
            "/absolute\n",
            "0.0.11 extra\n",
            "# comment\n",
        ] {
            fs::write(&path, bad).expect("write malformed pin");
            assert!(read_pin_file(&path).is_err(), "accepted {bad:?}");
        }
        assert_eq!(read_pin_file(&root.join("missing")).expect("absent"), None);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn validate_version_blocks_path_traversal_and_junk() {
        for good in ["0.0.11", "0.0.12-rc.1", "1.0.0+meta"] {
            assert!(validate_version(good), "rejected {good}");
        }
        for bad in [
            "",
            "..",
            "../x",
            "a/b",
            "a\\b",
            ".hidden",
            "-flag",
            "1 2",
            "x\ny",
            "nightly",
            "notes",
            "README.md",
        ] {
            assert!(!validate_version(bad), "accepted {bad}");
        }
    }

    #[test]
    fn installed_versions_filters_staging_and_sorts() {
        let root = temp_root("versions");
        for name in ["0.0.11", "0.0.10", ".install-123", "notes"] {
            fs::create_dir_all(root.join(name)).expect("mkdir");
        }
        fs::write(root.join("0.0.9"), b"").expect("write file");
        assert_eq!(
            installed_versions(&root).expect("list"),
            vec!["0.0.10".to_string(), "0.0.11".to_string()]
        );
        assert!(
            installed_versions(&root.join("absent"))
                .expect("missing root")
                .is_empty()
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn list_lines_mark_both_sources() {
        let selection = Selection {
            pinned: Some(Pin {
                version: "0.0.11".to_string(),
                file: PathBuf::from("fleen-toolchain"),
            }),
            default: Some("0.0.10".to_string()),
        };
        let installed = vec![
            "0.0.10".to_string(),
            "0.0.11".to_string(),
            "0.0.9".to_string(),
        ];
        assert_eq!(
            list_lines(&installed, &selection),
            vec![
                "0.0.10 (default)".to_string(),
                "0.0.11 (pinned)".to_string(),
                "0.0.9".to_string(),
            ]
        );

        let both = Selection {
            pinned: Some(Pin {
                version: "0.0.11".to_string(),
                file: PathBuf::from("fleen-toolchain"),
            }),
            default: Some("0.0.11".to_string()),
        };
        assert_eq!(
            list_lines(&["0.0.11".to_string()], &both),
            vec!["0.0.11 (default, pinned)".to_string()]
        );
        assert_eq!(list_lines(&[], &selection), vec!["(none)".to_string()]);
    }

    #[test]
    fn use_and_pin_write_expected_files() {
        let root = temp_root("commands");
        let ctx = make_ctx(&root);
        assert_eq!(run_use(&ctx, "0.0.10", true, false), 0);
        assert_eq!(
            Settings::load(&ctx.settings_path)
                .expect("load")
                .default
                .as_deref(),
            Some("0.0.10")
        );
        assert_eq!(run_pin(&ctx, "0.0.11", true, false), 0);
        assert_eq!(
            fs::read_to_string(ctx.cwd.join(PIN_FILE_NAME)).expect("read pin"),
            "0.0.11\n"
        );
        assert_eq!(run_use(&ctx, "../evil", true, false), 2);
        assert_eq!(run_pin(&ctx, "../evil", true, false), 2);
        assert_eq!(run_current(&ctx, true, false), 0);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn list_still_lists_versions_when_the_pin_is_malformed() {
        let root = temp_root("list-tolerant");
        let ctx = make_ctx(&root);
        // A valid installed version so `list` has something to enumerate.
        fs::create_dir_all(ctx.toolchains_root.join("0.0.11")).expect("mkdir toolchain");
        // A malformed pin in the project cwd: it must not block listing.
        fs::create_dir_all(&ctx.cwd).expect("mkdir proj");
        fs::write(ctx.cwd.join(PIN_FILE_NAME), "0.0.11\n0.0.10\n").expect("write bad pin");
        // `run_list` tolerates the broken pin and still lists the installed version.
        assert_eq!(run_list(&ctx, false, false), 0);
        let _ = fs::remove_dir_all(&root);
    }
}
