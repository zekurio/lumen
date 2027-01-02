use std::env;
use std::fs::{self, File, Permissions};
use std::io::{self, Read};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;

use super::{Platform, unix, unsupported};

pub(super) const PLATFORM: Platform = Platform::AppImage;
pub(super) const ARTIFACT: &str = "new.AppImage";

fn type_two(path: &Path) -> bool {
    let mut header = [0; 20];
    File::open(path)
        .and_then(|mut file| file.read_exact(&mut header))
        .is_ok()
        && &header[..6] == b"\x7fELF\x02\x01"
        && &header[8..11] == b"AI\x02"
        && header[18..20] == 62_u16.to_le_bytes() // EM_X86_64
}

pub(super) fn target() -> Option<PathBuf> {
    let image = PathBuf::from(env::var_os("APPIMAGE")?);
    let mount = PathBuf::from(env::var_os("APPDIR")?);
    let exe = env::current_exe().ok()?;
    let name = image.file_stem()?.to_str()?.to_ascii_lowercase();
    // APPIMAGE alone can be inherited from an unrelated launcher. Require
    // our packaged binary inside the runtime mount, not a distro install.
    if !cfg!(target_arch = "x86_64")
        || !mount
            .file_name()?
            .as_encoded_bytes()
            .starts_with(b".mount_")
        || mount.join("usr/bin/lumen") != exe
        || !image.is_absolute()
        || image.starts_with("/nix/store")
        || !image
            .extension()?
            .to_str()?
            .eq_ignore_ascii_case("AppImage")
        || !(name == "lumen" || name.starts_with("lumen-") || name.starts_with("lumen "))
    {
        return None;
    }
    let meta = image.symlink_metadata().ok()?;
    if !meta.is_file()
        || meta.nlink() != 1
        || meta.uid() != fs::metadata("/proc/self").ok()?.uid()
        || meta.mode() & 0o700 != 0o700
        || meta.mode() & 0o6022 != 0
        || !type_two(&image)
    {
        return None;
    }
    Some(image)
}

pub(super) fn helper(target: &Path, stage: &Path, _: &str) -> io::Result<Command> {
    let new = stage.join(ARTIFACT);
    if !type_two(&new) {
        return Err(unsupported());
    }
    let mode = target.metadata()?.mode() & 0o755;
    fs::set_permissions(&new, Permissions::from_mode(mode))?;
    // Both names are on the same filesystem. Keep the old inode for recovery
    // without first removing the installed file, even for an instant.
    fs::hard_link(target, stage.join("previous"))?;
    let mut command = unix::waiter(target, stage, INSTALL);
    for key in [
        "APPDIR",
        "APPIMAGE",
        "ARGV0",
        "OWD",
        "LD_LIBRARY_PATH",
        "LD_PRELOAD",
    ] {
        command.env_remove(key);
    }
    Ok(command)
}

const INSTALL: &str = r#"
    previous=$stage/previous
    if [ ! "$target" -ef "$previous" ]; then
        rm -rf "$stage"
        exit 1
    fi
    if mv -fT "$stage/new.AppImage" "$target"; then
        "$target" &
        child=$!
        sleep 1
        if kill -0 "$child" 2>/dev/null || wait "$child"; then
            rm -rf "$stage"
            exit 0
        fi
        mv -fT "$previous" "$target" || exit 1
    fi
    rm -rf "$stage"
    exec "$target"
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_other_elf_binaries() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Lumen.AppImage");
        let mut elf = *b"\x7fELF\x02\x01\x01\0AI\x02\0\0\0\0\0\x03\0\x3e\0";
        fs::write(&path, elf).unwrap();
        assert!(type_two(&path));
        elf[8] = 0;
        fs::write(&path, elf).unwrap();
        assert!(!type_two(&path));
    }

    #[test]
    fn failed_relaunch_restores_the_original_image() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("Lumen 'test' $HOME.AppImage");
        let stage = tempfile::tempdir_in(dir.path()).unwrap();
        let old = "#!/bin/sh\nexit 0\n";
        fs::write(&target, old).unwrap();
        fs::set_permissions(&target, Permissions::from_mode(0o700)).unwrap();
        fs::hard_link(&target, stage.path().join("previous")).unwrap();
        let new = stage.path().join(ARTIFACT);
        fs::write(&new, "#!/bin/sh\n: > \"$0.attempted\"\nexit 1\n").unwrap();
        fs::set_permissions(&new, Permissions::from_mode(0o700)).unwrap();
        let status = Command::new("/bin/sh")
            .args(["-c", INSTALL])
            .env("target", &target)
            .env("stage", stage.path())
            .status()
            .unwrap();
        assert!(status.success());
        assert!(target.with_added_extension("attempted").is_file());
        assert_eq!(fs::read_to_string(target).unwrap(), old);
        assert!(!stage.path().exists());
    }
}
