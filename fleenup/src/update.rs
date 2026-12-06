//! `update` / `self update` commands (T08, D8).
//!
//! Two separate concerns (D8):
//! - `fleenup update [version]` — upgrade the Fleen **toolchain** bundle. A
//!   missing argument upgrades to the latest published version; naming a
//!   version reinstalls/repairs it. This is a thin re-entry into the T04
//!   install path: the same download → SHA256 → std-version → link steps.
//! - `fleenup self update` — replace the **manager binary**
//!   (`$FLEENUP_HOME/bin/fleenup`) only. It never touches
//!   `$FLINT_HOME/toolchains`, the default, or any `fleen-toolchain` pin, so
//!   the installed set and pinned resolution are unchanged (the T08
//!   acceptance). The binary is swapped by a rename of a freshly downloaded,
//!   SHA256-verified copy; a failure leaves the running binary intact. On
//!   Windows, where a running `.exe` cannot be deleted, the old binary is
//!   renamed aside and the next invocation sweeps it (the pending-cleanup
//!   marker D8 names `fleenup.pending-update`).

use std::fs;
use std::path::{Path, PathBuf};

use crate::install::{
    self, TargetEntry, detect_target, find_version, parse_releases_json, verify_sha256,
};
use crate::report_error;
use crate::settings::FleenupHome;

/// Base name of the manager binary (`fleenup`; `fleenup.exe` on Windows).
pub const MANAGER_BINARY: &str = "fleenup";

/// Marker left beside a replaced Windows binary whose old copy could not be
/// deleted while it was running. The next manager start sweeps it (D8).
pub const PENDING_UPDATE_MARKER: &str = "fleenup.pending-update";

/// Installed manager binary file name: `.exe` suffix on Windows.
fn manager_binary_name() -> &'static str {
    #[cfg(windows)]
    {
        "fleenup.exe"
    }
    #[cfg(not(windows))]
    {
        MANAGER_BINARY
    }
}

/// Resolve the manager binary path under an injected home. Injectable so the
/// unit tests never touch the real `~/.fleenup`.
fn manager_binary_at(home: &FleenupHome) -> PathBuf {
    home.home.join("bin").join(manager_binary_name())
}

/// A manager artifact may be a plain binary OR an archive bundle
/// (`fleenup-<v>-<target>.tar.gz` / `.zip`, T01/D6); extraction finds the
/// `fleenup` / `fleenup.exe` binary inside.
fn is_archive_name(file: &str) -> bool {
    file.ends_with(".tar.gz") || file.ends_with(".tgz") || file.ends_with(".zip")
}

/// Find a `fleenup` / `fleenup.exe` binary anywhere under `dir`.
fn find_manager_binary(dir: &Path) -> Option<PathBuf> {
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = fs::read_dir(&d) else { continue };
        for entry in rd.flatten() {
            let p = entry.path();
            if p.is_dir() {
                stack.push(p);
            } else if let Some(name) = p.file_name().and_then(|s| s.to_str())
                && (name == MANAGER_BINARY || name == "fleenup.exe")
            {
                return Some(p);
            }
        }
    }
    None
}

/// The version the running manager was built as. `--version` on the CLI
/// reports the same value; `self update` compares it against the index.
pub fn current_manager_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Sweep any pending Windows self-update cleanup (D8). Best-effort: a file
/// locked by a still-running invocation is simply retried on the next start.
pub fn sweep_pending_update(home: &FleenupHome) {
    let bin = home.home.join("bin");
    let marker = bin.join(PENDING_UPDATE_MARKER);
    let Ok(entries) = fs::read_to_string(&marker) else {
        return;
    };
    for name in entries.lines() {
        let name = name.trim();
        // Only sweep plain sibling `*.old` names inside `bin`; never a path
        // that could escape the directory.
        if name.is_empty()
            || name == "."
            || name == ".."
            || name.contains('/')
            || name.contains('\\')
        {
            continue;
        }
        let old = bin.join(format!("{name}.old"));
        let _ = fs::remove_file(&old);
    }
    let _ = fs::remove_file(&marker);
}

