param(
    [string]$OutDir = "target\libmpv",
    [string]$Url = "https://github.com/shinchiro/mpv-winbuild-cmake/releases/download/20261210/mpv-dev-x86_64-20261210-git-afd386480c.7z",
    [string]$Sha256 = "9f7cb0c52e4e1297aa5ab2e33fe59273b81646a8d93b9361042d8d4c875d3af5"
)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$resolvedOut = [System.IO.Path]::GetFullPath($OutDir)
$libPath = Join-Path $resolvedOut "mpv.lib"
$dllPath = Join-Path $resolvedOut "libmpv-2.dll"

& (Join-Path $PSScriptRoot "fetch-vulkan-windows.ps1") -OutDir $resolvedOut

if ((Test-Path $libPath) -and (Test-Path $dllPath)) {
    Write-Host "Reusing cached Windows libmpv in $resolvedOut"
    exit 0
}

New-Item -ItemType Directory -Force -Path $resolvedOut | Out-Null
$tmpDir = Join-Path ([System.IO.Path]::GetTempPath()) ("lumen-libmpv-" + [System.Guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force -Path $tmpDir | Out-Null

try {
    $archive = Join-Path $tmpDir "mpv-dev.7z"
    Write-Host "Downloading $Url"
    Invoke-WebRequest -Uri $Url -OutFile $archive

    if ($Sha256) {
        $actual = (Get-FileHash -Path $archive -Algorithm SHA256).Hash.ToLowerInvariant()
        if ($actual -ne $Sha256.ToLowerInvariant()) {
            throw "SHA-256 mismatch for ${archive}: expected $Sha256, got $actual"
        }
    }

    $sevenZip = Get-Command 7z -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source -First 1
    if (-not $sevenZip -and (Test-Path "C:\Program Files\7-Zip\7z.exe")) {
        $sevenZip = "C:\Program Files\7-Zip\7z.exe"
    }
    if (-not $sevenZip) {
        throw "7z.exe not found on PATH or in C:\Program Files\7-Zip"
    }

    $extractDir = Join-Path $tmpDir "extract"
    New-Item -ItemType Directory -Force -Path $extractDir | Out-Null
    & $sevenZip x -y "-o$extractDir" $archive | Out-Null
    if ($LASTEXITCODE -ne 0) {
        throw "7z extraction failed with exit code $LASTEXITCODE"
    }

    $foundDll = Get-ChildItem -Path $extractDir -Recurse -Filter "libmpv-2.dll" | Select-Object -First 1
    if (-not $foundDll) { throw "libmpv-2.dll not found in archive" }

    Copy-Item -Force -Path $foundDll.FullName -Destination $dllPath

    $libExe = Get-Command lib.exe -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source -First 1
    if (-not $libExe) {
        $vswhere = Join-Path ${env:ProgramFiles(x86)} "Microsoft Visual Studio\Installer\vswhere.exe"
        if (Test-Path $vswhere) {
            $vsPath = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
            if ($vsPath) {
                $libExe = Get-ChildItem -Path (Join-Path $vsPath "VC\Tools\MSVC") -Recurse -Filter "lib.exe" |
                    Where-Object { $_.FullName -match 'Hostx64\\x64\\lib\.exe$' } |
                    Select-Object -ExpandProperty FullName -First 1
            }
        }
    }
    if (-not $libExe) {
        throw "MSVC lib.exe not found; run from a Visual Studio Developer shell or install VC++ Build Tools"
    }

    $defPath = Join-Path $resolvedOut "mpv.def"
    $foundDef = Get-ChildItem -Path $extractDir -Recurse -Filter "mpv.def" | Select-Object -First 1
    if ($foundDef) {
        Copy-Item -Force -Path $foundDef.FullName -Destination $defPath
    } else {
        $dumpbinExe = Join-Path (Split-Path -Parent $libExe) "dumpbin.exe"
        if (-not (Test-Path $dumpbinExe)) {
            $dumpbinExe = Get-Command dumpbin.exe -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source -First 1
        }
        if (-not $dumpbinExe) {
            throw "MSVC dumpbin.exe not found beside lib.exe; cannot derive mpv.def from libmpv-2.dll"
        }

        $dumpOutput = & $dumpbinExe /nologo /exports $dllPath
        if ($LASTEXITCODE -ne 0) {
            throw "dumpbin.exe failed with exit code $LASTEXITCODE"
        }

        $symbols = New-Object System.Collections.Generic.List[string]
        foreach ($line in $dumpOutput) {
            if ($line -match '^\s+\d+\s+[0-9A-Fa-f]+\s+[0-9A-Fa-f]+\s+(mpv_[A-Za-z0-9_]+)\b') {
                $symbols.Add($Matches[1])
            }
        }
        if ($symbols.Count -lt 20) {
            throw "Expected at least 20 mpv_* exports from libmpv-2.dll, found $($symbols.Count)"
        }

        $defLines = @("LIBRARY libmpv-2.dll", "EXPORTS") + ($symbols | Sort-Object -Unique)
        Set-Content -Encoding ASCII -Path $defPath -Value $defLines
    }

    & $libExe /nologo "/def:$defPath" /machine:x64 "/out:$libPath"
    if ($LASTEXITCODE -ne 0) {
        throw "lib.exe failed with exit code $LASTEXITCODE"
    }

    Write-Host "Prepared Windows libmpv import library and DLL in $resolvedOut"
} finally {
    Remove-Item -Recurse -Force -ErrorAction SilentlyContinue $tmpDir
}
