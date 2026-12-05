//! T07 — verify that fleenup's `std` compat link is actually consumed by
//! `fleen-compiler`'s existing tier-2 resolver, and that the shim's
//! `FLINT_STD_PATH` injection is a working second insurance when the link is
//! broken (D5). The compiler stays zero-intrusion: it only appears as a
//! dev-dependency of this integration test, never in fleenup's production
//! dependency graph.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use fleen_compiler::std_resolver::{
    COMPILER_VERSION, FLINT_HOME, FLINT_STD_PATH, ResolveError, StdResolver, StdSource,
    VERSION_FILE,
};
use fleenup::install::{
    compat_std_link_at, create_compat_link_at, remove_compat_link_at, remove_toolchain_at,
    toolchain_dir_at,
};
use fleenup::resolve::SelectionContext;
use fleenup::settings::Settings;
use fleenup::shim;
use fleenup::testutil::temp_root;

/// `StdResolver` reads process-wide env vars; serialize tests that mutate them.
static ENV_LOCK: Mutex<()> = Mutex::new(());

struct EnvGuard {
    var: &'static str,
    old: Option<String>,
}

impl EnvGuard {
    fn set(var: &'static str, value: String) -> Self {
        let old = std::env::var_os(var).map(|v| v.to_string_lossy().into_owned());
        // SAFETY: every env-mutating test holds ENV_LOCK, and Drop restores the
        // previous value before the lock is released.
        unsafe {
            std::env::set_var(var, value);
        }
        Self { var, old }
    }

    fn remove(var: &'static str) -> Self {
        let old = std::env::var_os(var).map(|v| v.to_string_lossy().into_owned());
        // SAFETY: same invariants as `set`.
        unsafe {
            std::env::remove_var(var);
        }
        Self { var, old }
    }
}

impl Drop for EnvGuard {
    fn drop(&mut self) {
        // SAFETY: same invariants as `set`.
        unsafe {
            match &self.old {
                Some(value) => std::env::set_var(self.var, value),
                None => std::env::remove_var(self.var),
            }
        }
    }
}

/// Lay out a minimal installed toolchain (bin stub + versioned std) under an
/// injected home; no fleenup command downloads anything in these tests.
fn install_toolchain(home: &Path, version: &str) -> PathBuf {
    let root = toolchain_dir_at(home, version);
    fs::create_dir_all(root.join("bin")).expect("mkdir bin");
    fs::create_dir_all(root.join("std")).expect("mkdir std");
    fs::write(root.join("std").join(VERSION_FILE), version).expect("write VERSION");
    fs::write(root.join("std").join("mod.fln"), "").expect("write mod.fln");
    let mut binary = root.join("bin").join(shim::tool_file_name("fleen-vm"));
    if cfg!(windows) {
        binary.set_extension("exe");
    }
    fs::write(binary, b"fake tool").expect("write binary stub");
    root
}

fn set_home(home: &Path) -> EnvGuard {
    EnvGuard::set(FLINT_HOME, home.to_string_lossy().into_owned())
}

/// The version string must differ from the compiler's, or the mismatch test
/// would not actually exercise the hard-error path.
fn mismatched_version() -> String {
    let bad = format!("{COMPILER_VERSION}-mismatch");
    assert_ne!(bad, COMPILER_VERSION);
    bad
}

