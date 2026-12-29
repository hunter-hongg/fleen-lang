//! Embedded-bytecode surface of the `fleen-run` standalone runner (0.1.2 S-T06).
//!
//! `build.rs` compiles the embedded `.fln` source to `.flnc` bytecode at build
//! time; the bytes are linked into the crate (and therefore the `fleen-run`
//! binary) through `include_bytes!`. Runtime temp-dir unpack is internal to the
//! binary (`src/unpack.rs`).

/// Compiled `.flnc` bytecode embedded into `fleen-run` at build time.
///
/// The payload is produced by `fleen-run/build.rs` from the source file named
/// by [`EMBEDDED_SOURCE`].
pub const EMBEDDED_FLNC: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/embedded.flnc"));

/// Path relative to the `fleen-run` crate root (`CARGO_MANIFEST_DIR`) of the
/// `.fln` source compiled into [`EMBEDDED_FLNC`].
pub const EMBEDDED_SOURCE: &str = env!("FLEEN_RUN_EMBEDDED_SOURCE");

#[cfg(test)]
mod tests {
    use super::*;
    use fleen_compiler::codegen::{from_bytes, to_bytes};
    use std::fs;
    use std::path::Path;

    fn embedded_source_text() -> String {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(EMBEDDED_SOURCE);
        fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("read embedded source {}: {e}", path.display()))
    }

    #[test]
    fn embedded_bytes_match_direct_compiler_output() {
        let source = embedded_source_text();
        let module = fleen_compiler::compile(&source).unwrap_or_else(|e| panic!("compile: {e}"));
        let expected = to_bytes(&module);
        assert_eq!(
            EMBEDDED_FLNC,
            expected.as_slice(),
            "embedded bytecode must equal a direct fleen-compiler output"
        );
    }

    #[test]
    fn embedded_bytes_match_on_disk_flnc_output() {
        let source = embedded_source_text();
        let module = fleen_compiler::compile(&source).unwrap_or_else(|e| panic!("compile: {e}"));
        let expected = to_bytes(&module);

        let on_disk = std::env::temp_dir().join("fleen-run-embedded-test.flnc");
        fs::write(&on_disk, &expected)
            .unwrap_or_else(|e| panic!("write on-disk .flnc {}: {e}", on_disk.display()));
        let bytes = fs::read(&on_disk)
            .unwrap_or_else(|e| panic!("read on-disk .flnc {}: {e}", on_disk.display()));
        let _ = fs::remove_file(&on_disk);

        assert_eq!(
            EMBEDDED_FLNC,
            bytes.as_slice(),
            "embedded bytes must equal the on-disk .flnc output"
        );
    }

    #[test]
    fn embedded_bytes_decode_and_verify() {
        let module =
            from_bytes(EMBEDDED_FLNC).unwrap_or_else(|e| panic!("decode embedded .flnc: {e}"));
        fleen_verify::verify(&module).unwrap_or_else(|e| panic!("verify embedded .flnc: {e}"));
    }
}