/// `fleenup update [version]`: upgrade / reinstall the toolchain bundle.
/// Delegates to the T04 install path (`None` = latest); unlike `install`, an
/// already-installed version is **reinstalled/repaired** (D8: "带参数重装修复
/// 指定版本"), preserving any existing install on failure. Returns exit code.
pub fn run_update(version: Option<String>, quiet: bool, color: bool) -> i32 {
    install::run_install_replacing(version, quiet, color)
}

/// Outcome of a `self update` attempt.
#[derive(Debug, PartialEq, Eq)]
pub enum SelfUpdateOutcome {
    /// The manager binary was replaced with `version`.
    Updated(String),
    /// Already running `version`; nothing to do.
    AlreadyCurrent(String),
}

/// Errors surfaced by [`self_update`]. Kept as data (not exit codes) so the
/// caller reports each with the right code and message.
#[derive(Debug)]
pub enum SelfUpdateError {
    /// IO / usage problem (exit code 2).
    Io(String),
    /// The manager could not be updated (exit code 1).
    Update(String),
}

/// One self-update step over an injected home. `download_dir` and `index_text`
/// are injected so the pure logic is testable without the real home; the
/// actual download is behind the `download` closure (production calls the
/// `curl` helper, tests copy a stub), matching the codebase's pure-and-
/// injectable convention (see `shim::plan`). The toolchain state
/// (`$FLINT_HOME/toolchains`, the default, the pins) is never read or written
/// here — that is the whole point of D8's boundary.
pub fn self_update(
    home: &FleenupHome,
    index_text: &str,
    download_dir: &Path,
    mut download: impl FnMut(&TargetEntry, &Path) -> Result<(), SelfUpdateError>,
) -> Result<SelfUpdateOutcome, SelfUpdateError> {
    let index = parse_releases_json(index_text).map_err(SelfUpdateError::Io)?;
    let target =
        detect_target().ok_or_else(|| SelfUpdateError::Io("unsupported platform".to_string()))?;
    let version = index.latest.clone();
    let entry = find_version(&index, &version)
        .ok_or_else(|| SelfUpdateError::Update(format!("unknown version {version}")))?;

    // The manager artifact is the fleenup-packaging bullet of T01. Until it is
    // published there is nothing to download, so the command reports
    // "not yet available" rather than pretending to succeed (D6: facts come
    // from the repo; the manager never hardcodes a version).
    let manager = entry.manager.as_ref().ok_or_else(|| {
        SelfUpdateError::Update(format!(
            "manager artifact for {version} is not published yet"
        ))
    })?;

    if manager.target != target {
        return Err(SelfUpdateError::Update(format!(
            "no manager artifact for {version} on {target}"
        )));
    }

    if version == current_manager_version() {
        return Ok(SelfUpdateOutcome::AlreadyCurrent(version));
    }

    let bin = home.home.join("bin");
    fs::create_dir_all(&bin)
        .map_err(|e| SelfUpdateError::Io(format!("cannot create {}: {e}", bin.display())))?;
    fs::create_dir_all(download_dir)
        .map_err(|e| SelfUpdateError::Io(format!("cannot create download directory: {e}")))?;

    // Download `manager.file`; sanitize to a bare file name inside scratch.
    let artifact_name = Path::new(&manager.file)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(&manager.file);
    let artifact = download_dir.join(artifact_name);
    download(manager, &artifact)?;
    match verify_sha256(&artifact, &manager.sha256) {
        Ok(true) => {}
        Ok(false) => {
            return Err(SelfUpdateError::Update(
                "sha256 mismatch; the running binary was left unchanged".to_string(),
            ));
        }
        Err(e) => {
            return Err(SelfUpdateError::Update(format!(
                "cannot compute sha256: {e}"
            )));
        }
    }

    // The manager artifact may be a plain binary or an archive bundle; locate
    // the `fleenup` / `fleenup.exe` binary to install.
    let new_binary = if is_archive_name(&manager.file) {
        let extract_dir = download_dir.join("manager-extract");
        let _ = fs::remove_dir_all(&extract_dir);
        let ok = if manager.file.ends_with(".zip") {
            install::extract_zip(&artifact, &extract_dir)
        } else {
            install::extract_tar_strip(&artifact, &extract_dir, false)
        };
        if !ok {
            return Err(SelfUpdateError::Update(format!(
                "cannot extract manager artifact '{}'",
                manager.file
            )));
        }
        find_manager_binary(&extract_dir).ok_or_else(|| {
            SelfUpdateError::Update(format!(
                "manager artifact '{}' contains no '{}' binary",
                manager.file,
                manager_binary_name()
            ))
        })?
    } else {
        artifact.clone()
    };

    let live = manager_binary_at(home);
    // Swap by rename: download-verify first, then replace. A failure before
    // this point left the running binary intact.
    let bin_name = manager_binary_name();
    let old = bin.join(format!("{bin_name}.old"));
    let marker_path = bin.join(PENDING_UPDATE_MARKER);
    let mut staged_old = false;
    if cfg!(windows) {
        // A running .exe cannot be deleted; move it aside and mark it for a
        // next-start sweep (D8 pending-cleanup).
        let _ = fs::remove_file(&old);
        if live.exists() {
            fs::rename(&live, &old).map_err(|e| {
                SelfUpdateError::Update(format!("cannot stage running binary: {e}"))
            })?;
            let _ = fs::write(&marker_path, format!("{bin_name}\n"));
            staged_old = true;
        }
    }
    match fs::rename(&new_binary, &live) {
        Ok(()) => {}
        Err(e) => {
            // The swap failed: restore the aside old binary and clear the
            // marker so a failure leaves the running binary intact (Windows).
            if staged_old {
                let _ = fs::rename(&old, &live);
                let _ = fs::remove_file(&marker_path);
            }
            return Err(SelfUpdateError::Update(format!(
                "cannot install new binary: {e}"
            )));
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&live)
            .map(|m| m.permissions())
            .map_err(|e| SelfUpdateError::Update(format!("cannot stat new binary: {e}")))?;
        perms.set_mode(0o755);
        fs::set_permissions(&live, perms)
            .map_err(|e| SelfUpdateError::Update(format!("cannot set exec bit: {e}")))?;
    }

    Ok(SelfUpdateOutcome::Updated(version))
}

