//! CLI integration tests for `fleen-run` (0.1.2 S-T05).
//!
//! Drives the real binary to lock the one-step compile → verify → execute
//! contract and the exit-code convention shared with `fleen-vm`:
//! 0 success, 1 compile/verify/runtime failure, 2 usage/IO error.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const RUN: &str = env!("CARGO_BIN_EXE_fleen-run");

fn run_cli(args: &[&str]) -> (i32, String, String) {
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
