//! Library surface of the `fleen-run` standalone runner (0.1.2 S-T06/S-T07).
//!
//! `build.rs` compiles the embedded `.fln` source to `.flnc` bytecode at build
//! time; the bytes are linked into the crate (and therefore the `fleen-run`
//! binary) through `include_bytes!`. At runtime [`unpack_embedded_to`] writes
//! the payload into a fresh temporary subdirectory that cleans up after itself.

use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

/// Compiled `.flnc` bytecode embedded into `fleen-run` at build time.
///
/// The payload is produced by `fleen-run/build.rs` from the repo-relative
/// source named by [`EMBEDDED_SOURCE`].
pub const EMBEDDED_FLNC: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/embedded.flnc"));

/// Repo-relative path (from the `fleen-run` crate root) of the `.fln` source
/// compiled into [`EMBEDDED_FLNC`].
pub const EMBEDDED_SOURCE: &str = env!("FLEEN_RUN_EMBEDDED_SOURCE");

/// File name of the unpacked bytecode inside its temporary subdirectory.
const UNPACKED_FILE_NAME: &str = "program.flnc";

/// Embedded `.flnc` bytecode unpacked into a temporary subdirectory.
///
/// The subdirectory is removed on drop (or earlier via [`Self::cleanup`]);
/// the caller-supplied base directory itself is never removed.
pub struct UnpackedBytecode {
    dir: PathBuf,
    file: PathBuf,
    cleaned: bool,
}

impl UnpackedBytecode {
    /// Path of the unpack subdirectory created under the base directory.
    pub fn dir_path(&self) -> &Path {
        &self.dir
    }

    /// Path of the unpacked `.flnc` file on disk.
    pub fn file_path(&self) -> &Path {
        &self.file
    }

    /// Remove the unpack subdirectory now instead of waiting for drop.
    ///
    /// # Returns
    /// - `Ok(())`: the unpack subdirectory was removed
    /// - `Err(io::Error)`: removal failed (the subdirectory may remain on disk)
    pub fn cleanup(mut self) -> io::Result<()> {
        self.cleaned = true;
        fs::remove_dir_all(&self.dir)
    }
}

impl Drop for UnpackedBytecode {
    fn drop(&mut self) {
        if !self.cleaned {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }
}

/// Unpack [`EMBEDDED_FLNC`] into a fresh `fleen-run-<pid>-<seq>` subdirectory
/// under `base_dir` (created if missing).
///
/// # Arguments
/// - `base_dir`: parent directory for the unpack subdirectory (e.g. `--temp-dir`)
///
/// # Returns
/// - `Ok(UnpackedBytecode)`: guard pointing at the unpacked `.flnc` file
/// - `Err(io::Error)`: base/subdirectory creation or bytecode write failed
///
/// # Errors
/// Returns an `io::Error` when `base_dir` is not a writable directory or the
/// payload cannot be written to disk.
///
/// # Example
/// ```no_run
/// use std::path::Path;
///
/// let unpacked = fleen_run::unpack_embedded_to(Path::new("/tmp"))?;
/// let _bytes = std::fs::read(unpacked.file_path())?;
/// unpacked.cleanup()?;
/// # Ok::<(), std::io::Error>(())
/// ```
pub fn unpack_embedded_to(base_dir: &Path) -> io::Result<UnpackedBytecode> {
    static SEQ: AtomicU64 = AtomicU64::new(0);

    fs::create_dir_all(base_dir)?;
    let dir = loop {
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let candidate = base_dir.join(format!("fleen-run-{}-{seq}", std::process::id()));
        match fs::create_dir(&candidate) {
            Ok(()) => break candidate,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    };
    let file = dir.join(UNPACKED_FILE_NAME);
    if let Err(e) = fs::write(&file, EMBEDDED_FLNC) {
        let _ = fs::remove_dir_all(&dir);
        return Err(e);
    }
    Ok(UnpackedBytecode {
        dir,
        file,
        cleaned: false,
    })
}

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

    fn unique_test_base(tag: &str) -> std::path::PathBuf {
        static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        std::env::temp_dir().join(format!("fleen-run-lib-{tag}-{}-{n}", std::process::id()))
    }

    #[test]
    fn unpack_embedded_writes_payload_under_base_subdir_and_cleans_up_on_drop() {
        let base = unique_test_base("drop");
        let unpacked = unpack_embedded_to(&base).expect("unpack embedded bytecode");

        let file = unpacked.file_path().to_path_buf();
        let dir = file.parent().unwrap().to_path_buf();
        assert_eq!(dir.parent(), Some(base.as_path()));
        assert!(file.starts_with(&dir));
        assert_eq!(
            fs::read(&file).expect("read unpacked .flnc"),
            EMBEDDED_FLNC,
            "unpacked file must hold the exact embedded FLNC bytes"
        );

        drop(unpacked);
        assert!(!dir.exists(), "drop must remove the unpack subdirectory");
        assert!(
            base.exists(),
            "cleanup must not delete the caller's base dir"
        );
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn unpack_embedded_explicit_cleanup_removes_subdir_and_decoded_file_runs() {
        let base = unique_test_base("clean");
        let unpacked = unpack_embedded_to(&base).expect("unpack embedded bytecode");
        let dir = unpacked.file_path().parent().unwrap().to_path_buf();

        let bytes = fs::read(unpacked.file_path()).expect("read unpacked file");
        let module = from_bytes(&bytes).expect("decode unpacked .flnc");
        fleen_verify::verify(&module).expect("verify unpacked .flnc");

        unpacked.cleanup().expect("explicit cleanup");
        assert!(!dir.exists(), "cleanup must remove the unpack subdirectory");
        let _ = fs::remove_dir_all(&base);
    }
}
