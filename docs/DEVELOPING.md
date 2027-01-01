# Developing

How to build, test and look at the apps while working on them.

## Build and test

```text
cargo build --release --workspace            # both apps and the server
cargo build --release -p dnd-player --example demo   # the player demo
cargo test --workspace
```

`--examples` on its own builds *only* the examples, not the apps, so build
the apps and the demo separately. On Windows a build fails with "Access is
denied" while the app it would replace is running: close it first (the app
saves on exit).

The tests load the real `content/` pack, so a broken TOML file, a feature
that grants a spell that doesn't exist, a background without its suggestion
tables or an entry without a usable description fails `cargo test`.

## PR checks

`.github/workflows/ci.yml` runs on every pull request and every push to
`master`. Every job must pass:

| job | what it runs | locally |
|-----|--------------|---------|
| Linux, Linux ARM64, Windows, macOS | build everything (apps, server, examples, tests), then every test | `cargo build --locked --workspace --all-targets && cargo test --locked --workspace` |
| Minimum Rust | `cargo check` with the `rust-version` in `Cargo.toml` (1.94) | `cargo +1.94 check --locked --workspace --all-targets` |
| Lints | clippy, failing on its error-level lints and on `future_incompatible` (code a future Rust will refuse); rustdoc with warnings as errors | `cargo clippy --workspace --all-targets -- -D future_incompatible` and `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps` |
| Android APK | `./build-android.sh --release` (NDK and platform versions read from `build.gradle.kts`) | the same |
| Android Gradle | cargo-ndk + Gradle 8.7, the way `build-android.ps1` builds on Windows | `.\build-android.ps1` |
| UI smoke test | `./build-linux.sh`, then every DM tab and character sub-tab, the player app's start screen and builder tabs, and every tab of the player demo, on a virtual display; fails when an app crashes, hangs or draws a blank window | `.github/scripts/ui-smoke.sh` (see its header) |
| Dependencies | `cargo deny check licenses bans sources` (`deny.toml`: permissive licenses only, crates.io only) and `cargo machete` (unused dependencies) | the same, after `cargo install cargo-deny cargo-machete` |
| Dependency review | on PRs: fails when the PR adds a dependency with a known vulnerability (moderate or worse) | - |
| Repo checks | `.github/scripts/repo-checks.sh` (files `.gitignore` excludes, binaries, files over 2 MB, CRLF line endings, lost executable bits, conflict markers), shellcheck on the scripts, actionlint on the workflows | `.github/scripts/repo-checks.sh` |
| Spelling | typos, with the allowed words in `_typos.toml` | `typos` |

`--locked` fails a PR that changes dependencies without updating
`Cargo.lock`. Clippy's style warnings and plain compiler warnings show on
the PR but don't fail it. Formatting isn't checked: the code is
hand-formatted and `cargo fmt` would rewrite most files. A new push to a PR
cancels the run it replaces.

On GitHub the ruleset "PR checks must pass" (Settings > Rules > Rulesets)
makes `master` require every job above, by name and from GitHub Actions
only, so a PR can't be merged until they all pass. A PR doesn't have to be
up to date with `master` first. Repository admins can bypass it, so the
owner can still push straight to `master`. If a job in `ci.yml` is renamed,
rename it in the ruleset too, or every PR waits for a check that never comes.

Each run keeps three downloads for 14 days on its Summary page:
`dnd-player-apk` (try the PR on a phone; it is signed with a throwaway
debug key made on the runner, so uninstall a locally built copy first),
`ui-screenshots` (every screen the smoke test opened, as PNG pictures, to see what a
PR changed) and `dnd-dm-linux-x86_64` (the `build-linux.sh` archive).

`.github/workflows/security.yml` checks `Cargo.lock` against the RustSec
advisory database (`cargo deny check advisories`) every Monday, on `master`
when `Cargo.lock` changes, and on PRs that change it. It isn't a required
check, since a new advisory can appear without any change here. Advisories
that are known and can't be fixed yet are listed in `deny.toml` with the
reason; remove an entry once its fix can land.

### Old saves

`crates/dnd-core/tests/old_saves.rs` opens every campaign in
`crates/dnd-core/tests/saves/` (each written by an older build, named
`<date>-<commit>`), checks that every character and map comes back and that
each sheet still builds, then saves and reloads it. It exists because
`load_campaign` doesn't stop for a character file it can't parse: it leaves
the character out with a log line, and the next save (the DM app saves on
exit) deletes the file. A field added to `Character`, `Campaign` or
`MapState` without `#[serde(default)]`, or a renamed or retyped field, does
exactly that to every existing save.

Never edit an old save to make the test pass; make the new code read it.
When the format changes on purpose, add a save from the new build next to
the old ones:

```text
cargo run -p dnd-core --example demo_campaign -- content /tmp/new-save
cp -r /tmp/new-save/demo_the_sunless_cellar crates/dnd-core/tests/saves/<date>-<commit>
```

## Seeing the apps without a screen

egui windows can't be captured from a script (screen grabs come back white),
so each app can save its own frame and exit. Keep screenshot runs on a
*copy* of a campaign: the DM app opened with `DND_DM_SHOT` never saves, and
one opened with `DND_DM_CAMPAIGN` saves back to that folder, never over the
campaign of the same name in `saves/`.

DM app (`target/release/dnd-dm.exe`):

| variable | effect |
|----------|--------|
| `DND_DM_SHOT=<file.bmp>` | save a picture after ~45 frames, then exit; never saves the campaign; doesn't start the server |
| `DND_DM_CAMPAIGN=<dir>` | open that campaign folder (and save back to it) |
| `DND_DM_VIEW=dashboard\|content\|characters\|creatures\|encounter\|map\|setting\|campaign\|tarot\|soundboard\|draw` | which tab |
| `DND_DM_ADD_SETTING=1` | open the Add setting window |
| `DND_DM_SETTING_TAB=overview\|calendar\|files\|timeline\|graph\|maps\|content` | which tab of the Setting screen (with `DND_DM_SELECT`, the entry or map open) |
| `DND_DM_CAMPAIGN_TAB=game\|notes\|timeline\|files\|sheets` | which tab of the Campaign screen |
| `DND_DM_TIMELINE=line` | the timeline drawn as a line |
| `DND_DM_SELECT=<id>` | with `DND_DM_TOOLS=weather` or `downtime`: the kind of weather or the activity explained |
| `DND_DM_GUIDE=<id>` | the Guide tab opens this guide of `guides/`, not the campaign's; `DND_DM_CAMPAIGN=none` runs no campaign |
| `DND_DM_READ=<id>`, `DND_DM_FIND=<text>` | with `DND_DM_CONTENT_KIND`: the entry opened in the list to read, and what is typed in the search |
| `DND_DM_CREATURE_TAB=lore\|pictures` | on the Creatures screen with `DND_DM_SELECT`, the tab of the creature shown |
| `DND_DM_CONTENT_KIND=<folder>` | on the Content tab, the kind shown (`spells`, `items`...; `tokens` for the Tokens tab); with `DND_DM_SELECT`, the entry open (on the Creatures screen too) |
| `DND_DM_ENCOUNTER_TAB=future` | the Future tab of the Encounters screen |
| `DND_DM_DROP=<file>;<file>` | with `DND_DM_SHOT`: these files are dropped on the window once, as if dragged there (they are really copied) |
| `DND_DM_PLAY=<name>` | with `DND_DM_DROP`: the frame after the drop, play the track or soundboard pad of that name (it is heard) |
| `DND_DM_INSTRUMENT=<id>` | on the soundboard: the Instruments tab with that one in hand; `lute+tune`: with a tune just recorded |
| `DND_DM_VOICE=<name>` | on the soundboard: the Voices tab on that entry of the setting, with something said |
| `DND_DM_TOKEN_SAVE=1` | with `DND_DM_DROP` on the Tokens tab: each photo is saved as a circle token as it opens (really saved) |
| `DND_DM_DROP_CHOICE=new\|under` | with `DND_DM_DROP` on the Map tab: answers the dropped picture's question (a new map, or under the map open) |
| `DND_DM_TAROT_TAB=deck\|encounters\|fate` | which tab of the Tarot screen (`fate`: Fateweaving) |
| `DND_DM_EXTRA_PICK=<n>` | an extra open on the Content screen shows its nth entry (from 0) as come up |
| `DND_DM_SELECT=<id>` | the selected character (Characters tab) or combatant (Encounter tab) |
| `DND_DM_MESSAGES=all\|<character id>` | starts with the ✉ Messages window open: every whisper, or that character's conversation |
| `DND_DM_CAST=<spell id>` | on the Map tab: the selected combatant aims that spell |
| `DND_DM_SHOT_SPELL=<seconds>` | with `DND_DM_CAST`: cast it, and take the picture that long into its animation |
| `DND_DM_CHAR_TAB=build\|sheet\|inventory\|spells\|modifiers\|notes\|player_notes\|model` | which character sub-tab |
| `DND_DM_DRAW_TOOL=move\|stamp\|scatter\|pen\|area\|name` | the tool in hand on Draw maps (`DND_DM_SELECT` names the drawing) |
| `DND_DM_DRAW_SEND=setting\|map\|file` | the drawing is sent there, and the picture shows where it went |
| `DND_DM_PAINT=1` | the 3D model on the screen is open for painting |
| `DND_DM_SHOT_SIZE=1366x768` | window size in points |
| `DND_DM_SHOT_ZOOM=1.5` | mimic Windows display scaling (125 % = 1.25, 150 % = 1.5) |
| `DND_DM_SHOT_POINTER=900,500` | keep the mouse pointer there (points), so hover-only things such as the scroll bars are in the picture |
| `DND_DM_SHOT_CLICK=1` | with `DND_DM_SHOT_POINTER`: click there once, part way through the run |
| `DND_DM_SHOT_DRAG=150,-40` | with `DND_DM_SHOT_POINTER`: press there and drag by that much (points) |
| `DND_DM_SHOT_SCROLL=200` | with `DND_DM_SHOT_POINTER`: turn the wheel there (points; below 0 scrolls down) |