#[test]
fn compat_link_satisfies_compiler_tier2_resolution() {
    let _lock = ENV_LOCK.lock().unwrap();
    let root = temp_root("t07-tier2");
    let home = root.join("flint");
    install_toolchain(&home, COMPILER_VERSION);
    create_compat_link_at(&home, COMPILER_VERSION).expect("create compat link");

    let _home = set_home(&home);
    let _path = EnvGuard::remove(FLINT_STD_PATH);

    let source = StdResolver::from_compiler_version()
        .resolve()
        .expect("tier-2 must resolve");
    assert_eq!(
        source,
        StdSource::FlintHome(compat_std_link_at(&home, COMPILER_VERSION)),
        "the compiler's second layer must hit fleenup's compat link"
    );
    assert_eq!(
        fs::read_to_string(source.path().expect("path").join(VERSION_FILE)).expect("read VERSION"),
        COMPILER_VERSION
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn mismatched_std_behind_compat_link_is_a_hard_error() {
    let _lock = ENV_LOCK.lock().unwrap();
    let root = temp_root("t07-mismatch");
    let home = root.join("flint");
    let toolchain = install_toolchain(&home, COMPILER_VERSION);
    let bad = mismatched_version();
    fs::write(toolchain.join("std").join(VERSION_FILE), &bad).expect("write bad VERSION");
    create_compat_link_at(&home, COMPILER_VERSION).expect("create compat link");

    let _home = set_home(&home);
    let _path = EnvGuard::remove(FLINT_STD_PATH);

    let err = StdResolver::from_compiler_version()
        .resolve()
        .expect_err("mismatch must not fall through to embedded");
    match err {
        ResolveError::VersionMismatch {
            external,
            compiler,
            source,
        } => {
            assert_eq!(external, bad);
            assert_eq!(compiler, COMPILER_VERSION);
            assert_eq!(
                source,
                StdSource::FlintHome(compat_std_link_at(&home, COMPILER_VERSION))
            );
        }
        other => panic!("expected VersionMismatch, got {other:?}"),
    }
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn broken_compat_link_still_resolves_via_shim_injection() {
    let _lock = ENV_LOCK.lock().unwrap();
    let root = temp_root("t07-fallback");
    let home = root.join("flint");
    let toolchain = install_toolchain(&home, COMPILER_VERSION);
    create_compat_link_at(&home, COMPILER_VERSION).expect("create compat link");
    remove_compat_link_at(&home, COMPILER_VERSION).expect("break the link");
    assert!(!compat_std_link_at(&home, COMPILER_VERSION).exists());

    // The shim's plan is the single source of the injected FLINT_STD_PATH: it
    // must point at the toolchain's own std, not the (now broken) compat link.
    let settings_path = root.join("fleenup-home").join("settings.toml");
    fs::create_dir_all(settings_path.parent().unwrap()).expect("mkdir settings dir");
    Settings {
        default: Some(COMPILER_VERSION.to_string()),
    }
    .save(&settings_path)
    .expect("save settings");
    let ctx = SelectionContext {
        cwd: root.join("proj"),
        settings_path,
        toolchains_root: home.join("toolchains"),
    };
    fs::create_dir_all(&ctx.cwd).expect("mkdir proj");
    let plan = shim::plan(&ctx, "fleen-vm").expect("plan");
    assert_eq!(plan.std_path, toolchain.join("std"));
    let cmd = shim::build_command(&plan, &[]);
    let injected = cmd
        .get_envs()
        .find(|(key, _)| key.to_str() == Some(FLINT_STD_PATH))
        .and_then(|(_, value)| value)
        .expect("shim must inject FLINT_STD_PATH")
        .to_string_lossy()
        .into_owned();

    let _home = set_home(&home);
    let _path = EnvGuard::remove(FLINT_STD_PATH);
    assert_eq!(
        StdResolver::from_compiler_version()
            .resolve()
            .expect("embedded fallback"),
        StdSource::Embedded,
        "without the link and without injection, versioned std is not selected"
    );

    drop(_path);
    let _injected = EnvGuard::set(FLINT_STD_PATH, injected);
    let source = StdResolver::from_compiler_version()
        .resolve()
        .expect("injection must rescue resolution");
    assert_eq!(source, StdSource::EnvVar(toolchain.join("std")));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn uninstall_removes_the_link_so_tier2_no_longer_hits() {
    let _lock = ENV_LOCK.lock().unwrap();
    let root = temp_root("t07-uninstall");
    let home = root.join("flint");
    install_toolchain(&home, COMPILER_VERSION);
    create_compat_link_at(&home, COMPILER_VERSION).expect("create compat link");

    let _home = set_home(&home);
    let _path = EnvGuard::remove(FLINT_STD_PATH);
    assert_eq!(
        StdResolver::from_compiler_version()
            .resolve()
            .expect("before"),
        StdSource::FlintHome(compat_std_link_at(&home, COMPILER_VERSION))
    );

    remove_toolchain_at(&home, COMPILER_VERSION).expect("uninstall");
    assert_eq!(
        StdResolver::from_compiler_version()
            .resolve()
            .expect("after"),
        StdSource::Embedded,
        "uninstall must remove the compat link with the toolchain"
    );
    let _ = fs::remove_dir_all(&root);
}
