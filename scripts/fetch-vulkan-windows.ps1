param([Parameter(Mandatory = $true)][string]$OutDir)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest
Add-Type -AssemblyName System.IO.Compression.FileSystem

# libmpv imports vulkan-1.dll at load time, even with software decoding.
# Pin the x64 loader and its notices from https://vulkan.lunarg.com/sdk/files.json.
$version = "1.4.370.0"
$stem = "VulkanRT-X64-$version-Components"
$sha256 = "c6da9e9a9cd77302e93fa4d1c5e1bbe7587abad80108d5dbebebe0d9ee9dd82f"
$stage = New-TemporaryFile
try {
    Invoke-WebRequest "https://sdk.lunarg.com/sdk/download/$version/windows/$stem.zip" -OutFile $stage.FullName
    if ((Get-FileHash $stage.FullName -Algorithm SHA256).Hash -ne $sha256) {
        throw "Unexpected Vulkan runtime archive checksum"
    }
    New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
    $zip = [IO.Compression.ZipFile]::OpenRead($stage.FullName)
    try {
        foreach ($file in @("x64/vulkan-1.dll", "VulkanRT-License.txt")) {
            $entry = $zip.GetEntry("$stem/$file")
            [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, (Join-Path $OutDir $entry.Name), $true)
        }
    } finally {
        $zip.Dispose()
    }
} finally {
    Remove-Item -LiteralPath $stage.FullName -Force
}
