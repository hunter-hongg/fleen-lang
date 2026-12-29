//! Build script for `fleen-run` (0.1.2 S-T06).
//!
//! Compiles the embedded `.fln` source to `.flnc` bytecode with the workspace
//! `fleen-compiler` and writes it to `$OUT_DIR/embedded.flnc`, which the crate
//! embeds with `include_bytes!`. The source is the non-trivial standalone
//! fixture (loop + shape call), so the embedded payload exercises more than a
//! hello-world module.

use std::{env, fs, path::PathBuf};

/// Path relative to `CARGO_MANIFEST_DIR` of the source compiled into the
/// embedded payload.
const EMBEDDED_SOURCE: &str = "../tests/e2e/valid/standalone_run.fln";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR")?);
    let source_path = manifest_dir.join(EMBEDDED_SOURCE);
    println!("cargo:rerun-if-changed={}", source_path.display());
    println!("cargo:rustc-env=FLEEN_RUN_EMBEDDED_SOURCE={EMBEDDED_SOURCE}");

    let source = fs::read_to_string(&source_path)?;
    let module = fleen_compiler::compile(&source)?;
    let bytes = fleen_compiler::codegen::to_bytes(&module);

    let out_dir = PathBuf::from(env::var("OUT_DIR")?);
    fs::write(out_dir.join("embedded.flnc"), &bytes)?;
    Ok(())
}
