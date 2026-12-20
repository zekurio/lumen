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
$process = Start-Process $setup.FullName -ArgumentList "/S" -Wait -PassThru
if ($process.ExitCode -ne 0) { throw "Installation failed" }

$shortcut = (New-Object -ComObject WScript.Shell).CreateShortcut($link)
if ($shortcut.TargetPath -ne "$dir\lumen.exe") { throw "Invalid Start Menu shortcut" }
if ((Get-ItemProperty $key).InstallLocation -ne $dir) { throw "Missing uninstall registration" }
$zip = Get-Item "$Dist\*.zip"
$extracted = Join-Path $env:RUNNER_TEMP "portable"
Expand-Archive -LiteralPath $zip.FullName -DestinationPath $extracted
foreach ($file in Get-ChildItem (Join-Path $extracted $zip.BaseName) -File) {
    $installed = Join-Path $dir $file.Name
    if ((Get-FileHash $file.FullName).Hash -ne (Get-FileHash $installed).Hash) {
        throw "Installed $installed differs from portable archive"
    }
}

# NSIS copies its uninstaller to a temporary directory. Wait for the child too.
$process = Start-Process "$dir\Uninstall.exe" -ArgumentList "/S" -Wait -PassThru
if ($process.ExitCode -ne 0 -or (Test-Path $dir) -or (Test-Path $link) -or (Test-Path $key)) {
    throw "Incomplete uninstall"
}
