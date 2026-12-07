//! `fleenup self uninstall` (T11, D7) — PATH anchor rollback and manager cleanup.
//!
//! This is the D7 counterpart of the `fleenup-init.sh` / `fleenup-init.ps1`
//! bootstrap: the bootstrap appends an anchor-delimited PATH block to a shell
//! profile (after backing it up); this command removes exactly that block
//! again, from every profile the bootstrap may have touched, and deletes the
//! manager artifacts (manager binary, shim binary, four shim entry points).
//!
//! Boundaries (D2/D8): installed toolchains, `settings.toml`, project pins and
//! the cached release index are **not** touched — `self update` and
//! `self uninstall` only own the manager installation itself.
//!
//! Everything up to the actual writes is injectable (`user_home`, `now`) so
//! unit tests never touch the real home directory or process time.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::report_error;
use crate::settings::FleenupHome;
use crate::shim::{TOOL_NAMES, tool_file_name};
#[cfg(windows)]
use crate::update::PENDING_UPDATE_MARKER;

/// D7 anchor delimiters. These must stay byte-for-byte identical to the
/// constants in `website/public/fleenup-init.sh`; the contract test at the
/// bottom of this module reads that script to guard the pairing.
pub const ANCHOR_START: &str = "# >>> fleenup >>>";
pub const ANCHOR_END: &str = "# <<< fleenup <<<";

/// Base name of the shim binary (the `fleenup` manager name lives in
/// `crate::update::MANAGER_BINARY`).
const SHIM_BINARY: &str = "fleenup-shim";

/// Compile-time copy of the shell side of the anchor contract (D7), used by
/// the contract test to keep both languages byte-for-byte in sync.
#[cfg(test)]
const INIT_SH: &str = include_str!("../../website/public/fleenup-init.sh");

/// Errors from a self-uninstall. Kept as data so the CLI can map them to
/// exit codes: state-class failures (a malformed anchor block) exit 1, IO
/// failures exit 2 (usage-class problems never reach this command).

#[derive(Debug, PartialEq, Eq)]
pub enum UninstallError {
    /// IO problem (exit code 2).
    Io(String),
    /// A profile carries a start anchor without a matching end anchor, or a
    /// nested start anchor (exit code 1). The profile is never written.
    Malformed(String),
}

impl UninstallError {
    fn exit_code(&self) -> i32 {
        match self {
            Self::Io(_) => 2,
            Self::Malformed(_) => 1,
        }
    }
}

/// A planned, validated profile rewrite. Nothing is written until every
/// candidate has been read and validated.
#[derive(Debug, PartialEq, Eq)]
pub struct ProfileChange {
    pub path: PathBuf,
    pub original: String,
    pub rewritten: String,
    pub backup: PathBuf,
}

/// What the command actually removed, for the status line and tests.
#[derive(Debug, PartialEq, Eq, Default)]
pub struct UninstallSummary {
    pub profiles_cleaned: usize,
    pub manager_removed: bool,
    pub shim_binary_removed: bool,
    pub shim_entries_removed: usize,
}

/// Remove every anchor-delimited block from `text`, preserving all content
/// before and after each block (and the original line-ending style).
///
/// Returns the rewritten text and the number of blocks removed. An unmatched
/// or nested start anchor is an error: a corrupt profile must never be
/// rewritten on a guess. Stray end anchors without a start are left alone as
/// ordinary user content.
pub fn remove_anchor_blocks(text: &str) -> Result<(String, usize), UninstallError> {
    let mut out = String::with_capacity(text.len());
    let mut in_block = false;
    let mut removed = 0;
    for line in text.split_inclusive('\n') {
        let bare = line.trim_end_matches('\n').trim_end_matches('\r');
        if !in_block {
            if bare == ANCHOR_START {
                in_block = true;
            } else {
                out.push_str(line);
            }
        } else if bare == ANCHOR_END {
            in_block = false;
            removed += 1;
        } else if bare == ANCHOR_START {
            return Err(UninstallError::Malformed(
                "nested anchor start inside a PATH block".to_string(),
            ));
        }
        // Any other line inside the block belongs to the block and is dropped.
    }
    if in_block {
        return Err(UninstallError::Malformed(
            "PATH anchor start without a matching end".to_string(),
        ));
    }
    Ok((out, removed))
}

/// Profiles the bootstrap may write, in a fixed order. The user home is
/// injected so tests can use a scratch directory.
pub fn profile_candidates(user_home: &Path) -> Vec<PathBuf> {
    vec![
        user_home.join(".zshrc"),
        user_home.join(".bashrc"),
        user_home.join(".profile"),
        user_home.join(".config/fish/conf.d/fleenup.fish"),
    ]
}

