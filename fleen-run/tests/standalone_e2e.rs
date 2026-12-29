//! Standalone e2e matrix for `fleen-run` (0.1.2 S-T08).
//!
//! Complements `cli.rs` (flag/mode integration-level CLI contracts) by running
//! the shared `tests/e2e/valid/standalone_*.fln` fixtures and the `shape_*`
//! invalid fixtures through the real `fleen-run` binary, and tying `--embedded`
//! output to the `.expected` pin of `EMBEDDED_SOURCE`.

mod common;

use common::{repo_path, run_cli, unique_dir};
use std::fs;
use std::path::{Path, PathBuf};

fn e2e_dir(sub: &str) -> PathBuf {
    repo_path("tests/e2e").join(sub)
}

fn normalize_lf(s: &str) -> String {
    s.replace("\r\n", "\n").replace('\r', "\n")
}

fn read_expected(path: &Path) -> String {
    let text = fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    normalize_lf(&text)
}

fn embedded_expected_stdout() -> String {
    let expected_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(fleen_run::EMBEDDED_SOURCE)
        .with_extension("expected");
    read_expected(&expected_path)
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
        let expected = read_expected(&fixture.with_extension("expected"));
        let fixture_str = fixture.to_string_lossy().into_owned();

        let (code, stdout, stderr) = run_cli(&["--no-color", &fixture_str]);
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
    assert_eq!(
        common::run_embedded_isolated("embedded-pin"),
        embedded_expected_stdout()
    );
}

#[test]
fn standalone_os_args_fixture_receives_program_args() {
    let fixture = e2e_dir("valid").join("standalone_os_args.fln");
    let fixture_str = fixture.to_string_lossy().into_owned();

    let (code, stdout, stderr) =
        run_cli(&["--no-color", &fixture_str, "--", "alpha", "beta", "gamma"]);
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

        let (code, _stdout, stderr) = run_cli(&["--no-color", &fln_str]);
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

    let expected = embedded_expected_stdout();

    let (code, stdout, stderr) = run_cli(&["--embedded", "--temp-dir", &base_str]);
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
