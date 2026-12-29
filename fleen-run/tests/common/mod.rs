//! Shared helpers for `fleen-run` binary-driven integration tests (`cli.rs`
//! and `standalone_e2e.rs`). Cargo compiles `common/` as a module, not a
//! standalone test target.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

const RUN: &str = env!("CARGO_BIN_EXE_fleen-run");

pub fn run_cli(args: &[&str]) -> (i32, String, String) {
    let output = Command::new(RUN)
        .args(args)
        .env_remove("NO_COLOR")
        .output()
        .unwrap_or_else(|e| panic!("spawn {RUN}: {e}"));
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

pub fn repo_path(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(rel)
}

pub fn unique_dir(tag: &str) -> PathBuf {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("fleen-run-test-{tag}-{}-{n}", std::process::id()))
}

/// Copy only the binary into an isolated tree (no `.fln` source in cwd or the
/// binary's directory, env cleared except `TMPDIR`), run `--embedded`, assert
/// exit 0 / empty stderr / full cleanup, and return stdout.
pub fn run_embedded_isolated(tag: &str) -> String {
    let root = unique_dir(tag);
    let cwd = root.join("cwd");
    let tmp = root.join("tmp");
    let bin_dir = root.join("bin");
    fs::create_dir_all(&cwd).unwrap();
    fs::create_dir_all(&tmp).unwrap();
    fs::create_dir_all(&bin_dir).unwrap();

    let copied_bin = bin_dir.join("fleen-run");
    fs::copy(RUN, &copied_bin).expect("copy fleen-run binary");

    let output = Command::new(&copied_bin)
        .arg("--embedded")
        .current_dir(&cwd)
        .env_clear()
        .env("TMPDIR", &tmp)
        .output()
        .unwrap_or_else(|e| panic!("spawn {}: {e}", copied_bin.display()));

    assert_eq!(
        output.status.code(),
        Some(0),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&output.stderr), "");
    assert_eq!(
        fs::read_dir(&tmp).unwrap().count(),
        0,
        "default temp unpack must clean up under TMPDIR"
    );
    assert_eq!(
        fs::read_dir(&cwd).unwrap().count(),
        0,
        "cwd must stay empty"
    );

    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    fs::remove_dir_all(&root).unwrap();
    stdout
}