/// Production download step: fetch `entry.url` to `dest`, sharing the T04
/// `install::download_to` `curl` transport.
fn download_via_curl(entry: &TargetEntry, dest: &Path) -> Result<(), SelfUpdateError> {
    install::download_to(&entry.url, dest).map_err(SelfUpdateError::Update)
}

/// Top-level `fleenup self update` command. Reads the release index and drives
/// [`self_update`]. `color` is pre-resolved (see `fleenup::color_enabled`);
/// pending Windows cleanup is swept once per process in `main`. Returns exit
/// code. `color` mirrors the rest of the CLI (`no_color` + `NO_COLOR`).
pub fn run_self_update(quiet: bool, color: bool) -> i32 {
    let home = FleenupHome::from_env();
    let index_text = match fs::read_to_string(install::env_releases_path()) {
        Ok(t) => t,
        Err(e) => {
            report_error(color, &format!("cannot read releases index: {e}"));
            return 2; // IO error
        }
    };
    let scratch = home.home.join(".self-update");
    let result = self_update(&home, &index_text, &scratch, download_via_curl);
    match result {
        Ok(SelfUpdateOutcome::AlreadyCurrent(v)) => {
            if !quiet {
                println!("fleenup {v} is already up to date");
            }
            0
        }
        Ok(SelfUpdateOutcome::Updated(v)) => {
            if !quiet {
                println!("updated fleenup to {v}; the running process is the old binary");
            }
            0
        }
        Err(SelfUpdateError::Io(msg)) => {
            report_error(color, &msg);
            2
        }
        Err(SelfUpdateError::Update(msg)) => {
            report_error(color, &msg);
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::FleenupHome;
    use crate::testutil::temp_root;
    use std::io::Write;
    use std::process::Command;

    /// The detected target, so test indexes carry a matching `manager` entry.
    fn this_target() -> String {
        detect_target()
            .expect("test runs on a supported platform")
            .to_string()
    }

    /// An index whose latest version publishes a manager artifact for the
    /// current platform, targeting `version`.
    fn manager_index(version: &str) -> String {
        format!(
            r#"{{"latest": "{v}", "versions": [{{"version": "{v}", "targets": [], "manager": {{"target": "{t}", "file": "fleenup", "url": "https://example.test/fleenup", "sha256": "PLACEHOLDER"}}}}]}}"#,
            v = version,
            t = this_target(),
        )
    }

    /// Write `content` to `path` and return its real sha256 hex.
    fn stage(path: &Path, content: &[u8]) -> String {
        let mut f = fs::File::create(path).expect("create file");
        f.write_all(content).expect("write file");
        let out = Command::new("sha256sum")
            .arg(path)
            .output()
            .expect("run sha256sum");
        String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .next()
            .expect("hash output")
            .to_string()
    }

    #[test]
    fn self_update_replaces_manager_binary_only() {
        let root = temp_root("selfupdate");
        let home = FleenupHome { home: root.clone() };
        let bin = root.join("bin");
        fs::create_dir_all(&bin).expect("bin");
        let version = "9.9.9"; // != CARGO_PKG_VERSION so it updates

        let mut index = manager_index(version);
        let dl = root.join("dl");
        fs::create_dir_all(&dl).expect("dl");
        // Stage a stub artifact and put its real hash into the index.
        let stub = dl.join("artifact");
        let hash = stage(&stub, b"new manager binary");
        index = index.replace("PLACEHOLDER", &hash);

        // Pre-seed toolchain state + a pin + a default; self update must not
        // touch any of it (D8: "不改动已安装工具链、不切换默认版本、不触碰项目锁定").
        let flint = root.join("flint");
        let toolchains = flint.join("toolchains").join("0.0.11");
        fs::create_dir_all(&toolchains).expect("toolchain");
        fs::write(toolchains.join("marker"), b"keep").expect("marker");
        let settings = root.join("settings.toml");
        fs::write(&settings, "default = \"0.0.11\"\n").expect("settings");
        let project = root.join("proj");
        fs::create_dir_all(&project).expect("proj");
        let pin = project.join("fleen-toolchain");
        fs::write(&pin, "0.0.11\n").expect("pin");

        let out = self_update(&home, &index, &dl, |entry, dest| {
            fs::copy(&stub, dest).map_err(|e| SelfUpdateError::Update(format!("copy: {e}")))?;
            let _ = entry;
            Ok(())
        })
        .expect("update");

        assert_eq!(out, SelfUpdateOutcome::Updated(version.to_string()));
        // The manager binary is the stub we downloaded.
        let live = manager_binary_at(&home);
        assert_eq!(fs::read(&live).unwrap(), b"new manager binary");
        // Toolchain set, default, and pin unchanged (D8 acceptance).
        assert_eq!(
            fs::read_to_string(toolchains.join("marker")).unwrap(),
            "keep"
        );
        assert_eq!(
            fs::read_to_string(&settings).unwrap(),
            "default = \"0.0.11\"\n"
        );
        assert_eq!(fs::read_to_string(&pin).unwrap(), "0.0.11\n");
        let names: Vec<String> = fs::read_dir(flint.join("toolchains"))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, vec!["0.0.11".to_string()]);
    }

    #[test]
    fn self_update_is_noop_when_already_current() {
        let root = temp_root("selfcurrent");
        let home = FleenupHome { home: root.clone() };
        let dl = root.join("dl");
        fs::create_dir_all(&dl).expect("dl");
        let index = manager_index(current_manager_version());

        let mut called = false;
        let out = self_update(&home, &index, &dl, |_, _| {
            called = true;
            Ok(())
        })
        .expect("update");

        assert_eq!(
            out,
            SelfUpdateOutcome::AlreadyCurrent(current_manager_version().to_string())
        );
        assert!(!called, "download must not run when already current");
        assert!(!root.join("bin").join(MANAGER_BINARY).exists());
    }

    #[test]
    fn self_update_errors_when_no_manager_artifact() {
        let root = temp_root("selfnomanager");
        let home = FleenupHome { home: root.clone() };
        let dl = root.join("dl");
        fs::create_dir_all(&dl).expect("dl");
        // Latest version publishes toolchain targets but no `manager` field.
        let index = format!(
            r#"{{"latest": "1.2.3", "versions": [{{"version": "1.2.3", "targets": [{{"target": "{t}", "file": "f.tar.gz", "url": "u", "sha256": "s"}}]}}]}}"#,
            t = this_target(),
        );

        let err = self_update(&home, &index, &dl, |_, _| unreachable!()).expect_err("should error");
        match err {
            SelfUpdateError::Update(msg) => {
                assert!(msg.contains("not published yet"), "{msg}");
            }
            other => panic!("expected Update error, got {other:?}"),
        }
        // Nothing was written under the home.
        assert!(!root.join("bin").exists());
    }

    #[test]
    fn self_update_rejects_sha256_mismatch() {
        let root = temp_root("selfhash");
        let home = FleenupHome { home: root.clone() };
        let bin = root.join("bin");
        fs::create_dir_all(&bin).expect("bin");
        // Pre-existing live binary must survive a failed swap.
        fs::write(bin.join(MANAGER_BINARY), b"old live binary").expect("live");

        let dl = root.join("dl");
        fs::create_dir_all(&dl).expect("dl");
        // Index demands a hash the downloaded stub will not match.
        let index = manager_index("9.9.9").replace("PLACEHOLDER", "deadbeef");

        let out = self_update(&home, &index, &dl, |entry, dest| {
            let _ = entry;
            fs::write(dest, b"tampered")
                .map_err(|e| SelfUpdateError::Update(format!("write: {e}")))?;
            Ok(())
        });

        assert!(matches!(out, Err(SelfUpdateError::Update(_))));
        // The running binary is intact.
        assert_eq!(
            fs::read(bin.join(MANAGER_BINARY)).unwrap(),
            b"old live binary"
        );
    }

    #[test]
    fn sweep_pending_update_removes_marker_and_old_binary() {
        let root = temp_root("selfsweep");
        let home = FleenupHome { home: root.clone() };
        let bin = root.join("bin");
        fs::create_dir_all(&bin).expect("bin");
        fs::write(bin.join("fleenup.old"), b"stale").expect("old");
        fs::write(
            bin.join(PENDING_UPDATE_MARKER),
            format!("{MANAGER_BINARY}\n"),
        )
        .expect("marker");

        sweep_pending_update(&home);

        assert!(!bin.join("fleenup.old").exists());
        assert!(!bin.join(PENDING_UPDATE_MARKER).exists());
    }

    #[test]
    fn manager_artifact_archive_name_is_not_rejected_upfront() {
        // A `fleenup-<v>-<target>.tar.gz` manager bundle (T01/D6) is no longer
        // rejected as "not a plain binary"; it proceeds to download/extract
        // and only fails later if no `fleenup` binary is found inside.
        assert!(is_archive_name("fleenup-1.2.3-x86_64-linux-gnu.tar.gz"));
        assert!(is_archive_name("fleenup-1.2.3-x86_64-windows.zip"));
        assert!(!is_archive_name("fleenup"));
        assert!(!is_archive_name("fleenup.exe"));
    }

    #[test]
    fn find_manager_binary_locates_fleenup_inside_tree() {
        let root = temp_root("selffind");
        let nested = root.join("fleenup-1.2.3-x86_64-linux-gnu").join("bin");
        fs::create_dir_all(&nested).expect("mkdir");
        fs::write(nested.join(MANAGER_BINARY), b"bin").expect("write");
        let found = find_manager_binary(&root).expect("found");
        assert!(found.ends_with(MANAGER_BINARY));
    }
}