Player demo (`target/release/examples/demo.exe`, a wizard and a fighter in a
cellar with two goblins, server on 127.0.0.1 only):

| variable | effect |
|----------|--------|
| `DND_PLAYER_SHOT=<file.bmp>` | save a picture and exit |
| `DND_PLAYER_TAB=stats\|combat\|spells\|items\|persona\|notes\|map\|dice` | which tab |
| `DND_PLAYER_CREATE="species,class,background"` | open the character builder with those picks |
| `DND_PLAYER_FIND=<text>` | that text is typed already in the builder's *Type to find* boxes |
| `DND_PLAYER_SCROLL=<points>` | start the builder or the sheet scrolled down |
| `DND_PLAYER_DEMO_FATE=<folder>` | give Thia a Thread of Fate from a book's `fateweaving/` folder (demo only) |
| `DND_PLAYER_DEMO_PACK=<folder>` | add a book's extras, spells and tokens to the demo game (a `tokens/circle/C_Goblin_Small.png` gives its goblins a picture) |
| `DND_PLAYER_DEMO_MODELS=<folder>` | Thia and the goblins stand on the map as painted models: `models/thia.stl` and `creatures/goblin.toml` with its model in that folder (demo only) |
| `DND_PLAYER_DEMO_HEIGHT=<points>` | the demo window's height |
| `DND_PLAYER_DEMO_CAST=<spell id>` | Thia casts that spell every 3 seconds (demo only) |
| `DND_PLAYER_SHOT_SPELL=<seconds>` | take the picture that long into the first spell's animation |
| `DND_PLAYER_DEMO_LEVEL=<level>` | Thia is locked at that level and the DM gives her the next (demo only) |
| `DND_PLAYER_DEMO_DOWN=1` | Thia is at 0 hit points and the DM hides death saves (demo only) |
| `DND_PLAYER_DEMO_LETTER=scene\|offer` | the DM sent Thia a death scene, or a second chance (demo only) |
| `DND_PLAYER_SCREEN=edit\|level` | open *Edit*, or the level-up screen |
| `DND_PLAYER_DEMO_NOTES=1\|new` | Thia has notes, and entries the DM shared (`new`: she isn't told of them yet) (demo only) |
| `DND_PLAYER_DEMO_ASK=save:dex` | the DM asks Thia for that roll (demo only) |
| `DND_PLAYER_DEMO_MESSAGES=1\|whisper` | Thia's player and the DM have written and Borin whispered; `whisper`: Thia whispers to Borin and is asked to roll (demo only) |
| `DND_PLAYER_NOTE=timeline\|line\|web\|<name>` | on the Notes tab: that page, or the entry of that name |
| `DND_PLAYER_AIM=<spell id>` | on the Map tab: start aiming that spell |

Convert BMP to PNG with PowerShell:

```powershell
Add-Type -AssemblyName System.Drawing
$b = [System.Drawing.Bitmap]::FromFile("C:\path\shot.bmp"); $b.Save("C:\path\shot.png", [System.Drawing.Imaging.ImageFormat]::Png); $b.Dispose()
```

On Linux, with ImageMagick:

```sh
magick shot.bmp -filter Lanczos -resize 1440x900 -strip shot.png   # DM app
magick shot.bmp -filter Lanczos -resize 430x880 -strip shot.png    # player app
```

On a display scaled to 200 % the BMP comes out at twice the window size,
hence the resize; the README pictures are 1440x900 (DM) and 430x880
(player). For README pictures, point `DND_DM_HOME` at a short relative
folder (run from its parent, `DND_DM_HOME=dnd-dm-demo`) so the Dashboard
doesn't show a home path, and take the player's start screen under
`unshare -rn` (no network) so its "you are <address>" line doesn't show the
machine's own LAN address.

## A practice table (playing a fight without a DM)

```text
cargo run --release -p dnd-player --example table            # port 8421, this machine only
cargo run --release -p dnd-player --example table -- --lan   # reachable from the Wi-Fi
```

A real server with the cellar fight on it. The first device to connect
plays Thia the wizard; the goblins and Borin take their own turns, and two
more goblins come when the first two are beaten. Over USB:
`adb reverse tcp:8421 tcp:8421`, then connect the phone to `127.0.0.1:8421`.
Everything a player does is also reachable with `curl` (see
`docs/API.md`, "Playing"), which is how a session can be scripted while
taking pictures with `DND_PLAYER_SHOT`.

## Fonts

egui's built-in font has no arrows (→ ↓ ▾), check marks (✓ ✗) or many
symbols; they draw as boxes. Use plain text, or draw the shape (the (i)
icon in `crates/dnd-mapview/src/help.rs` is painted, not typed). A few
emoji the font does have are used on buttons; check a new one with
`cargo run -p dnd-mapview --example glyphs`.

## Where things live

| what | where |
|------|-------|
| rules engine, sheet maths | `crates/dnd-core/src/sheet.rs` |
| playing (attacks, spells, rests, death, turns) | `crates/dnd-core/src/play.rs` |
| where a spell's area lands, who sees it, how long it stays | `crates/dnd-core/src/spellfx.rs` |
| spell animations, spells that stay, aiming on the map | `crates/dnd-mapview/src/spells.rs`, `lasting.rs`, `aim.rs` |
| what a character qualifies for | `crates/dnd-core/src/requirements.rs` |
| player-made characters (upload sanitising, suggestions) | `crates/dnd-core/src/builder.rs` |
| plain-language glossary for the (i) icons | `crates/dnd-core/src/glossary.rs` |
| entry summaries for the (i) icons | `crates/dnd-core/src/describe.rs` |
| text with `[[links]]`, the drawn timeline, the Web Graph (both apps) | `crates/dnd-mapview/src/links.rs`, `timeline.rs`, `web.rs` |
| rolls asked for, shared files, players' notes | `crates/dnd-core/src/asks.rs`, `journal.rs` |
| the (i) icon itself | `crates/dnd-mapview/src/help.rs` |
| DM app screens | `crates/dnd-dm/src/ui/*.rs` |
| player app screens | `crates/dnd-player/src/ui/*.rs` |
| LAN server routes | `crates/dnd-server/src/lib.rs` |

## The look (both apps)

Both apps are built from the same few parts, each defined once in its
`theme.rs` (`crates/dnd-dm/src/ui/theme.rs`, `crates/dnd-player/src/theme.rs`):
one control height and corner radius (`H_CTRL`, `R_CTRL`: 30 and 8 on the
desk, 44 and 12 on the phone), one card radius (`R_CARD`), the same colours,
and the same text face (Adwaita Sans, in `crates/dnd-mapview/assets/fonts`,
installed by `dnd_mapview::face::install`). Use the parts rather than
one-off sizes: `theme::primary` for the main action, a plain `ui.button`
for the rest, `theme::chip` / `theme::choice` for on/off and one-of-several
(`selectable_label` is for rows inside menus and tables only),
`theme::line_edit` for one-line text, `theme::card()` and
`theme::section()`. A button may never sit on top of text: where a row has
words and buttons, give the words the room the buttons leave
(`theme::Room`), or put the buttons on their own line. Lists of check boxes
go in a grid so they line up. `docs/PLAYER_APP.md` has the full table.

## Layout rules of thumb

Windows display scaling shrinks the space the app has. Rows of widgets use
`horizontal_wrapped`; a `ComboBox` can't wrap by itself, so `id_combo` in
`crates/dnd-dm/src/ui/mod.rs` starts a new row when the remaining width is
under 200 points (`available_size_before_wrap`, not `available_width`).
Framed tiles don't wrap either: lay them out in rows sized to the panel.

Vertical scroll areas that fill a page or a side panel go through
`theme::edge_scroll` (`crates/dnd-dm/src/ui/theme.rs`): the bar sits on the
window's right edge (a page near it, as in the player app) or on the panel's
separator line (the lists on the left), however narrow the rows, and the
content keeps its margin. A side panel with a list and something under it
(the Content tab's "New race" box) puts that part in a bottom
`TopBottomPanel` first, so the list scrolls instead of pushing it out of a
short window.

## Trying the speech engine

The tests of the real thing need a model and a sound file, so they only run
when asked. They print what was heard and how long it took:

```sh
DND_TEST_WHISPER=speech/base.en DND_TEST_SPEECH=talk.wav \
  cargo test --release -p dnd-dm -- --ignored a_file_becomes real_speech --nocapture
```

`real_speech` takes a WAV of 16 000 Hz, one channel and 16 bits, and
`DND_TEST_NAMES=Thia,Borin` gives it names. `the_model_is_fetched` goes
online; `microphones_here` lists the microphones and records nothing.
