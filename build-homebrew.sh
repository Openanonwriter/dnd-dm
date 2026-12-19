#!/usr/bin/env bash
# Packs your homebrew/ folder into dist/homebrew.zip for the player app.
#   ./build-homebrew.sh
#
# Import the zip on the phone (the homebrew shelf, then pick the .zip): files
# with the same name are written over, so a new zip brings every edit across.
# Only the .toml files go in (the app reads nothing else), with their folders
# (homebrew/TCE/classes/cleric.toml lands as TCE/classes/cleric.toml).
# Needs: zip
set -euo pipefail
root="$(cd "$(dirname "$0")" && pwd)"
mkdir -p "$root/dist"
zip_file="$root/dist/homebrew.zip"
rm -f "$zip_file"
cd "$root/homebrew"
find . -type f -name '*.toml' | sed 's|^\./||' | sort | zip -q -9 "$zip_file" -@
echo "homebrew: $(find . -type f -name '*.toml' | wc -l) files -> $zip_file"
