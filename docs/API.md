# LAN API (for player apps)

The DM app serves plain JSON on `http://<dm-ip>:8420` (port configurable).
Reads are open to anyone on the network. Writes require the campaign's join
code when one is set: header `X-Join-Code: 1234` or `?code=1234`.

The API is for the apps, not for web pages on other sites. It sends no CORS
headers and refuses (403) any request that carries an `Origin` other than the
server itself, and any request whose `Host` is a public domain name rather than
an IP address, `localhost`, a bare machine name or a name ending in `.local`,
`.lan`, `.home.arpa`, `.internal` or `.localhost`. That keeps a web page a
player happens to have open from reaching the server, directly or by pointing
its own domain at the DM's address (DNS rebinding).

| method | path | notes |
|--------|------|-------|
| GET | `/` | human status page |
| GET | `/api/info` | `{app, version, campaign, revision, join_code_required, characters, encounter_active, packs}` |
| GET | `/api/rules` | skills, PB table, XP table, conditions… |
| GET | `/api/content` | `{species: n, classes: n, …}` |
| GET | `/api/content/{kind}` | `[{id, name}]` — kind is a folder name (`spells`) |
| GET | `/api/content/{kind}/{id}` | full entry, tagged with `"kind"` |
| GET | `/api/characters` | `[{id, name, player, level, class_line}]` |
| GET | `/api/characters/{id}` | the character's choices (same shape as the TOML) |
| PUT | `/api/characters/{id}` | replace it wholesale. DM only: needs the `dm_code`. |
| POST | `/api/characters` | create; body is a character, `id` optional (made file-safe like a name: `"Thia Moon"` → `thia_moon`). DM only: needs the `dm_code`. |
| GET | `/api/characters/{id}/sheet` | every derived number: abilities, saves, skills, AC, HP, attacks, spellcasting, features, inventory, trace |
| GET | `/api/characters/{id}/sheet.html` | printable 5E sheet |
| GET | `/api/encounter` | player-safe view: visible combatants, positions, conditions, current turn; monster HP only if the DM allows |
| POST | `/api/roll` | `{"formula": "1d20+5"}` → `{total, rolls}`. At most 200 characters, 1000 dice in all and 10000 sides a die (400 otherwise; the same dice limits apply to every roll). |
| GET | `/ws` | WebSocket; sends `{"type":"revision","revision":N}` whenever anything changes — then re-fetch what you need |

## Player-safe views (use these in the player app)

Same shapes as above, with DM-only data removed: content entries marked
`hidden = true`, inventory items with `hidden = true` ("fog of war" for
loot), every `dm_notes` field, and the sheet's internal trace. Numbers are
not changed: a hidden ring still gives its +1.

