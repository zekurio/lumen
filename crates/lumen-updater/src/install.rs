//! Hand off installation to a process that outlives Lumen. Nothing in the
//! download cache is executed or extracted directly.

use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::Stdio;

use sha2::{Digest, Sha256};
use tempfile::TempDir;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Platform {
    Windows,
    Mac,
    AppImage,
    External,
}

#[cfg(target_os = "linux")]
#[path = "install/appimage.rs"]
mod native;
#[cfg(target_os = "macos")]
#[path = "install/mac.rs"]
mod native;
#[cfg(windows)]
#[path = "install/windows.rs"]
mod native;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod unix;

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
mod native {
    use super::*;
    use std::process::Command;

    pub(super) const PLATFORM: Platform = Platform::External;
    pub(super) const ARTIFACT: &str = "";
    pub(super) fn target() -> Option<PathBuf> {
        None
    }
    pub(super) fn helper(_: &Path, _: &Path, _: &str) -> io::Result<Command> {
        Err(unsupported())
    }
}

fn unsupported() -> io::Error {
    io::Error::new(
        io::ErrorKind::Unsupported,
        "externally managed Lumen install",
    )
}

// Probe the actual directory, not just its mode bits. A read-only volume or
// ACL can prevent creating the replacement even when the file looks writable.
fn prepare() -> io::Result<(PathBuf, TempDir)> {
    let target = native::target().ok_or_else(unsupported)?;
    let mut builder = tempfile::Builder::new();
    builder.prefix(".lumen-update-");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(std::fs::Permissions::from_mode(0o700));
    }
    let stage = builder.tempdir_in(target.parent().ok_or_else(unsupported)?)?;
    Ok((target, stage))
}

/// Returns `External` for development builds and installs we cannot replace.
pub fn platform() -> Platform {
    match prepare() {
        Ok(_) => native::PLATFORM,
        Err(_) => Platform::External,
    }
}

fn stage_copy(file: &Path, destination: &Path, expected: &str) -> io::Result<()> {
    let mut source = File::open(file)?;
    if !source.metadata()?.is_file() {
        return Err(io::Error::other("not an update file"));
    }
    let mut copy = File::create_new(destination)?;
    io::copy(&mut source, &mut copy)?;
    copy.sync_all()?;
    drop(copy);

    // Hash the private snapshot, not a path that another download can replace.
    let mut hash = Sha256::new();
    io::copy(&mut File::open(destination)?, &mut hash)?;
    if !format!("{:x}", hash.finalize()).eq_ignore_ascii_case(expected) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "update checksum mismatch",
        ));
    }
    Ok(())
}

/// Run on a worker thread. Quit Lumen only after the waiter signals readiness.
pub fn launch(file: &Path, sha256: &str) -> io::Result<()> {
    let (target, stage) = prepare()?;
    stage_copy(file, &stage.path().join(native::ARTIFACT), sha256)?;
    let mut child = native::helper(&target, stage.path(), sha256)?
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let mut ready = [0];
    let mut stdout = child.stdout.take().expect("piped stdout");
    if stdout.read_exact(&mut ready).is_err() || ready != *b"R" {
        let _ = child.kill();
        let _ = child.wait();
        return Err(io::Error::other("update helper did not start"));
    }
    // The helper now owns cleanup, including any backup needed for rollback.
    let _ = stage.keep();
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn replacement_of_cached_artifact_cannot_change_staged_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("download");
        let staged = dir.path().join("installer");
        let hash = format!("{:X}", Sha256::digest(b"verified"));
        fs::write(&file, b"verified").unwrap();
        stage_copy(&file, &staged, &hash).unwrap();
        fs::write(&file, b"stale").unwrap();
        assert_eq!(fs::read(staged).unwrap(), b"verified");
        let err = stage_copy(&file, &dir.path().join("second"), &hash).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
    }

    #[test]
    fn test_binary_is_not_an_installation() {
        assert_eq!(platform(), Platform::External);
    }
}
