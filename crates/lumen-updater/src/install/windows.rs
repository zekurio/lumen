use std::env;
use std::fs;
use std::io;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::{Platform, unsupported};

pub(super) const PLATFORM: Platform = Platform::Windows;
pub(super) const ARTIFACT: &str = "setup.exe";

pub(super) fn target() -> Option<PathBuf> {
    // Match packaging/windows/lumen.nsi. A portable copy of lumen.exe is
    // not the install that NSIS would update.
    let local = PathBuf::from(env::var_os("LOCALAPPDATA")?);
    let dir = local.join(r"Programs\Lumen");
    let exe = dir.join("lumen.exe");
    if !cfg!(target_arch = "x86_64")
        || !local.is_absolute()
        || !dir.join("Uninstall.exe").is_file()
        || exe.is_symlink()
        || exe.metadata().ok()?.permissions().readonly()
        || exe.canonicalize().ok()? != env::current_exe().ok()?.canonicalize().ok()?
    {
        return None;
    }
    Some(exe)
}

pub(super) fn helper(target: &Path, stage: &Path, hash: &str) -> io::Result<Command> {
    // NSIS writes the payload in place. Keep the runnable files in case it
    // fails part way through, e.g. because one of the DLLs is still locked.
    let dir = target.parent().ok_or_else(unsupported)?;
    let backup = stage.join("backup");
    fs::create_dir(&backup)?;
    for name in ["lumen.exe", "libmpv-2.dll", "vulkan-1.dll", "Uninstall.exe"] {
        fs::copy(dir.join(name), backup.join(name))?;
    }
    let root = PathBuf::from(env::var_os("SystemRoot").ok_or_else(unsupported)?);
    let mut command = Command::new(root.join(r"System32\WindowsPowerShell\v1.0\powershell.exe"));
    command
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .current_dir(dir)
        .args(["-NoProfile", "-NonInteractive", "-Command", INSTALL])
        .env("LUMEN_STAGE", stage)
        .env("LUMEN_TARGET", target)
        .env("LUMEN_HASH", hash)
        .env("LUMEN_PID", std::process::id().to_string());
    Ok(command)
}

// No interpolation of paths into PowerShell source. Lock the verified bytes
// against writes and deletion until setup exits. /S is case sensitive in NSIS.
const INSTALL: &str = r#"
    $ErrorActionPreference = 'Stop'
    $parent = [Diagnostics.Process]::GetProcessById([int]$env:LUMEN_PID)
    $null = $parent.Handle
    $stage = $env:LUMEN_STAGE
    $exe = $env:LUMEN_TARGET
    $dir = [IO.Path]::GetDirectoryName($exe)
    if ($dir -ne [IO.Path]::Combine([Environment]::GetFolderPath('LocalApplicationData'), 'Programs\Lumen')) { exit 1 }
    $setup = [IO.Path]::Combine($stage, 'setup.exe')
    $lock = [IO.File]::OpenRead($setup)
    try {
        $hash = [Security.Cryptography.SHA256]::Create().ComputeHash($lock)
        if ([BitConverter]::ToString($hash).Replace('-', '') -ne $env:LUMEN_HASH) { exit 1 }
        $ready = [Console]::OpenStandardOutput()
        $ready.WriteByte(82)
        $ready.Flush()
        $parent.WaitForExit()
        try {
            $result = Start-Process -FilePath $setup -ArgumentList '/S' -Wait -PassThru
            if ($result.ExitCode -ne 0) { throw 'NSIS failed' }
            Start-Process -FilePath $exe -WorkingDirectory $dir
        } catch {
            $restored = $true
            foreach ($file in [IO.Directory]::GetFiles([IO.Path]::Combine($stage, 'backup'))) {
                try {
                    [IO.File]::Copy($file, [IO.Path]::Combine($dir, [IO.Path]::GetFileName($file)), $true)
                } catch { $restored = $false }
            }
            Start-Process -FilePath $exe -WorkingDirectory $dir
            if (!$restored) { exit 1 }
        }
    } finally {
        $lock.Dispose()
    }
    [IO.Directory]::Delete($stage, $true)
"#;
