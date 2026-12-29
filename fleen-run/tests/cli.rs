//! CLI integration tests for `fleen-run` (0.1.2 S-T05/S-T07).
//!
//! Drives the real binary to lock both the `.fln` one-step compile → verify →
//! execute contract and `--embedded` unpack → verify → execute cleanup, plus
//! the exit-code convention shared with `fleen-vm`:
//! 0 success, 1 compile/verify/runtime failure, 2 usage/IO error.

mod common;

use common::{repo_path, run_cli, unique_dir};
use std::fs;
use std::path::PathBuf;

fn temp_fln(name: &str, source: &str) -> PathBuf {
    let path =
        std::env::temp_dir().join(format!("fleen-run-cli-{}-{name}.fln", std::process::id()));
    fs::write(&path, source).unwrap_or_else(|e| panic!("write {}: {e}", path.display()));
    path
}

#[test]
fn hello_world_example_prints_hello_world() {
    let path = repo_path("examples/0.1.2/hello.fln");
    let path_str = path.to_string_lossy().into_owned();

    let (code, stdout, stderr) = run_cli(&[&path_str]);
    assert_eq!(code, 0, "expected exit 0, stderr: {stderr}");
    assert_eq!(stdout, "Hello, world!\n");
    assert_eq!(stderr, "");
}

#[test]
fn repo_hello_example_runs_cleanly() {
    let path = repo_path("examples/0.0.1/hello.fln");
    let path_str = path.to_string_lossy().into_owned();
    let (code, _stdout, stderr) = run_cli(&[&path_str]);
    assert_eq!(
        code, 0,
        "expected examples/0.0.1/hello.fln to exit 0: {stderr}"
    );
    assert_eq!(stderr, "");
}

#[test]
fn nontrivial_loop_and_shape_program_executes() {
    // Self-contained (S-T05 does not depend on the S-T08 e2e fixture).
    let input = temp_fln(
        "loop_shape",
        "import std.io;\n\
         import std.str;\n\
         shape Show { func show(self): string; }\n\
         conform int Show { func show(self): string = std.str.from_int(self); }\n\
         func main() {\n\
             i = 1;\n\
             sum = 0;\n\
             while i <= 5 {\n\
                 sum = sum + i;\n\
                 i = i + 1;\n\
             }\n\
             std.io.println(sum.show());\n\
         }\n",
    );
    let input_str = input.to_string_lossy().into_owned();

    let (code, stdout, stderr) = run_cli(&[&input_str]);
    assert_eq!(code, 0, "expected loop+shape program to exit 0: {stderr}");
    assert_eq!(stdout, "15\n");

    let _ = fs::remove_file(&input);
}

#[test]
fn quiet_flag_suppresses_program_stdout() {
    let input = temp_fln(
        "quiet",
        "import std.io;\nfunc main() { std.io.println(\"seven\"); }\n",
    );
    let input_str = input.to_string_lossy().into_owned();

    let (code, stdout, stderr) = run_cli(&["--quiet", &input_str]);
    assert_eq!(code, 0, "quiet run failed: {stderr}");
    assert_eq!(stdout, "", "--quiet should suppress program stdout");

    let (code, stdout, stderr) = run_cli(&[&input_str]);
    assert_eq!(code, 0, "normal run failed: {stderr}");
    assert_eq!(stdout, "seven\n");

    let _ = fs::remove_file(&input);
}

#[test]
fn program_args_after_double_dash_reach_program() {
    let input = temp_fln(
        "args",
        "import std.io; import std.os; func main() { args = std.os.args(); std.io.println(args[0]); }\n",
    );
    let input_str = input.to_string_lossy().into_owned();

    let (code, stdout, stderr) = run_cli(&[&input_str, "--", "alpha"]);
    assert_eq!(code, 0, "args run failed: {stderr}");
    assert_eq!(stdout, "alpha\n");

    let (code, _stdout, _stderr) = run_cli(&[&input_str, "alpha"]);
    assert_eq!(code, 2, "program args without -- must exit 2");

    let _ = fs::remove_file(&input);
}

#[test]
fn std_os_exit_passes_code_through_without_stderr() {
    let path = repo_path("tests/e2e/invalid/std_os_exit.fln");
    let path_str = path.to_string_lossy().into_owned();
    let (code, _stdout, stderr) = run_cli(&[&path_str]);
    assert_eq!(code, 3, "std.os.exit(3) must exit 3");
    assert_eq!(stderr, "");
}

#[test]
fn no_color_strips_ansi_from_runtime_diagnostics() {
    let input = temp_fln("color", "func main() { x = 1; y = x / 0; }\n");
    let input_str = input.to_string_lossy().into_owned();

    let (plain_code, _plain_out, plain_err) = run_cli(&["--no-color", &input_str]);
    let (color_code, _color_out, color_err) = run_cli(&[&input_str]);
    assert_eq!(plain_code, 1);
    assert_eq!(color_code, 1);
    assert!(
        !plain_err.contains("\x1b["),
        "--no-color stderr must not contain ANSI: {plain_err:?}"
    );
    assert_ne!(plain_err, color_err, "expected ANSI color by default");

    let _ = fs::remove_file(&input);
}

