# Run only on a fresh Windows CI runner.
param([Parameter(Mandatory = $true)][string]$Dist)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest
$dir = Join-Path $env:LOCALAPPDATA "Programs\Lumen"
$link = Join-Path ([Environment]::GetFolderPath("Programs")) "Lumen.lnk"
$key = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\dev.zekurio.Lumen"
if ((Test-Path $dir) -or (Test-Path $link) -or (Test-Path $key)) {
    throw "Refusing to overwrite an existing installation"
}
$setup = Get-Item "$Dist\*-setup.exe"
# Run setup as a user would. Silent mode skips the progress window entirely.
$process = Start-Process $setup.FullName -PassThru
if (-not $process.WaitForExit(120000)) {
    $process.Kill()
    throw "Setup did not close on its own within two minutes"
}
if ($process.ExitCode -ne 0) { throw "Installation failed (exit $($process.ExitCode))" }

$shortcut = (New-Object -ComObject WScript.Shell).CreateShortcut($link)
if ($shortcut.TargetPath -ne "$dir\lumen.exe") { throw "Invalid Start Menu shortcut" }
$arp = Get-ItemProperty $key
if ($arp.InstallLocation -ne $dir) { throw "Missing uninstall registration" }
if ($arp.Publisher -ne "zekurio") { throw "Unexpected Publisher: $($arp.Publisher)" }
if ($arp.URLInfoAbout -ne "https://github.com/zekurio/lumen") { throw "Unexpected URLInfoAbout: $($arp.URLInfoAbout)" }
if ([int]$arp.EstimatedSize -le 0) { throw "Missing or zero EstimatedSize: $($arp.EstimatedSize)" }

foreach ($name in @("lumen.exe", "libmpv-2.dll", "vulkan-1.dll", "LICENSE", "VulkanRT-License.txt", "README.txt", "Uninstall.exe")) {
    $installed = Join-Path $dir $name
    if (-not (Test-Path $installed) -or (Get-Item $installed).Length -le 0) {
        throw "Missing or empty installed file: $installed"
    }
}

# Hold lumen.exe open without write sharing to verify the running-instance guard
# blocks both silent upgrade and silent uninstall without removing files or registry entries.
$lock = [System.IO.File]::Open("$dir\lumen.exe", [System.IO.FileMode]::Open, [System.IO.FileAccess]::Read, [System.IO.FileShare]::Read)
try {
    $blockedUpgrade = Start-Process $setup.FullName -ArgumentList "/S" -Wait -PassThru
    if ($blockedUpgrade.ExitCode -eq 0) {
        throw "Expected silent upgrade to abort while lumen.exe is locked"
    }
    $blockedUninstall = Start-Process "$dir\Uninstall.exe" -ArgumentList @("/S", "_?=$dir") -Wait -PassThru
    if ($blockedUninstall.ExitCode -eq 0) {
        throw "Expected silent uninstall to abort while lumen.exe is locked"
    }
    if (-not (Test-Path "$dir\lumen.exe") -or -not (Test-Path $link) -or -not (Test-Path $key)) {
        throw "Blocked uninstall modified installed files or registration"
    }
} finally {
    $lock.Dispose()
}

$process = Start-Process $setup.FullName -ArgumentList "/S" -Wait -PassThru
if ($process.ExitCode -ne 0) { throw "Silent upgrade failed (exit $($process.ExitCode))" }

# NSIS copies its uninstaller to a temporary directory. Wait for the child too.
$process = Start-Process "$dir\Uninstall.exe" -ArgumentList "/S" -Wait -PassThru
if ($process.ExitCode -ne 0 -or (Test-Path $dir) -or (Test-Path $link) -or (Test-Path $key)) {
    throw "Incomplete uninstall"
}
