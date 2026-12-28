//! Standalone e2e matrix for `fleen-run` (0.1.2 S-T08).
//!
//! Complements `cli.rs` (flag/mode unit-level CLI contracts) by running the
//! shared `tests/e2e/valid/standalone_*.fln` fixtures and the `shape_*` invalid
//! fixtures through the real `fleen-run` binary, and tying `--embedded` output
//! to the `.expected` pin of `EMBEDDED_SOURCE`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

const RUN: &str = env!("CARGO_BIN_EXE_fleen-run");

fn run_run(args: &[&str]) -> (i32, String, String) {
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

fn repo_path(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(rel)
}

fn e2e_dir(sub: &str) -> PathBuf {
    repo_path("tests/e2e").join(sub)
}

fn normalize_lf(s: &str) -> String {
    s.replace("\r\n", "\n").replace('\r', "\n")
}

fn unique_dir(tag: &str) -> PathBuf {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("fleen-run-st08-{tag}-{}-{n}", std::process::id()))
}

fn standalone_valid_fixtures() -> Vec<PathBuf> {
    let dir = e2e_dir("valid");
    let mut files: Vec<PathBuf> = fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("read {}: {e}", dir.display()))
        .map(|entry| entry.expect("dir entry").path())
        .filter(|path| {
            path.extension().is_some_and(|ext| ext == "fln")
                && path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.starts_with("standalone_"))
        })
        .collect();
    files.sort();
    files
}

#[test]
fn standalone_valid_fixtures_match_expected_stdout() {
    let fixtures = standalone_valid_fixtures();
    assert!(
        fixtures.len() >= 3,
        "expected at least 3 standalone_*.fln fixtures in tests/e2e/valid, found {fixtures:?}"
    );

    for fixture in fixtures {
        let expected_path = fixture.with_extension("expected");
        let expected = normalize_lf(
            &fs::read_to_string(&expected_path)
                .unwrap_or_else(|e| panic!("read {}: {e}", expected_path.display())),
        );
        let fixture_str = fixture.to_string_lossy().into_owned();

        let (code, stdout, stderr) = run_run(&["--no-color", &fixture_str]);
        assert_eq!(
            code,
            0,
            "{}: expected exit 0 (stderr: {stderr})",
            fixture.display()
        );
        assert_eq!(
            stderr,
            "",
            "{}: unexpected stderr: {stderr}",
            fixture.display()
        );
        assert_eq!(
            normalize_lf(&stdout),
            expected,
            "{}: stdout mismatch",
            fixture.display()
        );
    }
}

#[test]
fn embedded_binary_stdout_matches_embedded_source_expected_pin() {
    let source_path = Path::new(env!("CARGO_MANIFEST_DIR")).join(fleen_run::EMBEDDED_SOURCE);
    let expected_path = source_path.with_extension("expected");
    let expected = normalize_lf(
        &fs::read_to_string(&expected_path)
            .unwrap_or_else(|e| panic!("read {}: {e}", expected_path.display())),
    );

    // Copy only the binary into a clean tree, run with cleared env and an
    // isolated TMPDIR: no `.fln` source is reachable via cwd or env.
    let root = unique_dir("embedded-pin");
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
    assert_eq!(String::from_utf8_lossy(&output.stdout), expected);
    assert_eq!(String::from_utf8_lossy(&output.stderr), "");
    assert_eq!(
        fs::read_dir(&tmp).unwrap().count(),
        0,
        "embedded unpack temp dir must be cleaned up"
    );

    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn standalone_os_args_fixture_receives_program_args() {
    let fixture = e2e_dir("valid").join("standalone_os_args.fln");
    let fixture_str = fixture.to_string_lossy().into_owned();

    let (code, stdout, stderr) =
        run_run(&["--no-color", &fixture_str, "--", "alpha", "beta", "gamma"]);
    assert_eq!(code, 0, "args run failed: {stderr}");
    assert_eq!(stdout, "argc=3\nalpha\nbeta\ngamma\n");
    assert_eq!(stderr, "");
}

#[test]
fn standalone_invalid_shape_fixtures_fail_with_expected_errors() {
    for name in ["shape_dup", "shape_missing_conform", "shape_unknown_method"] {
        let base = e2e_dir("invalid").join(name);
        let fln = base.with_extension("fln");
        let fln_str = fln.to_string_lossy().into_owned();
        let expected_exit: i32 = fs::read_to_string(base.with_extension("exit"))
            .expect("read .exit")
            .trim()
            .parse()
            .expect("parse .exit");
        let needle = normalize_lf(
            fs::read_to_string(base.with_extension("stderr"))
                .expect("read .stderr")
                .trim(),
        );

        let (code, _stdout, stderr) = run_run(&["--no-color", &fln_str]);
        assert_eq!(code, expected_exit, "{name}: exit code (stderr: {stderr})");
        assert!(
            stderr.contains(&needle),
            "{name}: stderr {stderr:?} does not contain {needle:?}"
        );
    }
}

#[test]
fn embedded_temp_dir_keeps_base_and_preexisting_entries() {
    let base = unique_dir("keep-base");
    fs::create_dir_all(base.join("keep_subdir")).unwrap();
    fs::write(base.join("keep.txt"), b"sentinel").unwrap();
    fs::write(base.join("keep_subdir/inner.txt"), b"inner").unwrap();
    let base_str = base.to_string_lossy().into_owned();

    let expected_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(fleen_run::EMBEDDED_SOURCE)
        .with_extension("expected");
    let expected =
        normalize_lf(&fs::read_to_string(&expected_path).expect("read embedded expected"));

    let (code, stdout, stderr) = run_run(&["--embedded", "--temp-dir", &base_str]);
    assert_eq!(code, 0, "embedded run failed: {stderr}");
    assert_eq!(stdout, expected);
    assert_eq!(stderr, "");

    assert_eq!(
        fs::read(base.join("keep.txt")).unwrap(),
        b"sentinel",
        "pre-existing file must survive cleanup"
    );
    assert_eq!(
        fs::read(base.join("keep_subdir/inner.txt")).unwrap(),
        b"inner",
        "pre-existing subdirectory must survive cleanup"
    );
    assert_eq!(
        fs::read_dir(&base).unwrap().count(),
        2,
        "no unpack subdirectories may remain in base"
    );

    fs::remove_dir_all(&base).unwrap();
}
