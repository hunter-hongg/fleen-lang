//! T11 acceptance against the real `fleenup self uninstall` binary.
//!
//! The unit tests in `self_uninstall` cover the injectable logic; this test
//! drives the CLI with `FLEENUP_HOME` / `HOME` redirected to scratch dirs and
//! asserts the user-visible contract: the anchor block disappears, a backup
//! remains, manager artifacts are removed and installed toolchains survive.

use fleenup::self_uninstall::binary_file_name;
use fleenup::shim::tool_file_name;
use fleenup::testutil::temp_root;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const ANCHOR_START: &str = "# >>> fleenup >>>";
const ANCHOR_END: &str = "# <<< fleenup <<<";

fn write(path: &Path, text: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("parent");
    }
    fs::write(path, text).expect("write");
}

/// Mirror the manager/shim binary naming the command removes on this target.
/// (`self_uninstall::binary_file_name` is the shared source of truth.)
fn bin_name(base: &str) -> String {
    binary_file_name(base)
}

/// Mirror the shim entry naming (`shim::tool_file_name`).
fn shim_name(tool: &str) -> String {
    tool_file_name(tool)
}

fn uninstall(root: &Path) -> std::process::Output {
    let home = root.join("manager");
    let user = root.join("user");
    Command::new(env!("CARGO_BIN_EXE_fleenup"))
        .args(["--quiet", "--no-color", "self", "uninstall"])
        .env("FLEENUP_HOME", &home)
        .env("HOME", &user)
        .env_remove("FLEENUP_NO_MODIFY_PATH")
        .env_remove("NO_COLOR")
        .output()
        .expect("run fleenup self uninstall")
}

#[test]
fn cli_self_uninstall_removes_anchor_and_backs_up_profile() {
    let root = temp_root("selfuninstall-cli");
    let home = root.join("manager");
    let user = root.join("user");
    let bin = home.join("bin");
    let shims = home.join("shims");
    let block = format!(
        "{ANCHOR_START}\nexport PATH=\"$HOME/.fleenup/shims:$HOME/.fleenup/bin:$PATH\"\n{ANCHOR_END}\n"
    );
    write(&user.join(".bashrc"), &format!("ORIGINAL\n{block}TAIL\n"));
    write(&bin.join(bin_name("fleenup")), "manager");
    write(&bin.join(bin_name("fleenup-shim")), "shim");
    for tool in ["fleen-vm", "fleen-compiler", "fleen-verify", "flint-cli"] {
        write(&shims.join(shim_name(tool)), "entry");
    }
    // A toolchain under FLINT_HOME must survive (D2/D8 boundary).
    let toolchain = root.join("flint").join("toolchains").join("0.0.11");
    write(&toolchain.join("marker"), "keep");

    let out = uninstall(&root);
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        fs::read_to_string(user.join(".bashrc")).unwrap(),
        "ORIGINAL\nTAIL\n"
    );
    let backups: Vec<PathBuf> = fs::read_dir(&user)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(".fleenup-backup-"))
        })
        .collect();
    assert_eq!(backups.len(), 1, "exactly one backup must remain");
    assert_eq!(
        fs::read_to_string(&backups[0]).unwrap(),
        format!("ORIGINAL\n{block}TAIL\n")
    );
    assert!(!bin.join(bin_name("fleenup")).exists());
    assert!(!bin.join(bin_name("fleenup-shim")).exists());
    assert!(!shims.join(shim_name("fleen-vm")).exists());
    assert_eq!(
        fs::read_to_string(toolchain.join("marker")).unwrap(),
        "keep"
    );
    // A second run is a no-op that still exits 0.
    let again = uninstall(&root);
    assert!(again.status.success(), "second run must be idempotent");
    assert_eq!(
        fs::read_to_string(user.join(".bashrc")).unwrap(),
        "ORIGINAL\nTAIL\n"
    );
}

#[test]
fn cli_self_uninstall_rejects_a_corrupt_anchor_without_deleting_the_manager() {
    let root = temp_root("selfuninstall-cli-bad");
    let home = root.join("manager");
    let user = root.join("user");
    write(
        &user.join(".bashrc"),
        &format!("BEFORE\n{ANCHOR_START}\nexport PATH=x\n"),
    );
    write(&home.join("bin").join(bin_name("fleenup")), "manager");

    let out = uninstall(&root);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        fs::read_to_string(user.join(".bashrc"))
            .unwrap()
            .contains(ANCHOR_START)
    );
    assert!(home.join("bin").join(bin_name("fleenup")).exists());
}