/// Compact timestamp for backup names, matching T09's
/// `~/.fleenup-backup-<YYYYMMDDHHMMSS>-<profile>` scheme without pulling in a
/// date crate. Howard Hinnant's `civil_from_days` on the Unix epoch.
fn compact_timestamp(now: SystemTime) -> String {
    let secs = now.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() as i64;
    let days = secs.div_euclid(86_400);
    let sod = secs.rem_euclid(86_400);
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    format!(
        "{year:04}{m:02}{d:02}{:02}{:02}{:02}",
        sod / 3600,
        (sod % 3600) / 60,
        sod % 60
    )
}

/// Backup path for one profile, under the user home (same scheme as T09).
fn backup_path(user_home: &Path, profile: &Path, now: SystemTime) -> PathBuf {
    let name = profile.file_name().unwrap_or_default().to_string_lossy();
    user_home.join(format!(
        ".fleenup-backup-{}-{}",
        compact_timestamp(now),
        name
    ))
}

/// Validate every candidate profile and plan its rewrite. No file is read
/// from the real home by this function — `user_home` is injected.
pub fn plan_profile_cleanup(
    user_home: &Path,
    now: SystemTime,
) -> Result<Vec<ProfileChange>, UninstallError> {
    let mut changes = Vec::new();
    for path in profile_candidates(user_home) {
        let text = match fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => {
                return Err(UninstallError::Io(format!(
                    "cannot read {}: {e}",
                    path.display()
                )));
            }
        };
        if !text.contains(ANCHOR_START) {
            continue;
        }
        let (rewritten, removed) = remove_anchor_blocks(&text).map_err(|e| match e {
            UninstallError::Malformed(msg) => {
                UninstallError::Malformed(format!("{}: {msg}", path.display()))
            }
            other => other,
        })?;
        if removed == 0 {
            continue;
        }
        changes.push(ProfileChange {
            path: path.clone(),
            original: text,
            rewritten,
            backup: backup_path(user_home, &path, now),
        });
    }
    Ok(changes)
}

/// Back up and rewrite the planned profiles. Backups are written first, so a
/// failed rewrite never destroys the original content.
pub fn apply_profile_cleanup(changes: &[ProfileChange]) -> Result<(), UninstallError> {
    for change in changes {
        fs::write(&change.backup, &change.original).map_err(|e| {
            UninstallError::Io(format!("cannot back up {}: {e}", change.path.display()))
        })?;
        fs::write(&change.path, &change.rewritten).map_err(|e| {
            UninstallError::Io(format!("cannot rewrite {}: {e}", change.path.display()))
        })?;
    }
    Ok(())
}

/// Platform file name for a manager/shim binary (`fleenup.exe` on Windows).
///
/// Mirrors `crate::update::manager_binary_name` and `crate::shim::tool_file_name`
/// for a base name plus the `.exe` suffix; shared so the e2e tests can reuse
/// the same naming instead of mirroring it by hand.
pub fn binary_file_name(base: &str) -> String {
    #[cfg(windows)]
    {
        format!("{base}.exe")
    }
    #[cfg(not(windows))]
    {
        base.to_string()
    }
}

/// How one binary was dealt with during removal.
#[derive(Debug, PartialEq, Eq)]
enum BinaryRemoval {
    Absent,
    Removed,
    /// A running Windows `.exe` was renamed aside with a `.old` suffix and
    /// must be swept on the next start (the D8 pending-cleanup marker).
    #[cfg(windows)]
    Staged,
}

/// Delete a regular file without following symlinks (a shim entry may be a
/// symlink; only the link itself is removed).
fn remove_file_if_exists(path: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(_) => {
            fs::remove_file(path)?;
            Ok(true)
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

/// Remove one manager/shim binary. On Windows a running `.exe` cannot be
/// deleted, so fall back to a rename-aside registered for the next-start
/// sweep (`sweep_pending_update` already clears `<name>.old` from `bin`).
fn remove_binary(path: &Path) -> io::Result<BinaryRemoval> {
    let meta = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(BinaryRemoval::Absent),
        Err(e) => return Err(e),
    };
    #[cfg(windows)]
    {
        if !meta.is_file() {
            return Ok(BinaryRemoval::Removed);
        }
        match fs::remove_file(path) {
            Ok(()) => Ok(BinaryRemoval::Removed),
            Err(_) => {
                let mut old = path.as_os_str().to_os_string();
                old.push(".old");
                let old = PathBuf::from(old);
                let _ = fs::remove_file(&old);
                fs::rename(path, &old)?;
                Ok(BinaryRemoval::Staged)
            }
        }
    }
    #[cfg(not(windows))]
    {
        if meta.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::IsADirectory,
                format!("{} is a directory", path.display()),
            ));
        }
        fs::remove_file(path)?;
        Ok(BinaryRemoval::Removed)
    }
}

