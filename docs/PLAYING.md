# Playing a session

What the apps do during a game, and who presses what. The DM's PC decides
everything (dice, hits, damage); phones only ask.

## Before the game

1. **DM**: open `dnd-dm`, pick or make a campaign, start the server (top bar).
2. **Players**: open `dnd-player`, type a name, connect. Each makes a
   character (species, class, scores, skills, gear, **spells**). There is no
   send button: once every pick is made it goes to the DM by itself, a few
   seconds after the player stops changing it, and later changes in the
   builder follow. A character built offline goes the moment the phone
   joins. A new character is added to the player's list; the old ones stay,
   and the player switches between them (tap the name on the sheet) until
   the game starts.
   A player who already has a character can still swap chosen spells on the
   Spells tab until the game starts.
3. **DM**: Dashboard → *Start game*. From then on the DM hands out
   characters, and players can add spells (after a level-up) but not swap.

## Exploring

- Map tab on the phone: drag your token or tap a square to walk, tap a door
  to open it. Each player sees only what their character sees.
- Any roll from the sheet (skill, save, attack, the Dice tab) is rolled on
  the DM's PC and shows up for everyone under **Dice → At the table**, and
  for the DM at the bottom of the Encounter screen.
- *Next d20: normal / advantage / disadvantage* applies to the next roll and
  then goes back to normal.
- To ask for a roll, click a check, save or skill on the character's sheet in
  the DM app. Pick who rolls, a DC if you like, advantage or disadvantage,
  and why. A card comes up in the player's app with the roll ready to make;
  with *Later* it waits at the top of their sheet. Players see the DC only
  with **Show the DC** ticked. The *Rolls asked for* window shows who has
  rolled and whether they passed. An ask for a player who isn't connected
  waits until they are.

## A session

On the DM app's *Campaign* screen, *Campaign notes* lists the sessions. Make
the next one with *New session* and write its prep. *Start game* on the
Dashboard opens the newest, with the prep to read and the notes to write.
Things worth remembering go on the campaign's *Timeline* from there.

### The session's XP

Each session has an **XP** box under its notes. Only what is in the box
counts, never a creature named in the notes.

- *Creature* finds one by name; set how many. *Add from the fight* puts in
  the creatures of the fight on Encounters, each only once: take out any that
  got away. The party, sidekicks and creatures the players called are left
  out. *Other XP* is for a trap, a quest or good roleplaying.
- A creature worth more in its lair has a tick for that.
- Turn off who missed the session, then **Give XP**: each gets an even share,
  rounded down, on their sheet. *Undo* takes the last one back. What is
  added later is given out by itself.
- The box says who has enough XP for a new level; you give it with
  **⬆ Level Up** on the Characters screen.

Players don't see the box, only the XP on their own sheet.

### Recording a session, and its transcript

**⏺ Record** in the DM app's top bar records the current session with the
microphone (one is made if there is none). **⏸** skips a break, **⏹ Stop** ends
it. One microphone in the middle of the table works best. Tell your players
that you are recording.

The recording is then turned into text on your own computer, in the
background, and shows as the session's **Transcript** on *Campaign notes*: a
line for every half minute or so, with its time. For a rough idea, it took a
fifth to half as long as the talk on the laptop it was made on. Close the app
and it goes on from there next time; *Later* puts it off. There you can search
it, correct it, and select a part to **Add to notes**. Only you see the
transcript: it is on no timeline, and nothing of it goes to the players. It
doesn't say who spoke, and people talking at once are heard badly. The names
of the characters, the campaign's Files, the creatures in the fight and the
setting's entries (30 at most) are given to it, so they come out spelled right.

**📥 Import a recording** takes one made elsewhere: press it, then drop the
file on the window (MP3, Ogg Vorbis, WAV or FLAC; a phone's M4A has to be
converted first). It is added after what the session already has.

The first time, the app needs the speech model, OpenAI's Whisper in English:
**Get the speech model** fetches it once from huggingface.co with the
computer's `curl` (*Base*, 293 MB), or put its three files in
`speech/base.en/` yourself. *Small* (970 MB) makes fewer mistakes and is
slower. Nothing else is fetched, and nothing said is ever sent anywhere.

Recordings are kept in `recordings/<campaign>/`, beside `saves/`: about 115 MB
an hour, a file for each minute, so a crash loses a minute at most. Once all
of one is text the Transcript offers to delete it; the text stays
(`session_1.txt` there). Deleting a session deletes both.

## The Campaign Guide

**Guide** in the DM app is the campaign's own book, for you alone: players
never get it. It is saved with the campaign, in its `guide/` folder.

You can write other guides too, with or without a campaign running. *Guides*,
at the top left, lists them all and makes new ones. Each is for one of your
settings, or for none (a one-shot), and its cover changes that. *Fill from the
setting* makes chapters of its setting's entries. Press *Use it in* your
campaign to run it there as a module; other campaigns can run the same guide.
They are saved in the `guides/` folder. A guide you remove is kept in
`guides/_removed`.

- *Fill from the campaign* makes chapters of the setting's entries, the
  campaign's files, prepared encounters, maps and the creatures they use, a
  page for each. Use it again later and it adds only what is new.
- *Chapter* starts one of your own. Pages can go under pages, and the arrows
  on a page being edited move it, with all its own pages.
- The buttons over the text put these marks in, or type them yourself:

| You write | You get |
|---|---|
| `# Name`, `## Name`, `### Name` | a heading, big to small |
| `**bold**`, `*italic*`, `***both***` | bold and italic words |
| `* thing` or `1. thing` | a list |
| `> words` | a box to read aloud |
| `! words` | a box with an aside for you |
| <code>&#124; d6 &#124; What &#124;</code> | a table row; the first is its head |
| `===` | a new page starts here in the PDF |
| `[[a name]]` | a link to an entry, a creature or another page |

- *From the app* puts in a creature, spell, item, map, encounter, NPC or
  anything else. The page shows it as it is now, so a changed stat block
  changes in the guide too.
- Drop a picture on the window to put it in the page, or on the cover.

### The guide as a PDF

**Make a PDF**, on the left of the Guide screen, turns the whole guide into a
book for you: a cover, a table of contents with page numbers, two columns, a
new page for each chapter, boxes for what you read aloud and for your own
notes, stat blocks, tables, pictures and maps. It has all your DM notes, so
it isn't for players.

- *Like a book* has old paper and a red cover. *On white, to save ink* has
  the same pages for printing.
- The cover has the title, subtitle, name and picture from the guide's
  *Cover* page.
- The contents, `[[links]]` to other pages and the side panel's bookmarks can
  be clicked.
- A map without a picture is drawn from its squares, with its walls and
  doors.
- `===` in a page's text starts a new page there.
- What a page names that isn't in your books or campaign is left out, and
  listed when the PDF is done.

It is saved in the `exports` folder and opened. A new one takes the place of
the last, so close it first.

## Running a module

**DM Tools > Modules** runs an adventure from its pages: one a book brings
(see [CONTENT_FORMAT.md](CONTENT_FORMAT.md)), or a guide of your own. Any
of them can be read at any time, with no campaign running too. Running one
takes a campaign, which keeps its own place in it, so several campaigns can run
the same module. A campaign can run several. Players see none of it, only what
you show.

- *We are here* marks the page the party is at: the module opens there. Mark
  pages done or skipped, or press *Done, go on* at the bottom of each.
- What is on a page has its buttons. A fight goes to Encounters, now with the
  party in it or kept under Future; if the current encounter has
  other creatures or notes, you are asked what to do with it. A map is put in play, a
  picture shown to the players. Treasure has its dice rolled and waits on
  *Treasure* to be handed out, and XP goes in the newest session's XP box.
