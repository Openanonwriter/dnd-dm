# Packs your homebrew/ folder into dist/homebrew.zip for the player app.
#   .\build-homebrew.ps1
#
# Import the zip on the phone (the homebrew shelf, then pick the .zip): files
# with the same name are written over, so a new zip brings every edit across.
# Only the .toml files go in, with their folders
# (homebrew/TCE/classes/cleric.toml lands as TCE/classes/cleric.toml), and the
# page pictures of a book's own character sheet (its sheet/ folder): the app
# reads nothing else.
# What only the DM uses stays out, so the zip can be handed to players: maps,
# creatures, encounter cards, the tarot deck, the Threads of Fate (the DM
# app sends players their part of those), a book's dm/ folder, and its DM
# tables (treasure, weather, traps, downtime, tools... the list is DM_FILES in
# crates/dnd-core/src/library.rs). So does any pack whose pack.toml says
# `private = true`.
$ErrorActionPreference = "Stop"
$root = $PSScriptRoot
$src = Join-Path $root "homebrew"
$out = Join-Path $root "dist"
$zip = Join-Path $out "homebrew.zip"

Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem

New-Item -ItemType Directory -Force $out | Out-Null
if (Test-Path $zip) { Remove-Item $zip }

$dmFiles = @("creature_numbers.toml", "creature_lore.toml", "creature_templates.toml", "works_with.toml", "treasure.toml", "weather.toml", "item_power.toml", "downtime.toml", "traps.toml", "hazards.toml", "higher_level_start.toml", "loyalty.toml", "tool_uses.toml", "optional_rules.toml", "sidekicks.toml", "encounter_difficulty.toml")
# folders of packs marked `private = true`
$private = @(Get-ChildItem $src -Recurse -File -Filter pack.toml | Where-Object { (Get-Content $_.FullName -Raw) -match '(?m)^private\s*=\s*true' } | ForEach-Object { $_.DirectoryName + '\' })
$files = Get-ChildItem $src -Recurse -File | Where-Object { $_.Extension -eq '.toml' -or $_.FullName -match '\\sheet\\[^\\]+\.(png|jpe?g|webp)$' } | Where-Object { $_.FullName.Substring($src.Length) -notmatch '\\(maps|drawings|brushes|creatures|encounter_cards|tarot|fateweaving|dm)\\' -and $dmFiles -notcontains $_.Name }
$files = @($files | Where-Object { $f = $_.FullName; -not ($private | Where-Object { $f.StartsWith($_) }) })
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