/// Delete the manager binary, shim binary and the four shim entry points
/// under `fleenup_home`. Nothing under `$FLINT_HOME` is touched (D2).
pub fn remove_manager_artifacts(fleenup_home: &Path) -> io::Result<UninstallSummary> {
    let bin = fleenup_home.join("bin");
    let shims_dir = fleenup_home.join("shims");
    #[cfg(windows)]
    let mut staged: Vec<String> = Vec::new();
    let mut summary = UninstallSummary::default();

    for base in [crate::update::MANAGER_BINARY, SHIM_BINARY] {
        let path = bin.join(binary_file_name(base));
        match remove_binary(&path)? {
            BinaryRemoval::Absent => {}
            BinaryRemoval::Removed => summary_flag(&mut summary, base),
            #[cfg(windows)]
            BinaryRemoval::Staged => {
                staged.push(binary_file_name(base));
                summary_flag(&mut summary, base);
            }
        }
    }

    for tool in TOOL_NAMES {
        let entry = shims_dir.join(tool_file_name(tool));
        if remove_file_if_exists(&entry)? {
            summary.shim_entries_removed += 1;
        }
        #[cfg(windows)]
        {
            // T10's `.cmd` wrapper re-invokes the sibling `.exe`; it is part
            // of the shim entry and goes away with it.
            let cmd = shims_dir.join(format!("{tool}.cmd"));
            let _ = remove_file_if_exists(&cmd)?;
        }
    }

    #[cfg(windows)]
    if !staged.is_empty() {
        let marker = bin.join(PENDING_UPDATE_MARKER);
        let mut lines = fs::read_to_string(&marker).unwrap_or_default();
        for name in staged {
            if !lines.lines().any(|line| line == name) {
                lines.push_str(&name);
                lines.push('\n');
            }
        }
        fs::write(marker, lines)?;
    }
    Ok(summary)
}

fn summary_flag(summary: &mut UninstallSummary, base: &str) {
    if base == crate::update::MANAGER_BINARY {
        summary.manager_removed = true;
    } else {
        summary.shim_binary_removed = true;
    }
}

/// Full self-uninstall over injected paths. Validate all profiles before
/// writing any of them, then clean profiles, then remove manager artifacts.
pub fn self_uninstall_at(
    manager_home: &Path,
    user_home: &Path,
    now: SystemTime,
) -> Result<UninstallSummary, UninstallError> {
    let changes = plan_profile_cleanup(user_home, now)?;
    apply_profile_cleanup(&changes)?;
    let mut summary = remove_manager_artifacts(manager_home)
        .map_err(|e| UninstallError::Io(format!("cannot remove manager artifacts: {e}")))?;
    summary.profiles_cleaned = changes.len();
    Ok(summary)
}

/// Resolve the real user home (`$HOME` > `$USERPROFILE`). Unlike
/// `FleenupHome`, a missing home is an error here: profiles have no relative
/// fallback and writing to a stray `.fleenup` would be unsafe.
fn resolve_user_home() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}