- *Your notes* under each page are kept with the campaign. The module itself
  never changes, so another campaign can run it from the start.
- *Add to prep* puts a link to the page in the newest session's prep. You can
  type one too: `[[page:The Old Mill]]`.

In your own guide, *From the app* has *Fight*, *Treasure* and *XP* to put on a
page. They write a line you can change:

| Line | What it is |
|---|---|
| `{{fight:ogre x2, wolf}}` | creatures, by id |
| `{{treasure:2d6 gp, potion_of_healing x2, Silver ring (25 gp)}}` | coins, items and valuables |
| <code>{{xp:200&#124;Talking the miller down}}</code> | XP, and what for |

After a <code>&#124;</code> comes the name it has on the page.

## People and places the party meets

The Campaign screen's **Files** are the setting's entries as this campaign
knows them. Add one to write what the party found out, or make an entry only
this campaign has. **Players know** is for you to keep track of: nothing, an
alias, or the truth. An entry's **Alias** is another name for it, and
`[[that name]]` links to the same entry.

Findings stay in the campaign until you press **Send findings to the
setting**. They go in a box with the campaign's name on the setting's entry,
and **Update the setting** replaces only that box.

**Share with players** sends an entry to everyone or only some, and shows
what they get first: the name and the description, or for an alias its name
and *What players are told*. DM notes, findings, connections and the true
name are never sent, and links in the text stay links only where the player
has the other entry. Players keep what you sent until you press **Update for
players**; **Stop sharing** takes it out of their notes. Once they learn the
truth, set it under *Players know* and share again: the entry they have gets
the new name, and what they wrote on it stays.

## The players' notes

In the player app, **More → Notes** has three pages:

- **Files:** entries the player makes (people, places, items, notes) and the
  ones you shared, marked *from the DM*. `[[a name]]` links to an entry and
  `[[a date]]` to a day. Under an entry of yours they write notes of their
  own, which an update never touches.
- **Timeline:** their own events, and every day their notes or your shared
  texts name. None of your events show there.
- **Web Graph:** how their entries link.

The notes belong to the character. You can read them on the Characters
screen under *Player's notes*; other players can't, and nothing in them goes
into the campaign or the setting. Away from the DM's laptop they can be read
but not changed.

## Messages and whispers

A player writes you from the **✉** page of their app (under *More*): only
you read it. Your **✉** button in the top bar counts what is new, and opens
a conversation with each character's player, where you answer. A player sees
a button at the top of their sheet when something new comes.

On the same page a player can **whisper**: to one or more characters, to the
party, or to someone you play (they type who). After they press *Whisper*,
their app asks them to roll Dexterity (Stealth); *Take it back* cancels it.
Nobody hears anything before the roll. Then each other character compares
their passive Perception with it:

- meeting the roll, they get "You hear Thia whispering to Borin";
- beating it by 5 or more, they get the words too;
- below it, nothing.

Those it is for always get the words, and so do you, with the roll and who
heard what. A whisper to an NPC comes only to you. The roll stays off the
table's log. When the whisperer and a listener both stand on the map, only
listeners within 30 feet count; anyone not on it is taken to be near. The
creatures on the map are compared too, for you alone, so you can decide what
they make of it.

Turn whispers off, or change the 5 and the 30 feet, under *Whispers* in the
✉ window (the switch is also among the campaign's *Rules for players*).

## A fight

Fights can be prepared ahead on the *Future* tab of the Encounters screen:
creatures, notes, and the XP it is worth (and how hard it is for the party,
when a book in your homebrew has a difficulty table). *Make current* brings one
to the *Current* tab with the party added; then start at placing them on the
map below. *Put away* moves the current one back to Future.

1. **DM**: Encounter → add the party (*All PCs*) and the creatures, place
   them on the Map tab, *Roll initiative (all)*, *Start*. The creatures'
   initiative is rolled; each player is asked for theirs on their phone, and
   their place in the order fills in as they roll.
2. The table feed announces each turn. The player whose turn it is sees
   **Your turn** and an **End turn** button on every tab.
3. **Attacking (player)**: tap a creature on the map (or pick it under
   *Target* on the Combat tab), then press an attack. The DM's PC rolls to
   hit against the target's armor class, rolls damage (doubled dice on a
   20, or with the house rule *Critical hits: the extra dice count as maximum*
   in Campaign → rules, the dice rolled once and the extra ones added at
   their highest), halves or cancels it for resistances and immunities, and takes it off
   the target. Without a target the buttons just roll the dice.
4. **Casting (player)**: Spells tab → *Cast*. A slot is spent by itself
   (the ⬆ menu casts with a bigger slot, or as a ritual). With targets
   picked: attack spells roll to hit each one, save spells roll each
   creature's save against your DC and ask each character's player for
   theirs (their damage lands when they roll), healing heals, and anything else is
   announced. Concentration is marked on the caster. A spell with an area
   opens the map with its squares in orange: tap to put it somewhere (or turn
   a cone), see who it catches, then *Cast*. Nothing is spent before that, nor
   when it turns out to be too far. Fog, a web or a wall of fire
   [stays on the map](MAPS.md#spells-that-stay) until it ends.
5. **Creatures (DM)**: click the creature in the tracker, pick a *target*
   and press one of its attacks. Damage lands on the character's sheet and
   phone at once. To cast a spell, select its token on the Map tab and press
   *Cast a spell* (see [MAPS.md](MAPS.md#spells-on-the-map)). *Next ▶* moves on (dead creatures are skipped).
   A save a character owes goes to their player: the *Rolls asked for*
   window shows who hasn't rolled yet (hover for the damage waiting), and
   *Cancel* takes it back. The app never rolls it for them.
7. **What the table works out**: advantage a feature gives (Fey Ancestry
   against a charm spell, Dwarven Resilience against poison) and the
   disadvantage of a condition or exhaustion come with the roll, and the
   player sees why and can still change it. Paralyzed, stunned, unconscious
   and petrified fail Strength and Dexterity saves without a roll. Characters'
   resistances count when they take damage; a barbarian's "while raging"
   ones once they have the Raging condition (spending a use of Rage gives it).
   Damage to someone concentrating calls for a Constitution save against DC
   10 or half the damage, one for each hit: a creature's is rolled, a
   character's goes to their player (◎ in the tracker while it waits), and a
   failure ends the spell. Being incapacitated, paralyzed, stunned,
   unconscious or petrified ends it too, and the log says why.
   Spells that last stay on whoever they took hold of: Hold Person's
   paralysis (with a save again at the end of each of the target's turns:
   a character's player rolls it), Bless's d4 on attacks and saves, Shield
   of Faith's +2 AC, Hunter's Mark's d6. The tracker marks them ✨ and lists
   them with the time left and an End button; they end when their time is
   up or their caster stops concentrating, and the log says so.
   At 0 hit points a character falls unconscious and prone. Exhaustion halves
   speed at 2, halves the hit point maximum at 4, stops them at 5 and kills
   at 6.
8. **At 0 hit points** a player gets *Roll death save*: three passes make
   them stable, three fails kill, a 20 puts them back up with 1.

## Death

Three failed death saves and the character is **dead** (the DM sees a red
DEAD label, the player "Your character has died"). The dead can't rest,
spend hit dice or roll death saves, and ordinary healing (cure wounds,
potions, the +5 buttons) does nothing for them; the server refuses it all.
Only a revival spell brings them back: *revivify* or *raise dead* at 1 hit
point, *reincarnate*, *resurrection* or *true resurrection* at full. The DM
can also override it with *Bring back to life* on the character's Notes &
State tab. A long rest needs at least 1 hit point even for the living.

**Keeping players in the dark**: tick Campaign tab → Rules for players →
*Hide death saves from players*. The player still presses *Roll death save*,
but only hears that it was rolled. You see the number and the count (under
"At the table" on the Encounters screen, in its list, and next to the token
on the Map screen). Their app looks the same whether the character is dying,
stable or dead, and at 0 hit points it can't rest or add hit points by itself.
When you want them to know, select the token on the Map screen and press
**☠ Dead**. Two things still show by themselves: a natural 20 (back up with 1
hit point), and a healing spell that does nothing because the character has
died.

**Death scenes**: write what a player reads when a death save goes a certain
way: the 1st, 2nd and 3rd success, the 1st, 2nd and 3rd failure, and a
natural 20. A character's own scenes are at the bottom of its Notes & State
tab; scenes for characters without their own are under Campaign tab → Rules
for players. An empty box sends nothing. A natural 1 is two failures, so it
sends the scene for the count it reaches. The scene fills that player's
screen and nobody else's. With **Ask me first** (the default) it waits in the
*Death's door* window, where you can change it, send it or skip it; with
**Send now** it goes out with the roll. Death saves can stay hidden: the
scenes still go out, and say only what you wrote.

**2nd Chance**: when a character has died, this button is on the Encounters
and Map screens (with the character selected) and on the Characters screen.
Write the offer and its consequence, choose the hit points they come back
with, and send it; *Save for later* keeps an offer to use again in this
campaign. Only that player gets it, to accept or refuse. They read the price
first, unless you tick *Keep the price secret*: then their app says nothing
about a price. If they accept, the character is back up and the price is
written on the sheet (a secret one goes in your DM notes). Any effect on the
rules is yours to apply. If they refuse, the character stays dead. You are
told the answer either way, and *Take back* withdraws an offer that has not
been answered. A player needs an up-to-date player app for both.

Campaign tab → Rules for players → *Players' attacks change hit points*: turn this off and attacks
and spells are only rolled and announced; the DM applies the numbers.

## Reach, range and movement

With Campaign tab → Rules for players → *Enforce reach, range and movement* on (the default), the
DM's PC checks every attack and spell against the map:

- **Melee** reaches 5 ft, 10 ft with a reach weapon. **Thrown** weapons work
  in melee and out to their range. **Ranged** weapons and spells have a
  normal range and, for weapons, a long range (a longbow is 150/600).
- Past normal range the roll has **disadvantage**; past long range it is
  refused. A ranged attack with an enemy within 5 ft has disadvantage.
- **Cover**: lines are drawn from the attacker's best corner to the four
  corners of the target's space. Walls or closed doors across one or two of
  them give **half cover** (+2 AC), three give **three-quarters** (+5), all
  four **total cover**: it cannot be attacked or targeted. A window gives
  three-quarters at most. Another creature in the way, or a barrel, crate,
  table, chest, pillar, statue, altar, boulder, tree, bookshelf or well,
  gives half cover. The log says it ("Goblin 2 has half cover: +2 AC"),
  and a Dexterity save against a spell put on the map gets the same bonus
  for cover between the creature and where the spell bursts.
- **Spells**: *Touch* means next to the target, *Self (15-foot cone)* means
  within 15 ft, an area spell reaches its range plus its radius. A spell that
  cannot reach is refused before a slot is spent.
- **Conditions** change the roll by themselves: a blinded, poisoned,
  frightened, restrained or prone attacker has disadvantage; a blinded,
  paralyzed, restrained, stunned or unconscious target gives advantage; a
  prone target gives advantage up close and disadvantage from afar; a hit on
  a paralyzed or unconscious creature within 5 ft is a critical. Someone
  stunned, paralyzed, unconscious or at 0 hit points cannot attack or cast.
- **Movement** in a fight is the character's speed per turn (the squares in
  reach are tinted on the phone's map). *Dash* doubles it. Grappled,
  restrained, stunned or paralyzed means no movement.
- **Reactions**: each combatant has one a round, back at the start of its
  own turn. An opportunity attack or a reaction spell such as Shield uses
  it; the tracker marks it ⟲ and the phone says "reaction used".
- **Opportunity attacks**: a creature that leaves an enemy's reach on its
  own turn offers that enemy one melee attack (its reach comes from the
  sheet's melee weapons, or a monster's melee attacks). Not if the enemy's
  reaction is used, it is incapacitated, it can't see the mover, or the
  mover took Disengage. A player gets a card on their phone, even off their
  turn, with their melee attacks and *Let it go*; a monster gets a row on
  the Encounters screen above the tracker. The move happens first and the
  attack is made where the mover left reach. Offers lapse when the next
  turn starts. Being moved by the DM out of turn provokes nothing. Campaign
  tab → Rules for players → *Opportunity attacks* turns the offers off.
- **Dodge**: until the start of its next turn, attacks against it have
  disadvantage (if it can see the attacker) and it has advantage on
  Dexterity saves; not while it is incapacitated, grappled or restrained.
  **Disengage**: its movement provokes no opportunity attacks this turn.
  The phone has both beside Dash; the Encounters screen has Dash, Dodge and
  Disengage for the selected combatant. Attacking after Dodge is left to
  the table.
- **Prone**: *Stand up* (the phone, and the Encounters screen) costs half
  the speed. Moving while prone is crawling: every foot costs two.
- **Grapple** and **Shove**: one of the attacker's attacks, against a
  creature within 5 ft and no more than one size larger. The attacker's
  Athletics against the target's Athletics or Acrobatics, whichever is
  better; a tie changes nothing. A player's character rolls their own check,
  also when they are the target (a card on their phone); the DM's app rolls
  for creatures. Won, a grapple leaves the target grappled (speed 0), a
  shove knocks it prone or pushes it 5 ft away. The grappler drags what it
  holds along at half speed (every foot costs two, three while crawling).
  The grapple ends with *Let go*, when the grappler can't act, or when the
  two are out of reach. **Escape** is an action: Athletics or Acrobatics
  against the grappler's Athletics. A grapple from a monster's attack (an
  escape DC in its text) isn't tracked: the escape roll goes to the DM.
  The phone has these beside Dash, for the chosen target; the Encounters
  screen has them for the selected combatant, with a target to pick.
- **Frightened**: a creature can't move closer to what frightens it, when
  the app knows what that is (the spell or feature that frightened it).
- **Charmed**: a charmed creature can't attack its charmer or target it
  with a spell that attacks, calls for a save or does damage, when the app
  knows the charmer (the spell or feature that charmed it).
- **Invisible**: with Campaign tab → Rules for players → *Invisible
  creatures are hidden* on (the default), an invisible creature (the
  condition ticked, and not outlined by Faerie Fire) is on no player's map
  or list except its own player's. The DM sees it. Off, it shows as usual.
- **Hide** is an action, only out of every enemy's clear sight: invisible,
  in darkness that enemy can't see into, or behind three-quarters or total
  cover. Otherwise the app names the enemy that sees it. A player's
  character rolls their own Stealth; the DM's app rolls a creature's. It is
  hidden from each enemy whose passive Perception is under the total:
  gone from that player's map, its attacks against them with advantage,
  theirs against it with disadvantage. Attacking or casting a spell ends
  it. The Encounters screen has Hide, *Hide from all* (no roll) and
  *Reveal* for the selected combatant.
- **Surprise**: before *Start*, *Surprise…* on the Encounters screen picks
  the side sneaking up. Each sneaking character's player rolls Stealth on
  their phone; the DM's app rolls for creatures. Everyone on the other side
  whose passive Perception is under every one of those totals is
  surprised: no move, action or reaction until its first turn ends. The
  tracker has a *Surprised* box to set it by hand.

The phone shows the distance to each target and greys out attacks that
cannot reach. Every number comes from the sheet, so anything that changes
speed, reach or range there (a level, a feat, an item, a DM modifier with
target `speed`, `attack.reach`, `attack.range` or `spell.range`) changes
what is allowed. Tokens that are not on the map are not checked.

## Features with limited uses

Every feature that runs out shows its uses as dots on the phone's Combat
tab, and rests bring them back. These also have a **Use** button that does
what the feature says; dice are the player's own, as for any roll:

- **Second Wind** (1d10 + fighter level) and **Wholeness of Body** (three
  times the monk level) heal the character. **Lay on Hands** spends points
  from the pool on the chosen target (yourself without one) within touch,
  or 5 points to end poisoned; not on undead or constructs.
- **Action Surge**: the attack count starts over, once a turn.
- **Ki**: Flurry of Blows (after the Attack action: the next two unarmed
  strikes are counted as the flurry), Patient Defense (Dodge), Step of the
  Wind (Dash or Disengage). **Stunning Strike** is a box above the attacks:
  on the next melee hit, 1 ki and a Constitution save against the ki DC, or
  stunned until the end of the monk's next turn.
- **Attacks a feature gives** are picked in the list above the attacks,
  then made with the usual Attack button: Frenzy (a bonus action while in
  a frenzy; a level of exhaustion when the rage ends), Retaliation and
  Giant Killer (the reaction), Horde Breaker (once a turn, on another
  creature beside the first), Volley and Whirlwind Attack (the action;
  attack each target in turn). Beside it are boxes for **Quivering Palm**
  (3 ki on an unarmed hit; its Use button ends the vibrations later),
  **Hurl Through Hell** and **Knock out** (a melee attack that takes a
  creature to 0 leaves it unconscious and stable).
- More Use buttons: Stillness of Mind, Empty Body (4 ki), Divine Sense,
  Holy Nimbus, Countercharm, Tranquility, Preserve Life (give each target
  its share), Intimidating Presence, Draconic Presence (5 sorcery points:
  awe or fear), Dragon Wings, Hide in Plain Sight, Primeval Awareness (a
  slot), Eldritch Master, Stand Against the Tide, Dark One's Own Luck and
  Peerless Skill (the die is rolled and said; add it to the roll).
  **Overchannel** is a box in the cast panel.
- **Bardic Inspiration** goes to the chosen character within 60 ft (a d6,
  d8 from 5th level, d10 from 10th, d12 from 15th). They tick it on an
  attack or on the DM's roll card before rolling, and roll it themselves.
  A rest clears it. The tracker marks them 🎵.
- **Channel Divinity: Turn Undead** and **Turn the Unholy**: undead (and
  fiends) within 30 ft make Wisdom saves; on a failure they are *turned*
  for a minute, which any damage ends. From 5th level, Destroy Undead
  destroys those of a low enough challenge rating. **Sacred Weapon**: +Cha
  to attack rolls for a minute.
- **Cleansing Touch** ends a spell on the paladin, or on the target touched.
- **Indomitable** and **Stroke of Luck**: when a save (or, for Stroke of
  Luck, a check) the DM asked for fails against a DC shown to the player,
  the card offers to roll the save again (the new roll stands) or to count
  the d20 as a 20, or to let it stand; what waited on the roll lands after.
  After an attack misses, a *Stroke of Luck: hit* button turns it into a hit.
- **Relentless Endurance** works by itself: at 0 hit points (and not killed
  outright) the half-orc drops to 1 instead, once a long rest.
- **Arcane Recovery** and **Natural Recovery** (out of a fight) bring back
  spent slots adding up to half the class level, none above 5th. **Font of
  Magic** turns a slot into sorcery points, or points into a slot that
  lasts until a long rest.

The Encounters screen shows a character's uses left under the selected
combatant. The rest are still counted by hand.

## Wild Shape

A druid's Wild Shape has a beast picker on the Combat tab. It lists the
beasts their druid level allows: challenge 1/4 or lower and no flying or
swimming speed at 2nd level, 1/2 and no flying at 4th, 1 at 8th. A beast
from an optional book shows only while the player has that book on.
Taking a shape spends a use (none at 20th level); the uses come back with
a short or long rest.

- The sheet and the token take the beast's AC, hit points, speeds,
  darkvision, size, Strength, Dexterity and Constitution, its attacks and
  its traits. The druid keeps their Intelligence, Wisdom and Charisma,
  their features, and their saves and skills, with the better of their
  bonus and the beast's.
- No spells in a beast's shape until Beast Spells (18th level).
  Concentration on a spell cast before is kept.
- At 0 hit points the druid changes back to the hit points they had, and
  the damage left over carries on. They also change back when they fall
  unconscious, with *Change back* (the phone, or the DM's Encounters
  screen), or when the hours run out: half the druid level, a short rest
  counting one and a long rest eight.

What happens to worn equipment, and the beast's Hit Dice, are left to the
table: the AC is the beast's.

## Creatures a character calls

A spell or item that brings creatures (Conjure Animals, Find Familiar,
Animate Dead, a Horn of Valhalla, an elemental gem) asks its player which
ones, from what its text allows, and where on the map they appear. A
creature from an optional book is listed only while the player has that book
on. Dice the item asks for, such as a Bag of Tricks, are the player's.

- **In the fight:** they roll initiative together, or act right after their
  caller where the text says so. They leave when the time is up,
  concentration ends or they drop to 0 hit points. Familiars, steeds and
  raised undead are kept on the character from fight to fight.
- **On the phone:** a card on the Combat tab for each, with its hit points,
  speed, attacks and actions. On its turn the player moves it on the map and
  rolls its dice, its saves too. The spell's own limits hold: a familiar
  can't attack (a Pact of the Chain warlock's does, in place of one of
  their own attacks), and undead need a bonus action to be told what to do.
- **The DM:** *I run it* on the Encounters screen takes a creature over, and
  *Breaks free* turns it on its caller. An elemental breaks free by itself
  when concentration is lost.
- **Who picks:** *You pick the creatures players call*, a campaign setting,
  gives the choice to the DM. The question then waits in the Encounters
  screen and beside the map. It also waits there when the text says the DM
  chooses.

Not done by themselves: a familiar delivering a touch spell, and a save the
caller makes each turn to keep a demon in hand (use *Breaks free*). Wish,
Gate and True Polymorph are the DM's to run.

## Sidekicks

A sidekick is a weak creature that comes along with the party and gains
levels with it. It needs a book with sidekick classes in your homebrew.

- **Make one** on DM Tools > Sidekicks: a class, a creature, a name, the
  character it goes along with, and who runs it (that character's player, or
  the DM). Then make its choices. To share it, change the character there,
  in the middle of a fight too.
- **Levels:** it starts at the party's average level. When the average goes
  up, the page and the log say so. Its Hit Dice are rolled by whoever runs it.
- **On the phone** its card is on the Combat tab with the player's other
  creatures: attacks, features, spells with their slots, checks and saves.
  The DM has the same on its fight card in Encounter.
- **Help:** with an enemy picked, the next attack of an ally on it has
  advantage; with an ally picked, their next ability check has. It lasts
  until the helper's next turn.
- **At 0 hit points** it falls unconscious and makes death saves, hidden from
  the table when the campaign hides them.
- **Rests** are taken with the character it goes along with. Out of a fight
  it can spend Hit Dice.
- It counts as one of the party in how hard a fight is.

## Another shape by a spell

Polymorph, Animal Shapes and Shapechange ask which creature, from what the
spell allows, once the target is picked. The party's own are willing; anyone
else saves first (players roll theirs), and a shapechanger isn't changed.

- A character's sheet and token become the creature's, as with Wild Shape:
  with Polymorph their mind too, and none of their features. A creature's
  token takes the new stat block, and the Encounters screen says what it was.
- They turn back when the spell ends or at 0 hit points, to the hit points
  they had, and the damage left over carries on.
- Casting Animal Shapes or Shapechange again while it lasts gives a new form
  without another slot.

## Falling

The DM's *Fall* button on the Encounters screen drops the selected
combatant the Amount in feet: 1d6 bludgeoning for every 10 feet, up to
20d6, rolled like a trap's damage, and prone after any damage. A monk
with **Slow Fall** takes off five times their monk level with their
reaction, if it is free. Someone under **Feather Fall** (cast as a reaction
when they start to fall, on up to five creatures) lands on their feet
unhurt; the spell is then spent.

## Features that work on their own

These need no button; the table applies them as play goes. Dice are still
the player's own.

- **Evasion** (rogue, monk, the hunter's option, and creatures with the
  trait): a Dexterity save for half damage costs nothing when made, and half
  when failed. This counts for spells and traps.
- **Potent Cantrip**: a creature that makes its save against the wizard's
  damage cantrip still takes half. **Empowered Evocation** adds the
  wizard's Intelligence modifier to an evocation spell's damage.
- **Aura of Protection**: the paladin's Charisma modifier (at least +1) on
  the saves of the other characters within 10 ft (30 ft from 18th level),
  while the paladin is conscious. The roll card says where it comes from.
  **Aura of Courage** and **Aura of Devotion** keep them from being
  frightened or charmed. Without places on the map, everyone in the fight
  counts as in reach. The tracker marks them 🛡.
- **Purity of Body** (no poisoned) and **Mindless Rage** (no charmed or
  frightened while raging).
- **Uncanny Dodge** and **Deflect Missiles**: after a hit, the phone asks
  whether to use the reaction. Uncanny Dodge gives back half of the hit;
  Deflect Missiles gives back 1d10 + Dexterity modifier + monk level of a
  ranged weapon's hit, and catches the missile when that covers it all.
- **Relentless Rage**: a raging barbarian who drops to 0 (and isn't killed
  outright) rolls a Constitution save, DC 10 and 5 more each time until a
  rest. Made, they are at 1 hit point.
- **Divine Strike** and **Colossus Slayer**: their extra dice ride on the
  first weapon hit of each turn (Colossus Slayer on a creature already
  hurt). A box above the attacks holds them back.
- **Open Hand Technique**: pick prone, push or no reactions above the
  attacks; it lands on a Flurry of Blows hit, with the save it calls for.
  A push is moved on the map by hand.
- **Dark One's Blessing**: temporary hit points (Charisma modifier +
  warlock level) when the warlock drops a hostile creature to 0.
- **Disciple of Life** (2 + the spell's level more from a healing spell),
  **Blessed Healer** (the cleric heals 2 + the spell's level when healing
  someone else) and **Supreme Healing** (healing dice at their highest).
- **Survivor**: at the start of the champion's turn, with half their hit
  points or fewer (and above 0), 5 + Constitution modifier back.
- **Lucky** (the halfling's): a 1 on the d20 of an attack, check or save
  may be rolled again, and the new roll stands. The roll card and the attack
  list offer it.
- **Reliable Talent**: on a skill check the rogue is proficient in, a d20 of
  9 or lower counts as 10.
- **Elusive**: no attack roll has advantage against the rogue while they
  can act.
- **Remarkable Athlete** adds half the proficiency bonus (rounded up) to
  Strength, Dexterity and Constitution checks the champion isn't proficient
  in; **Jack of All Trades** adds half (rounded down) to any check the bard
  isn't proficient in.
- **Song of Rest**: while a bard of the party is up, the first hit die each
  character spends after a rest also rolls the bard's die (d6, up to d12).
- **Cutting Words**: when a creature's attack hits someone, a College of
  Lore bard within 60 feet gets a card. The bard rolls a Bardic Inspiration
  die, and it is taken off the attack roll; if that brings it under the AC,
  the hit is undone and its hit points come back. It spends the bard's
  reaction and one Bardic Inspiration.
- **Favored Enemy** and **Natural Explorer**: notes on the ranger's Survival
  and Intelligence checks, and on the Intelligence and Wisdom checks they
  are proficient in; which enemy and terrain count is the table's to say.
- **Halfling Nimbleness** needs nothing: on the map anyone may pass through
  another creature's space; only ending a move there is refused.

A homebrew feature of another name that **works like** one of these (or like
a feature with a Use button) does the same, with its own uses and, where the
book gives them, its own dice, range and class level. The DM sets it in the
Content editor ("Works like"); see [CONTENT_FORMAT.md](CONTENT_FORMAT.md#features).

A homebrew feature can also say **what it does** in a spell's words (a save,
an area, damage, healing, a condition, how long): its Use button then casts
it like a spell that costs no slot, from its own uses or another feature's
(Channel Divinity). The DM can fill it in from the feature's text with
**Suggest from text** in the Content editor. It can also go off on its own:
on a weapon hit, after being hit (a reaction), at the start or end of their
turn, on dropping a foe, after a save, or always around them as an aura. One
that would roll dice outside the player's own roll waits for them as *Ready
now* instead.

Creatures' traits work on their own too, rolled by the DM app: Pack
Tactics and Sunlight Sensitivity change their attack rolls, Charge (and
Pounce) adds its damage and a save against prone after a run, Magic
Weapons gets past resistance to nonmagical attacks, Regeneration heals at
the start of their turn (not after the damage that stops it), Undead
Fortitude rolls to stay at 1 hit point, and Keen Hearing or Sight makes
them harder to hide from. When a creature with Legendary Resistance fails
a save, its card on the Encounter screen offers **Succeed instead** or
**Let it fail**: the DM chooses.

Its other actions are buttons on its card on the Encounter screen, and
beside the map when its token is selected: breath weapons, gazes, legendary
actions. A cone, line or burst is put on the map like a spell, and the app
shows who is in it; anything else is aimed by clicking tokens (or ticking
names when it isn't on the map). Players roll their own saves, the app rolls
the creatures'. Hold the pointer over a button for its full text: what the
app can't work out from it is for the DM to settle, and an action it can't
read at all is still counted.

- **(Recharge 5-6):** greyed once used. The app rolls the d6 at the start of
  its turn and tells only the DM.
- **(3/Day)** and **(Recharges after a Short or Long Rest):** counted;
  **It rested: Short / Long** gives them back. ↺ gives one use back.
- **Legendary actions:** a dot for each one left, spent by what an action
  costs and refilled at the start of its turn. Click a dot to change it by
  hand. They can't be used on its own turn.
- **Rays picked at random:** 🎲 rolls which ones.

- **Calling others:** an action that summons has a button for each thing it
  can bring. Click the map where they should appear. The app rolls whether it
  works and how many come, puts each on the nearest free place and rolls its
  initiative. They leave when their time is up, when whoever called them
  falls, or with **Send them away**. Those that come later arrive by
  themselves. A creature that was called can't call others.
- **In its lair:** creatures with a lair have this switch, off to begin with.
  Turned on, the lair takes a turn on initiative 20, after anyone tied, and
  its effects are offered then: pick one, or go on with **Next**. An effect
  that can't be used again yet is greyed and says why, and a lair that has to
  roll for it is rolled for you. What lasts "until initiative count 20" ends
  by itself. The lair is passed over while its creature can't act, and goes
  with it. Some creatures are worth more XP there, and the fight's difficulty
  follows the switch. An effect the app can't read at all is counted, and its
  text is under the pointer for you to play out.
- **What a lair can do besides:** the card shows whom its creature senses, has
  **Return** for those it took to another plane, years to move the campaign's
  date by, and **More legendary actions** where a book gives it some without
  saying how many. Everyone can be made to roll initiative again: the players
  are asked for theirs.
- **Spell slots:** a creature whose stat block gives slots has a dot for each.
  Casting spends one, except what it casts at will; a long rest brings them
  back. Click a dot to change it by hand.

**What holds and what lingers:**

- **Slow ground:** webs, thorns, mud and the like cost a walker double (or more,
  when the text says so), and the player app only offers the squares in reach.
  Tokens the DM drags go anywhere.
- **Break free:** what can be ended with an action and a check (a web, mud, an
  illusion) has a button for it: by the effect on the creature's card for the
  DM, under *Spells on you* for a player, who rolls the check.
- **No healing:** nothing gives hit points back until the effect ends.
- **Antimagic:** nobody casts from there or at someone there, magic items lend
  nothing, and spells already on them wait until it is gone.
- **Damage shared:** when one creature is tethered to another, damage to the
  other waits for its save. Take the roll away and the damage lands whole.
- **Casting that hurts:** the player is warned first and can choose something
  else. Once the save is made, they cast the spell again and it goes off. The DM
  is warned at the first click on a creature's spell and goes on with a second.

**Fog, darkness and who sees whom** (Campaign tab, *Fog and darkness hide*, on
by default):

- **Thick fog and magical darkness** block sight into, out of and through them.
  Players still see the cloud on their map, but no creature in or behind it. The
  DM always sees everyone. Darkvision and torches don't help in magical darkness.
- **Special senses count:** blindsight and tremorsense work within their range,
  truesight sees through magical darkness but not fog, and so does a creature
  whose text says magical darkness doesn't impede it.
- **Attacks:** disadvantage against someone the attacker can't see, advantage
  against someone who can't see the attacker; both cancel out. The roll says why.
  This holds in plain darkness without darkvision or a light too.
- **Opportunity attacks** are only offered against someone the enemy sees leave.
- **"A creature you can see":** a player's spell is refused, with the reason. The
  DM is warned at the first click and goes on with a second.
- **Dim light and patchy fog:** 5 less passive Perception against someone hiding
  there. A player rolling Perception is told it has disadvantage if it relies on
  sight; the player picks, since listening isn't affected.
- **What clears it:** Daylight and Darkness end each other by their levels. Gust
  of Wind clears fog and gas in its line, for good. On a map marked *Open air*,
  the wind in today's weather ends a cloud after the turns its text gives (a
  moderate wind takes four to clear Stinking Cloud), or on its caster's next turn
  when it gives none. A wind too weak for the text does nothing.
  Cloudkill rolls on by itself on its caster's turn; Incendiary Cloud waits for
  its caster to say where.
- **Fireworks or smoke:** a spell that offers either (Pyrotechnics) has a button
  for each while it is aimed.
- **A storm that changes** (Storm of Vengeance) hides, slows and blows fog away
  only in the rounds its text says so.
- **Death clouds:** a creature whose text leaves smoke behind when it dies (a
  smoke mephit) leaves it where it fell. Drop it by hand under *Spells in effect*.

Players see the area and what it did, never the uses left, the recharge rolls
or that there is a lair.

Homebrew conditions (a pack's `conditions.toml`, made on the Content
screen's **Conditions** tab) go in every condition list and work like the
built-in ones: the built-in conditions they carry go on and come off with
them, attack rolls, checks and saves get their advantage, disadvantage or
automatic failure, speed drops to 0 or half, and their modifiers change the
sheet while they hold. Damage at the start of a turn is rolled by the DM
app for a creature, and by the player for a character; a save at the end
of a turn ends one when it is made, asked of the player for a character.
Their text shows by the condition on both apps.

## Spells changed as they are cast

- **Metamagic**: a sorcerer picks an option on the spell's card (Spells
  tab) or under the map while aiming; only the ones that fit the spell
  show, each with its cost, and the sorcery points come off when it is
  cast. Careful Spell asks who it shields: they make their save whatever
  they roll. Heightened Spell gives one target disadvantage on its save.
  Twinned Spell allows a second target, Distant Spell doubles the range (a
  touch reaches 30 feet), and Extended Spell doubles how long what it leaves
  lasts. With Empowered Spell, the player rolls the damage dice, rolls up
  to their Charisma modifier of them again, and gives the total. Quickened
  and Subtle Spell are noted in the log.
- **Sculpt Spells**: an evoker unticks up to 1 + the spell's level of the
  creatures an evocation catches, and they are left out of it.
- **Eldritch Invocations**: Agonizing Blast adds Charisma to each beam of
  eldritch blast, Repelling Blast pushes a creature it hits 10 feet away on
  the map (stopping at walls and other creatures), and Eldritch Spear makes
  its range 300 feet. Invocations that cast a spell at will (Armor of
  Shadows, Fiendish Vigor, Mask of Many Faces…) give that spell a *Cast at
  will* button that spends no slot.
- **Fiendish Resilience**: on the Combat tab, a warlock picks the damage
  type they resist; it can be changed when a rest ends.
- **Divine Intervention**: *Call on your deity (d100)*. At or under the
  cleric level, the deity answers and the DM decides how; then not again for
  7 days (counted as long rests). A failed call may be tried again after a
  long rest. At 20th level it always works.

## Counterspell and Dispel Magic

A spell cast in a fight within 60 feet of an enemy who could cast
Counterspell (the spell known or prepared, a slot of 3rd level or higher,
their reaction free, the caster in sight) is **held**: nothing is spent and
nothing happens yet. Each of them answers:

- **A player** gets a card on the phone naming the caster and the spell,
  with a button for each slot they could spend and *Let it go*.
- **A creature** with Counterspell in its stat block gets buttons on the
  Encounters screen, beside the line that says who is casting. *Let it
  through* answers for everyone, and so does going on to the next turn.

A slot of the spell's level or higher stops it. A lower one takes a
spellcasting ability check against DC 10 + the spell's level. A countered
spell still costs its slot and its casting time. Spells cast as a reaction
and Counterspell itself are not held.

**Dispel Magic** ends every spell on its target of the slot's level or
lower, and rolls the same check for each one above it. A spell remembers
the slot it was cast with, and that is the level that counts. Only spells:
not what an item or a feature put there. A spell's area on the map (a
wall, a cloud) has *Dispel* in the list of spells on the player's map, for
one who has Dispel Magic ready, within 120 feet of it: their action and the
slot picked, with the same check. The DM ends an area with its own *End* button.

With Campaign tab → Rules for players → *Counterspell: players see which
spell* off, the card says only that a spell is being cast, and by whom.

## Spell scrolls

Give a scroll its spell by naming it: the item's own name or its notes say
which ("Scroll of Fireball", or *Fireball* in the notes of a *Spell scroll
(3rd level)*). The spell then shows with the item, like a wand's. Reading
it casts the spell with no slot and no components, at the scroll's own save
DC and attack bonus (13 and +5 up to 2nd level, 15 and +7 for 3rd and 4th,
17 and +9 for 5th and 6th, 18 and +10 for 7th and 8th, 19 and +11 for 9th),
and the scroll is gone. The spell must be on the reader's class list (a
thief with Use Magic Device reads any). A spell of a higher level than the
reader can cast takes a spellcasting ability check against DC 10 + its
level first; on a failure the scroll is wasted.

## Verbal, somatic and material components

A spell with a verbal component can't be cast inside a **Silence** on the
map, or by a combatant the DM ticked *Can't speak*. Inside a Silence no one
takes thunder damage.

With Campaign tab → Rules for players → *Spell components are checked* on
(the default), a spell with a somatic or material component needs a free
hand: a weapon in one hand and a shield or a second weapon in the other
leaves none. A material component can be handled by the hand that holds
the focus, so a staff that is a focus, or a holy symbol carried by someone
with a shield (it is taken to be on the shield), is enough for those. A
material component without a price needs a component pouch or a
spellcasting focus in the inventory (an arcane or druidic focus, a holy
symbol, an instrument). Spells from items and scrolls need none of this.

## Costly components

With Campaign tab → Rules for players → *Costly components are checked* on
(the default), a spell whose material component has a price (Revivify's
diamond worth 300 gp, Identify's pearl worth 100 gp) needs that much of it
in the caster's inventory. The app reads the price and what it is from the
spell's components line, and finds items by name (diamond, pearl, gold
dust). An item's value is a price in its name or notes ("Diamond (300
gp)"), or its price in the book; several add up. Without it, the cast is
refused before a slot is spent. A spell that consumes it uses up just
enough, most valuable first, and the log says what went. A component pouch
or focus doesn't stand in for it. Treasure gems come in as "Gemstone (N
gp)": rename one to say what it is. A component priced "each" or "per"
something, and spells cast from items or at will, are left to the table.
The phone's spell card says what is needed and whether they carry it.

## Items in play

Items do what they say when they are used, with the player's own dice.

- **Drink and Use**: a potion, a healer's kit or another item that is used
  up has a button on the Items tab, and on the Combat tab under *Items to
  use*. In a fight it is an action on your turn. *Give to…* (or *Use on…*)
  picks someone within 5 feet. One comes out of the pack (a healer's kit
  counts its ten uses first).
  - Potions of Healing: the player rolls 2d4 + 2 up to 10d4 + 20.
  - Potions that act like a spell last as long as they say, without
    concentration, and show under *Spells on you*: Heroism (10 temporary hit
    points and Bless), the Giant Strength potions, the Resistance potions,
    Speed (Haste), Invisibility, Growth and Diminution (1d4 hours, rolled),
    Flying and Climbing (a speed equal to walking), Water Breathing,
    Gaseous Form. Antitoxin gives advantage on saves against poison.
  - A Potion of Poison deals its damage and asks for the Constitution save;
    the save comes again at the end of each turn.
  - A healer's kit stabilizes a creature at 0 hit points.
  - Anything else that is used up (Clairvoyance, a Philter of Love, a spell
    scroll) still comes out of the pack, and the DM's log gets its words.
- **Charges**: a wand, staff or ring shows its charges as dots. Its spells
  have *Cast* buttons, with a box for more charges where they raise the
  level (a Wand of Fireballs). They go through the usual casting, at the
  item's save DC or else the wielder's, and need no slot. Spending the last
  charge of one that can be destroyed rolls its d20. A long rest counts as
  a dawn: *Dawn: roll 1d6 + 1 charges back* lets the player roll what
  returns. The DM can set charges by hand on the Inventory tab.
- **Powers**: an item with a power of its own (a Horn of Blasting, a Mace
  of Terror) has a button for it, with what it does beside it. One with an
  area is aimed on the map like a spell; the targets make their saves and
  the player rolls the damage. A power that comes back at dawn, or after so
  many days, waits for as many long rests; the DM can give it back sooner
  on the Inventory tab. An item that casts a spell without charges (a Cape
  of the Mountebank) has a *Cast* button.
  - An item that calls creatures (a Horn of Valhalla, a Bag of Tricks) asks
    its player which and where: see "Creatures a character calls" above.
  - A power the app can't play out is still counted, and the DM's log gets
    its words. Tables of effects (a Wand of Wonder) are the DM's to run.
- **Weapons that do more**: extra damage from a weapon's magic is rolled
  with the hit, only where it counts: against a dragon (Dragon Slayer), on
  a 20 (Vicious Weapon), or while its flames burn (Flame Tongue). A save it
  forces comes right after. What the player chooses to use (a Staff of
  Striking's charges) is ticked on the attack's card first, and is spent
  only on a hit.
- **Switch on, Switch off**: for a flaming blade, a torch, a lantern or
  anything else that sheds light. Its light shows on the map around whoever
  carries it. A weapon goes out when it is put away, and everything goes
  out over a long rest. How long a torch or its oil burns is left to the
  table.
- **Ammunition**: an attack with a bow, crossbow, sling or blowgun spends an
  arrow, bolt, bullet or needle from the pack, and with none left it can't
  be made. After the fight, *Recover ammunition* on the Items tab brings
  back half of what was shot.
- **Armor without proficiency**: disadvantage on Strength and Dexterity
  checks, saves and attacks, and no spells. The Items tab and the attack
  cards say why.
- **Heavy weapons**: a Small character attacks with them at disadvantage.
- **Weight**: carrying more than the carrying capacity (15 times Strength)
  drops speed to 5 feet. The SRD's *Variant encumbrance* (a campaign
  setting, off by default) slows a character by 10 feet past 5 times
  Strength, and by 20 feet past 10 times, with disadvantage on Strength,
  Dexterity and Constitution checks, saves and attacks.

## Resting and levelling

- Combat tab → *Spend a d8* (a hit die: rolled, plus Constitution),
  *Short rest*, *Long rest*. The DM has *Short rest (party)* and *Long rest
  (party)* on the Dashboard. A long rest restores hit points, spell slots,
  limited features and half the hit dice.
- Features with a number of uses (Second Wind, Channel Divinity, Arcane
  Recovery…) are dots under **Limited uses** on the Combat tab.
- **Level up**: the DM presses **⬆ Level Up** on the Characters screen. The
  player gets a message, picks what the new level brings and sends it; the
  button's row shows who is still to do so, and *Take back* withdraws it.
  The player takes the average for hit points or lets the DM's app roll
  (never less than the average). If the new level brings spells, the
  player's Spells tab shows **Learn** with what they may pick. Raising the
  level by hand on the Build tab still works.

## Who can change a character

The first time **Start game** is pressed with a character in the campaign,
its build locks, and it stays locked between sessions.

| | Player | DM |
|---|---|---|
| Race, class, level, scores, skills, feats, most hit points | reads | changes |
| Picture, personality, appearance, backstory, notes | changes | changes |
| Hit points (up to the most), death saves, spell slots, limited uses, prepared spells, what is equipped | changes | changes |
| Coins and items | uses up, can't add | changes |
| Inspiration | spends | gives |

To let a player fix a mistake, press **Unlock** on the Characters screen:
*Edit* in their app then opens the builder, and items, coins, wounds and
level stay as they are. The character locks again with **Lock**, or at the
next *Start game*. The DM's app checks all this itself, whatever a player's
app sends, and the campaign log notes what players change in hit points,
spell slots, coins, items and inspiration.

## Who knows which spells

| Class kind | Example | Chooses | Prepares |
|---|---|---|---|
| Spellbook | Wizard | cantrips + 6 spells, 2 more per level | from the book, each long rest |
| Whole list | Cleric, druid, paladin | cantrips only | from the whole class list |
| Known | Bard, ranger, sorcerer, warlock | cantrips + `spells_known` per level | nothing: all are ready |

Spells a feature grants (a cleric's domain spells, a paladin's oath, a
Land druid's terrain, racial magic) are marked **always** and never count
against the limits. The DM can always add any spell to a character by hand;
those stay.

## Ways of moving, and the world around a fight

- **Climbing, swimming, squeezing, flying.** A player picks how they move
  in the *Moving* list on the Combat tab; the DM in the combatant's row.
  Climbing or swimming without a speed for it costs 1 more for each foot,
  and so does squeezing through a space one size too small, which also
  gives disadvantage on the squeezer's attacks and advantage on attacks
  against them. With a climbing, swimming or flying speed that speed is
  used. Flying takes a flying speed, and nothing on the ground slows it.
- **Jumping.** The Combat tab says how far: a long jump of the Strength
  score in feet and a high jump of 3 + the Strength modifier, with a
  10-foot run (half from a standing start). Pick *jump* in the *Moving*
  list and the next move is one long jump: no farther than that distance,
  at the usual cost in movement, and difficult terrain and fallen creatures
  on the way cost nothing more. Landing on difficult terrain takes a DC 10
  Dexterity (Acrobatics) check, rolled by the app, or they fall prone. Then
  they are walking again. A ranger with **Land's Stride** has advantage on
  saves against plants made or moved by magic (Entangle).
- **Underwater.** The DM ticks *Underwater* for the whole fight, or gives
  one combatant the condition *underwater*. Melee weapon attacks have
  disadvantage without a swimming speed, except with a dagger, javelin,
  shortsword, spear or trident. Ranged weapon attacks can't be made past
  normal range and have disadvantage within it, except with a crossbow, a
  net, or a thrown javelin, spear, trident or dart. Everyone underwater
  resists fire.
- **Breath.** *Hold breath* (the player's, or the DM's *Holds breath*)
  gives 1 + Constitution modifier minutes, counted down a round at the
  start of each of their turns. Out of air, or *Suffocating* straight
  away, they have their Constitution modifier in rounds (1 at least) and
  then drop to 0 hit points. *Breathe* ends it.
- **Food and water.** Dashboard → *Food and water (party)* ends a day for
  every character. No water: a level of exhaustion, two for one already
  exhausted. Half the water: a DC 15 Constitution save or the same. No food
  (half rations count as half a day) for more than 3 + Constitution
  modifier days: a level each day after. A day of eating starts the count
  again. A monk with Timeless Body needs neither.
- **Search.** An action: Wisdom (Perception) against the Stealth of every
  enemy hidden from the searcher.
- **Use an object.** An action for a thing with no button of its own (a
  lever, a stuck door): the player's *Use an object*, the DM's *Uses an
  object*. A thief with Fast Hands spends a bonus action when the action is
  gone.
- **Flasks.** Acid, alchemist's fire, holy water and oil have *Throw at…*
  on the Items list: the action, and a ranged attack with an improvised
  weapon (the Dexterity modifier, no proficiency) at a creature within 20
  feet. Acid: 2d6 acid. Holy water: 2d6 radiant to a fiend or an undead.
  Alchemist's fire: 1d4 fire at the start of each of the target's turns
  until its action and a DC 10 Dexterity check put it out (*Put out the
  flames*). Oil: 5 more fire damage the next time fire hurts the target
  within a minute.
- **Mounts.** *Mount* a creature within 5 feet that is at least one size
  larger, for half your speed; *Dismount* costs the same. The rider then
  moves their own token and the mount carries them, at the mount's speed,
  on the rider's turn; the mount's one action is Dash, Disengage or Dodge.
  A mount knocked prone throws its rider: on their feet with their
  reaction, prone without one. A rider knocked prone makes a DC 10
  Dexterity save or falls off, and so does a shove. The mount's own turn
  is passed over. An intelligent mount, or one given its head, gets
  *Acts on its own* in its row: it keeps its turn, does as it likes and
  carries its rider along, who can't steer it. Whether a creature is
  willing is the table's call.
- **Fliers.** One that is flying (its *Moving* list says fly) and is
  knocked prone falls, unless it hovers or a Fly or Levitate spell holds
  it up: the log says so, and *Fall* with the height deals the damage.
- **Gazes.** A basilisk's or a medusa's gaze asks for its save at the
  start of the turn of each enemy within 30 feet that it and they can see.
  *Avert eyes* (a player's tick box, the DM's *Eyes averted*) skips the
  save: their attacks against that creature then have disadvantage and its
  attacks against them advantage. A failed save restrains; failed again at
  the end of the next turn, it petrifies. A medusa's gaze failed by 5 or
  more petrifies at once.
- **Shapechangers.** A creature whose stat block keeps attacks to a form
  ("Bite (Wolf or Hybrid Form Only)") has a *Form* list in its row. In a
  form, the attacks kept to another are refused, and its Armor Class and
  speed are that form's where its stat block gives them (a werewolf: AC
  11 and 30 feet as a humanoid, AC 12 and 40 feet as a wolf).

## A warlock's pact

- **Pact of the Blade.** The feature's button lists the melee weapons and
  *Dismiss it*. Picking one takes the action and puts a pact weapon in the
  inventory, equipped: it counts as magical and the warlock is proficient
  with it. It needs an empty hand. Picking another form replaces it. To bond a magic weapon
  instead, write *pact weapon* in that item's notes.
- **Thirsting Blade and Lifedrinker** are the pact weapon's alone: two
  attacks in an Attack action with it (one with anything else), and the
  Charisma modifier as necrotic damage on its hits.
- **Pact of the Chain.** The familiar's card on the phone says *attacks
  with its reaction, in place of one of your attacks*. Its attack buttons
  work on the warlock's own turn: the attack uses one of the attacks of the
  warlock's Attack action and the familiar's reaction.
- **Voice of the Chain Master.** The button puts the warlock's sight on
  the map at the familiar's eyes, at any distance, until it is used again.
  Meanwhile they are blinded and deafened where they stand.
- **Gaze of Two Minds.** With a willing humanoid within 5 feet picked: the
  same through that creature's eyes, until the end of the warlock's next
  turn. Using it again each turn keeps it up.
- **Witch Sight.** Within 30 feet, one made invisible by an illusion or
  transmutation spell is seen (no disadvantage, they can be targeted), and
  the Combat tab names each shapechanger and each creature changed or
  disguised by a spell (Polymorph, Disguise Self, Alter Self, Seeming) for
  what it is.
- **A familiar delivers a touch spell.** When a touch spell's target is
  out of the caster's reach but within 5 feet of their familiar, and the
  familiar is within 100 feet with its reaction free, the cast goes
  through: the log says *delivered by* the familiar, and its reaction is
  spent. Any caster's familiar does this, not only a warlock's.

A ranger's **Foe Slayer** goes on the attack roll when that turns a miss
into a hit, and on the damage otherwise; the roll's line says which.

## Rules the apps enforce

Everything a character has is checked against what it qualifies for:
subclass level, class options with prerequisites (an invocation that needs
Pact of the Blade), feat prerequisites, multiclass ability scores, spells
above the castable level or off the list, the number of cantrips, known and
prepared spells, class skill picks, ability score improvements at the right
levels, and armor the character is proficient with and strong enough for.

- **DM**: anything goes. The Build tab starts with a *Rules check* list of
  what is broken, and each offending pick has a red outline with the reason
  on hover. Drop-downs show options the character doesn't qualify for in
  red.
- **Players**: red-outlined options can't be picked; tapping one says what
  it needs. The server refuses a character or spell choice that breaks a
  rule.
- **Allowing it**: Campaign tab → Rules for players → *Players may break the rules* (everyone), or
  *Let this character's player pick options they don't qualify for* on a
  character's Build tab. The picks still show in red, and the player's
  Spells tab gains *More spells your DM allows*.

## Help for new players

Every stat, skill, condition, section heading, class, subclass, species,
background, feat, item and spell has a small **(i)**. Hover it on the PC for
a short explanation; tap it on the phone for the full text in a popup (tap
elsewhere to close). The wording lives in `crates/dnd-core/src/glossary.rs`
(game terms) and is built from the content files for everything else.

## Trying it alone

```text
cargo run --release -p dnd-player --example demo
```

opens the player app against a small fight running inside the same program
(nothing is opened to the network). `DND_PLAYER_TAB=spells` starts on a tab;
`DND_PLAYER_CREATE="dwarf,cleric,acolyte"` opens the character builder with
those picks. See `docs/DEVELOPING.md` for the rest.
