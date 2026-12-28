//! Internal temp-dir unpack and cleanup guard for the embedded bytecode.

use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use fleen_run::EMBEDDED_FLNC;

const UNPACKED_FILE_NAME: &str = "program.flnc";

pub(crate) struct UnpackedBytecode {
    dir: PathBuf,
    file: PathBuf,
    cleaned: bool,
}

impl UnpackedBytecode {
    pub(crate) fn dir_path(&self) -> &Path {
        &self.dir
    }

    pub(crate) fn file_path(&self) -> &Path {
        &self.file
    }

    pub(crate) fn cleanup(&mut self) -> io::Result<()> {
        match remove_entry(&self.dir) {
            Ok(()) => {
                self.cleaned = true;
                Ok(())
            }
            // Leave `cleaned` false so the Drop right after this return retries once.
            Err(e) => Err(e),
        }
    }
}

impl Drop for UnpackedBytecode {
    fn drop(&mut self) {
        if !self.cleaned {
            let _ = remove_entry(&self.dir);
        }
    }
}

fn remove_entry(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() && !meta.file_type().is_symlink() => fs::remove_dir_all(path),
        Ok(_) => fs::remove_file(path),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err),
    }
}

fn create_private_dir(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        let mut builder = fs::DirBuilder::new();
        builder.mode(0o700).create(path)
    }
    #[cfg(not(unix))]
    {
        fs::create_dir(path)
    }
}

pub(crate) fn unpack_embedded_to(base_dir: &Path) -> io::Result<UnpackedBytecode> {
    static SEQ: AtomicU64 = AtomicU64::new(0);

    fs::create_dir_all(base_dir)?;
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir = loop {
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let candidate = base_dir.join(format!("fleen-run-{}-{nanos}-{seq}", std::process::id()));
        match create_private_dir(&candidate) {
            Ok(()) => break candidate,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    };
    let file = dir.join(UNPACKED_FILE_NAME);
    if let Err(e) = fs::write(&file, EMBEDDED_FLNC) {
        let _ = remove_entry(&dir);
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
    use fleen_compiler::codegen::from_bytes;

    fn test_base(tag: &str) -> PathBuf {
        let base =
            std::env::temp_dir().join(format!("fleen-run-unpack-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        base
    }

    #[test]
    fn unpack_writes_exact_payload_in_private_subdir_and_drop_cleans_only_subdir() {
        let base = test_base("drop");
        let unpacked = unpack_embedded_to(&base).expect("unpack embedded bytecode");

        let file = unpacked.file_path().to_path_buf();
        let dir = unpacked.dir_path().to_path_buf();
        assert_eq!(dir.parent(), Some(base.as_path()));
        assert_eq!(file.parent(), Some(dir.as_path()));
        assert_eq!(
            fs::read(&file).expect("read unpacked .flnc"),
            EMBEDDED_FLNC,
            "unpacked file must hold the exact embedded FLNC bytes"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&dir)
                .expect("stat unpack dir")
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o700, "unpack dir must be private (0700)");
        }

        drop(unpacked);
        assert!(!dir.exists(), "drop must remove the unpack subdirectory");
        assert!(
            base.exists(),
            "cleanup must not delete the caller's base dir"
        );
        fs::remove_dir_all(&base).expect("remove test base");
    }

    #[test]
    fn unpack_explicit_cleanup_removes_subdir_after_decode_and_verify() {
        let base = test_base("clean");
        let mut unpacked = unpack_embedded_to(&base).expect("unpack embedded bytecode");
        let dir = unpacked.dir_path().to_path_buf();

        let bytes = fs::read(unpacked.file_path()).expect("read unpacked file");
        let module = from_bytes(&bytes).expect("decode unpacked .flnc");
        fleen_verify::verify(&module).expect("verify unpacked .flnc");

        unpacked.cleanup().expect("explicit cleanup");
        assert!(!dir.exists(), "cleanup must remove the unpack subdirectory");
        fs::remove_dir_all(&base).expect("remove test base");
    }

    #[cfg(unix)]
    #[test]
    fn cleanup_failure_is_returned_and_drop_still_retries() {
        use std::os::unix::fs::PermissionsExt;

        let base = test_base("retry");
        let mut unpacked = unpack_embedded_to(&base).expect("unpack embedded bytecode");
        let dir = unpacked.dir_path().to_path_buf();

        // Removing `dir` requires write permission on its parent `base`.
        fs::set_permissions(&base, fs::Permissions::from_mode(0o555)).expect("chmod base 0555");
        let result = unpacked.cleanup();
        assert!(result.is_err(), "cleanup in a read-only base dir must fail");
        assert!(
            !unpacked.cleaned,
            "failed cleanup must not set cleaned flag"
        );
        assert!(
            dir.exists(),
            "failed cleanup must not report directory removed"
        );

        // Once the parent is writable again, Drop's retry removes the directory.
        fs::set_permissions(&base, fs::Permissions::from_mode(0o755)).expect("chmod base 0755");
        drop(unpacked);
        assert!(
            !dir.exists(),
            "Drop must retry removal after failed cleanup"
        );
        fs::remove_dir_all(&base).expect("remove test base");
    }

    #[cfg(unix)]
    #[test]
    fn remove_entry_on_symlink_removes_link_not_target() {
        use std::os::unix::fs::symlink;

        let base = test_base("symlink");
        let target = base.join("target");
        fs::create_dir_all(&target).expect("create target dir");
        fs::write(target.join("marker"), b"keep").expect("write marker");
        let link = base.join("link");
        symlink(&target, &link).expect("create symlink");

        remove_entry(&link).expect("remove symlink entry");
        assert!(!link.exists(), "symlink itself must be removed");
        assert_eq!(fs::read(target.join("marker")).unwrap(), b"keep");

        fs::remove_dir_all(&base).expect("remove test base");
    }
}
