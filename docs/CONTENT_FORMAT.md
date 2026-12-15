# Content format

Everything is [TOML](https://toml.io). One entry per file is the normal
style (`homebrew/spells/fireball.toml`). Several entries can share a file using
an array named after the folder: `[[items]]`, `[[spells]]`, `[[creatures]]`…
(or `[[entries]]`).

A file is identified by the **folder** it is in:

| folder        | kind        | required keys          |
|---------------|-------------|------------------------|
| `species/`    | species     | `id`, `name`           |
| `classes/`    | class       | `id`, `name`           |
| `subclasses/` | subclass    | `id`, `name`, `class`  |
| `backgrounds/`| background  | `id`, `name`           |
| `items/`      | item        | `id`, `name`           |
| `feats/`      | feat        | `id`, `name`           |
| `spells/`     | spell       | `id`, `name`           |
| `creatures/`  | creature    | `id`, `name`           |

A file anywhere else needs `kind = "spell"` (etc.) at the top.
Files and folders starting with `.` or `_` are ignored. Everything not listed
below is optional and has a sensible default.

`id` is what other files refer to (`species = "dwarf"`). Use lower-case
letters, digits and `_`. Two packs with the same id: the later pack wins.

Every entry accepts `hidden = true`: player apps then never see it (DM-only
monsters, unrevealed magic items, secret subclasses). The DM app shows it
normally.

You rarely need to touch these files by hand: the **Content** tab edits every
field with forms and writes the TOML for you. Edits to base content are saved
as overrides in `homebrew/`; base files are never changed.

## Packs

A pack is a folder of content (`content/`, `homebrew/`). A `pack.toml` in it
names it, and a folder inside a pack with its own `pack.toml`
(`homebrew/XGE/pack.toml`) is a pack too, which a campaign can switch off on
the Campaign screen:

```toml
name = "Strixhaven: A Curriculum of Chaos"
description = "Options for a game at the magic university."
setting = "Strixhaven"   # optional: only for one world
```

`setting` marks everything in the pack as belonging to one world. The apps
list those options after the general ones, under a "Setting-specific" heading
and grouped by setting, so they don't crowd the everyday choices. Leave it
out for content that fits any game.

```toml
name = "Kickstarter Book"
optional = true          # off on the phone until the player turns it on
```

`optional = true` makes a book players turn on themselves: the player app
keeps its races, classes, feats, spells and items out of the builder and
Browse until the player ticks the book under Homebrew → Optional books. A
pack inside an optional pack is optional too, so a `homebrew/Optional/`
folder whose `pack.toml` says `optional = true` makes every book put in it
optional. An entry that replaces one from another pack (the same id) is
never left out, since the entry it replaced is gone. Characters who already
use something from a book that is off keep it on their sheet and exports.
This is the player's choice of what to see; which books a campaign accepts
is the DM's, on the Campaign screen.

The DM app's Content tab puts every new entry in a book of that folder:
pick one under **Book**, or type a name and press **New book** to make
`homebrew/Optional/<name>/` with its `pack.toml`. A spell of the book goes in
its `spells/` folder, a feat in `feats/`, and so on.

A setting's homebrew has a book of its own: on the Setting screen's
**Content** tab, **Make the <setting> book** makes `homebrew/Optional/<setting id>/`
with `setting = "<setting name>"` in its `pack.toml`, and new races, spells
and the rest made there go in it and open on the Content screen.

## Setting entries (`campaigns/<setting>/entities.toml`)

The Setting screen's **Files** tab keeps the DM's entries about the world:
NPCs, items, locations, factions, organizations, notes, or any type typed in.
An entry can name others it is connected to; the **Web Graph** tab draws them:

```toml
[[entities]]
id = "npc-varra"
type = "npc"
name = "Captain Varra Holt"
visibility = "lore"      # or "dm": only the DM knows it
links = [{ to = "fac-holt", label = "member of" }]
```

An entry can have a picture: `image = "pictures/npc-varra.jpg"`, a PNG, JPEG
or WebP file relative to the setting's folder. The Files tab shows it with a
**Show to players** button: every player's app pops the picture up (with
the entry's name, nothing else) until they close it, and **Stop showing**
takes it away.

Timeline events (`timeline.toml`) list the entries they involve in
`entities = [...]`; an entry's **Add an event** on the Files tab adds one
already linked to it, and the **Timeline** tab lists them all by date.

Text links work as in Obsidian. In an entry's description or DM notes, or an
event's description, `[[Cinderholm]]` links to the entry of that name (case
doesn't matter), `[[House Holt|the Holts]]` shows other words, and
`[[House Holt#History]]` names a part of it. Typing `[[` offers the names of
entries. These links count as connections on the Web Graph, each entry lists
what links to it ("Linked from") and where its name is said without a link,
and renaming an entry rewrites the links to it. A link that names no entry
but reads as a date of the setting's calendar, such as `[[30 Deepdark 1038]]`,
`[[Deepdark 30, 1038 AE]]` or `[[1038-12-30]]`, is a date: it shows on the
Timeline at that day, with a button to make it an event. A link to a name
with no entry yet is drawn faded; clicking it makes the entry.

## Formulas

Any `value`, `condition`, `uses`, `prepared`, `damage` or `hp_formula` string
is a formula. Numbers, `+ - * / % ^`, parentheses, comparisons
(`< <= > >= == !=`), `&&`, `||`, `!`, dice (`1d8`, `d20`, `4d6kh3`, `2d20kl1`),
and functions `floor ceil round abs max min clamp if mod`:

| variable                  | meaning                                  |
|---------------------------|------------------------------------------|
| `level`                   | total character level                    |
| `class.<id>.level`        | levels in one class (`class.fighter.level`) |
| `pb` / `proficiency_bonus`| proficiency bonus                        |
| `str dex con int wis cha` | final ability scores                     |
| `str_mod` … `cha_mod`     | ability modifiers                        |
| `armored`, `shield`       | 1 if wearing armor / a shield            |
| `armor_light/medium/heavy`| 1 if wearing that armor category         |
| `ac`, `hp.max`, `save.<k>`, `skill.<k>`, `caster_level` | available to *later* targets (attacks, features, uses) |
| `xp`                      | experience points                        |
| `chose.<id>`              | 1 if the character picked the option `<id>` under any choice, 0 if not (`chose.ancestry_red`) |

Dice in a sheet value are averaged (`1d4` → 2.5); dice in rolls are rolled.

## Modifiers

```toml
[[modifiers]]
target = "skill.perception"   # see table
op = "add"                    # default add
value = "2"                   # formula; empty = 0
condition = "level >= 5"      # optional
min_level = 5                 # optional shortcut for the same thing
source = "Keen Eye"           # optional; otherwise the feature/item name
note = "vs. traps"            # shown on the sheet
```

Ops: `add`, `set`, `max` (take higher — Unarmored Defense, Gauntlets of Ogre
Power), `min`, `mul`, `grant` (proficiency), `expertise`, `advantage`,
`disadvantage`, `note`. Order of application for a target:
set → add → mul → max → min.

### Targets the engine understands

| target | effect |
|--------|--------|
| `ability.str` … `ability.cha` | ability score (applied first; conditions here may only use base scores and level) |
| `ability_max.str` … `ability_max.cha` | the highest the character's own bonuses raise that score (20 to start; Primal Champion adds 4). The DM's own modifiers and magic items go past it |
| `proficiency_bonus` | PB |
| `save.str` … `save.cha`, `save.all` | saving throw bonus |
| `skill.<key>`, `skill.all` | skill bonus (`expertise` op doubles PB) |
| `passive.perception` / `investigation` / `insight` | passive scores |
| `ac` | final armor class |
| `ac.base` | alternative AC formula candidate, e.g. `op = "max", value = "10 + dex_mod + con_mod"` |
| `hp.max`, `hp.per_level` | hit points |
| `initiative`, `speed`, `speed.fly`, `speed.swim`, `darkvision` | |
| `attack.melee`, `attack.ranged`, `attack.all` | weapon attack rolls |
| `damage.melee`, `damage.ranged`, `damage.all` | weapon damage (dice allowed; shown as a note) |
| `spell.attack`, `spell.dc` | |
| `attack.reach` | melee reach in feet (base 5, or 10 with the reach property): `add 5` for long arms |
| `attack.range` | weapon range in percent (base 100): `mul 2` or `set 200` doubles normal and long range |
| `attack.martial_arts` | the martial arts die (base 0, none): with `max 6`, unarmed strikes and monk weapons (a shortsword, or a simple melee weapon that isn't two-handed or heavy) use the better of Str and Dex and roll at least a d6 |
| `spell.range` | spell range in percent (base 100), for ranges given in feet |
| `proficiency.save.<k>`, `proficiency.skill.<k>`, `proficiency.armor.<x>`, `proficiency.weapon.<item id or category>`, `proficiency.tool.<x>`, `proficiency.language.<x>` | with `op = "grant"` |
| `resistance.<type>`, `immunity.<type>`, `vulnerability.<type>` | damage defenses, with `op = "grant"`: a damage type (`fire`), `all` or `spells`. A `note` says when it holds (`note = "while raging"` shows "Bludgeoning (while raging)"); a `condition` on `chose.<id>` ties it to a pick (a dragonborn resists their ancestry's type) |
| `carrying_capacity` | |
| anything else | collected under "Other" on the sheet — invent your own |

Skill keys are the `key` values from `rules.toml` (`sleight_of_hand`, …).

## Features

Species traits, class/subclass features, background features and creature
traits/actions all use the same shape:

```toml
[[features]]
name = "Second Wind"
level = 1                       # class level (or 1)
description = "…"
uses = "1"                      # formula, optional
recharge = "short_rest"         # free text
modifiers = [ { target = "ac", op = "add", value = "1", condition = "armored" } ]
attack = { to_hit = 4, reach = "reach 5 ft.", damage = "1d6 + 2", damage_type = "slashing" }  # creatures
options = "fighting_style"      # a choice: pick from the feats tagged with this word
choose = "1"                    # how many picks (formula), e.g. "if(class.warlock.level >= 5, 3, 2)"
spells = ["bless", "cure_wounds"]   # granted spells: always prepared, never counted
spell_choice = { count = 1, list = "wizard", level = 0 }   # spells the player picks, granted the same way
expertise = "if(class.rogue.level >= 6, 4, 2)"   # skills to pick for expertise (formula)
spellcasting_ability = "cha"    # its spells cast with this ability ("choice": the one picked under it)
```

**Choices.** A feature with `options` lets the character pick that many
feats carrying the tag (Fighting Style, Eldritch Invocations, Metamagic,
Pact Boon, Draconic Ancestry, the Hunter's techniques, the Land druid's
terrain, a half-elf's +1s and skills). The picks are stored on the
character as `choices = { "Fighting Style" = ["style_defense"] }`; each
picked feat's modifiers and granted spells apply, and it shows on the sheet
as "Fighting Style: Defense". Option feats also carry the tag `option`,
which keeps them out of the general feat list at ability score
improvements. The DM picks on the Characters tab; players pick in the
builder, and the server checks every pick. The built-in options live in
`content/feats/class_options.toml`.

A choice can also give a real feat: `options = "feat"` offers any feat that
isn't a class option (the variant human), and `options = "feat:lucky,skilled"`
offers only the feats named (a background's "one feat of your choice: Lucky
or Skilled"). Prerequisites are checked as for any feat. The pick shows as
"Fortune's Favor: Skilled", and the builder asks for it on the tab of what
gives it: Background, Race or Class.

`options` may name several tags, `"skill_choice,tool_choice"`. Besides the
options in the packs, the app makes a +1 for each ability (see Feats), one for each tool and language in
`rules.toml` and each simple or martial weapon among the items: tags
`tool_choice` (or `tool_artisan`, `tool_instrument`, `tool_gaming`,
`tool_other`), `language_choice` and `weapon_choice` (or `weapon_simple`,
`weapon_martial`). Picking one grants that proficiency. An option that would only give skills, tools or languages the character already has shows in red in the builder, marked "already have", and can't be picked; so does a class skill the background, race or a feat's pick already gives (the DM's Build tab marks it the same way).

**Granted spells.** Spells in a feature's (or feat's) `spells` are always
prepared and don't count against known or prepared limits. Each unlocks
once the character can cast spells of its level (domain spells at cleric
1/3/5/7/9, oath spells at paladin 3/5/9/13/17), so list them all at once.
Species traits take a `level` (character level), so racial magic can arrive
later: the tiefling gets hellish rebuke at 3rd and darkness at 5th.

**Spell picks.** A feature with `spell_choice` lets the player pick `count`
spells of that `level` (0 = cantrip) from a class's `list` (leave it out
for any list; `"cleric,wizard"` for either): the high elf's wizard cantrip,
the Land druid's bonus cantrip. It can narrow the pick further with
`school = "divination,enchantment"`, `ritual = true`, `attack = true` (spells
that need an attack roll) or `from = ["light", "sacred_flame"]` (only those). `up_to = true` makes `level` a
ceiling: any level from cantrips up to it (Magical Secrets' "two spells of a level
you can cast" is `{ count = 2, level = 5, up_to = true }` at 10th level). A
feature can't hold a spell pick and an `options` pick together (both would be
stored under its name): put the spell pick in a feature of its own. The picks are stored in `choices` under the feature's name, are
granted like `spells`, and the server checks them. Players pick in the
builder, under "Spells from your race and features", even when their class
casts no spells.

**Casting ability.** A feature or feat whose spells are cast with an ability
of their own sets `spellcasting_ability`: a key (`"cha"` for a tiefling's
Infernal Legacy, `"int"` for Magic Initiate's wizard), `"choice"` for the
ability picked under it (Fey Touched's +1, picked as `ability_int` …, or a
`casting_int` … `casting_cha` option for a feat that only asks which ability
casts: `options = "casting_int,casting_wis,casting_cha"`), `"choice:<feature
name>"` for the pick of another feature (a fairy's later spells use Fairy
Magic's), or `"as:<feat id>"` for what another feat casts with (Adept of the
Black Robes uses Initiate of High Sorcery's). Its spells, granted or picked,
and those of options picked under it, then show with their own save DC and
attack bonus on the sheet, the exports and the player's Spells tab, and are
rolled with them. Leave it out for spells cast as the character's class.

**In a fight.** `action = "action"`, `"bonus_action"`, `"reaction"`,
`"free"` or `"passive"` on a feature or feat lists it under Actions, Bonus
actions, Reactions, Free (no action needed) or Always on on the player's
Combat tab, with its uses when it runs out. `"free"` is for something used
in a fight without an action (Action Surge, Sneak Attack, Divine Smite);
`"passive"` for something always at work in a fight (Savage Attacks,
Evasion, a fighting style). Leave it out for a feature that doesn't matter
in a fight. The DM can
set it in the Content editor ("In a fight").

**Expertise.** A feature with `expertise` lets the player pick that many
skills they are proficient in for double proficiency (the rogue and bard).
The counts of every such feature add up; the picks are the character's
`expertise`. Players pick in the builder; the server and the DM's rules
check refuse a skill they aren't proficient in, or too many.

## Species

```toml
id = "dwarf"
name = "Dwarf"
size = "Medium"          # Tiny Small Medium Large Huge Gargantuan
speed = 25
speeds = { fly = 30 }    # extra movement modes
darkvision = 60
languages = ["Common", "Dwarvish"]
description = "…"
[[modifiers]] …
[[traits]] …
```

## Classes

```toml
id = "fighter"
name = "Fighter"
hit_die = 10
primary_abilities = ["str", "dex"]
saving_throws = ["str", "con"]            # only the first class grants these
armor_proficiencies = ["light", "medium", "heavy", "shields"]
weapon_proficiencies = ["simple", "martial", "longsword"]   # categories or item ids
tool_proficiencies = []
subclass_level = 3
subclass_label = "Martial Archetype"
asi_levels = [4, 8, 12, 16, 19]
starting_equipment = ["…"]                # free text
[skill_choices]
count = 2
from = ["acrobatics", "athletics"]        # empty = any
multiclass_prerequisite = "Strength 13 or Dexterity 13"   # also "Dexterity 13 and Wisdom 13"
[multiclass]                              # what multiclassing into it gives (SRD table)
armor = ["light", "medium", "shields"]
weapons = ["simple", "martial"]
tools = ["thieves' tools"]              # read like tool_proficiencies
skills = 1                                # to choose from its skill list
[spellcasting]                            # optional; may also sit on a subclass
ability = "int"
progression = "full"                      # full | half | half_up (half caster from 1st level) | third | pact
prepared = "max(1, int_mod + class.wizard.level)"
cantrips_known = [3,3,3,4,…]              # by class level
spells_known = [ … ]                      # for "known" casters
spellbook_start = 6                       # spellbook casters: spells at level 1…
spellbook_per_level = 2                   # …and how many more each level
ritual_casting = true
spell_lists = ["wizard"]                  # extra class lists to draw from
list = ["mending", "fly"]                 # spells on this class's own list (see below)
[[features]] …
```

Slots come from `rules.toml` (`spell_slots`, `pact_slots`) using the usual
multiclass caster-level maths.

**Multiclassing.** A character's first class gives everything above; a class
taken later gives only its `[multiclass]` proficiencies (a class without one,
like the wizard, gives none). Saving throws come from the first class, and
starting equipment too. The scores (with race bonuses and improvements) must
meet the `multiclass_prerequisite` of every class the character has. Hit
points: the first class's 1st level takes the whole die, every other level
the average or a roll. Each class has its own improvements, at its own
levels (`level` plus `class` on the advancement; an empty `class` is the
first one). Players pick a second class on the builder's Class tab.

Which spells a player may choose follows from these: with `spells_known` the
character knows that many; with `spellbook_start` it has a book of that size;
with neither (cleric) it prepares straight from the whole class list.

**A class's own list.** A spell is on a class's list when its `classes`
names the class. A class from another pack can instead name its spells in
`[spellcasting] list`: after each pack loads, the class is added to those
spells' `classes`, so a homebrew class brings its whole list without
copying or changing the base pack's spells. A list entry that names no
known spell shows up as a content warning.

## Subclasses

```toml
id = "champion"
name = "Champion"
class = "fighter"
[[features]] …           # `level` is the class level
```

## Backgrounds

```toml
id = "acolyte"
name = "Acolyte"
skill_proficiencies = ["insight", "religion"]
skill_choices = { count = 1, from = ["arcana", "history"] }  # optional: more skills the player picks (no `from` = any skill)
tool_proficiencies = []      # e.g. ["gaming set"]
tool_choices = { count = 1 }  # optional: more tools the player picks, `from = ["Herbalism kit", …]` to limit them
languages = []               # fixed languages, e.g. ["Dwarvish"]
language_choices = 2
starting_equipment = ["…"]
[feature]
name = "Shelter of the Faithful"
description = "…"
[[variants]]                 # optional other versions of the background
name = "…"
description = "…"
[[suggestions]]              # suggested characteristics, shown in both apps
name = "Personality trait"
fills = "personality"        # personality | ideals | bonds | flaws | backstory | notes
pick = 2                     # how many to choose (default 1)
options = ["…", "…"]
```

Players tap a suggestion in the builder to add it to that field (tap again
to remove it) or roll for a random one; the DM gets the same ideas from
menus on the Notes & State tab.

A background's `skill_choices` show up in the builder as a pick named
"<Background> Skill" (for example "Night Stalker Skill"), choosing from the
`skill_<key>` option feats in `content/feats/class_options.toml`. A skill the
character already has from somewhere else is shown in red and can't be taken.
`tool_choices` work the same way, as a pick named "<Background> Tool" from
the tools in the rules (or only those named in `from`).

## Items

```toml
id = "longsword"
name = "Longsword"
kind = "weapon"            # weapon armor shield gear consumable wondrous tool ammunition
cost = "15 gp"
weight = 3.0
rarity = "common"
requires_attunement = false
description = "…"
[weapon]
damage = "1d8"
damage_type = "slashing"
category = "martial"       # simple | martial
kind = "melee"             # melee | ranged
properties = ["versatile"] # finesse light heavy two_handed thrown reach ammunition loading versatile
versatile = "1d10"
range = "80/320"
bonus = 1                  # magic +N to hit and damage
[armor]
base_ac = 16
category = "heavy"         # light | medium | heavy | shield
dex_cap = 0                # omit for unlimited (light), 2 for medium, 0 for heavy
strength_requirement = 13
stealth_disadvantage = true
bonus = 0
[[modifiers]] …            # apply while equipped (and attuned if required)
```

Attack bonus = ability mod (Str; Dex for ranged; best of both for finesse)
+ PB if proficient + `bonus` + `attack.*` modifiers. Proficiency is checked
against the weapon's `category`, the item `id`, the item name, or a
`proficiency.weapon.<x>` grant.

## Feats

```toml
id = "skilled"
name = "Skilled"
prerequisite = ""          # shown to people, e.g. "5th level, Pact of the Blade"
requires = ""              # checked by the app, e.g. "class.warlock.level >= 5 && feat.pact_blade"
description = "…"
tags = []                 # "option" + a word makes it a class option (see Choices)
spells = []               # granted spells while the character has it
[[modifiers]] …

[[features]]               # what the feat asks the player to choose
name = "Skilled"
description = "Three skills or tools, in any combination."
options = "skill_choice,tool_choice"
choose = "3"
```

**Picks.** A feat's `[[features]]` take `options`/`choose`, `spell_choice`
and `expertise` as described under Features. They apply wherever the feat
comes from (an ability score improvement, a background's or race's feat),
and the builder asks for them on that tab, Spells for spell picks. Name each
one so it reads well before its pick: a feature called "Athlete" with the
pick "+1 Strength" shows as "Athlete: +1 Strength". A pick that is itself an
option feat can have features of its own: Magic Initiate offers a class, and
the class (`tags = ["option", "magic_initiate_class"]`) offers that class's
cantrips and spell. The app also makes a +1 option for each ability, tagged `ability_choice` and
`ability_str` … `ability_cha`, for half-feats: `options = "ability_str,ability_dex"`.

**Requirements.** `requires` is a formula. Besides the usual variables it
can use `feat.<id>` (any feat or class option the character has),
`spell.<id>` (known or granted), `species.<id>`, `background.<id>` and
`subclass.<id>`, each 1 if the character has it and 0 if not. The apps also
check, without any `requires`: a subclass taken before its class level,
multiclassing without the class's `multiclass_prerequisite` scores (written
like "Strength 13 or Dexterity 13"), spells above the castable level or off
the class list, too many cantrips/spells/prepared spells, skills off the class
list, ability score improvements at the wrong level, and armor the character
isn't proficient with or strong enough for.

The DM can give a character anything: rule breaks get a red outline and are
listed under **Rules check** on the Build tab. Players can only pick what
their character qualifies for — the server refuses the rest — unless the DM
ticks **Players may break the rules** on the Campaign tab, under Rules for players (everyone) or **Let this
character's player pick options they don't qualify for** on a character's
Build tab. Those picks still show in red.

## Spells

```toml
id = "fireball"
name = "Fireball"
level = 3                 # 0 = cantrip
school = "evocation"
casting_time = "1 action"
range = "150 feet"
components = "V, S, M"
duration = "Instantaneous"
concentration = false
ritual = false
classes = ["wizard", "sorcerer"]   # a subclass id ("fiend") adds it to that subclass's list
attack = false
save = "dex"
save_half = true          # a successful save halves the damage (default: none)
upcast = "1d6"            # added per slot level above the spell's own
heal = "1d8 + mod"        # healing instead of damage; `mod` = casting modifier
revive = "1"              # brings a dead target back with this many HP ("max" = all); revivify, raise dead…
damage = "8d6"
damage_type = "fire"
area = { shape = "sphere", size = 20, width = 5 }   # sphere cube cone line cylinder
description = "…"
higher_levels = "…"
picture = "fireball.jpg"  # a picture beside this file (see Pictures below)
```

## Pictures

Every kind of entry can have a picture: a PNG, JPEG or WebP file beside the
entry's own file, named in `picture`. A creature can have more (another
form, a variant) in `alt_pictures`. The DM app's Content screen shows the
picture above the entry, and "Show to players" puts it on every player's
app. Players also see it when they read the entry in their app's Browse
(never a creature's, nor a hidden entry's).

To give an entry a picture in the DM app, open it on the Content screen and
drop the file on the window. It is copied beside the entry's file, named
after the entry and made at most 1200 pixels across (PNG when it has
see-through parts, JPEG otherwise); a file already there is never
overwritten. "Picture for another form" adds a creature's next picture the
same way, and "Remove picture" only clears the entry's field: the file
stays. The same works for a setting entry on the Setting screen's Files tab
(copied into the setting's `pictures/` folder).

```toml
id = "crimson_abbot"
name = "The Crimson Abbot"
picture = "crimson_abbot.png"
alt_pictures = ["crimson_abbot_transformed.png"]
```

## Sound (`audio`)

Any entry (species, class, subclass, background, item, feat, spell,
creature, setting feature, extra) can keep sound tracks to play in the DM
app: music, a creature's roar, ambience. The files sit beside the entry's
TOML file. Drop an MP3, OGG, WAV or FLAC file on the DM app's window while
the entry is open on the Content screen and it's copied there and added.

```toml
[[audio]]
file = "crimson_abbot_theme.ogg"
name = "The Abbot's Hymn"   # shown name; leave out to use the file's name
loop = true                 # start again when it ends (default false)
volume = 70                 # percent, 0-200 (default 100)
```

Tracks are never sent to the player app.

## The soundboard (`soundboard/`)

The DM app's Soundboard screen is one board for every campaign, kept in the
home folder (beside `content/`): `soundboard/soundboard.toml`, and the sound
files dropped on it in `soundboard/audio/`. It stays off git. Everything on
it can be set up on the screen: drop files on a section, drag sounds from
the All sounds list, right-click a pad to change it.

```toml
master = 80                # how loud the whole board plays, percent (default 100)

[[section]]
name = "Music"
one_at_a_time = true       # a pad started here fades out the one playing here

[[section.pad]]
file = "audio/tavern.ogg"  # in soundboard/
name = "Tavern Fiddles"    # leave out to use the file's name
loop = true
volume = 70
colour = "orange"          # grey, red, orange, yellow, green, teal, blue or purple

[[section.pad]]
file = "audio/harbour.ogg"
from = "setting:ashen-reach"   # a file in that setting's folder
```

`from` says where the file is: left out for the board's own folder,
`setting:<id>` for a setting's folder, `campaign` for the open campaign's
save folder, `path` when `file` is a full path (sound kept with a content
entry). A pad whose file isn't there shows as missing. When a setting is
open, its entries' and events' sounds also show on the board by themselves.

## Extras (`extras/`)

Anything else a book has that the app has no special place for: a madness
table, rumours, an omens deck, a list of festival games. Make one on the
DM app's Content screen (the Extras tab), or write a `.toml` file in a
book's `extras/` folder. Each is used one of three ways:

- `list`: entries to read and pick from;
- `deck`: draw one at random; drawn ones stay out until shuffled back;
- `table`: roll the dice; each entry covers the rolls in its `roll`.

On the Content screen the DM draws, rolls or picks, reads what came up and
can show its picture to the players. A new extra is DM only; set `hidden =
false` ("Players too" in the form) and players read it in their app's
Browse, once its book is turned on. DM notes never reach them.

```toml
id = "madness"
name = "Madness Table"
description = "Roll when a character sees the Hollow King."
mode = "table"          # list | deck | table
die = "1d6"             # a table's dice; left out, a die as big as the highest roll
hidden = true           # DM only
picture = "madness.png" # a file beside this one

[[rows]]                # the entries ("rows", since `entries` holds several entries of a kind)
name = "Whispers"
roll = "1-3"            # "4" or "1-3"
text = "You hear the moths."
picture = "madness_whispers.jpg"
dm_notes = "The moths are real."   # never sent to players

[[rows]]
name = "Laughter"
roll = "4-6"
text = "You can't stop laughing."
```

## Explaining content to players

Every entry's `description` is what the (i) icons and hover tips show, so
write it for someone new to the game. The apps add the numbers themselves
(a class's hit die and saves, an item's damage or AC, a spell's casting
details), so the description only needs to say what the thing is and does.
Weapon `properties` are explained from the built-in glossary.

## Creatures

```toml
id = "goblin"
name = "Goblin"
size = "Small"
kind = "humanoid (goblinoid)"
alignment = "neutral evil"
ac = 15
ac_note = "leather armor, shield"
hp = 7
hp_formula = "2d6"
cr = "1/4"
xp = 50
senses = ["darkvision 60 ft."]
languages = ["Common", "Goblin"]
damage_resistances = []
damage_immunities = []
damage_vulnerabilities = []
condition_immunities = []
spells = ["fire_bolt"]
[speed]
walk = 30
fly = 60
[abilities]
str = 8
dex = 14
con = 10
int = 10
wis = 8
cha = 8
[saves]
dex = 4            # only list proficient saves; others derive from abilities
[skills]
stealth = 6
[[traits]] …
[[actions]] …      # with attack = { to_hit, reach, damage, damage_type }
[[bonus_actions]] …
[[reactions]] …
[[legendary_actions]] …
```

Proficiency bonus is derived from CR. Omitted `hp` is averaged from `hp_formula`.

## Setting features (`setting_features/*.toml`)

A setting's own rules for characters that fit no other kind: The Crooked
Moon's dark bargains and chaotic curses, a tarot card's blessing, a mark of
fate. Only the DM gives one, on the Characters screen; it then works like a
feat (its modifiers, spells and picks apply) and shows on the sheet and in
the player app under its category. A player's own upload can't add one, and
rebuilding a character keeps the ones the DM gave.

```toml
id = "bargain_of_the_eye"
name = "Bargain of the Eye"
category = "Dark Bargain"     # how the book groups it; shown as the source
prerequisite = ""             # text only
description = "You see what others cannot."
cost = "Your reflection no longer shows in mirrors."   # shown after the description
spells = ["detect_magic"]     # granted, as for a feat
spellcasting_ability = "wis"  # as for a feat
action = ""                   # as for a feat
hidden = false                # hidden from player apps until given

[[modifiers]]                 # applied while the character has it
target = "save.wis"
op = "add"
value = "2"

[[features]]                  # picks, limited uses, attacks: as for a feat
name = "Eye's Boon"
options = "skill_choice"
choose = "1"
```

A character lists the ones it has as `setting_features = ["bargain_of_the_eye"]`.

## Tokens (`tokens/`)

A pack (a book) keeps token pictures for the map in a `tokens/` folder, in
sub-folders if it likes (`tokens/creatures/`, `tokens/players/`). Every PNG,
WebP or JPEG file in there is a token; nothing in it is read as content. A
token's key is its file name in lower case (`C_Dingpot_Tiny.png` is
`c_dingpot_tiny`), and a size in the name (Tiny, Small, Medium, Large, Huge,
Gargantuan) is read as the token's size: at the end (`C_Dingpot_Tiny`) or
before a creature type (`TD_Ketgrinn_medium_fey`); a part naming two sizes
(`smallmedium`) gives the first. Keep the two kinds of token apart:
`tokens/circle/` for portraits in a round frame, `tokens/top_down/` for
creatures seen from above. A later pack's token
with the same key replaces an earlier one. The DM app's Content screen lists
them on its Tokens tab and makes and opens each book's folder; the map
uses them (see [MAPS.md](MAPS.md#tokens)): a creature is drawn with the token
named like it, so `C_Bat Hound_Medium` and `TD_Bat_Hound_medium_monstrosity`
are both the Bat Hound's (the `C_` or `TD_` start, the size and the creature
type after it, upper or lower case and apostrophes don't matter).

To add tokens without opening a folder, drop the pictures (several at once
is fine) on the DM app's window while the Tokens tab is open. Under *Add
tokens* choose the book they go *Into*, a *sub-folder* (type one, or pick one
the book has already), and a *Size*: *From the file name*, or a size put on
the end of every name that doesn't give one (`Ember Imp` dropped as Tiny
becomes `Ember Imp_Tiny.png`). The files are copied as they are, keeping
see-through edges, and a file already there is never written over: a second
`Ember Imp_Tiny.png` comes in as `Ember Imp_Tiny_2.png`.

## Tarot deck (`tarot/`)

A pack (a book) may bring a tarot deck: `.toml` files in a `tarot/` folder,
with the card pictures they name (PNG, WebP or JPEG, relative to the file).
Nothing in it is read as content. A later pack's card with the same id
replaces an earlier one. The DM app's Tarot screen shows the deck and draws
from it.

```toml
name = "Crooked Moon Tarot"
description = "Every card holds a little fate."

[[suits]]
name = "Cups"
description = "Vessels of emotion and intuition."

[[cards]]
id = "the_fool"                 # optional: made from the name
name = "The Fool"
arcana = "major"                # or "minor"
number = 0                      # 0-21, or 1-14 (Ace to King) in a suit
figure = "The Wanderer"          # who the card shows
image = "cards/major_00.jpg"
meaning = "A fresh start."
upright = "Take the first step."
reversed = "Look before you leap."
# a Fated Tarot Reading (the DM gives the card to a character)
fated_roll = 17                 # its number on the reading's table
fated_reading = "“Ah, the Fool! A good card to start with.”"   # on the player's sheet
fated_reward = "If The Fool is drawn, ..."               # the DM's only
fated_item = "tin_flute"
# a quick reading (a d12 table)
short_roll = 1
short_meaning = "A fresh start"

[[cards]]
name = "Ace of Cups"
arcana = "minor"
suit = "Cups"
number = 1
upright = "New love."
reversed = "Blocked emotions."
```

A character's `fated_tarot` lists the cards drawn for them; their sheet
shows each card with its `fated_reading` (or its upright meaning), never
the reward, and the player app shows the card's picture. Only the DM gives
them. When a book has setting features named `curse_<card id>_upright` and
`curse_<card id>_reverse`, the Tarot screen can draw a curse with the deck.

## Encounter cards (`encounter_cards/`)

A book can bring a deck of chance encounters, for when the party travels,
rests or explores: `.toml` files in an `encounter_cards/` folder. They show
on the Tarot screen's **Encounter Cards** tab, where the DM draws one at
random (cards drawn stay out until shuffled back) or picks one, and puts its
creatures for the party's level into the fight.

```toml
name = "Road Encounters"
description = "How to use them (shown before a card is open)."

[[cards]]
name = "Toll Bridge"               # id made from the name when left out
difficulty = "Hard"                # Trivial, Easy, Medium, Hard, Deadly
setup = "Someone has built a gate across the bridge."
development = "Left alone, they wave the party over and name a price."
outcome = "Refusing to pay starts a fight."
foes = [
  { level = 1,  name = "Bandit", creature = "bandit", count = "4" },
  { level = 6,  name = "Toll Keeper", count = "4" },       # no stat block: shown, not added
  { level = 12, name = "Bandit Captain", creature = "bandit_captain", count = "party" },
]
creatures = ["mastiff"]            # others it names, linked
items = ["toll_ledger"]
```

A party gets the foes of the highest `level` it has reached (the campaign's
highest character level, or one the DM sets). A tier that adds to the one
below lists the lower tier's foes again. `count` is a number, dice (`1d4`),
`party` (one per character) or `level` (the party's level).

## Threads of Fate (`fateweaving/`)

A book can bring personal story arcs that run through its adventure:
`.toml` files in a `fateweaving/` folder, with each thread's symbol picture
beside them. They show on the Tarot screen's **Fateweaving** tab, where the
DM gives each character a thread, reads where and how their next
touchpoint happens, and marks it done, which gives its reward. In the
player app a character picks a free thread (one per character), writes
their answers and sees how far along it they are on the Persona page. From
an optional book, all of this stays out of the player app until the player
turns the book on.

```toml
name = "Fateweaving"
description = "How it works, for the DM."

[[stages]]                         # every arc goes through these, in order
id = "incitement"
name = "Incitement"
description = "What happens at this stage."
placement = "Where in the adventure (DM only)."
reward_text = "The reward in the book's words."
reward = "inspiration"             # none, inspiration, bless, twist, ability_increase, feat

[[threads]]
id = "lantern"                     # made from the name when left out
name = "Thread of the Lantern"
symbol = "symbols/lantern.png"
background = "lamplighter"         # the background it goes with
summary = "What it is about."
goal = "What the character must do."
personalization = "Questions the player answers to make it theirs."
call_to_adventure = "How it starts."

[[threads.touchpoints]]            # DM only: never sent to players
stage = "incitement"
page = "page 177"
text = "Where and how it happens."
```

What the app gives when the DM marks a stage done: `inspiration`;
`bless` (the Bless spell's effect, until the DM ends it); `twist` (a Twist
of Fate the player spends); `ability_increase` (+2 to an ability the DM
picks, which may go up to 24); `feat` (a feat the DM picks, added to the
sheet). Right-clicking a done stage takes it back with its reward.

## Maps (`maps/`)

A pack's `maps/` folder holds battle maps ready to play: one map file per
map (written like a campaign's maps) with its picture beside it. The Map
tab's **From a book** list puts a copy on a campaign's shelf. See
[MAPS.md](MAPS.md#maps-from-a-book).

## rules.toml

Skills, proficiency bonus table, XP thresholds, point-buy costs, standard
array, distance rule, feet per square, HP mode, spell slot tables, size
categories, condition and damage type lists. Any key you omit keeps the 5e
default. See `content/rules.toml`.

## Characters (`characters/<id>.toml`)

Every character is one file in the roster folder beside `saves/`, whether
or not a campaign uses it. A campaign lists its characters by id
(`roster = ["bruenor", ...]` in `campaign.toml`). Saves from before the
roster kept them in `saves/<campaign>/characters/`; the DM app moves them
into the roster the first time it starts, and keeps the old folder as
`characters-before-roster/`.

Only *choices* are stored; every derived number is recomputed on load:

```toml
id = "bruenor"
name = "Bruenor"
player = "Bob"
species = "dwarf"
background = "acolyte"
classes = [{ class = "fighter", subclass = "champion", level = 4 }]
base_abilities = { str = 16, dex = 12, con = 14, int = 8, wis = 10, cha = 10 }
skill_proficiencies = ["perception", "survival"]
expertise = []
feats = []
advancements = [{ level = 4, ability_increases = { str = 2 } }]
inventory = [
  { item = "chain_mail", equipped = true },
  { item = "longsword", equipped = true, qty = 1 },
  { item = "ring_of_protection", equipped = true, attuned = true, hidden = true, dm_notes = "actually cursed" },  # hidden = player app can't see it
]
dm_notes = "owes the thieves' guild 200 gp"   # never sent to players
hp = { current = 40, temp = 0 }
spells = { known = [], prepared = [], slots_used = [] }
modifiers = [{ target = "ac", op = "add", value = "1", source = "Blessing of Moradin" }]
```
