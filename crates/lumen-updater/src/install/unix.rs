use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::Command;

pub(super) fn waiter(target: &Path, stage: &Path, install: &str) -> Command {
    // Pass paths as arguments, never shell source. Drop the AppImage mount
    // from the working directory and loader environment before waiting.
    let mut command = Command::new("/bin/sh");
    command
        .process_group(0)
        .current_dir("/")
        .env_remove("BASH_ENV")
        .env_remove("ENV")
        .arg("-c")
        .arg(format!(
            r#"
            target=$1
            stage=$2
            printf R || exit 1
            exec >/dev/null
            while kill -0 "$3" 2>/dev/null; do sleep 1; done
            {install}
            "#
        ))
        .arg("lumen-update")
        .arg(target)
        .arg(stage)
        .arg(std::process::id().to_string());
    command
}
