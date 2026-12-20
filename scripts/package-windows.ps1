param(
    [Parameter(Mandatory = $true)][string]$Version,
    [Parameter(Mandatory = $true)][string]$Binary,
    [Parameter(Mandatory = $true)][string]$MpvDir,
    [Parameter(Mandatory = $true)][string]$OutDir
)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

if (-not (Test-Path $Binary)) { throw "Binary not found: $Binary" }
$dll = Join-Path $MpvDir "libmpv-2.dll"
if (-not (Test-Path $dll)) { throw "libmpv-2.dll not found in $MpvDir" }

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
    $licenseFile = Join-Path $repoRoot "LICENSE"
    if (Test-Path $licenseFile) {
        Copy-Item -Force -Path $licenseFile -Destination (Join-Path $pkgDir "LICENSE")
    }
    Get-ChildItem -Path $MpvDir -Filter "*.dll" | ForEach-Object {
        Copy-Item -Force -Path $_.FullName -Destination (Join-Path $pkgDir $_.Name)
    }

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
            & $signtool sign /f $pfxPath /p $env:WINDOWS_CERT_PASSWORD /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 $stagedExe
            if ($LASTEXITCODE -ne 0) { throw "signtool failed with exit code $LASTEXITCODE" }
        } finally {
            Remove-Item -Force -ErrorAction SilentlyContinue $pfxPath
        }
    }

    @"
Lumen v$Version (Windows x86_64, preview)

Extract this folder and run lumen.exe. Keep libmpv-2.dll beside lumen.exe.

Windows support is currently a preview build. Track remaining platform work
(AppData config/cache paths, Credential Manager limits, Snap Layouts, and
code signing) in the Windows release readiness issue on GitHub.
"@ | Set-Content -Encoding UTF8 -Path (Join-Path $pkgDir "README.txt")

    $archive = Join-Path $resolvedOut "$stem.zip"
    if (Test-Path $archive) { Remove-Item -Force $archive }
    Compress-Archive -Path $pkgDir -DestinationPath $archive -CompressionLevel Optimal
    Write-Host "Wrote $archive"
} finally {
    Remove-Item -Recurse -Force -ErrorAction SilentlyContinue $stage
}
