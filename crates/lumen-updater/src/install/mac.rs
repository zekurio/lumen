use std::env;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::{Platform, unix, unsupported};

pub(super) const PLATFORM: Platform = Platform::Mac;
pub(super) const ARTIFACT: &str = "release.zip";
const CODESIGN: &str = "/usr/bin/codesign";

fn standalone(app: &Path) -> bool {
    app.join("Contents/MacOS/lumen").is_file()
        && app.join("Contents/Info.plist").is_file()
        && app.join("Contents/Frameworks/libmpv.2.dylib").is_file()
}

pub(super) fn target() -> Option<PathBuf> {
    let exe = env::current_exe().ok()?.canonicalize().ok()?;
    let app = exe.ancestors().nth(3)?;
    if !cfg!(target_arch = "aarch64")
        || !exe.ends_with("Lumen.app/Contents/MacOS/lumen")
        || app.starts_with("/nix/store")
        || app.starts_with("/Volumes")
        || app
            .components()
            .any(|c| c.as_os_str() == "AppTranslocation")
        || !standalone(app)
    {
        return None;
    }
    Some(app.to_owned())
}

// Release builds can be ad hoc signed. A Developer ID install must never
// downgrade to an ad hoc build or switch signing teams, even with a valid ZIP.
fn requirement(signature: &str) -> io::Result<String> {
    let identifier = r#"identifier "dev.zekurio.Lumen""#;
    let team = signature
        .lines()
        .rev()
        .find_map(|line| line.strip_prefix("TeamIdentifier="))
        .ok_or_else(unsupported)?;
    if team == "not set" && signature.lines().any(|line| line == "Signature=adhoc") {
        return Ok(identifier.to_owned());
    }
    if team.len() != 10 || !team.bytes().all(|c| c.is_ascii_alphanumeric()) {
        return Err(unsupported());
    }
    Ok(format!(
        r#"{identifier} and anchor apple generic and certificate 1[field.1.2.840.113635.100.6.2.6] exists and certificate leaf[field.1.2.840.113635.100.6.1.13] exists and certificate leaf[subject.OU] = "{team}""#
    ))
}

fn check(command: &mut Command) -> io::Result<()> {
    if !command.output()?.status.success() {
        return Err(io::Error::other("cannot unpack or verify Lumen.app"));
    }
    Ok(())
}

pub(super) fn helper(target: &Path, stage: &Path, _: &str) -> io::Result<Command> {
    let current = Command::new(CODESIGN).arg("-dv").arg(target).output()?;
    if !current.status.success() {
        return Err(unsupported());
    }
    let required = requirement(&String::from_utf8_lossy(&current.stderr))?;
    check(
        Command::new("/usr/bin/ditto")
            .args(["-x", "-k"])
            .arg(stage.join(ARTIFACT))
            .arg(stage),
    )?;
    let new = stage.join("Lumen.app");
    if !standalone(&new) || new.is_symlink() {
        return Err(unsupported());
    }
    check(
        Command::new(CODESIGN)
            .args(["--verify", "--deep", "--strict"])
            .arg(&new),
    )?;
    check(
        Command::new(CODESIGN)
            .arg("--verify")
            .arg(format!("-R={required}"))
            .arg(&new),
    )?;
    Ok(unix::waiter(target, stage, INSTALL))
}

const INSTALL: &str = r#"
    previous=$stage/previous.app
    if /bin/mv "$target" "$previous"; then
        if /bin/mv "$stage/Lumen.app" "$target"; then
            if /usr/bin/open -n "$target"; then
                /bin/rm -rf "$stage"
                exit 0
            fi
            /bin/mv "$target" "$stage/Lumen.app" || exit 1
        fi
        /bin/mv "$previous" "$target" || exit 1
    fi
    /bin/rm -rf "$stage"
    /usr/bin/open -n "$target"
"#;

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn developer_id_updates_require_the_installed_team() {
        let requirement_for_team =
            requirement("Authority=Developer ID Application: Example\nTeamIdentifier=0123ABCDEF")
                .unwrap();
        assert!(requirement_for_team.contains(r#"subject.OU] = "0123ABCDEF""#));
        assert!(requirement_for_team.contains("anchor apple generic"));
        assert!(requirement("TeamIdentifier=not set").is_err());
        assert!(requirement("Signature=adhoc\nTeamIdentifier=not set").is_ok());
    }

    #[test]
    fn restores_previous_bundle_when_open_fails() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("Lumen 'test' $HOME.app");
        fs::create_dir(&target).unwrap();
        fs::write(target.join("old"), []).unwrap();
        let stage = tempfile::tempdir_in(dir.path()).unwrap();
        fs::create_dir(stage.path().join("Lumen.app")).unwrap();
        let status = Command::new("/bin/sh")
            .arg("-c")
            .arg(INSTALL.replace("/usr/bin/open", "false"))
            .env("target", &target)
            .env("stage", stage.path())
            .status()
            .unwrap();
        assert!(!status.success());
        assert!(target.join("old").is_file());
        assert!(!stage.path().exists());
    }
}
