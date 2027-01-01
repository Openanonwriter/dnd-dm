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

A book can add tools to the rules' list, so its backgrounds and classes can
offer them (the base pack has only the SRD's):

```toml
[[tools]]
name = "Chess set"
group = "gaming"         # artisan, gaming, instrument or other
```

The base pack has no standard array and no point-buy table (the SRD 5.1 has
neither): the builders then offer *Set scores* and *Rolled*. A book adds them
the same way:

```toml
standard_array = [16, 14, 12, 12, 10, 8]

[point_buy]
budget = 30
min = 8
max = 16
[point_buy.costs]
8 = 0
9 = 1
```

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

`campaign_off = true` makes a book the DM turns on: it is off in every
campaign until the DM ticks it in that campaign's content packs (Campaign
screen). Until then the DM app counts it as left out, and players don't
see its entries at all: not in the builder, not in Browse, not from a copy
of the book in the phone's own homebrew.

`private = true` marks your own copy of something that must not be passed on,
such as a book you own typed in word for word. The apps use it like any other
pack, but `build-linux.sh` and the `build-homebrew` scripts leave its whole
folder out of what they make.

```toml
name = "Strange Gadgets"
campaign_off = true      # off in a campaign until the DM turns it on there
```

The DM app's Content screen (Creatures, for a creature) puts every new entry
in a book of that folder:
pick one under **Book**, or type a name and press **New book** to make
`homebrew/Optional/<name>/` with its `pack.toml`. A spell of the book goes in
its `spells/` folder, a feat in `feats/`, and so on.

### What stays with the DM

A `dm/` folder inside a pack (`homebrew/XGE/dm/items/`) holds entries only
the DM uses. The DM app loads them like any others, but players never get
them in the builder, Browse or the server's lists. When the DM gives a
character one of these items, its description goes with that character's
sheet, so the player can still read it.

A book's DM tables are files with fixed names, read wherever they sit:
`treasure.toml`, `weather.toml`, `traps.toml`, `hazards.toml`,
`downtime.toml`, `item_power.toml`, `higher_level_start.toml`,
`loyalty.toml`, `creature_numbers.toml`, `creature_lore.toml`,
`creature_templates.toml`, `works_with.toml`, `tool_uses.toml`,
`optional_rules.toml`, `sidekicks.toml` and `encounter_difficulty.toml`
(the list is
`DM_FILES` in `crates/dnd-core/src/library.rs`). `conditions.toml` is not
one of them: players get it. `build-homebrew.ps1` and
`build-homebrew.sh` leave them out of `dist/homebrew.zip`, along with `dm/`
folders, maps, creatures and the card decks. The player app also skips them
if an older zip brought them in.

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
| `raging`, `prone`, … (any condition) | 1 while the character has that condition |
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

`advantage` and `disadvantage` on `save.<k>`, `save.all`, `skill.<k>`,
`skill.all`, `check.<k>`, `check.all` and `initiative` change the roll itself,
when it's made. With no `note` they always hold. A `note` says when (the
content's own words), and the table matches it to what the roll is against:

| the note mentions | holds when the roll is against |
|---|---|
| `spell` or `magic` | a spell |
| `poison` | poison damage, or something whose text mentions poison |
| `charm` | something whose text mentions being charmed |
| `frighten` or `fear` | something whose text mentions fear |
| `gas` or `vapor` | something whose text mentions gas, vapor or fumes |
| `concentration` | a save to keep concentrating after taking damage |
| `you can see` | anything, unless the character is blinded, incapacitated or worse |