| method | path |
|--------|------|
| GET | `/api/player/content/{kind}` |
| GET | `/api/player/content/{kind}/{id}` |
| GET | `/api/player/characters/{id}` |
| GET | `/api/player/characters/{id}/sheet` |
| GET | `/api/player/encounter` (alias of `/api/encounter`): with an `X-Device-Id` header, without the combatants that player's character can't see (invisible or hidden) |
| PATCH | `/api/player/characters/{id}` — body is a `PlayerPatch` (any of `hp, death_saves, spells, conditions, exhaustion, inspiration, currency, inventory, notes, appearance, personality, ideals, bonds, flaws, backstory, player, custom, fate, journal`); `fate` is `{thread, personalization, spend_twist}`: a thread is taken only while the character follows none and no other character follows it, and a Twist can only be spent (stages and rewards are the DM's); needs the join code; returns the updated player view. Hidden items and DM notes are preserved server-side; an `inventory` list replaces only the visible items. Once the character has played (`played`, set the first time it is locked), the worth of `currency` can't rise, item quantities can't rise, no item can be added and `inspiration` can only go off. A maximum for hit points is never taken from a player. What isn't allowed is left as it was, so use the character in the answer. |
| PUT | `/api/player/characters/{id}/picture` — body is the character's photo, a PNG at most 1024 pixels a side and 5 MB; kept in `characters/portraits/`. Needs the join code and `X-Device-Id`, and only for the character that device plays or one its player built (403). Returns the `Seat`, whose `picture` is a mark of the photo the DM has (`""` for none; absent when this server takes no photos), so an app knows whether to send its own. |
| DELETE | `/api/player/characters/{id}/picture` — takes the photo away, under the same rules; returns the `Seat`. |

## Who is at the table (devices)

Each player app makes up a random `device_id` on first run and asks the
player for their name. The DM sees every device by name on the Dashboard
("Players at the table") and assigns a character to each.

| method | path | notes |
|--------|------|-------|
| POST | `/api/player/register` | body `{device_id, name}`; needs the join code. Call on connect and on every refresh (it is also the heartbeat). Returns a `Seat`: `{device_id, name, character, character_name, can_choose}`; `character` is `null` until the DM assigns one. |
| POST | `/api/player/claim` | body `{device_id, character}`; when the DM ticked "Players may pick their own character" (`can_choose`), or, between sessions, for one of the player's own characters (`Seat.mine`); else 403. 409 if another device holds that character. Returns the `Seat`. |
| GET | `/ws?device=<device_id>` | same socket as `/ws`; while it is open the device shows as online. |

A device counts as online for 45 s after its last check-in. Send
`X-Device-Id` with `PATCH /api/player/characters/{id}`: unless picking is
allowed, the server refuses (403) edits to a character that is not assigned
to that device. Assignments are saved in `campaign.toml` under `[[devices]]`.

## Player-made characters

Between sessions a player may build a character in the app and upload it.
The DM switches between "Between sessions" and "Game in progress" on the
Dashboard (`settings.game_live` in `campaign.toml`) and sets the level new
characters start at (`settings.player_start_level`, default 1). While a game
is live, uploads are refused and the DM assigns characters instead.

`Seat` carries what the app needs to know: `game_live`, `start_level`,
`rolled` (the ability scores the server rolled for this device, empty until
asked), `made_character` (the assigned character is one this player built),
`can_create` (no game running, and either nothing assigned or the
assigned character is the player's own, which they may rebuild) and
`allow_rule_breaks` (the DM lets this device pick options its character
doesn't qualify for: campaign-wide `settings.allow_rule_breaks`, or the
character's own `allow_rule_breaks`), `mine` (every character of this player:
the ones this device built, the ones whose `player` is the device's name, and
the one it plays; as `{id, name, player, level, class_line, locked}`) and `made` (the
ids in `mine` this device built). Each device remembers every character it
built in `[[devices]] made_all` (`made` is the latest).

| method | path | notes |
|--------|------|-------|
| GET | `/api/player/builder` | → `{species, classes, subclasses, backgrounds, feats, items, item_entries, rules, start_level, spells, extras, fateweaving, fateweaving_book, fateweaving_taken}`: every non-hidden choice, item names (id → name) and the full item entries, the rules tables and every visible spell, enough to build and preview a character offline and to explain every pick. `extras` holds the books' own decks, tables and lists players may read, without their DM notes; `fateweaving` holds the Threads of Fate without their touchpoints, `fateweaving_book` the optional book they come from (the player app leaves them out while it is off), `fateweaving_taken` the threads characters already follow. |
| GET | `/api/player/picture/{kind}/{id}` | The picture of a content entry players may read (`?entry=N`: the Nth entry of an extra). Never a hidden entry's or a creature's, and only a file beside the entry's own; needs the join code. |
| GET | `/api/player/fate/{id}` | A Thread of Fate's symbol (PNG or JPEG); needs the join code. The player app asks only for threads in the options it shows, so none from a book the player has off. |
| POST | `/api/player/abilities/roll` | body `{device_id}`. The server rolls 4d6-drop-lowest six times, stores the set on the device, writes it to the campaign log and returns the `Seat`. Calling again returns the same set until the DM clears it (↻ on the device's row). 403 while the game is live. |
| POST | `/api/player/level_up` | body `{device_id, pick}`: take one level the DM gave the character this device plays (its `level_ups`; 409 if there is none or a pick is not legal). `pick` is `{class, subclass, advancement, choices, expertise, skills, tools, roll}`, all but `class` optional; `choices` holds only the new picks by feature name, `roll: true` lets the server roll the hit die. Returns an `ActionResult`. |
| GET | `/api/player/letters` | (`X-Device-Id` header) → what the DM sent this device's character alone, oldest first: `[{id, text, offer, price, hp}]`. `offer: true` is a second chance at life: `price` is what it costs (empty when there is none, or when the DM keeps it secret), `hp` the hit points they come back with. Empty for a device without a character. |
| POST | `/api/player/letters` | body `{device_id, id, answer}`: `read` for a scene, `accept` or `refuse` for an offer. Returns the letters left; 409 when the DM took it back, it was answered already, or the answer doesn't fit. |
| GET | `/api/player/asks` | (`X-Device-Id` header) → the rolls the DM asks of this device's character: `[{id, label, bonus, mode, reason, dc}]`. `dc` only when the DM shows it. A roll with `damage` set (`"3d8"`) is no d20 but the damage of their spell area that caught someone: rolled with `POST /api/player/asks` like any other; the target's save follows. |
| POST | `/api/player/asks` | body `{device_id, id, dice}`: make that roll. Returns an `ActionResult`; whether it passed is only said when the DC is shown. |
| GET | `/api/player/journal` | (`X-Device-Id` header) → `{given, calendar, today}`: what the DM shared with this device's character (`given`: `[{id, seq, type, name, text, picture}]`, `seq` goes up with each update), and the setting's calendar. Links to entries the character doesn't have are sent as plain words. |
| GET | `/api/player/given/{id}/picture` | (`X-Device-Id` header) The picture of something shared with this device's character, when the DM sent it along; else 404. |
| POST | `/api/player/characters` | body `{device_id, character, gear}`; needs the join code and a registered device. 403 while the game is live, 409 if the DM assigned this device its character, 400 with a readable reason if a choice is not legal. Returns 201 and the new `Seat`; the character is assigned to the device. With `add: true` (current apps) the upload is a new character and the player's others stay; `replace: "<id>"` updates one of the player's own characters instead (409 if it isn't theirs). Without `add` (older apps), if the device already plays a character it made, that one is replaced. The player app calls this by itself whenever a finished draft changes, so a run of replacements under the same name leaves one "updated their character" line in the log instead of one per change. |

The server keeps only what a player may choose: name, species, one class at
the campaign's start level, the subclass (required once the class has
reached its subclass level), background, base ability scores, class skill
picks, one improvement per ASI level reached (`advancements`: +2 to one
ability, +1 to two, or a feat), `choices` (fighting style, invocations and
other class options, each checked against its feature's option list and
count), known and prepared spells, and the free-text fields. A pick the
character doesn't qualify for (a feat or option whose `requires` fails, a
spell too high to cast) is refused with the reason unless the DM allows rule
breaks for the campaign or for the character being rebuilt. `ability_method`
must be `standard_array`, `point_buy` or `rolled`; rolled scores must be
exactly the set the server rolled for that device. Modifiers, extra items,
XP, HP overrides and DM notes in the upload are dropped.

A character is locked (`locked`) the first time a game goes live with it in
the campaign: then a `replace` is refused with 403 until the DM unlocks it.
An unlocked character that has played may be replaced by its player also
while a game is live; its level must stay the same, and its items, coins,
wounds, used slots and id stay as they are.

Starting gear comes from the class's and background's `starting_equipment`
lines, in that order. In a line with an "or", " or " and commas
separate the options ("A, B or C") and "+" or "and" join the things in one
option; a line without "or" is a list you get all of. `gear[i]` picks the option
of line `i` (0 = first). Words that match an item id or name become that
item ("20 arrows" → 20 × `arrow`), "10 gp" becomes money, and anything else
is kept as a free-text item for the DM to settle.

`POST /api/characters` and `PUT /api/characters/{id}` (which take a whole
character, unchecked) need the `dm_code`.

## DM remote control

Require the campaign's `dm_code` (header `X-DM-Code` or `?dm_code=`); refused
while it is empty.

| method | path | body |
|--------|------|------|
| POST | `/api/dm/characters/{id}/inventory` | `{item, qty?, hidden?, custom?, name?, notes?, dm_notes?}` → `{index}` |
| PATCH | `/api/dm/characters/{id}/inventory/{index}` | any of `{hidden, qty, equipped, attuned, notes, dm_notes}` |
| DELETE | `/api/dm/characters/{id}/inventory/{index}` | |
| GET | `/api/dm/devices` | → `[{id, name, character, online, last_seen}]` |
| PUT | `/api/dm/devices/{id}` | `{character: "<id>"}` assigns, `{character: null}` unassigns → `Seat` |
| DELETE | `/api/dm/devices/{id}` | forget the device |

All JSON mirrors the TOML files one to one (same field names), so a player
app can cache a character as TOML or JSON interchangeably.

## The map

See `docs/MAPS.md`. `GET /api/encounter` no longer carries the map's content
(only its name and size), and a creature the party cannot see has no `pos`.

| method | path | notes |
|--------|------|-------|
| GET | `/api/player/map?device=<device_id>` | → `MapView`: what that device's character may know. `cells` (terrain rows, `?` = never seen), `seen` (`0` never, `1` remembered, `2` in view), `light` (`0` dark, `1` dim, `2` bright), `walls`, `lights`, `props`, `markers`, `tokens` (`mine` = this player may move it), `picture` (the picture drawn under the map, when it has one), `effects` (spells that went off in the last 8 seconds, as far as the viewer sees them: `seq` to play each once, `spell`, `look`, `from`, `hits`, `cells`, `origin`, `picture`), `lasting` (spells that stay: `id`, `name` and `spell` when the viewer may know them, `look`, `cells`, `origin`, `rounds_left`, `mine`, `moves`), `concentrating` (the spell this player's own character concentrates on, `""` when only the condition is set), `distance_rule`. Without a device, the whole party's view. |
| GET | `/api/player/map/picture` | The picture under the map in play (`picture` in the `MapView` names it), as PNG, JPEG or WebP; needs the join code. 404 when it has none. |
| GET | `/api/player/model/{key}` | A painted 3D model's pictures as a token (PNG: 16 facings in four rows of four, east first and then clockwise, each with the middle of its base 72% of the way down), by the `model` of a token in the `MapView`; needs the join code. Only for a token on the map that the party can see right now: 404 otherwise. Never the model itself. A token's `model` is empty when it has none; the key changes when the pictures are made again. |
| GET | `/api/player/token/{key}` | A token's picture (PNG, JPEG or WebP), by the `picture` of a token in the `MapView`; needs the join code. Only for a token on the map that the party can see right now: 404 for a hidden one or any other. In the `MapView`, a token's `picture` is empty for a drawn figure, and `top_down` says the picture is seen from above (turn it the way the token faces) rather than a round portrait. |
| POST | `/api/player/map/move` | body `{device_id, x, y}`; needs the join code. Walks the device's own character there. 409 with the reason when there is no way, it is too far or someone is standing there; 403 when it is not their turn. → `{feet, map}`. |
| POST | `/api/player/map/door` | body `{device_id, x, y}` (a point in squares). Opens or closes the door nearest that point if the character is next to it and it is not locked. → `{feet: 0, map}`. |

## Playing (rolls, attacks, spells, turns)

Everything here needs the join code and a `device_id` that has a character.
The dice are rolled on the server. `mode` is `normal`, `advantage` or
`disadvantage`. Each call answers `{text, hit, total, damage}` and adds a
line to the table feed; a refusal is 409 with the reason.

| method | path | notes |
|--------|------|-------|
| GET | `/api/player/table` | → the last 60 `TableEntry` `{seq, time, who, text, kind}`: what everyone at the table has seen happen. `kind` is `roll`, `attack`, `spell`, `turn` or `rest`. A hidden death save is only "rolls a death save". Lines meant for the DM alone are left out. |
| GET | `/api/player/spells` | → every spell players may read. |
| POST | `/api/player/spells` | body `{device_id, known: [ids]}`. Sets the spells the character knows, within what its class allows (see `docs/PLAYING.md`); with rule breaks allowed, any visible spell on the class list. While a game is live, spells can be added but not dropped. → the character. |
| POST | `/api/player/roll` | body `{device_id, formula, label, mode}`. A roll the whole table sees. |
| POST | `/api/player/attack` | body `{device_id, attack, target, mode}`; `attack` is an index into the sheet's `attacks`, `target` a combatant id. Rolled against the target's armor class; damage is applied unless the campaign setting `players_apply_damage` is off. Optional: `how` for an attack a feature gives (`frenzy`, `retaliation`, `giant_killer`, `horde_breaker`, `volley`, `whirlwind`), `quiver` (Quivering Palm), `hurl` (Hurl Through Hell), `knock_out` (a melee attack that knocks out instead of killing). |
| POST | `/api/player/cast` | body `{device_id, spell, slot, targets: [ids], mode, aim, item, metamagic, protect, heighten}`. `slot` 0 = cantrip or ritual, or a spell an invocation casts at will. `metamagic` (optional) lists Metamagic options (`careful`, `distant`, `empowered`, `extended`, `heightened`, `quickened`, `subtle`, `twinned`), paid in sorcery points; `protect` the targets Careful Spell shields; `heighten` the target with disadvantage. `overchannel: true` is an evoker's Overchannel (a wizard spell of 1st to 5th level at its highest damage). With `item` (an item id the character carries) the spell is cast from its charges: `slot` is then the charges to spend (more raise the level where the item allows), and no slot is spent. `aim` (optional) puts a spell with an area on the map: `{x, y, angle}`, the square and the direction in radians; `targets` are then those in the area. 409 with nothing spent when it can't reach. Spends the slot, then attack roll / saving throws / healing per target as the spell says. |
| POST | `/api/player/do` | body `{device_id, action, arg}` with `action` = `end_turn`, `short_rest`, `long_rest`, `hit_die` (`arg` = `"d8"`), `death_save`, `dash`, `drop_concentration` (at any time, also off their turn), `end_spell` (`arg` = the `id` of a spell of theirs in the map's `lasting`) or `move_spell` (`arg` = `"id,x,y"`, in squares; only a spell that can be moved, on their turn), `use_item` (`arg` = an item id, or `"item,target"` for a creature within 5 feet), `recharge` (`arg` = an item id whose dawn charges are owed), `recover_ammo` (after a fight), `cutting_words` (a bard's reaction to the hit in their `tactics`), `grapple`, `shove_prone` or `shove_push` (`arg` = a combatant id; on their turn, their Athletics), `escape` (from a grapple), `release` (let go of whom they hold), `stand_up` (from prone, half their speed), `hide` (the Hide action, their Stealth), `resilience` (`arg` = a damage type, for Fiendish Resilience), `explode` (`arg` = an explosive's item id). A dead character (0 HP, three failed death saves) gets 409 for all but `end_turn`; a long rest also needs at least 1 HP. While the DM hides death saves (`Seat.hide_death_saves`), `death_save` only answers that it was rolled, also for a stable or dead character, rests and `hit_die` at 0 HP always get the same 409, and `death_saves` and the `stable` condition are left out of every player view until the DM marks the character `dead`. |
| GET | `/api/player/calls?key=&slot=&targets=` | → what a spell or an item's power would call, or the shapes it gives the targets (`dnd_core::calling::CallView`), or `null`. The pick goes with the cast, as `call: {offer, creatures, at}`. |
| GET | `/api/player/companions` | → the creatures this device's character called (`dnd_core::companions::CompanionView`). |
| POST | `/api/player/companions` | body `dnd_core::companions::CompanionReq`: one of them attacks, acts, dashes, ends its turn… `/api/player/map/move` moves one with its `token`. |
| POST | `/api/player/do` (more actions) | `counterspell` (`arg`: the slot level) and `let_spell` answer a spell that waits to be countered (the sheet's `tactics.counter`); `search`; `move_mode` (`arg`: `walk`, `climb`, `swim`, `squeeze`, `fly`); `avert` (`arg`: `on` or `off`); `mount` (`arg`: a combatant id, or empty to dismount), `mount_dash`, `mount_disengage`, `mount_dodge`; `hold_breath`, `breathe`; `douse`; `use_object`; `dispel_area` (`arg`: `<area id>,<slot level>`, for one whose `tactics.dispel` lists slots). A flask of acid, alchemist's fire, holy water or oil is thrown with `use_item` and `arg` `<item>,<target>`. A spell scroll is read with `/api/player/cast` and its `item`. |
| POST | `/api/player/use` | body `{device_id, feature, target, amount, choice}`: a limited feature's Use button (see `dnd_core::features::use_kind`). For `Wild Shape`, `choice` is a beast's creature id from the sheet's `beast_shapes`, or `revert` to change back; for `Draconic Presence` it is `awe` or `fear`, for `Primeval Awareness` a slot level, for `Channel Divinity: Preserve Life` the shares as `id=points,id=points`; while in a shape the sheet's numbers are the beast's and `beast_form` names it. Returns an `ActionResult`; 409 with the reason when it can't be used. |

`PATCH /api/player/characters/{id}` can no longer change which spells are
known (only `prepared`, `slots_used`), and now also takes `uses` (uses spent
of limited features, by feature name). For a dead character the patch's
`hp.current` and `death_saves` are ignored: only a revival spell
(`/api/player/cast` with revivify, raise dead…) or the DM brings them back.
