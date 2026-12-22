param(
    [Parameter(Mandatory = $true)][string]$Version,
    [Parameter(Mandatory = $true)][string]$Binary,
    [Parameter(Mandatory = $true)][string]$MpvDir,
    [Parameter(Mandatory = $true)][string]$OutDir
)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

if ([bool]$env:WINDOWS_CERT_PFX_BASE64 -xor [bool]$env:WINDOWS_CERT_PASSWORD) {
    throw "Windows signing requires both WINDOWS_CERT_PFX_BASE64 and WINDOWS_CERT_PASSWORD"
}
if (-not $env:WINDOWS_CERT_PFX_BASE64) {
    Write-Warning "No Authenticode certificate configured. The Windows app and installer will be unsigned."
}

function Sign-Artifact([string]$Path) {
    if ($env:WINDOWS_CERT_PFX_BASE64 -and $env:WINDOWS_CERT_PASSWORD) {
        $pfxPath = Join-Path $stage "codesign.pfx"
        [System.IO.File]::WriteAllBytes($pfxPath, [System.Convert]::FromBase64String($env:WINDOWS_CERT_PFX_BASE64))
        try {
            $signtool = Get-Command signtool.exe -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source -First 1
            if (-not $signtool) {
                $signtool = Get-ChildItem -Path "${env:ProgramFiles(x86)}\Windows Kits\10\bin" -Recurse -Filter "signtool.exe" -ErrorAction SilentlyContinue |
                    Where-Object { $_.FullName -match '\\x64\\signtool\.exe$' } |
                    Sort-Object FullName -Descending |
                    Select-Object -ExpandProperty FullName -First 1
            }
            if (-not $signtool) { throw "signtool.exe not found" }
            & $signtool sign /f $pfxPath /p $env:WINDOWS_CERT_PASSWORD /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 $Path
            if ($LASTEXITCODE -ne 0) { throw "signtool failed with exit code $LASTEXITCODE" }
            & $signtool verify /pa /tw $Path
            if ($LASTEXITCODE -ne 0) { throw "Authenticode verification failed for $Path" }
        } finally {
            Remove-Item -Force -ErrorAction SilentlyContinue $pfxPath
        }
    }
}

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$resolvedOut = [System.IO.Path]::GetFullPath($OutDir)
$stem = "lumen-v$Version-x86_64-windows"
$stage = Join-Path ([System.IO.Path]::GetTempPath()) ("lumen-pkg-" + [System.Guid]::NewGuid().ToString("N"))
$pkgDir = Join-Path $stage $stem
New-Item -ItemType Directory -Force -Path $pkgDir | Out-Null

try {
    $stagedExe = Join-Path $pkgDir "lumen.exe"
    Copy-Item -Force -Path $Binary -Destination $stagedExe
    $repoRoot = Split-Path -Parent $PSScriptRoot
    Copy-Item -LiteralPath (Join-Path $repoRoot "LICENSE") -Destination $pkgDir
    foreach ($file in @("libmpv-2.dll", "vulkan-1.dll", "VulkanRT-License.txt")) {
        Copy-Item -LiteralPath (Join-Path $MpvDir $file) -Destination $pkgDir
    }

    Sign-Artifact $stagedExe

    @"
Lumen v$Version (Windows x86_64, preview)

Settings and themes live in %APPDATA%\lumen.
Artwork cache lives in %LOCALAPPDATA%\lumen\cache.

libmpv builds and sources: https://github.com/shinchiro/mpv-winbuild-cmake
Vulkan loader: https://vulkan.lunarg.com/ (see VulkanRT-License.txt)
"@ | Set-Content -Encoding UTF8 -Path (Join-Path $pkgDir "README.txt")

    $installer = Join-Path $resolvedOut "$stem-setup.exe"
    if (Test-Path $installer) { Remove-Item -Force $installer }
    $define = if ($IsWindows) { "/D" } else { "-D" }
    & makensis "${define}PAYLOAD=$pkgDir" "${define}OUTPUT=$installer" "${define}VERSION=$Version" (Join-Path $repoRoot "packaging/windows/lumen.nsi")
    if ($LASTEXITCODE -ne 0) { throw "NSIS failed with exit code $LASTEXITCODE" }
    Sign-Artifact $installer
    Write-Host "Wrote $installer"
} finally {
    Remove-Item -Recurse -Force -ErrorAction SilentlyContinue $stage
}
