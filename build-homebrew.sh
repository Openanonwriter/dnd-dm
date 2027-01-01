#!/usr/bin/env bash
# Packs your homebrew/ folder into dist/homebrew.zip for the player app.
#   ./build-homebrew.sh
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
# Needs: zip
set -euo pipefail
root="$(cd "$(dirname "$0")" && pwd)"
mkdir -p "$root/dist"
zip_file="$root/dist/homebrew.zip"
rm -f "$zip_file"
cd "$root/homebrew"
dm_files="creature_numbers\.toml|creature_lore\.toml|creature_templates\.toml|works_with\.toml|treasure\.toml|weather\.toml|item_power\.toml|downtime\.toml|traps\.toml|hazards\.toml|higher_level_start\.toml|loyalty\.toml|tool_uses\.toml|optional_rules\.toml|sidekicks\.toml|encounter_difficulty\.toml"
# folders of packs marked `private = true`, one per line
private_dirs="$(grep -rlE --include=pack.toml "^private[[:space:]]*=[[:space:]]*true" . | sed 's|^\./||; s|pack\.toml$||' || true)"
list() { find . -type f | sed 's|^\./||' | grep -E '\.toml$|(^|/)sheet/[^/]+\.(png|jpe?g|webp)$' | grep -vE '(^|/)(maps|drawings|brushes|creatures|encounter_cards|tarot|fateweaving|dm)/' | grep -vE "(^|/)($dm_files)$" | awk -v dirs="$private_dirs" 'BEGIN { n = split(dirs, d, "\n") } { for (i = 1; i <= n; i++) if (d[i] != "" && index($0, d[i]) == 1) next; print }' | sort; }
list | zip -q -9 "$zip_file" -@
echo "homebrew: $(list | wc -l) files -> $zip_file"