#[test]
fn compile_error_exits_1() {
    let input = temp_fln("bad_compile", "func main( {\n");
    let input_str = input.to_string_lossy().into_owned();
    let (code, _stdout, stderr) = run_cli(&["--no-color", &input_str]);
    assert_eq!(code, 1, "compile failure should exit 1, stderr: {stderr}");
    assert!(stderr.contains("Compile error"), "stderr: {stderr}");
    let _ = fs::remove_file(&input);
}

#[test]
fn runtime_error_exits_1_and_reports() {
    let input = temp_fln("bad_runtime", "func main() { x = 1; y = x / 0; }\n");
    let input_str = input.to_string_lossy().into_owned();
    let (code, _stdout, stderr) = run_cli(&["--no-color", &input_str]);
    assert_eq!(code, 1, "runtime failure should exit 1, stderr: {stderr}");
    assert!(!stderr.is_empty(), "expected runtime diagnostic on stderr");
    let _ = fs::remove_file(&input);
}

#[test]
fn missing_file_exits_2() {
    let missing = temp_fln("does_not_exist_12345", "");
    let _ = fs::remove_file(&missing);
    let missing_str = missing.to_string_lossy().into_owned();
    let (code, _stdout, _stderr) = run_cli(&[&missing_str]);
    assert_eq!(code, 2, "missing input file should exit 2");
}

#[test]
fn non_fln_input_exits_2() {
    let txt = std::env::temp_dir().join(format!("fleen-run-{}.txt", std::process::id()));
    fs::write(&txt, "func main() {}").unwrap();
    let txt_str = txt.to_string_lossy().into_owned();
    let (code, _stdout, _stderr) = run_cli(&[&txt_str]);
    assert_eq!(code, 2, "non-.fln input should exit 2");
    let _ = fs::remove_file(&txt);
}

#[test]
fn embedded_copied_binary_runs_in_isolated_dir_without_source_files() {
    assert_eq!(common::run_embedded_isolated("isolated"), "15\n");
}

// Together with the binary unit tests (payload written and executed from
// `base`) and `embedded_temp_dir_creation_failure_exits_2` (unpack fails when
// `--temp-dir` is unusable), this pins `--temp-dir` usage and cleanup.
#[test]
fn embedded_temp_dir_override_is_used_and_cleaned_up() {
    let base = unique_dir("override");
    fs::create_dir_all(&base).unwrap();
    let base_str = base.to_string_lossy().into_owned();

    let (code, stdout, stderr) = run_cli(&["--embedded", "--temp-dir", &base_str]);
    assert_eq!(code, 0, "embedded --temp-dir run failed: {stderr}");
    assert_eq!(stdout, "15\n");
    assert_eq!(stderr, "");

    let entries: Vec<_> = fs::read_dir(&base)
        .expect("base dir must still exist after cleanup")
        .map(|e| e.unwrap().path())
        .collect();
    assert!(
        entries.is_empty(),
        "unpack dir must clean up after execution, leftover: {entries:?}"
    );

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn embedded_temp_dir_override_works_with_quiet() {
    let base = unique_dir("quiet");
    fs::create_dir_all(&base).unwrap();
    let base_str = base.to_string_lossy().into_owned();

    let (code, stdout, stderr) = run_cli(&["--embedded", "--quiet", "--temp-dir", &base_str]);
    assert_eq!(code, 0, "embedded quiet run failed: {stderr}");
    assert_eq!(stdout, "", "--quiet must suppress embedded program stdout");
    assert_eq!(
        fs::read_dir(&base).unwrap().count(),
        0,
        "no temp leftovers after quiet run"
    );

    let _ = fs::remove_dir_all(&base);
}

#[test]
fn embedded_temp_dir_creation_failure_exits_2() {
    // A regular file cannot serve as the parent of the unpack subdirectory.
    let blocker = unique_dir("blocker").with_extension("file");
    fs::write(&blocker, b"not a directory").unwrap();
    let blocker_str = blocker.to_string_lossy().into_owned();

    let (code, _stdout, stderr) =
        run_cli(&["--embedded", "--no-color", "--temp-dir", &blocker_str]);
    assert_eq!(code, 2, "unwritable temp dir must exit 2, stderr: {stderr}");
    assert!(!stderr.is_empty(), "expected IO error diagnostic on stderr");
    assert_eq!(fs::read(&blocker).unwrap(), b"not a directory");

    let _ = fs::remove_file(&blocker);
}

#[test]
fn embedded_cli_rejects_ambiguous_or_missing_mode() {
    // S-T05 contract: bare `fleen-run` without <file.fln> still exits 2.
    let (code, _stdout, _stderr) = run_cli(&[]);
    assert_eq!(code, 2, "no args without --embedded must exit 2");

    let base = unique_dir("cli-guard");
    let base_str = base.to_string_lossy().into_owned();
    let path = repo_path("examples/0.1.2/hello.fln");
    let path_str = path.to_string_lossy().into_owned();

    for args in [
        &["--embedded", path_str.as_str()][..],
        &["--temp-dir", base_str.as_str()][..],
        &["--temp-dir", base_str.as_str(), path_str.as_str()][..],
    ] {
        let (code, _stdout, _stderr) = run_cli(args);
        assert_eq!(code, 2, "expected usage exit 2 for {args:?}");
    }
    assert!(
        !base.exists(),
        "rejected --temp-dir must not create the base directory"
    );
}