A note the table can't match (or a roll the player makes on their own,
against nothing the table knows) is shown to the player as a maybe; they pick
advantage themselves when it counts.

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
| `damage.melee`, `damage.ranged`, `damage.all` | weapon damage. Dice (`value = "1d8"`) are rolled with each hit, never averaged, and doubled on a critical hit; a damage type in the `note` (`note = "radiant"`) gives them their own type, otherwise they take the weapon's. Dice on `attack.*` are rolled with the attack roll; anywhere else they count 0 and the sheet warns |
| `spell.attack`, `spell.dc` | |
| `attack.reach` | melee reach in feet (base 5, or 10 with the reach property): `add 5` for long arms |
| `attack.range` | weapon range in percent (base 100): `mul 2` or `set 200` doubles normal and long range |
| `attack.martial_arts` | the martial arts die (base 0, none): with `max 6`, unarmed strikes and monk weapons (a shortsword, or a simple melee weapon that isn't two-handed or heavy) use the better of Str and Dex and roll at least a d6 |
| `spell.range` | spell range in percent (base 100), for ranges given in feet |
| `crit.range` | the lowest natural d20 that is a critical hit with a weapon (base 20): `min 19` crits on 19–20 |
| `crit.extra_dice` | more of the weapon's damage dice on a critical hit with a melee weapon (base 0): `add 1`. They are rolled after the doubled dice, never doubled themselves; with the house rule that maxes a critical hit's extra dice they count at their highest |
| `damage.strength` | damage with melee weapons used with Strength (and unarmed strikes): a `condition = "raging"` holds it to the Raging condition |
| `damage.one_handed` | damage with a melee weapon that isn't two-handed, when it is the only weapon in hand |
| `damage.reroll` | with `max 2`, a two-handed melee weapon's damage dice that show 2 or less are rolled again once (`2d6r2`) |
| `attack.sneak_dice` | d6s added once a turn to a hit with a finesse or ranged weapon, when the attacker has advantage or another creature on its side, able to act, is within 5 feet of the target, and doesn't have disadvantage. The player can hold it back |
| `attack.count` | attacks in one Attack action (base 1): `max 2`. The table counts them each turn ("attack 1 of 2") but doesn't stop more |
| `attack.offhand_mod` | with `op = "grant"`: the off-hand attack (two light melee weapons in hand) adds the ability modifier to its damage, as the main attack does |
| `attack.smite` | with `op = "grant"`: before a melee attack the player picks a spell slot; on a hit it is spent for 2d8 radiant damage, plus 1d8 for each slot level above 1st (at most 5d8), plus 1d8 against an undead or a fiend. A miss spends nothing |
| `attack.reckless` | with `op = "grant"`: the player can attack recklessly for the turn: advantage on Strength melee attacks, and the Reckless condition gives attacks against them advantage until their next turn starts |
| `proficiency.save.<k>`, `proficiency.skill.<k>`, `proficiency.armor.<x>`, `proficiency.weapon.<item id or category>`, `proficiency.tool.<x>`, `proficiency.language.<x>` | with `op = "grant"` |
| `resistance.<type>`, `immunity.<type>`, `vulnerability.<type>` | damage defenses, with `op = "grant"`: a damage type (`fire`), `all` or `spells`. A `note` says when it holds (`note = "while raging"` shows "Bludgeoning (while raging)"). The table takes it into account when it deals damage to the character: with no note it always counts; `nonmagical` counts against anything but spells and magic weapons; `while raging` counts while the character has the Raging condition (spending a use of Rage gives it); notes that only repeat what the item or feature already needs (`curse`, `while holding it`, `carrying`, `heavy armor`, `aura`) count. Any other note ("Starry Form") is left for the DM, who is told it might apply; a `condition` on `chose.<id>` ties it to a pick (a dragonborn resists their ancestry's type) |
| `armor.full_speed` | with `op = "grant"`: armor the character isn't strong enough for doesn't slow them (a dwarf) |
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
summary = "…"                   # optional: a shorter version for printouts (the stat block)
uses = "1"                      # formula, optional
recharge = "short_rest"         # free text
modifiers = [ { target = "ac", op = "add", value = "1", condition = "armored" } ]
attack = { to_hit = 4, reach = "reach 5 ft.", damage = "1d6 + 2", damage_type = "slashing", extra = "plus 2d6 fire" }  # creatures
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

For "you gain proficiency in X; if you already have it, choose another",
give the feature the grant as a modifier, the other choices as `options`,
and `if_already = "skill.persuasion"` (or `"save.wis"`): the pick is only
offered to a character who has that proficiency from something else (class,
background, race, a feat, the DM).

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

**Works like.** A homebrew feature, feat or creature trait can do what a
feature the app already puts into play does, whatever its name:

```toml
[[features]]
name = "Iron Breath"
uses = "1"
recharge = "short_rest"
action = "bonus_action"
works_like = "Second Wind"
works_like_with = { class = "wizard", dice = "1d6" }   # optional
```

It gets that feature's Use button on the phone, or what it does on its own in
play (Evasion's saves, an aura, extra damage once a turn, a reaction after a
hit). Its uses are its own, and the log names it. `works_like_with` gives it
numbers of its own where the built-in has fixed ones: `class` (whose level
counts: Second Wind's heal, Bardic Inspiration's die, an aura reaching 30
ft at 18th), `dice` (Second Wind's d10, Divine Strike's d8s, Colossus
Slayer's d8, Deflect Missiles' d10, the Bardic Inspiration die), `range` in
feet (an aura's 10 ft, Bardic Inspiration's 60, Turn Undead's 30, Lay on
Hands' touch) and `damage_type` (Divine Strike, Colossus Slayer). Anything
left out keeps the built-in's own. The features it can name are
`BUILT_INS` in `crates/dnd-core/src/passives.rs`: the Use buttons, the
features that work on their own, Metamagic and the invocations that change a
spell. The DM picks it in the Content editor ("Works like").

**A spell so many times a day.** A feature with `uses` that grants up to three
`spells` casts them with its uses, no slot spent: the Spells page shows a "No
slot" button with the uses left (slots stay in the ⬆ menu). It is cast at the level
the description gives it ("cast the hellish rebuke spell as a 2nd-level
spell"), else its own, with the feature's `spellcasting_ability`. A costly
component is asked for, unless the description says it needs no material
components.

**What it does.** A feature (or creature trait) with an `effect` acts like a
spell when used: its Use button casts it, costing no slot, through the same
rules as any spell. Its area goes on the map, players are asked for their
saves, creatures' saves are rolled, damage and healing are the player's dice,
and conditions, buffs and timers end on their own. The log says "uses" it.

```toml
[[features]]
name = "Made-up Glare"
action = "action"
uses_from = "Channel Divinity"   # spend another feature's uses (else its own `uses`)
effect = { area = { shape = "sphere", size = 30 }, save = "wis",
           dc = "8 + pb + wis_mod", condition = "frightened",
           duration = "1 minute", repeat_save = true }
```

`effect` takes a spell's fields: `range` ("Self", "Touch", "30 feet"; left
out: Self with an area, else Touch), `area`, `save`, `save_half`, `damage`,
`damage_type`, `heal`, `temp_hp`, `condition`, `duration`, `repeat_save`,
`concentration`, `modifiers` (on its targets while it lasts), `mark` and
`animation`, plus `targets` (`self`, `ally`, `creature`, `area`: what the Use
button asks for). Its own: `dc` and `attack`, formulas worked out from the
sheet (left out: the character's spell save DC; no attack roll), and
`ability`, whose modifier is `mod` in `damage` and `heal`. Formulas may use
the sheet's variables (`pb`, `wis_mod`, `class.cleric.level`). A creature's
trait works out its own with its scores and its proficiency bonus by
challenge rating; the DM casts it from the map's Cast panel, where it is
listed as a "feature".

In the Content editor, **What it does** holds these fields, and **Suggest
from text** fills them in from the description (a save and its DC, an area
or range, damage and its type, healing, temporary hit points, conditions, how
long it lasts) for the DM to check before saving. It goes by plain wording
and leaves empty what it can't tell.

**Going off on its own.** With `when` in its `effect`, a feature goes off
without its Use button:

| `when` | goes off | its targets |
|---|---|---|
| `on_hit` | on the character's weapon hit (`weapon = "melee"` or `"ranged"` for only those) | the creature hit |
| `hit_taken` | after they are hit: a reaction the phone offers, as Uncanny Dodge is | themself (`targets = "self"`) or who hit them |
| `turn_start`, `turn_end` | at the start or end of their turn | themself, or those in its `area` |
| `drop_foe` | when they drop a foe to 0 hit points | themself, or the foe |
| `on_save` | after their save (`made = true` or `false` for only one) | themself, or whose effect it was |
| `aura` | always, while they can act in a fight: its `modifiers` and `condition`, no save | those within its `area` (or `range`): allies and themself; `targets = "ally"` for the others only, `"creature"` for foes |

`once_per_turn = true` lets it go off once a turn, `reaction = true` makes it
take the reaction (`hit_taken` always does), and `only_if` is a formula that
must hold (`"raging"`). Its uses are spent as it goes off; with none left it
doesn't. Extra damage on a hit with no save is added to the hit, as Divine
Strike's is, and the player can hold it back the same way.

Dice stay the player's: on a hit or after a save they are part of the
player's own roll, but one that would roll dice at the start or end of a
turn or on dropping a foe, or that says `ask = true`, is made **ready**
instead: the phone shows *Ready now* with its Use button until their turn
ends.

```toml
[[features]]
name = "Made-up Thunder"
effect = { when = "on_hit", weapon = "melee", once_per_turn = true, damage = "1d6", damage_type = "thunder" }
```

Suggest from text spots the usual wording ("when you hit a creature with a
melee weapon", "when a creature hits you", "at the start of each of your
turns", "when you reduce a creature to 0 hit points", "once on each of your
turns").

**Reviewing your homebrew.** The Content screen's **Review features** tab
lists the homebrew features (classes, subclasses, species, feats and
backgrounds) that do nothing on the sheet or the map yet: no `effect`,
`works_like`, modifiers, spells, choices or attack, and not a built-in
feature by name. It shows those whose text Suggest from text can read, by
entry, with what it reads. **Accept** saves that into the entry's file (one
at a time, or the ticked ones together), **Edit** opens the entry to fill it
in yourself, and **Skip** hides it for good: skipped features are listed in
`feature_review_skipped.toml` in the homebrew folder (delete a line to see
it again). When the text names a built-in feature to work like ("as with
your Rage"), a **Works like** button offers that instead. Features that
class additions bring (`add_to`) aren't listed.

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
starting_equipment = ["…"]                # "A or B" is a choice; "A + B" or "A, B" gives both; "(A) x, y, 5 gp; or (B) 50 gp" works too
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

**Adding features to a class.** A book that only adds features to a class
(Tasha's optional class features) doesn't copy the class. Its file, in a
`classes/` folder, names the class with `add_to` and lists only the new
features, and any spells it adds to the class's list:

```toml
add_to = "barbarian"
spell_list = ["shield"]          # optional: spells added to the class's list

[[features]]
name = "Instinctive Pounce (Optional)"
level = 7
description = "…"
```

They go on the end of that class, wherever it came from, marked with the
book's name. The class keeps its own file: saving it on the Content screen
writes only its own features. When the book is optional, the player app
shows these features only once the player turns the book on. A file that
names a class no pack has shows up as a content warning.

## Subclasses

The Content screen lists a subclass under its `class`, and makes one from the
Classes tab's "New" box. One whose class isn't loaded has a row of its own.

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
kind = "weapon"            # weapon armor shield gear consumable wondrous tool ammunition mount vehicle
cost = "15 gp"
weight = 3.0
rarity = "common"
requires_attunement = false
calls = ["goat"]           # creatures it becomes or calls (ids; left out, read from the description)
attunement_by = "a dwarf"  # who may attune (optional; read from "(requires attunement by …)" in the description)
cursed = false             # attuning curses you (optional; a "Curse." paragraph in the description does the same)
description = "…"
[weapon]
damage = "1d8"
damage_type = "slashing"
category = "martial"       # simple | martial
kind = "melee"             # melee | ranged
properties = ["versatile"] # finesse light heavy two_handed thrown reach ammunition loading versatile reload burst_fire
versatile = "1d10"
range = "80/320"
bonus = 1                  # magic +N to hit and damage
reload = 4                 # the reload property: shots before reloading (an action or a bonus action)
burst_fire = { cube = 5, save = "con", dc = 9, shots = 3 }   # spray a cube instead of one attack
proficiency = "odd guns"   # a proficiency of its own, instead of its category's
ammo = "pellet"            # the ammunition property: a word in what it shoots (unset: a bow arrows, a crossbow bolts, a sling bullets, a blowgun needles)
[explosive]                # something thrown or lit: an action on the sheet that uses one up
range = 15                 # feet it can be thrown (0: it goes off where it is)
radius = 5                 # each creature within this many feet
save = "dex"
dc = 8
damage = "2d4"
damage_type = "thunder"
save_half = true           # a success halves it (else it avoids it)
note = "…"                 # anything else, in words
[on_use]                   # using one up (a potion, a kit): a Drink or Use button; a consumable without it is used up and the DM told
verb = "Drink"             # the button (unset: Drink for a potion, else Use)
heal = "2d4 + 2"           # hit points back, rolled by the player
temp_hp = "10"
damage = "3d6"             # and damage_type
save = "con"               # with dc: a failed save brings `condition`
dc = 13
condition = "poisoned"     # without a save: brought for the duration
repeat_save = true         # saved against again at the end of each turn
duration = "1d4 hours"     # dice rolled by the player
spell = "bless"            # a spell's numbers and conditions, without concentration
stabilize = true           # a creature at 0 hit points
cures = "poisoned"
uses = 10                  # uses in each one (a healer's kit)
others = true              # also on a creature within 5 feet (potions always)
note = "…"
[[on_use.modifiers]] …     # for the duration
[charges]                  # left out, read from the description the SRD's way ("has 7 charges", "regains 1d6 + 1 … at dawn", "(save DC 15)", "fireball (3 charges)")
max = 7                    # 0: none, whatever the description says
regain = "1d6 + 1"         # each dawn (a long rest), rolled by the player; "all"
destroy = true             # the last charge spent: a d20, on a 1 it is gone
dc = 15                    # spells cast from it (0: the wielder's DC)
attack = 7                 # and ability_mod: theirs too, with a dc (left out: the dc less 8, and the wielder's)
vanish = true              # the last charge spent: it is gone
spells = [{ spell = "fireball", cost = 1, upcast = true }]   # also per_level, max_level, level, at_will
# what else an item does is read from its description: see "Powers in the words" below
[armor]
base_ac = 16
category = "heavy"         # light | medium | heavy | shield
dex_cap = 0                # omit for unlimited (light), 2 for medium, 0 for heavy
strength_requirement = 13
stealth_disadvantage = true
bonus = 0
[[modifiers]] …            # apply while equipped (and attuned if required)
```

**Powers in the words.** What an item does with an action, and what a magic
weapon adds to a hit, are read from the description, worded the SRD's way:

| Words | What the app does |
| --- | --- |
| "you can use an action to…", then "Each creature in a 30-foot cone must make a DC 15 Constitution saving throw. On a failed save, a creature takes 5d6 thunder damage and is deafened for 1 minute." | a button, aimed on the map |
| "…makes its attack roll with a +7 bonus. On a hit, for each charge you spend, the target takes 2d10 force damage" | a button with an attack roll |
| "you can use an action to cast the web spell (save DC 13)", "at will" | a *Cast* button |
| "cast one of the following spells from it (save DC 15): fear, slow, or web", "once a spell has been cast, that spell can't be cast again until the next dawn" | a *Cast* button for each, each once a day |
| "you can use it to cast certain spells", "it can't be used to cast that spell again until the next dawn", then a line of its own with their names: "Bless, magic missile." | the same |
| "make a DC 15 saving throw, the type of which is specified in the table", then rows like "- Acid: 5 ft. wide, 30 ft. long line, Dexterity" | a button for each row |
| "you can use your reaction to expend 1 charge to force the creature to make a DC 13 Dexterity saving throw" | a button that takes the reaction |
| "become an Ember Form for 1 minute", then "Once you use the belt's Ember Form property, that property can't be used again until the next dawn" | a button once a day; what the form lets you do has its own |
| "As an action, you can invoke the rune to cast the bless spell", "can't be invoked again until the next dawn" | a *Cast* button, once a day |
| "the spell has a duration of 1 minute and doesn't require concentration" | the spell is cast that way |
| "takes 4d6 acid, cold, or fire damage (your choice)" | the dice, with no type: resistance is left to the DM |
| "it produces its own", "requires no ammunition" | no arrows to count |
| "can't be used again until the next dawn", "until 7 days have passed" | when it comes back |
| "expend 1 charge", "expend 1 to 3 of its charges" | what it costs |
| "use an action to turn invisible", "a flying speed of 60 feet" | the same on whoever uses it |
| "When you hit a dragon with this weapon, the dragon takes an extra 3d6 damage of the weapon's type" | extra dice against that kind of creature (also "a giant hit by the weapon takes an extra 1d8", and "to creatures that aren't oozes" for all but that kind) |
| "When you roll a 20 on an attack roll… takes an extra 4d6 slashing damage" | extra dice on a 20 |
| "When you hit… you can expend up to 3 of its charges. For each charge you expend, the target takes an extra 1d6 force damage." | a choice on the attack's card |
| "on a hit, the whip deals an extra 1d6 fire damage", "a creature hit by this weapon takes an extra 1d6 fire damage" | extra dice on every hit |
| "The first time you hit any creature… on your turn, the creature must succeed on a DC 12 Strength saving throw" | a choice on the attack's card |
| "While the sword is ablaze, it deals an extra 2d6 fire damage" | extra dice while switched on |
| "shed bright light in a 40-foot radius and dim light for an additional 40 feet" | *Switch on*, and its light on the map |

The item form in the DM app lists what it understood under *In play*, so a
new item can be checked before it is handed out. An `on_use` or `explosive`
replaces the powers read from the text.

**Attunement and curses.** A character is attuned to at most three items:
the player app won't attune a fourth, and the server holds a player's
changes to that. The DM app can go past it (a house rule) and shows
"Attuned 4 / 3" in red. An item limited to some (`attunement_by`, or "a
cleric or paladin" in the description) warns a player whose character
doesn't fit, and lets them. A cursed item, once attuned, holds on: the
player can't end the attunement, take it off or throw it away until the DM
uses Remove curse on the Inventory tab (the attunement ends; the item stays
cursed for the next one). Until a player attunes to it, or the DM ticks
"The player knows", their app leaves the "Curse." paragraph out of the
item's description. The DM can also curse any one item a character carries
by hand.

**Made from a weapon or armor.** A magic item that can be any weapon or
armor of a kind leaves out `[weapon]`/`[armor]` and says what it may be made
from:

```toml
id = "flame_tongue"
kind = "weapon"
base = "sword"             # what it may be made from (below)
bonus = 0                  # added to the base's attack and damage, or AC
```

When the DM gives it, the character's Inventory tab asks which one it is;
if only one item fits, that one is used. The sheet then takes the base's
damage, properties, AC, weight and kind, adds `bonus`, and names it "Flame
Tongue (Rapier)". `base` holds alternatives split by commas, and every word
in one must hold: `weapon`, `sword`, `axe`, `armor` (not shields), `shield`,
`ammunition`, `light`/`medium`/`heavy`, `melee`/`ranged`, a damage type, or
an item id; `-word` rules one out. So Vorpal Sword is `"sword slashing"`,
Giant Slayer `"axe, sword"`, Mithral Armor `"medium -hide_armor, heavy"` and
Dragon Scale Mail `"scale_mail"`. Only mundane items count as a base.

Attack bonus = ability mod (Str; Dex for ranged; best of both for finesse)
+ PB if proficient + `bonus` + `attack.*` modifiers. Proficiency is checked
against the weapon's `category`, the item `id`, the item name, or a
`proficiency.weapon.<x>` grant. A weapon with `proficiency` is checked
against that instead of its category: proficiency in martial weapons
doesn't cover it, a `proficiency.weapon.odd_guns` grant does (the DM app's
Modifiers tab has a button for it).

**Reload and burst fire.** The sheet counts a reload weapon's shots: each
attack uses one, and with none left it can't attack until **Reload** (rests
don't reload it). **Burst fire** rolls the weapon's damage once and uses
`shots`; each creature in the cube makes the save, and the DM applies it.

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
animation = "web"         # its look on the map, when not the automatic one
stays = true              # its area stays on the map (false: over at once)
condition = "paralyzed"   # conditions it brings: on a failed save, or on each target without one ("prone, incapacitated")
repeat_save = true        # the target saves again at the end of each of its turns; a success ends it
modifiers = [{ target = "ac", op = "add", value = "2" }]   # its targets' numbers while it lasts; `slot` = the slot level
mark = "1d6"              # the caster's weapon hits on its target add this (Hunter's Mark)
temp_hp = "1d4 + 4"       # temporary hit points for each target
works_like = "Eldritch Blast"   # what changes that spell (its invocations) changes this one, and asks for either
```

On the map a spell is animated from this: `area` gives its shape (up to 300
ft), a `range` that starts with "Self" puts it at the caster, `damage_type`
gives its look, and "around corners" in the description lets it past walls. A
`picture` taller than it is wide is shown as a spell card; any other is the
bolt or the blast itself. See [MAPS.md](MAPS.md#spells-on-the-map).

`animation` is one of `fire` `cold` `lightning` `thunder` `acid` `poison`
`radiant` `necrotic` `psychic` `force` `steel` `healing` `ward` `charm`
`illusion` `nature` `mist` `arcane` `web` `dark` `water` `wind` `stone`.
Leave `stays` out to let the app go by the duration and the description:
areas that are about being in the place (fog, "enters the area", "difficult
terrain") stay, while cones and spells that mark whoever was there when they
were cast don't. `duration` gives how many rounds it lasts ("1 minute" is 10).

### What a spell leaves on its targets

`condition`, `modifiers` and `mark` stay on each target the spell takes
hold of: one that fails its save, or with no save, each one it reaches
(a spell with a range of "Self" and no area lands on its caster). The
modifiers are those of features (see [Modifiers](#modifiers)): dice on
`attack.*` and `save.*` are rolled with the roll (Bless), and a player's are
on their sheet, explained ("+2 AC · Shield of Faith"); on a creature, AC,
speed, saves and attacks change. Casting it again on the same target
replaces it. It ends, with its conditions and numbers, when `duration` runs
out (counted at its caster's turns, and an hour or eight for a rest), when a
concentration spell's caster stops concentrating or casts another, when a
`repeat_save` succeeds, or when the DM ends it in the tracker. An
"Instantaneous" spell's condition or numbers end when its text says: "until
the start of your next turn", or "for 1 minute".

### Spells and items that call creatures

Read from the description, worded the SRD's way:

| Words | What the app does |
| --- | --- |
| "One beast of challenge rating 2 or lower", "Two beasts of challenge rating 1 or lower" | the player picks one of the offers, then the creatures |
| "When you cast this spell using certain higher-level spell slots… twice as many with a 5th-level slot" | the numbers follow the slot |
| "in one of the following forms you choose: bat, cat…" | those creatures |
| "uses the statistics for a riding horse", or a stat block in the text ("uses the Glass Hound stat block") | that creature, or one made from the block |
| "1d4 + 1 black bears appear within 60 feet" | how many, rolled by the player, and how near |
| "a creature you determine by rolling a d8 and consulting the table", with rows such as "1-4: Wolf" | the player's roll picks |
| "disappears when it drops to 0 hit points or when the spell ends", "for 1 hour", "at the next dawn" | when they leave |
| "can't attack", "use a bonus action to… command" | what they can do |
| "your concentration is broken… the elemental doesn't disappear" | it breaks free |
| "The spell ends if the pony takes any damage" | it does |

An item needs the words of a power too ("you can use an action to…", "can't
be used again until 5 days have passed"). What can't be read, or is left to
the DM ("the DM chooses"), waits for the DM.

A spell that "transforms" its target, whose "game statistics are replaced by
the statistics of the chosen beast", gives a shape: "whose challenge rating
is equal to or less than the target's", "a challenge rating of 4 or lower"
or "equal to your level or lower" says how strong, and "retains its alignment
and Intelligence, Wisdom, and Charisma" what stays. One where the target
keeps its own hit points is left to the DM.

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

**Lore.** The DM app shows a creature's lore on its own Lore tab (Creatures
screen) and behind "Show lore" in a fight. It never goes to players. Write a
creature's own history in the "Your lore" box there, or in its file:

```toml
lore = """
Nobody in Hollowmere says its name after dark.
**The First Winter.** It came down with the snow...
"""
```

Lore that several creatures share, or that adds to a creature from another
pack, goes in a `creature_lore.toml` in the pack:

```toml
[[lore]]
title = "Mire Folk"
creatures = ["mire_scout", "mire_queen"]   # creature ids; the lore shows on each
page = 12                                  # optional
text = """
Plain paragraphs, one per line.
**Bound to the Mire.** A paragraph with a name.
## A Heading
- A list line
> A quote
"""
```

Creatures named in lore become links on their own, in the plural too; the names
need no marks. When two books have a creature of one name, lore leads to the one
from its own book; "Newt (Mud)" is that book's "Newt" too. Names that are
also everyday words (guard, scout) are links only in a list or after a number. The DM's notes work the same way, and there
`[[Guard]]` links one anywhere, unless the setting or the campaign has an entry
of that name. Typing `[[` there offers creatures as well as entries.

A name written "Newt, Elder" or "Newt (Elder)" is a variant of the creature
called "Newt": "elder newt" in a text links to it, and the two show under each
other's *Variants*, with those made from them by a template.

The *Works with* box over the lore has the creatures the lore names, and those
whose own lore names this one. Under them is its *Family*: creatures with its
name in theirs ("Newt King" and "Giant Newt" for a newt), or told of with it in
one piece of a book's lore about no more than twelve. Those the DM adds or takes out there are kept in `works_with.toml` in the homebrew
folder, by creature id:

```toml
pairs = [["mire_queen", "bog_wolf"]]   # each is in the other's box

[removed]
mire_queen = ["mire_scout"]            # named in its lore, but not shown
```

## Creature templates

A template is a set of changes that makes one creature into another. They go
in a `creature_templates.toml` in a pack (your homebrew folder is one). On a
creature's page, *Apply a template* lists those that fit it, shows what would
change, and keeps the result as a new creature; the first one stays as it is.

```toml
[[template]]
id = "mirebound"
name = "Mirebound"
page = 12                          # optional, as are most of these
text = "The mire keeps what it drowns."      # what it is, with lore's marks
note = "Its lair actions are up to you."     # what the app can't settle
called = "Mirebound {name}"        # the new name; or change a word of it:
rename = ["Ogre", "Mire Ogre"]
lore_of = "mire_queen"             # that creature's lore shows on the new one too
# who it goes on: kinds, not_kinds, sizes, names, not_names, not_with (templates)
fits = { kinds = ["beast", "giant"], sizes = ["Medium", "Large"], not_names = ["swarm of *"] }

[[template.picks]]                 # something to pick; {depth} is then its word
label = "Depth"
options = [{ name = "Shallow", words = { depth = "cold" } }, { name = "Deep", words = { depth = "necrotic" } }]

[template.change]
kind = "undead"
noun = "drowned one"               # what its text calls it from now on
damage_resistances = ["{depth}"]   # also damage_immunities, damage_vulnerabilities, condition_immunities
senses = ["darkvision 60 ft."]     # the longer range counts
languages = ["Mirespeech"]
expertise = ["stealth"]            # twice its proficiency bonus
speed_less = 10                    # and speed_least = 5
speeds = { fly = "40", swim = "walk" }  # gained: feet, or as fast as it walks; "0" takes one away
abilities = { int = 4 }
lose_traits = ["Keen *"]           # * stands for anything; ["*"] is all of them
lose_actions = ["Hop"]             # actions, bonus actions and reactions it loses
retype = [{ on = ["bite", "* breath"], from = ["fire"], to = "{depth}" }]
borrow = [{ sizes = ["Large"], from = "mire_queen", action = "Mud Spit*", least_cr = "2" }]

[[template.change.traits]]         # also actions, bonus_actions, reactions
name = "Waterlogged"
description = "The {noun} (save DC {dc_con}) can't be set on fire."
```

`change` also takes `alignment`, `ac` with `ac_note`, `senses_only`,
`no_languages`, `no_saves`, `no_skills`, and `plain_attacks` (it keeps only
Multiattack and melee attacks with ordinary weapon damage; one left with none
gets an unarmed strike). A type given to a creature whose list leaves it open
("cold (blue), fire (red)") takes that list's place. A `retype` with only `on`
and `words` changes words anywhere on the creature. `retype` can `rename` the action, change `words` in
its text and `add` to it. `spells = { ability = "cha", cr_per_level = 3 }` on
the template has the DM pick spells: as many as the ability's modifier, up to
a level of the challenge rating divided by that; `{spells}` lists them.
`{name}`, `{noun}`, `{mod_str}`, `{dc_str}` and `{hit_str}` (any ability) work
in every text.

The same file can give creatures of another pack more to do, without a copy
of them:

```toml
[[addition]]
creatures = ["ogre"]
[[addition.actions]]               # or traits
name = "Call the Mire (1/Day)"
description = "…"
```

or a lair: `[addition.lair]` and `[[addition.lair.actions]]`, written as in a
creature's own file. A creature that has one keeps its own, unless the
addition says `more = true` under `[addition.lair]`: then its actions join
those the creature's lair has.

## 3D models (`model`)

A creature can have a 3D model: an STL file (binary or text), the kind made
for printing miniatures, beside its own file. Open the creature in the DM
app and drop the STL on the window: it shows on the *Pictures & 3D* tab. It is copied there as it is, named after
the creature, and never over another file; drag the model to turn it. *Tip
over* stands up one made lying down, and *Turn the front* turns it a quarter.
*Remove model* only clears the field.

```toml
[model]
file = "crimson_abbot.stl"
tip = 1    # quarter turns that stand it up (left out: none)
turn = 2   # quarter turns that bring its front to the front
```

A character has one the same way, on its *3D model* tab on the Characters
screen; the file goes in `characters/models/`. Players' apps don't show
models yet.

An STL has no colours. **Paint** under the model gives it some: *Brush*
paints where you drag, *Fill* paints a whole area up to its edges or to other
paint (the slider says how sharp an edge has to be), and *Pick up* takes a
colour from the model. Drag beside the model, or with the right button, to
turn it; the wheel zooms and the middle button moves it. *Undo* goes back up
to 60 steps while the model is open. The paint is saved by itself in a
`.paint` file beside the STL (`crimson_abbot.paint`), which is never changed.
Delete the `.paint` file, or press *Strip the paint*, for a bare model.

A `.paint` file can be made by another program too, and the app shows it as
soon as it changes: the 8 bytes `DNDPNT01`, the number of triangles (u32),
nine f32 for each triangle (three corners of x, y, z) and then three bytes
(red, green, blue) for each, all little-endian.

A model on the map is a 3D token: the DM app saves its pictures facing every
way in a `.facings.png` beside the STL (see [MAPS.md](MAPS.md)), and makes
them again when the model or its paint changes. Deleting that file is safe.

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

[instruments]              # how loud each instrument plays, where it was changed
lute = 70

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

Voices kept by name on the Voices tab are `[[voice]]` tables on the board. A
setting's entry keeps its own in `voice`; what is left out is 0. `like` is
`"male"` or `"female"`, and `lift` how many semitones that moves whoever
records it (-12 to 12, measured by the app when it is left out):

```toml
[entities.voice]
pitch = -6      # semitones, -12 to 12
size = 42       # -60 (tiny) to 60 (huge)
growl = 10      # these go from 0 to 100, as do whisper, tremble, flat, double, metal and echo
```

A line said there is a WAV file in `audio/` (the setting's folder, or the
board's for one nobody says), with what was really said beside it in
`audio/takes/` under the same name, to make the line again in another voice.

A pad's file can also be a tune recorded on the Instruments tab, kept in
`soundboard/audio/` as the notes that were played:

```toml
# The Mill Reel.tune
instrument = "lute"        # bagpipes, drum, dulcimer, flute, horn, lute, lyre, pan_flute, shawm or viol
# seconds from the start, seconds held, note
notes = [
    "0.000 0.450 G3",
    "0.500 0.450 D4",
]
```

The notes are named as on the instrument's buttons: `C#4`, the bagpipes' `Low G`
and `Drones`, the drum's `Low`, `High`, `Rim` and `Roll`.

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

### Rules to read

A `list` extra whose `tags` hold `"rules"` (the SRD's use `"srd_rules"`)
is a rule: it leaves the Extras tab for the **Rules** tab of the DM app's
Content screen, and the **Rules** topic of the player app's Browse. Its
other tag says its chapter: `characters`, `equipment`, `playing`,
`combat`, `spellcasting` or `running` (with none, it goes under "More
rules"). The app's content has the SRD's, in its own words
(`content/extras/srd_rules.toml`); a book's go in its `extras/` folder
(any file name but `rules.toml`, which holds a pack's game numbers) and
land in the same chapters, beside them, marked with the book's folder name
(" · XGE"). A book the campaign turns off takes its rules off the tab, and
the player app shows them only once the player turns the book on. The
example is made up.

A rule also tagged `"dm_tools"` is a guide for the DM: it is read on **DM
Tools, Guides** instead of the Rules tab, grouped by another tag of its:
`npcs`, `places`, `puzzle` or `treasure` (with none, "More rules"). Give it
`hidden = true` so players don't see it.

```toml
id = "kite_flying"
name = "Kite Flying"
description = '''
A kite flies while the wind holds.

Strings

A string holds a kite for an hour.

Cutting a String. A cut string lets the kite go.'''
mode = "list"
hidden = false          # true: the DM's only
tags = ["rules", "playing"]

[[rows]]                # a part of the rule, with its own name
name = "Gusts"
text = '''
* A gust lifts the kite 10 feet.
* A lull drops it 10 feet.'''
```

In the text, paragraphs are split by blank lines. A short line on its own,
with no full stop, is a heading (the contents list jumps to it); a
paragraph that starts with a short title and a full stop ("Cutting a
String.") shows the title set off; lines starting `* ` or `- ` are a list,
and `1. ` a numbered one (the number kept); a paragraph starting ` > ` is an
aside. Search looks through all of it. The parts of the rule named
`Conditions` are shown when the DM hovers a condition (in the encounter, on
a token, on a character sheet).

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
A creature whose `kind` is a vehicle, a building or a siege weapon can have
`damage_threshold = 6`: a hit doing less does nothing to it, one of at
least that does all of it. Other kinds have none, whatever the file says.
An object (a ship, a siege weapon) can give its abilities as all 0, and its
stat block leaves them out.
`legendary_text` (a top-level key) is the paragraph above the legendary
actions: how many the creature takes, and when. An action whose
`description` already gives its attack in words ("Melee Weapon Attack: +4
to hit, …", as the SRD's do) shows that text alone; its `attack` numbers are
still what the app rolls.

**Actions besides attacks.** Any action, bonus action, reaction or legendary
action whose text asks for a save becomes a button in play, resolved from its
words. Nothing else has to be filled in. What the app looks for:

| In the text | In play |
|---|---|
| `(Recharge 5-6)`, `(3/Day)`, `(Recharges after a Short or Long Rest)` in the name | its uses |
| `(Costs 2 Actions)` in a legendary action's name | what it costs, of the number in "can take 3 legendary actions" (3 when not said) |
| "DC 15 Dexterity saving throw" | the save |
| "30-foot cone", "60-foot line that is 5 feet wide", "20-foot-radius sphere", "each creature within 10 feet of the …", "at a point within 60 feet" | the area, put on the map |
| "one creature within 30 feet", "up to three creatures" | how many it is used on, and how far |
| "21 (6d6) fire damage" (one kind or more), "half as much damage" | the damage |
| a condition's name, "for 1 minute", "until the end of its next turn", "repeat the saving throw at the end of each of its turns" | the condition, how long, and the saves against it |
| "must repeat the saving throw" and what "on a failure" then brings | the second save (restrained, then petrified) |
| "pushed 10 feet", "knocked prone", "drops to 0 hit points", "speed is halved" | the same |
| "is immune to" after a made save | that creature's action does nothing to it until a long rest |
| "of the … choice" | other creatures start unticked |
| "magic" or "magical" | Magic Resistance helps |

An action with several choices (breath weapons, eye rays) puts each on a line
of its own, its name first: `Ember Breath. The drake exhales …`, or
`1. Ember Ray. …`; "at random" in the first line adds a button that rolls
which. A legendary action that "makes a tail attack" or "uses its Stone Gaze"
uses the action of that name.

An action that summons is read too: "has a 40 percent chance of summoning 1d4
mudlings, two ash wolves, or one caller" offers the three, by the names of
creatures in the library (or "use the Ash Wolf stat block"). "Within 60 feet",
"remains for 1 minute", "arrive in 1d4 rounds", "on the same initiative count"
and "if the attempt fails, … takes 5 (1d10) psychic damage" are followed.

**Lairs.** A creature with a lair can be fought in it: its lair takes a turn
on initiative 20.

```toml
[lair]
cr = "9"                 # its challenge rating there, if it is another
repeat = "not_twice"     # any | not_twice (two rounds in a row) | all_first (not
                         # until each was used) | rest (not until a rest)
needs = 11               # it acts on this or more on a d20 (left out: always)

[[lair.actions]]
name = "Bees"
description = "A cloud of bees fills a 20-foot-radius sphere centered on a point the wyrm chooses within 120 feet of it. The cloud remains until the wyrm uses this lair action again or dies. …"
```

Its effects are read like any other action. An area that lasts "until
initiative count 20 on the next round", or "until the wyrm uses this lair
action again", stays on the map until then; "as though it had cast the fog
cloud spell" borrows that spell's area; "one random ember ray of the orb" fires one of its
rays. `more_legendary = 0` under `[lair]` gives its creature a box for more
legendary actions at home, starting at that number.

These words are read too, in lairs and (the first five) in spells and other
actions:

| In the text | In play |
|---|---|
| "difficult terrain", "costs 2 feet of movement", "spend 4 feet of movement" | the area slows whoever walks there, but not its creature after "creatures other than the …" |
| "can't regain hit points" | no healing while it lasts |
| "an action to attempt a DC 15 Strength check", "Escaping requires a successful DC 15 Strength (Athletics) or Dexterity (Acrobatics) check", "check against your spell save DC" | **Break free**, with that check |
| "a Charisma check contested by" | the same, against its creature's check |
| "3rd level (3 slots)" under Spellcasting | its slots |
| "On initiative count 20 on the next round, the mud hardens … increases to 20" | the DC to break free from then on |
| "creatures in the water … have vulnerability to lightning damage" | only those on water squares (anyone, on a map without water) |
| "walls within 60 feet … starts its turn within 10 feet of such a wall" | the open squares by the walls ask for the save |
| "whenever the wyrm takes damage, the target must make … half the damage" | the damage is shared on a failed save |
| "tries to cast a spell of 4th level or lower … 1d6 necrotic damage per level" | a save before the casting, or the spell is wasted |
| "an antimagic field fills" its target's space | magic does nothing there |
| "heavily obscured", "darkness spreads", "lightly obscured" | the area hides what is in it: thick fog, magical darkness, or a haze |
| "When the puffer dies, it leaves behind smoke that fills a 5-foot-radius sphere … heavily obscured" | that cloud, where it fell |
| "make either sparks or smoke", then a line "Smoke. … 20-foot radius …" for each | a choice while the spell is aimed |
| "Round 5-10. …" at the start of a line | what the area does in those rounds only |
| "the radius of the fog increases by 20 feet for each slot level above 1st" | a bigger area from a higher slot |
| "A moderate wind … disperses the cloud after 4 rounds" | how long it lasts in the day's wind |
| "disperses it", "disperses gas" | a cloud that wind clears, and a wind that clears clouds |
| "moves 10 feet away from you at the start of each of your turns" | the cloud rolls on by itself |
| "a 20-foot-radius cloud of ink extends all around" its creature | a cloud laid where it stands |
| "heavily obscured to others", "has truesight … 120 feet" | on a creature: hard to see, or sees through magical darkness |
| "casts mind mist on any number of creatures" | that spell on each, with its own save |
| "rolls a d8 and regains a spell slot of" that level or lower | the highest one spent comes back |
| "must reroll initiative", "years forward or backward", "shifts itself and up to seven" others | as it says |

Anything else is counted and shown for the DM to play out.

**Traits that act in a fight.** These traits are put into play by their
name (or by `works_like` on a trait of another name), with the numbers
taken from the trait's own text. The DM app rolls the creature's dice; a
character's save is still asked of their player.

| Trait | In play |
|---|---|
| Pack Tactics | advantage on its attack when one of its allies that can act is within 5 feet of the target |
| Sunlight Sensitivity | disadvantage on its attacks while the map is in daylight (darkness 0) |
| Resistance in Dim Light | resistance while it stands in dim light or darkness on the map, except to the types its text names after "isn't" |
| Invisibility | as a trait whose text says it "is invisible": it joins a fight invisible |
| Magic Weapons | its weapon attacks count as magical against resistance to nonmagical attacks |
| Charge, Pounce, Trampling Charge | after moving at least the feet its text gives this turn, a hit with the attack it names adds the extra damage and the save against prone (once a turn) |
| Regeneration | the hit points its text gives back at the start of its turn, unless it took the damage types its text names since its last turn, or is at 0 |
| Undead Fortitude | dropped to 0 by damage that isn't radiant or a critical hit, a Constitution save (DC 5 + the damage) leaves it at 1 |
| Legendary Resistance (3/Day) | when it fails a save, its card on the Encounter screen offers **Succeed instead**: it is put back as it was and the save lands as made, one use gone |
| Magic Resistance | advantage on saves against spells and magical effects |
| Keen Hearing, Keen Sight | +5 on its passive Perception against a Hide roll; Keen Smell (and these) note advantage when it relies on that sense |

A creature's trait can also have an `effect` with `when` (see **Going off
on its own** under features): it goes off on its hit, when it is hit, at
the start or end of its turn, on dropping a foe, after its save, or as an
aura, and the DM app rolls its dice. One with `ask = true` is only named in
the log, for the DM to use.

### Magic item power (`item_power.toml`)

A book's guide to how much a magic item of each rarity should do, in a
file named `item_power.toml` in any folder of a pack. With one, the item
editor shows the limits under an item's rarity, and warns (it never
stops you) when the item goes past them: a weapon's or armor's magic
bonus, a flat bonus in its modifiers to AC, attack rolls, saving throws,
ability checks or spell attacks, or a spell its description names where
it speaks of casting or a spell. The example is made up.

```toml
[[rarities]]
rarity = "uncommon"        # common | uncommon | rare | very rare | legendary
max_spell_level = 2        # the highest spell it should give
max_bonus = 1              # the highest bonus (0: none)
```

The item editor also asks two questions about attunement, and has **Make a
variant** (a copy in your homebrew) and **Change it**: another form (a
mundane weapon's or armor's stats, the magic bonus kept, or for an item
made from any sword, what it's made from), another damage type (in its
weapon, modifiers and description), or joined with another item (both
descriptions and modifiers, and a step more rare).

### Starting above 1st level (`higher_level_start.toml`)

What a character made above 1st level gets besides its normal starting
equipment, by level and by how much magic the campaign has (the campaign
setting **Magic in this campaign**: low, standard or high, shown when a
pack has this file). The server rolls the gold when it makes the
character (a rebuild in the same band keeps the gold rolled), and the
player picks the magic items on the Gear tab of the character builder,
from the books they have turned on. Fewer picks are fine; more, or of
another rarity, are refused. Levels with no row get nothing extra. The
example is made up.

```toml
[[rows]]
levels = [4, 9]            # lowest and highest level
magic = "standard"         # low | standard | high
gold = 300                 # gold pieces,
dice = "2d6x10"            # plus these
items = { uncommon = 1, "very rare" = 1 }   # magic items to pick, by rarity
```

### Loyalty (`loyalty.toml`)

A book's optional loyalty rule. With the file and the campaign setting
**Loyalty** on, an NPC's card in the Setting has **Travels with the party
(this campaign)**: their loyalty is kept with the campaign, never sent to
players, and listed for the DM on the Dashboard. The example is made up.

```toml
max_from = "wis"           # the highest score is the party's best in this ability
start = 0.25               # it starts at this part of the highest
floor = 0                  # and never goes below this
page = "Full text: A book, p. 1."

[[changes]]                # a button on the card: rolls and logs the change
id = "kind"
name = "Treated kindly"
dice = "+1d2"              # or "-3d2"

[[bands]]                  # what a score means
scores = [0, 2]
name = "Wavering"
summary = "…"
warn = true                # shown as a warning
```

### How hard a fight is (`encounter_difficulty.toml`)

The SRD gives each monster's XP but no way to rate a fight, so the base pack
has no such file and the DM app's box shows only the XP a fight is worth.
With this file in a pack the box becomes *Difficulty*: the party's
thresholds are added up and the monsters' XP, multiplied for how many there
are, is compared with them. The last pack that has the file wins.

```toml
page = "82"
# Easy, Medium, Hard and Deadly XP for one character: one row per level, level 1 first
thresholds = [[10, 20, 30, 40], [20, 40, 60, 80]]
# what the monsters' XP is multiplied by, lowest first
multipliers = [0.5, 1.0, 1.5, 2.0]
# the most monsters for each multiplier from the second on; more take the next
upto = [1, 2]
few = 3                    # a party of fewer goes one multiplier up (0: never)
many = 6                   # a party of this many or more goes one down (0: never)
# what each rating means: Trivial, Easy, Medium, Hard, Deadly
meanings = ["…", "…", "…", "…", "…"]
```

### Sidekicks (`sidekicks.toml`)

Classes for a sidekick: a weak creature that comes along with the party and
gains levels with it. With the file, DM Tools > **Sidekicks** makes one from
any creature of `max_cr` or lower. It starts at the party's average level;
when the average goes up the page offers the next level. The DM runs it, or
one player does on their phone. DM only. The class below is made up.

```toml
max_cr = "1/4"
page = "Full text: A book, p. 1."

[[classes]]
id = "torchbearer"
name = "Torchbearer"
text = "…"
speaks = true              # only for a creature that speaks a language
proficiency = [2, 2, 3]    # the proficiency bonus at each level: here it has three
increases = [2]            # levels at which its ability scores go up (2 points)

[[classes.features]]
level = 1
name = "Handy"
text = "…"
saves = ["dex", "wis"]     # proficiency in one of these saving throws
skills = 2                 # and in so many skills,
skill_list = ["nature", "stealth", "survival"]  # of these (left out: any)

[[classes.features]]
level = 2
name = "Rally"
text = "…"
does = "second_wind"       # what the app does with it, see below
dice = "1d4"
uses = 1                   # between rests; per = "day": between long rests

[[classes.features]]
level = 3
name = "Way"               # one of these is picked
options = [
  { name = "Guard", does = "guard", range = 5, text = "…" },
  { name = "Bold", does = "to_hit", amount = 1, text = "…" },
]
```

`expertise = 1` doubles its proficiency bonus with that many of its skills.
A later feature with the same `name` and `does` takes the earlier one's
place. A class that casts has `casting`, with a number for every level:

```toml
[classes.casting]
cantrips = [1, 1, 2]
spells = [1, 2, 3]         # spells it knows
slots = ["2", "3", "3/1"]  # by slot level, from 1st up
roles = [{ id = "hedge", name = "Hedge mage", lists = ["druid"], ability = "wis" }]
```

What `does` can be:

- `quick_help`: the Help action as a bonus action. `strike`: helping that way
  reaches `range` feet, and its next hit on that target this turn deals
  `dice` more. `inspire`: whoever it helps adds `dice` to the roll, or to the
  damage.
- `quick_moves`: Dash, Disengage or Hide as a bonus action.
- `evasion`, `reliable`: as the class features Evasion and Reliable Talent.
- `to_hit`: `amount` more on attack rolls. `armor`: `amount` more AC.
  `critical`: a critical hit on `amount` or higher. `extra_attack`: `amount`
  more attacks.
- `guard`: its reaction gives disadvantage to an attack within `range` feet of
  it on someone else.
- `second_wind`: a bonus action for `dice` + its level hit points.
- `ready`: advantage on initiative. `reroll_save`: a failed save rolled again.
- `cantrip_damage`: its casting modifier on its cantrips' damage.
  `school_damage`: the same on the damage or healing of spells of one school,
  picked with it, that use a slot. `focus`: damage doesn't end its
  concentration.

A feature without `does` is words for whoever plays it.

### Optional rules the app applies (`optional_rules.toml`)

A book's optional rules that the app can put into play. With the file,
Campaign > Settings shows an **Optional rules** group, each off until the
DM turns it on: a rest variant (the rest buttons and the log say how long
a rest took; a long rest of days moves the calendar on), an initiative
score instead of a roll, a save after massive damage (the creature is
marked ⚡ in the encounter; a click rolls a creature's save and, on a
failure, the table it names; a character's save goes to their player), and flanking (shown in the encounter and on the map's
token panel; when its `gives` line has the word "advantage", a melee attack
by one of the flankers gets advantage, and a "+N" in it is added to the roll). What each rule says goes in the book's rules to read
(`extras/`). DM only. The numbers below are made up.

```toml
[[rests]]                  # as many as the book has; the campaign picks one
id = "slow_going"
name = "Slow going"
short = "2 hours"
long = "3 days"
long_days = 3              # days the calendar moves on (0: under a day)
note = "Every fight counts."
page = "p. 1"

[initiative_score]         # no roll: base + the initiative bonus
name = "Steady start"
base = 7
page = "p. 2"

[massive_damage]
name = "Big hit"
percent = 40               # damage from one source of this much of the HP maximum
dc = 12
save = "con"
table = "jolt"             # an extra (a table) rolled on a failed save
page = "p. 3"

[flanking]                 # two foes beside it on opposite sides or corners
name = "Pincers"
gives = "an edge on melee attacks against it"   # "advantage" or "+N" here change the roll
page = "p. 4"
```

The score stays within the highest, which follows the party (a character
leaving can lower it).

### Downtime (`downtime.toml`)

Lifestyles, downtime activities and their tables. Every `downtime.toml` in
a pack adds to the others (an entry with the same `id`, or name, replaces
one): the app's content has the SRD's lifestyles and activities (crafting,
practicing a profession, recuperating, researching, training); a book's go
in a pack of its own. DM Tools, Downtime runs them. The example is made up.

```toml
[[lifestyles]]
id = "snug"
name = "Snug"
per_day = "3 sp"           # coins a day ("" for nothing)
description = "…"

[[activities]]
id = "whittling"
name = "Whittling"
kind = "craft"             # how the app runs it (below)
progress = "4 gp"          # a day's work toward the value of what is made
materials = 0.5            # materials cost this part of the value
cost_per_day = "1 sp"      # spent each day
days = 20                  # the days it takes (training, recuperating, rites)
check = "skill:persuasion" # a check at the end, asked of the player or rolled
dc = 12
covers = "snug"            # this lifestyle costs nothing while doing it,
halves = "fancy"           # and this one half
charges = "fancy"          # it costs this lifestyle instead of their own
summary = "One line for the list."
description = "…"
page = "Full text: A book, p. 1."
```

`kind` is one of: `craft` (a project of an item's market value), `train`
(a project of `days`: a language or tool, learned at the end), `profession`
(`covers`, `covers_guild` and `covers_performer` lifestyles), `recuperate`
(`days`, then the `check`), `research` (`cost_per_day`), and for a book's:
`carouse` (d100 + level on the `carousing` table), `business` (d100 + days,
at most `max_days`, plus `debt` for each unpaid debt, on the `business`
table), `sell` (the `check` finds a buyer, then d100 + the rarity's
`modifier` + Persuasion on the `selling` table), `rites` (after `days`,
inspiration for `inspiration` dice of days), `rumors` (the `settlements`'
days, then the `check`), `renown` (renown × `days_per_renown` days for +1),
`magic_item` (a project of the rarity's `craft_cost`, half for a
consumable, at `progress` a day), `stronghold` (a project of a
property's `build_days`; it becomes the party's property) and `other` (a
day's `cost_per_day`, the `check` if there is one, and a d100 on its own
table: `[[outcomes]]` whose `table` is the activity's `id`, adding
`adds = "level"` or `"days"` to the roll).

```toml
[[outcomes]]               # a line of a d100 table
table = "carousing"        # carousing | business | selling
roll = [51, 999]           # lowest and highest total (-999, 999: or lower/higher)
text = "A lucky night."
gold = "+2d4x10"           # gp gained, or lost ("-1d6x5")
lifestyle_back = true      # the lifestyle paid for the days comes back
# upkeep = 1.5             # a business: times its upkeep a day to pay
# offer = 0.5, shady = 1.0 # selling: parts of the price offered

[[rarities]]               # selling and making magic items
rarity = "rare"
price = 900                # gp a buyer starts from
find_days = "1d6"
modifier = -5
craft_cost = 800
min_level = 4

[[properties]]             # upkeep, every 30 days, and building one
name = "Mill"
per_day = "3 gp"
skilled = 1
untrained = 2
build_cost = 2000          # 0: not built in downtime
build_days = 40

[[settlements]]            # rumors
size = "Hamlet"
days = "1d6"

[[level_training]]         # training to gain levels (a campaign setting)
levels = [2, 6]
days = 5
cost = 12
```

**In play.** Each character has a lifestyle, paid for the days of
downtime. Projects (crafting, training, a magic item, a stronghold,
training for a level) keep with the character until done, and other
characters can help with crafting and magic items (each adds their day's
work and pays their own costs; what is made is the owner's), and the player
sees them, with the lifestyle and renown, on the Items tab of their app.
The party's property comes due for upkeep every 30 days (by the calendar's
date, or the days DM Tools moves on), paid from its owner. Two campaign
settings: **Renown** (off by default: renown with organizations, and
gaining it in downtime) and **Training to gain levels** (off by default: a
level the DM gives is a training project first, by `[[level_training]]`).
The DM can also make their own downtime options on DM Tools (➕ Create a
downtime option, of any kind, or a copy of one): they are kept with the
campaign, not in a file.

**Activities of checks.** `kind = "checks"` runs an activity of one or more
checks. With a DC (the activity's `dc`, the choice's, or `dc_roll` dice
rolled for each check), the line of its table is found by how many
succeed (`roll = [2, 2]`); with none, by the first check's total. The
example is made up.

```toml
[[activities]]
id = "heist"
name = "Heist"
kind = "checks"
checks = [
    { roll = "skill:stealth", label = "getting in" },
    { roll = "skill:perception|skill:deception" },  # the character's best
    { roll = "check:con", add = "hitdie" },          # + their largest Hit Die
]
choices = [                 # what they go for: its DC, prize and cost
    { name = "A baker", dc = 12, gold = "40 gp", cost = "3 gp", complications = "heist_bakers" },
]
# dc_roll = "4 + 2d8"       # each check's DC rolled instead
# stake = [5, 50]           # a stake between these gp
# bonus_gp = 50             # +1 for each 50 gp spent more,
# bonus_weeks = true        # and each workweek (5 days) past the first,
# bonus_max = 5             # at most +5
# sells = true              # selling an item, at `prices`' base
complication = 10           # percent chance of a complication...
complication_days = 5       # ...for each 5 days (part of it for fewer)
complication_on = [1]       # and one whenever exactly 1 check succeeds
prices = [{ rarity = "rare", asking = "(1d4 + 2) * 100", base = 300 }]

[[outcomes]]
table = "heist"
roll = [2, 2]
text = "All of it."
loot = 1.0                  # the choice's prize times this (-1: a fine)
# stake = 1.5               # the stake won (or lost, below 0) times this
# earn = "snug"             # a week of this lifestyle's coins
# offer = 0.5               # selling: the base price times this
# magic = "B"               # items on offer, from a magic item table,
# magic_rolls = "1d3"       # rolled this many times, at `asking` prices

[[outcomes]]
table = "heist_complications"  # <id>_complications, or the choice's own
roll = [1, 1]
text = "A witness."
rival = true                # it might involve a rival
```

Any activity can have `complication` and a `<id>_complications` table
(🎲 A complication rolls one whatever the chance). A `magic_item` activity
can have `crafting = [{ of = "uncommon", days = 10, cost = 60 }]`: by an
item's id or its rarity (halved for a consumable when by rarity), made in
days, and only those items. A `train` activity can have `days_per_int`:
days taken off for each point of Intelligence modifier.

**Rivals.** `rival_ideas = ["A jealous baker", …]` at the top of a
`downtime.toml` gives the DM ideas to roll on. Rivals live with the
campaign, on DM Tools, Downtime: who they are, what they want and have, and
their plan's steps (their actions, or events); when downtime is resolved,
⏩ It happens moves one on and logs it. A complication that might involve a
rival names the campaign's rivals.

### Weather (`weather.toml`)

A pack may keep a book's weather tables in a file named `weather.toml`, in
any folder (the last one loaded wins). DM Tools, Weather rolls the day on
them; without one the DM sets the weather by hand and no effects show. The
example is made up.

```toml
name = "A book"

[[temperature]]            # rolled on a d20, from the normal for the season
roll = [1, 15]
text = "Normal for the season"
[[temperature]]
roll = [16, 20]
text = "Warmer"
change = "+1d6x5"          # degrees Fahrenheit: dice, times a number

[[wind]]
roll = [1, 20]
wind = "light"             # none | light | moderate | strong

[[precipitation]]          # rain above 32 °F, snow at or below
roll = [1, 20]
precipitation = "none"     # none | light | heavy

[[effects]]                # what it does in play, when all it names hold
id = "baking"
name = "Baking heat"
heat_at = 90               # at or above (cold_at: at or below), °F
# wind = "strong", precipitation = "heavy", rain = true, desert = true, altitude = true
save = "con"               # a saving throw at the end of each hour
save_dc = 8
dc_step = 2                # the DC goes up this much each hour after the first
safe = "fire"              # resisting or immune to this damage passes
disadvantage = "heavy armor"   # who rolls with disadvantage ("armor": the app checks)
summary = "What it does, in a few words."
page = "Full text: A book, p. 1."
```

**Normal for the season.** On the Setting page each month of the calendar
can have a normal temperature (°F); today's month gives the normal the
weather is rolled from. Without one, the Weather card has its own.

**In play.** The day's weather is kept with the campaign and its date, and
shows at the top of the DM app (greyed once the date moves on). "Tell the
players" posts it to the table. An effect with a `save` gets "An hour
passes": the DC for that hour, who passes for resisting the damage, who has
disadvantage for their armor, a button that asks the players for the save,
and "+1 exhaustion" for those who fail.

### Traps and hazards (`traps.toml`, `hazards.toml`)

A pack may keep traps and hazards in files named `traps.toml` or
`hazards.toml`, in any folder. The app's own content has the SRD's sample
traps in `content/traps.toml`. They show on the DM Tools tab (Traps &
hazards) and go on the map as hidden props. The DM's own are kept with the
campaign. The example is made up.

```toml
[[traps]]
id = "glue_floor"
name = "Glue Floor"
kind = "hazard"            # mechanical | magic | hazard
danger = "setback"         # setback | dangerous | deadly (optional)
look = "slime"             # how it looks on the map: trap (default), web, slime, mold
trigger = "Stepping on the shiny flagstones."
spot = "Wisdom (Perception)"
spot_dc = 12               # 0: no check finds it (or the DM decides)
disarm = "a bucket of hot water"
disarm_dc = 0
save = "dex"               # the saving throw it asks for...
save_dc = 11
# attack = 6               # ...or an attack's bonus (leave out `save`)
damage = "1d10"            # rolled once for everyone it catches
damage_type = "acid"
half = true                # half on a successful save
always = false             # the damage lands either way; the save only stops the condition
condition = "restrained"   # put on whoever is hit or fails the save
area = "a 10-foot square"
description = "What it is and anything the numbers don't say."
```

A trap with neither `attack` nor `save` but `damage` (a pit) hurts
everyone it is sprung on. One with none of them has nothing to roll: its
window shows what it is.

A few more keys, all optional:

```toml
levels = "1-4"             # the levels it suits
attacks = 2                # attacks on each target, each rolling its own damage
misfire = 5                # a disarm check of 5 or lower sets it off
after = "Its speed is 0 until it breaks free (DC 12 Strength)."   # what follows, in words
```

`danger` may also be `moderate`, which the danger guide reads as a setback.

**Complex traps.** A trap with `initiative` counts takes turns. DM Tools →
Traps & hazards lists it under Complex traps, and **Add to the encounter**
gives it a turn on each count, after the creatures on the same count. Each
turn's notes say which elements act then. The trap's card counts successes
against each element that can be defeated, and gives the XP once every
part is disabled. On the map, its window springs one element at a time.

```toml
initiative = [20, 10]      # [20], [10], or both
xp = 100                   # for overcoming it

[[traps.elements]]
name = "Swinging logs"
kind = "active"            # active (on its turns) | dynamic (changes as it runs) | constant
initiative = 20            # the count an active element acts on
attack = 4                 # or save / save_dc / half, as for a trap
damage = "1d8"
damage_type = "bludgeoning"
condition = "prone"
area = "the first 20 feet"
text = "What it does, in words."
counter = "How it is defeated, in words."
successes = 3              # successes that disable it (0: not counted)
```

**On the map.** Right-click a trap with the Move tool for its window: who
notices it (each character's passive Perception, against `spot_dc`, within
3 squares); spring it on the tokens near it, with attacks rolled against
AC and creatures' saves rolled; then apply the damage (halved by
resistance, doubled by vulnerability) and the condition. Each character's
save goes to their player at once, and their damage and condition land when
they roll (a paralyzed or stunned one fails a Dexterity save outright).
When a character's token comes within 2 squares of a hidden trap, the DM's
status line says who notices it. Players never see a hidden trap, or which
trap a revealed one is.

**A trap's danger.** The SRD's guide, which the Make a trap form uses:

| Danger | Save DC | Attack | Damage at 1–4 / 5–10 / 11–16 / 17–20 |
|---|---|---|---|
| Setback | 10–11 | +3 to +5 | 1d10 / 2d10 / 4d10 / 10d10 |
| Dangerous | 12–15 | +6 to +8 | 2d10 / 4d10 / 10d10 / 18d10 |
| Deadly | 16–20 | +9 to +12 | 4d10 / 10d10 / 18d10 / 24d10 |

### What tools are good for (`tool_uses.toml`)

A book's notes on tool proficiencies go in a file named `tool_uses.toml`, in
any folder. Each note gives what is in the kit, the skills the tool helps
with, its special uses and sample DCs. DM Tools → Tools shows them one tool
at a time. On the DM app's character sheet, hovering a tool proficiency
shows its note: a note is found by its `id`, its `name` or a name in `also`,
ignoring case and punctuation. Files add to each other, and a note with the
same id replaces the earlier one. Notes are DM-only and never go in the
homebrew zip. The example is made up.

```toml
about = "How tools and skills work together, shown above the list."
page = "My Book, p. 1."

[[tools]]
id = "kite_kit"                  # the tool's item id, if it has one
name = "Kite-maker's kit"
also = ["Kite kit"]              # other names a sheet may use
components = "Paper, string and glue."
skills = [{ skill = "Nature", text = "Reading the wind." }]
uses = [{ name = "Fly a message", text = "Sends a note on the wind." }]
dcs = [{ activity = "Mend a kite", dc = 7 }, { activity = "Fly in a storm", dc = 0 }]  # 0: it varies
page = "My Book, p. 2."
```

### A book's treasure tables (`treasure.toml`)

A pack may keep a book's treasure tables in a file named `treasure.toml`,
in any folder. The DM Tools tab's Treasure section rolls on them. No tables
come with the app; this is for a book you own, in your homebrew folder. The
numbers below are made up.

The Treasure section also lists every **common magic item** in the library
(`rarity = "common"`). You can search the list, roll one at random, add one
to what was found, or give it to a character. A book's common items belong
in its `dm/items/` folder (see [What stays with the DM](#what-stays-with-the-dm)),
so players never see them in their lists.

```toml
name = "My Book"

[[individual]]                 # what one creature carries
cr = [0, 4]                    # challenge ratings, lowest and highest
rows = [                       # d100 ranges ("00" is 100); a coin left out is none
  { roll = [1, 50], cp = "3d6" },
  { roll = [51, 100], gp = "1d4*10" },   # dice times a number
]

[[hoard]]
cr = [0, 4]
coins = { sp = "2d6*100", gp = "1d6*10" }
rows = [
  { roll = [1, 30] },
  { roll = [31, 70], gems = ["2d4", 20] },            # 2d4 gems of 20 gp
  { roll = [71, 100], art = ["1d4", 50], magic = [["1d4", "A"], ["1", "B"]] },
]

[[gems]]                       # one name per face of the die, in order
value = 20
names = ["Cloudy quartz", "Banded stone"]

[[art]]
value = 50
names = ["Painted cup"]

[[magic]]
table = "A"
rows = [
  { roll = [1, 70], item = "Potion of healing" },
  { roll = [71, 80], item = "Potion of resistance", ids = ["potion_of_fire_resistance", "potion_of_cold_resistance"] },
  { roll = [81, 90], item = "Odd lantern", id = "lantern_of_revealing" },
  { roll = [91, 100], item = "Figurine", pick = [   # a smaller table rolled on
    { roll = [1, 3], item = "Bronze griffon" },
    { roll = [4, 4], item = "Silver raven" },
  ] },
]
```

**Rolling.** Individual treasure rolls d100 for each creature. A hoard
rolls its coins and a d100 for the rest (the DM may type the d100 they
rolled). "Book averages" uses the dice's averages, rounded down. A rolled
gem or art object is picked from its value's names.

**Items.** A magic item row finds its library item by name: the same
name; "Ioun stone (agility)" as "Ioun Stone of Agility"; "Bag of tricks
(gray)" as "Gray Bag of Tricks"; a library item whose name starts the row
("Armor, +1 half plate" is "Armor, +1", made from half plate); or the only
one the row's name starts. Only magic items (ones with a `rarity`) count.
`id` names the item outright, and `ids` gives several, one picked at
random. An item not in the library is handed out as written. When it
loads, the app warns about d100 ranges with gaps or overlaps and tables a
hoard names but the file doesn't have.

### A book's table for making creatures (`creature_numbers.toml`)

A pack may keep a book's table for making a monster in a file named
`creature_numbers.toml`, in any folder. The creature builder (Build by
challenge rating) then uses its numbers, and the book's way of working out a
challenge rating, instead of the app's own averages. No table comes with the
app; this is for a book you own, in your homebrew folder.

```toml
name = "The book's name"
flying_ac = 1            # effective AC for a flier that does damage at range…
flying_up_to = "10"      # …up to this expected challenge rating
saves = [[4, 1]]          # from 4 saving throw bonuses, +1 effective AC

[[cr]]                   # one per challenge rating, lowest first
cr = "1"
pb = 2
ac = 12
hp = [20, 40]            # lowest and highest
attack = 4
damage = [5, 10]         # damage a round, lowest and highest
dc = 12

[[hp_multiplier]]        # resistances and immunities, by expected rating
from = "0"
to = "4"
resistances = 1.5
immunities = 1.75

[[feature]]              # a trait and what it adds; matched by its name
name = "Magic Resistance"
effect = "The book's words, for reading."
ac = 1                   # also: attack, damage, hp_times, hp_percent,
                         # hp_by_cr = [["4", 10], ["30", 20]], per_use,
                         # noted ("round", "attack", "once", "once_two",
                         # "swallow"), regenerate, targets, hp_to_damage,
                         # up_to, also = ["other words in its name"]
```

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

To make a circle token from a photo, drop it (or several) on the DM app's
window while the Tokens tab is open, with *Dropped pictures are* on *Photos
to make circle tokens of*. Each photo opens in turn:

- drag it to move it under the circle, scroll to zoom;
- pick a ring (none, gold, silver, red, black or any colour) and its width;
  for a picture with see-through parts, the colour behind it too;
- type a name, or pick the creature or character it is for, which fills in
  the size as well. A photo named like one (`Goblin.jpg`) starts with it;
- see it as it will be, and on the map's squares at its size.

*Save token* writes `tokens/circle/C_<name>_<Size>.png` in the chosen book,
512 pixels across and see-through outside the circle; the photo isn't
changed. A taken name gets `_2`. The size in the name is a label: the map
draws every token at the size of its creature. When a circle token of the
same name is there already the map may go on using that one, and the new one
is picked by hand on the Map screen.

To add finished tokens instead, switch to *Already finished tokens* and drop
the pictures (several at once is fine). Under *Add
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

## A book's character sheet (`sheet/`)

A pack (a book) may bring a character sheet of its own. Both apps then offer
it among the exports, filled in with the character: the DM app in campaigns
that use the book, the player app once the player turns the book on (and has
its homebrew on the device: the DM app doesn't send sheets). The folder holds
a picture of each page with its boxes empty (PNG, JPEG or WebP, US Letter),
and a `.toml` file that says what is written where:

```toml
name = "The Moth Book sheet"

[[pages]]
picture = "page1.png"             # beside this file
boxes = [
  { show = "name", at = [148, 374, 248, 16], size = 15 },
  { show = "save.str.mark", at = [28, 78, 15, 15] },
  { show = "attack.*.name", at = [141, 0, 94, 12], rows = [492, 510, 528] },
  { show = "features.class", at = [143, 613, 288, 127] },
]
```

`at` is the box's left, top, width and height in points (72 to the inch) on a
page of 612 by 792. Also:

- `rows`: the same box again at each of these tops; `*` counts 1, 2, 3…
- `size`, `min`: the largest and smallest the text is printed, in points. It
  starts at the largest and shrinks until it fits.
- `center = true`: text in the middle of the box.
- `wrap = true`: one line that may run on to a second.
- `ring = true`: a mark shades what is printed there instead of covering it.

What `show` can be:

| `show` | |
|---|---|
| `name` `player` `species` `background` `class` `subclass` `level` `xp` `alignment` `size` `speed` | |
| `portrait` | the character's picture |
| `score.str` `mod.str` `save.str` `save.str.mark` | for each ability; a `mark` is a circle filled when proficient |
| `skill.stealth` `skill.stealth.mark` | for each skill (its key in rules.toml) |
| `passive.perception` `passive.insight` `passive.investigation` `proficiency` `initiative` | |
| `inspiration` `shield` | marks |
| `ac` `hp` `hp.max` `hp.temp` `hit_dice.max` `hit_dice.spent` `conditions` | |
| `death.success.1`…`3` `death.fail.1`…`3` | marks |
| `attack.1.name` `.bonus` `.damage` `.notes` | weapons, then cantrips that do damage |
| `features.class` `features.species` `features.feats` `features.other` | names and uses, with as much of their text as fits |
| `story` `appearance` `notes` | `story` is personality, ideals, bonds, flaws and backstory; `notes` also has the features with no box of their own |
| `languages` `tools` `weapons` `equipment` | lists |
| `armor.light` `.medium` `.heavy` `.shield` | marks |
| `attuned.1` `attuned.1.mark` | attuned items |
| `coins.cp` `.sp` `.ep` `.gp` `.pp` | |
| `casting.int` `.wis` `.cha` | marks: the ability spells are cast with |
| `casting.mod` `casting.dc` `casting.attack` | |
| `slots.1` `slots.1.2` | slots of a level, and a mark for each one spent |
| `spell.1.level` `.name` `.time` `.range` `.notes` `.concentration` `.ritual` `.material` | cantrips and prepared spells; the last three are marks |
| `setting.Dark Bargain` `setting.Dark Bargain.1` | the character's [setting features](#setting-features-setting_featurestoml) of a category: all of them, or the first |
| `fate.thread` `fate.notes` `fate.rewards` | the [Thread of Fate](#threads-of-fate-fateweaving), never what only the DM knows |

A page is added at the end for what doesn't fit: the rest of a long text,
more spells than there are rows, a fourth bargain. Nothing in the folder is
read as content.

## Maps (`maps/`)

A pack's `maps/` folder holds battle maps ready to play: one map file per
map (written like a campaign's maps) with its picture beside it. The Map
tab's **From a book** list puts a copy on a campaign's shelf. See
[MAPS.md](MAPS.md#maps-from-a-book).

## Modules (`dm/modules/`)

An adventure to run from **DM Tools > Modules** is a folder in a pack's
`dm/modules/`, with a `guide.toml` and its pictures in `pictures/`. The
folder's name is its id. It has to be in `dm/`, so players never get it.

```toml
title = "Trouble at the Mill"
subtitle = "An adventure for levels 1 to 3"
author = "Me"
cover = "mill.png"

[[pages]]
id = "door"        # what places and notes are kept by: don't change it later
title = "The Door"
depth = 1          # 0 is a chapter, up to 3 for a page under a page
text = """
> Words to read aloud.

{{fight:ogre x2, wolf|Ambush at the door}}
{{treasure:2d6 gp, potion_of_healing|Under the floorboards}}
{{xp:200|Talking the miller down}}
{{book_map:My Book/mill_cellar}}
{{picture:mill.png|The mill at dusk}}
"""
```

A page's text is written as in the Campaign Guide, which saves the same file.
`book_map` names a map in a pack's `maps/` by the pack's name and the map's
id. A module named after a folder another book has too is left out, with a
warning.

## rules.toml

Skills, proficiency bonus table, XP thresholds, point-buy costs, standard
array, distance rule, feet per square, HP mode, spell slot tables, size
categories, condition and damage type lists. Any key you omit keeps the 5e
default. See `content/rules.toml`.

## Homebrew conditions (`conditions.toml`)

A file named `conditions.toml`, in any folder of a pack, adds conditions
with rules of their own. They join the condition lists (pickers, the
Encounter screen, the map) beside the SRD's, which stay built in. The
Content screen's **Conditions** tab shows the SRD's to read and makes and
changes these. Players get them with the rest of the content; one from an
optional book shows on the phone only once its player turns that book on.

```toml
[[conditions]]
name = "Made-up Daze"
description = "What the condition says, shown by it on both apps."
includes = ["incapacitated"]        # built-in conditions it carries
attacks = "disadvantage"            # its attack rolls
attacked = "advantage"              # attack rolls against it
checks = "disadvantage"             # its ability checks
saves = { dex = "fail", wis = "disadvantage" }   # or saves = "disadvantage"
speed = "half"                      # or "zero"
modifiers = [{ target = "ac", op = "add", value = "-2" }]
turn_start_damage = "1d4 necrotic"  # at the start of each of its turns
turn_end_save = { ability = "con", dc = 12 }     # made: it ends
```

Every field but `name` is optional. `saves` takes one word for every save
(`"advantage"`, `"disadvantage"` or `"fail"`) or one for each ability
(`all` for the rest). The built-in conditions in `includes` go on with it
and come off with it, unless something else put them on. `modifiers` are
the usual [modifiers](#modifiers), on a character's sheet or a creature's
numbers while it holds. Start-of-turn damage is rolled by the DM app for a
creature and asked of the player for a character; so is the save at the
end of a turn.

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
