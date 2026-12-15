# Packs your homebrew/ folder into dist/homebrew.zip for the player app.
#   .\build-homebrew.ps1
#
# Import the zip on the phone (the homebrew shelf, then pick the .zip): files
# with the same name are written over, so a new zip brings every edit across.
# Only the .toml files go in (the app reads nothing else), with their folders
# (homebrew/TCE/classes/cleric.toml lands as TCE/classes/cleric.toml).
$ErrorActionPreference = "Stop"
$root = $PSScriptRoot
$src = Join-Path $root "homebrew"
$out = Join-Path $root "dist"
$zip = Join-Path $out "homebrew.zip"

Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem

New-Item -ItemType Directory -Force $out | Out-Null
if (Test-Path $zip) { Remove-Item $zip }

$files = Get-ChildItem $src -Recurse -File -Filter *.toml
$archive = [System.IO.Compression.ZipFile]::Open($zip, [System.IO.Compression.ZipArchiveMode]::Create)
try {
    foreach ($f in $files) {
        # forward slashes, as zip tools on every system read them
        $name = $f.FullName.Substring($src.Length + 1).Replace('\', '/')
        [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, $f.FullName, $name, [System.IO.Compression.CompressionLevel]::Optimal) | Out-Null
    }
} finally {
    $archive.Dispose()
}
$kb = [math]::Round((Get-Item $zip).Length / 1KB)
Write-Host "homebrew: $($files.Count) files, $kb KB -> $zip" -ForegroundColor Green
