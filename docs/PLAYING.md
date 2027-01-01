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
creatures, notes, and how hard it is for the party. *Make current* brings one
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

## Falling

The DM's *Fall* button on the Encounters screen drops the selected
combatant the Amount in feet: 1d6 bludgeoning for every 10 feet, up to
20d6, rolled like a trap's damage, and prone after any damage. A monk
with **Slow Fall** takes off five times their monk level with their
reaction, if it is free.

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
  returns. The DM can set charges by hand on the Inventory tab. Items with
  powers of their own (a Wand of Wonder, a Bag of Tricks) are still the
  DM's to run.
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