/// Top-level `fleenup self uninstall` command. Returns the exit code.
pub fn run_self_uninstall(quiet: bool, color: bool) -> i32 {
    let manager_home = FleenupHome::from_env();
    let Some(user_home) = resolve_user_home() else {
        report_error(color, "cannot resolve user home directory");
        return 2;
    };
    let now = SystemTime::now();
    match self_uninstall_at(&manager_home.home, &user_home, now) {
        Ok(summary) => {
            if !quiet {
                println!(
                    "fleenup removed: {} profile(s) cleaned, {} shim entr{} removed",
                    summary.profiles_cleaned,
                    summary.shim_entries_removed,
                    if summary.shim_entries_removed == 1 {
                        "y"
                    } else {
                        "ies"
                    }
                );
                println!("installed toolchains were left untouched");
            }
            0
        }
        Err(err) => {
            let code = err.exit_code();
            let message = match err {
                UninstallError::Io(msg) | UninstallError::Malformed(msg) => msg,
            };
            report_error(color, &message);
            code
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::temp_root;
    use std::time::Duration;

    const BLOCK: &str = concat!(
        "# >>> fleenup >>>\n",
        "export PATH=\"$HOME/.fleenup/shims:$HOME/.fleenup/bin:$PATH\"\n",
        "# <<< fleenup <<<\n",
    );

    fn write(profile: &Path, text: &str) {
        if let Some(parent) = profile.parent() {
            fs::create_dir_all(parent).expect("parent");
        }
        fs::write(profile, text).expect("write profile");
    }

    #[test]
    fn anchor_contract_matches_the_bootstrap_script() {
        assert!(
            INIT_SH.contains(&format!("PATH_ANCHOR_START='{ANCHOR_START}'")),
            "the shell script must use Rust's start anchor verbatim"
        );
        assert!(
            INIT_SH.contains(&format!("PATH_ANCHOR_END='{ANCHOR_END}'")),
            "the shell script must use Rust's end anchor verbatim"
        );
        assert!(
            INIT_SH.contains(r#"export PATH="$HOME/.fleenup/shims:$HOME/.fleenup/bin:$PATH""#),
            "the canonical D7 PATH line must stay in the bootstrap"
        );
    }

    #[test]
    fn removes_one_block_and_preserves_surrounding_content() {
        let input = format!("BEFORE\n{BLOCK}AFTER\n");
        let (out, removed) = remove_anchor_blocks(&input).expect("remove");
        assert_eq!(removed, 1);
        assert_eq!(out, "BEFORE\nAFTER\n");
    }

    #[test]
    fn removes_every_content_variant_and_all_blocks() {
        let fish = "# >>> fleenup >>>\nfish_add_path /tmp/h/shims /tmp/h/bin\n# <<< fleenup <<<\n";
        let custom =
            "# >>> fleenup >>>\nexport PATH=\"/tmp/h/shims:/tmp/h/bin:$PATH\"\n# <<< fleenup <<<\n";
        let input = format!("{BLOCK}{fish}KEEP\n{custom}");
        let (out, removed) = remove_anchor_blocks(&input).expect("remove");
        assert_eq!(removed, 3);
        assert_eq!(out, "KEEP\n");
    }

    #[test]
    fn no_anchor_leaves_text_unchanged() {
        let input = "PATH=/usr/bin\n# >>> not fleenup >>>\n";
        let (out, removed) = remove_anchor_blocks(input).expect("remove");
        assert_eq!(removed, 0);
        assert_eq!(out, input);
    }

    #[test]
    fn corrupt_anchor_is_an_error_and_yields_no_partial_output() {
        let err = remove_anchor_blocks("BEFORE\n# >>> fleenup >>>\nexport PATH=x\n").unwrap_err();
        assert!(matches!(err, UninstallError::Malformed(_)));
        let err = remove_anchor_blocks("# >>> fleenup >>>\n# >>> fleenup >>>\n# <<< fleenup <<<\n")
            .unwrap_err();
        assert!(matches!(err, UninstallError::Malformed(_)));
    }

    #[test]
    fn handles_crlf_and_missing_final_newline() {
        let input = "# >>> fleenup >>>\r\nexport PATH=x\r\n# <<< fleenup <<<".to_string();
        let (out, removed) = remove_anchor_blocks(&input).expect("remove");
        assert_eq!(removed, 1);
        assert_eq!(out, "");
    }

    #[test]
    fn profiles_cover_all_bootstrap_targets() {
        let home = temp_root("profiles");
        let names: Vec<String> = profile_candidates(&home)
            .iter()
            .map(|p| {
                p.strip_prefix(&home)
                    .unwrap()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        assert_eq!(
            names,
            vec![
                ".zshrc".to_string(),
                ".bashrc".to_string(),
                ".profile".to_string(),
                ".config/fish/conf.d/fleenup.fish".to_string(),
            ]
        );
    }

    #[test]
    fn compact_timestamp_is_utc_yyyymmddhhmmss() {
        assert_eq!(compact_timestamp(UNIX_EPOCH), "19700101000000");
        let some_day = UNIX_EPOCH + Duration::from_secs(1_767_000_000);
        assert_eq!(compact_timestamp(some_day), "20251229092000");
    }

    #[test]
    fn cleanup_removes_anchors_from_every_profile_and_backs_up() {
        let root = temp_root("selfuninstall");
        let home = root.join("home");
        let manager = root.join("manager");
        let now = UNIX_EPOCH + Duration::from_secs(1_767_000_000);
        write(&home.join(".bashrc"), &format!("ORIGINAL\n{BLOCK}TAIL\n"));
        write(
            &home.join(".config/fish/conf.d/fleenup.fish"),
            "# >>> fleenup >>>\nfish_add_path /x/shims /x/bin\n# <<< fleenup <<<\n",
        );
        write(&home.join(".zshrc"), "UNTUCHED\n");

        let summary = self_uninstall_at(&manager, &home, now).expect("uninstall");
        assert_eq!(summary.profiles_cleaned, 2);
        assert_eq!(
            fs::read_to_string(home.join(".bashrc")).unwrap(),
            "ORIGINAL\nTAIL\n"
        );
        assert!(
            !fs::read_to_string(home.join(".config/fish/conf.d/fleenup.fish"))
                .unwrap()
                .contains(ANCHOR_START)
        );
        assert_eq!(
            fs::read_to_string(home.join(".zshrc")).unwrap(),
            "UNTUCHED\n"
        );
        assert_eq!(
            fs::read_to_string(home.join(".fleenup-backup-20251229092000-.bashrc")).unwrap(),
            format!("ORIGINAL\n{BLOCK}TAIL\n")
        );
        assert!(
            home.join(".fleenup-backup-20251229092000-fleenup.fish")
                .exists()
        );
    }

    #[test]
    fn cleanup_deletes_only_manager_artifacts_and_is_idempotent() {
        let root = temp_root("selfartifacts");
        let home = root.join("home");
        let manager = root.join("manager");
        let bin = manager.join("bin");
        let shims = manager.join("shims");
        fs::create_dir_all(&bin).expect("bin");
        fs::create_dir_all(&shims).expect("shims");
        write(
            &bin.join(binary_file_name(crate::update::MANAGER_BINARY)),
            "manager",
        );
        write(&bin.join(binary_file_name(SHIM_BINARY)), "shim");
        for tool in TOOL_NAMES {
            write(&shims.join(tool_file_name(tool)), "entry");
        }
        #[cfg(windows)]
        for tool in TOOL_NAMES {
            write(&shims.join(format!("{tool}.cmd")), "wrapper");
        }
        // Boundary: a toolchain, settings and the cached index stay put.
        let toolchain = root
            .join("flint")
            .join("toolchains")
            .join("0.0.11")
            .join("bin");
        write(&toolchain.join("fleen-vm"), "toolchain");
        write(&manager.join("settings.toml"), "default = \"0.0.11\"\n");
        write(&manager.join("releases.json"), "{}");

        let first = self_uninstall_at(&manager, &home, UNIX_EPOCH).expect("first");
        assert!(first.manager_removed);
        assert!(first.shim_binary_removed);
        assert_eq!(first.shim_entries_removed, TOOL_NAMES.len());
        assert!(
            !bin.join(binary_file_name(crate::update::MANAGER_BINARY))
                .exists()
        );
        assert!(!bin.join(binary_file_name(SHIM_BINARY)).exists());
        for tool in TOOL_NAMES {
            assert!(!shims.join(tool_file_name(tool)).exists());
        }
        assert!(toolchain.join("fleen-vm").exists());
        assert!(manager.join("settings.toml").exists());
        assert!(manager.join("releases.json").exists());

        let second = self_uninstall_at(&manager, &home, UNIX_EPOCH).expect("second");
        assert_eq!(second.profiles_cleaned, 0);
        assert!(!second.manager_removed);
        assert!(!second.shim_binary_removed);
        assert_eq!(second.shim_entries_removed, 0);
    }

    #[test]
    fn malformed_profile_blocks_everything() {
        let root = temp_root("selfmalformed");
        let home = root.join("home");
        let manager = root.join("manager");
        let bin = manager.join("bin");
        fs::create_dir_all(&bin).expect("bin");
        write(
            &bin.join(binary_file_name(crate::update::MANAGER_BINARY)),
            "manager",
        );
        write(&home.join(".bashrc"), "# >>> fleenup >>>\nexport PATH=x\n");

        let err = self_uninstall_at(&manager, &home, UNIX_EPOCH).unwrap_err();
        assert!(matches!(err, UninstallError::Malformed(_)));
        assert!(
            fs::read_to_string(home.join(".bashrc"))
                .unwrap()
                .contains(ANCHOR_START)
        );
        assert!(
            bin.join(binary_file_name(crate::update::MANAGER_BINARY))
                .exists()
        );
    }
}
