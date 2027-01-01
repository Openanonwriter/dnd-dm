# Roadmap

Things planned for later, so they aren't forgotten. Not promises of how
they'll be built: each gets designed when its turn comes.

## Rules in the Content section

The SRD's rules are on the Content screen's Rules tab (and the player app's
Browse), chapter by chapter, with Xanathar's Guide's and the Dungeon Master's
Guide's optional rules beside them; four of the DMG's (rest variants,
initiative score, massive damage, flanking) the app can apply as campaign
settings. Still to come: the other books' rules that aren't races, classes, spells or items,
the same way, and maybe Xanathar's DM tools (encounter building, random
encounters by terrain, name tables) on DM Tools. Each in our own words with its
page, in the book's homebrew folder, not in the content that comes with
the app.

## AI hookups: AI as the DM or a character

Let an AI take a seat at the table: run the game as the DM (narrating,
playing the creatures, asking for rolls, through the same actions the DM
app uses), or play a character beside the others (choosing its moves and
rolling its own dice like any player). Off unless turned on; the app keeps
working for people without AI.

## Modules to run

DM Tools > Modules runs an adventure from its pages (see Done). Still to come:
campaign books the DM owns, added by hand, one at a time, to the private
homebrew folder.

## Sounds that come with the app

Public domain sounds in the core app, ready to use on the Soundboard: nature
(rain, wind, a river, a forest at night), towns (a market, a tavern, a smithy),
fights (swords clashing, arrows, shields) and animals (wolves, horses, birds).
Only sounds whose source says they are public domain or CC0, so the app can be
shared and sold, with a list of where each came from. Small files, so the app
stays quick to download.

## Brushes that come with the app

Add the brushes: drawing brushes in the core app for Draw maps (coasts,
mountains, forests, towns, dungeon furniture), so it has some before a pack is
dropped in. Only ones whose licence lets the app be shared and sold.

## Obsidian notes to a setting

Convert Obsidian files to a setting: pick a vault's folder and its notes become
entries, with their pictures, tags and `[[links]]`, folders sorted into kinds
(NPCs, places, factions) for the DM to check before anything is made. The
vault itself is only read.

## DM remotely

### Player app audio

Play sound on the players' devices too, through the game server: the DM
starts a track (a theme, the storm outside) and it plays in every player's
app, or only on the device of one player. The DM app already keeps and plays
tracks (see Done); this adds sending them out, and a volume control in the
player app. Tracks from an optional book play only for players who have
turned that book on.

## Done

- **Voices:** the Soundboard's Voices tab records a line from the microphone and
  changes the voice: male or female (fitted to whoever
  records it), eleven to start from, and sliders for pitch, size, growl,
  whisper, tremble, flat, second voice, metal and echo. The voice is saved on
  the NPC's entry, so later lines match, and earlier ones can be made again
  when it changes. Nothing leaves the computer (`crates/dnd-dm/src/voice.rs`).
- **Soundboard instruments:** the Soundboard's Instruments tab plays the SRD's
  ten instruments with the mouse, fingers or the keyboard: a labelled button
  for each note a real one has, chords on the strings, one breath at a time on
  the winds, drones on the bagpipes. What is played can be recorded, named and
  kept as a pad. The app makes the sound itself
  (`crates/dnd-dm/src/instruments.rs`, `tunes.rs`).
- **Campaign Guide as a PDF:** the whole guide as a book for the DM, on old
  paper or on white: cover, contents with page numbers, two columns, chapter
  openings, boxes, stat blocks, tables, pictures and maps, with links and
  bookmarks. The app writes the file itself (`crates/dnd-dm/src/pdf.rs` and
  `guide_pdf.rs`), in free fonts.
- **Modules:** DM Tools > Modules runs a book's adventure, or the DM's own
  Campaign Guide, from its pages: fights go to Encounters, maps in play,
  pictures to the players, treasure to Treasure and XP to the session's XP
  box. The campaign keeps the place, what is done and the DM's notes, and a
  session's prep can link to a page.
- **Guides without a campaign:** the Guide screen lists the DM's guides and
  makes new ones, each for a setting or for none (`guides/`,
  `crates/dnd-core/src/own_guides.rs`). Any campaign can run one, and modules
  can be read with no campaign running. The Dashboard shows the setting and the
  modules of the campaign that is picked, or offers to add them.
- **Campaign Guide, on screen:** the campaign's own book on the Guide screen:
  a table of contents with chapters and pages, search, boxed text, tables,
  pictures and links, and creatures, items, entries, encounters and maps shown
  as they are now. The app can lay out chapters from what the campaign has.
- **XP box:** each session in Campaign notes has a box for the creatures its
  fights had and other XP. The app adds it up, shares it out and puts it on
  the sheets when the DM says so; it can be undone. Creatures only named in
  the notes don't count.
- **Sidekicks:** DM Tools > Sidekicks makes a weak creature into a companion
  that levels with the party. The DM or a player runs it; it keeps its hit
  points, slots and uses between fights, makes death saves, rests, and counts
  in how hard a fight is. The classes come from a book's `sidekicks.toml`.
- **Fog and darkness:** thick fog and magical darkness block sight, on the
  players' maps and for attacks, spells, hiding and opportunity attacks; special
  senses, light, wind and drifting clouds are played by their text.
- **Lingering effects:** ground that slows, wounds that can't be healed, holds
  broken with an action, antimagic, shared damage, casting that hurts, other
  planes. They are read from the text of spells, actions and lairs, so homebrew
  works too. Creatures' spell slots are counted.
- **Creatures' actions in play:** breath weapons, frightful presences, eye
  rays and legendary actions have a button each on the creature's fight card
  and beside the map. They are read from the creature's own text, so homebrew
  works too; players roll their own saves. Uses are counted, recharge is
  rolled at the start of its turn, and legendary actions refill then.
- **Summoning and lairs:** creatures that call others do it with a button: the
  app rolls whether it works and how many come, and they join and leave by
  themselves. A creature with a lair can be fought in it: the lair acts on
  initiative 20, each effect by its own rule about repeating, and the fight's
  difficulty follows. Lairs are part of a creature's homebrew file, or a pack
  gives one to another pack's creatures.
- **Creature templates:** *Apply a template* on a creature's page makes a new
  creature from it (one touched by a dragon, one raised from the dead), with a
  list of what changes first. Templates are homebrew files, and a pack can add
  actions to another pack's creatures. Resistance that only holds in the dark
  follows the map's light, and creatures that are always invisible start so.
- **Extra damage on creature attacks:** "plus 2d6 fire" is rolled with every hit,
  as its own type, doubled on a critical hit (or at its highest with the house
  rule). A hit of several kinds lands at once, so it asks for one concentration
  save. A druid in a beast's shape rolls it too.
- **Creature lore:** every creature has a Lore tab in the DM app, for its own
  history (new homebrew ones too), and packs can carry lore in a
  `creature_lore.toml`. It shows in fights as well and never goes to players.
  Other creatures named in the lore, and in the DM's session notes, prep,
  Files, setting entries and timeline events, are links to them, with a way
  back. *Works with* over the lore lists the others in it, those whose lore
  names this one, and the creature's variants and family; the DM adds and
  takes out creatures there. Its pictures and 3D model have a tab of their own. NPCs in a campaign's
  own Files can have a stat block to open, as those of the setting do.
  A pack marked `private = true` stays out of everything the build scripts
  pack.
- **New content in play:** races, classes, subclasses, backgrounds and feats
  can all have features that work like the built-in ones, and the Content
  screen has the boxes for it on each (a background's feature had only its
  name and text). The spell form has what a spell does in play: healing,
  temporary hit points, half damage on a save, conditions, numbers while it
  lasts and more from a higher slot. A spell can work like Eldritch Blast, so
  its invocations count for it.
- **Touch screen map:** the map in a window of its own for a touch screen at
  the table, as the party sees it. Players drag their characters and tap
  doors by the rules on their phones; it can be turned, follow the turn, and
  show squares 1 inch across (see MAPS.md).
- **Homebrew conditions:** a pack's `conditions.toml` adds conditions with
  rules of their own (built-in conditions they carry, advantage or
  disadvantage, failed saves, speed, modifiers, damage at the start of a
  turn, a save at the end of one), in every condition list, made on the
  Content screen's Conditions tab and shown on the phones.
- **The DMG's maps:** the Appendix C maps cropped from the book into
  `homebrew/DMG/maps`, one map a floor, each fitted to its printed grid,
  under "From a book" on the Map tab. A map can be set to have no grid, for
  you and the players: the two town maps, drawn to a scale bar, are.
- **Ships, siege weapons and firearms:** with the DMG's files in
  `homebrew/DMG`, the ships and siege weapons as stat blocks that join a
  fight and go on the map, and the airship. A damage threshold for
  vehicles, buildings and siege weapons. Ship repair as a downtime
  activity. Firearms and explosives as a book that is off in each campaign
  until the DM turns it on, hidden from players until then; reload and
  burst fire on the sheet, explosives as actions that use one up, and
  firearms needing a proficiency of their own.
- **Starting above 1st level, and loyalty:** with the DMG's files in
  `homebrew/DMG`, a campaign setting for low, standard or high magic; a
  character made above 1st level gets its gold rolled by the server and
  picks its magic items in the builder. Loyalty, a campaign setting: an NPC
  travelling with the party has a score only the DM sees, kept with the
  campaign, with buttons for its changes and the band it is in.
- **Making magic items:** with a book's `item_power.toml` (the DMG's in
  `homebrew/DMG`), the item editor shows the rarity's highest spell level
  and bonus and warns when an item goes past them. Two attunement
  questions; **Make a variant**; and changing an item to another form,
  another damage type, or joined with another item.
- **Magic items that work in play:** powers with an action, spells cast
  without charges, extra damage on a hit, flames and lights switched on and
  off, all read from the item's own words, so homebrew works the same way.
  The item form has boxes for use effects, charges, explosives, magazines
  and burst fire, and shows what the app understood. Still the DM's to run:
  tables of effects (Wand of Wonder, Deck of Many Things) and arrows of
  slaying.
- **Players calling creatures, and new shapes:** spells and items that bring
  creatures ask the player which and where; the player runs them from the
  phone, within the spell's own limits, and the DM can take any of them over.
  Polymorph, Animal Shapes and Shapechange change the sheet and the token,
  and change them back. All read from the text, so homebrew works too.
- **Downtime on DM Tools:** lifestyles and the SRD's downtime activities
  (crafting, a profession, recuperating, researching, training) in the
  app's content, and a book's from `homebrew/DMG/downtime.toml`
  (carousing, running a business, selling magic items, sacred rites,
  sowing rumors, gaining renown, crafting a magic item, building a
  stronghold). A downtime period: each character's activity and days,
  the tables rolled, checks asked of the players, coins paid and gained.
  Long projects keep with the character, and the party's property comes
  due for upkeep every 30 days. Characters can help with each other's
  crafting, and the DM can make their own downtime options, with a d100
  table of their own. Renown and training to gain levels are
  campaign settings, off by default. Players see their lifestyle,
  projects and renown in their app.
- **Weather on DM Tools:** roll the day's temperature, wind and rain or
  snow on a book's tables (`homebrew/DMG/weather.toml`), or set it by
  hand, from each month's normal temperature in the Setting's calendar.
  What it does in play (strong wind, heavy rain or snow, sandstorms, high
  altitude), the weather at the top of the DM app, telling the players,
  and the hourly saves of extreme cold and heat: the DC climbing, who
  passes for resisting the damage, who has disadvantage for their armor,
  asking the players and exhaustion for those who fail. Weather and
  Downtime list everything on the left and explain the one picked on the
  right, as traps and hazards do.
- **Attunement and curses:** at most three attuned items (the player app
  and server hold players to it; the DM can go past it), a warning when an
  item is for someone else ("requires attunement by a paladin"), and cursed
  items: attuning reveals the curse and binds the character to the item
  until the DM removes it. The SRD's cursed items are known by their
  "Curse." paragraph; the DM can curse any carried item by hand.
- **Guides on DM Tools:** a book's rules for the DM (puzzles, strange
  places, NPCs who come along) are read and searched there instead of on
  Content's Rules tab.
- **Traps and hazards on DM Tools and the map:** the SRD's sample traps
  (in the app's content) and the DMG's dungeon and wilderness hazards (from
  `homebrew/DMG/hazards.toml`) can be read, rolled and placed on the map,
  hidden. Make your own with the SRD's guide to a trap's danger for the
  party's level; they keep with the campaign. On the map, right-click one
  for who notices it (passive Perception against its DC), to spring it on
  the tokens near it (attacks rolled, creatures' saves rolled, players
  asked for theirs) and apply the damage and condition, or mark it
  disarmed. Characters walking up to a hidden one give the DM a quiet note
  of who notices.
- **Treasure on a DM Tools tab:** a new DM Tools tab in the side bar rolls
  what creatures carry and treasure hoards by challenge rating (rolled, or
  the book's averages, or a d100 rolled at the table), with gems, art objects
  and Magic Item Tables A–I, from `homebrew/DMG/treasure.toml`. Rolled items
  link to the app's own items (an armor's kind too); coins split evenly
  among the party, and gems, art and items go to one character with "Give
  to…". The DMG's magic items the SRD lacks are in `homebrew/DMG/items` as
  facts and a short summary with the book page. Without the tables, coins
  and items can still be typed in and handed out.
- **The DMG's monster numbers from your homebrew folder:** with the
  Dungeon Master's Guide's tables in `homebrew/DMG/creature_numbers.toml`,
  Build by challenge rating uses the book's numbers and ranges and its way
  of working out a challenge rating, and lists what it counted (resistances,
  saving throws, flying, the traits in its features table). Without the
  file the app keeps its own numbers from the SRD's creatures.
- **Whispers and private messages:** a player and the DM write each other
  privately, and a player whispers to other characters, the party or an NPC.
  They roll Stealth for it; those near enough whose passive Perception meets
  the roll hear whispering, and those who beat it by the DM's margin hear the
  words. The DM always gets them.
- **Audio transcribed notes:** *Record* in the DM app's top bar records the
  session, or a recording made elsewhere is brought in, and it is turned into
  text on the DM's own computer, with the campaign's names spelled right. The
  transcript can be searched, corrected and copied into the session's notes;
  only the DM sees it, and the recording can be deleted afterwards.
- **3D tokens:** a character or creature with a painted model stands on the
  map as that miniature, on both the DM's map and the players', facing the
  way it walks and lying down when it falls. A **3D tokens** switch on the
  Map screen turns them off. The phones get pictures of the model, never the
  model itself.
- **Drawing maps:** a Draw maps screen with stamps from your own brush packs
  (`.abr`), scattered forests, pens, filled areas and names. A finished map
  goes to the setting, the Map screen or a picture.
- **Painting 3D models:** a brush, a fill that stops at edges, miniature-paint
  colours and undo, on the model itself. The colours are kept in a file
  beside the STL, with the shape made light enough for tokens and phones.
- **3D models of characters and creatures:** an STL file, the kind made for
  printing miniatures, dropped on an open creature or character is saved
  with it and shown in 3D, to turn and look at. It can be stood up and
  turned to the front, ready for 3D tokens.
- **Rolls asked for, shared files and players' notes:** clicking a check,
  save or skill on a character in the DM app asks its player, or the party,
  to roll it; a card comes up in their app, and the DM sees who has rolled
  and who passed. Entries on the campaign's Files can be shared with
  everyone or some players, under the alias they know. Players' notes are
  entries with links, a timeline and a web of their own, which the DM can
  read. This was the last of five steps of changes from using the DM app.
- **Campaign Files and aliases:** a campaign has its own Files: findings on
  the setting's entries, and entries only it has. Entries have aliases, and
  each campaign keeps track of whether its players know nothing, an alias or
  the truth. Findings are sent to the setting with a button, into a box of
  the campaign's own, so the setting's text is never overwritten.
- **Sessions and timelines:** Campaign notes are a list of sessions, each
  with its prep and its notes; *Start game* opens the current one. Notes
  from before became the first session. The Campaign screen has a Timeline
  of what happened in it. Its events and session notes (never the prep) show
  on the setting's timeline under the campaign's name. Both timelines can be
  drawn as a *Line* to zoom and move along, coloured by campaign.
- **Creatures and encounters:** creatures have their own screen, above
  Encounters in the sidebar, with each one's challenge rating in the list. A
  creature opens with its stat block on top, following the fields under it
  as they change. *Build by challenge rating* shows the usual numbers for a
  rating beside the creature's own and says which rating its numbers look
  like; a new creature starts with the usual numbers for the rating picked.
  Encounters has *Current* and *Future* tabs: future ones are prepared with
  creatures, notes and their difficulty for the party, saved with the
  campaign, and *Make current* brings one over.
- **Quick fixes from using the DM app:** the Spells list filters by school,
  casting time, range, duration, components, concentration and ritual, and
  sorts by any of them under headings. The Creatures screen has
  the same list, with filters for type and challenge rating (from one to
  another), sorted by name, rating, type or size. The spells fill the large space as
  rows; clicking one opens it in the list, laid out as in the player app,
  and its *Edit* button opens the form. The setting's Web Graph zooms with
  the mouse wheel and pans by dragging. Setting Files have a narrow list
  with *New entry* on top. Long names no longer push the Map screen's side
  panels off the screen. *Start game* opens the campaign notes, and *Game
  settings* is now *Game Rules*.
- **The whole SRD:** a check of everything against the SRD 5.1 filled the
  gaps: all 322 monsters (the 25 the app had keep their ids), the
  Grappler feat, Branding Smite, lifestyles, food, drink, lodging, services
  and trade goods, and the SRD's rules chapters as Extras anyone can read
  (the DM's chapters, such as madness, traps and poisons, stay DM only;
  the madness tables roll). Freezing Sphere and Prismatic Wall are wizard
  spells only, as in the SRD. Spells, monsters, class and race features and
  the Acolyte now use the SRD's own words; a printed stat block keeps the
  shorter wording so it still fits on a page.
- **Every SRD item:** the base content now has all of the SRD 5.1 items
  it was missing: the tools and kits (artisan's tools, gaming sets,
  instruments, disguise, forgery, herbalism, navigator's and poisoner's
  kits), mounts, barding, tack, drawn vehicles and ships, a few odds and
  ends (glass bottle, steel mirror, merchant's scale, soap) and every magic
  item, each variant its own entry. A magic item made from any weapon or
  armor of a kind (Flame Tongue, Armor +2, Vorpal Sword) has a picker on the
  character's Inventory tab in the DM app for which sword or armor it is;
  the sheet then uses that one's damage, AC and weight with the bonus added.
  When only one fits (Dragon Scale Mail) it is used without asking.
- **Encounter calculator (2014 rules):** a Difficulty box on the DM app's
  Encounters screen weighs the characters in the fight against its
  creatures: each level's Easy / Medium / Hard / Deadly thresholds, the
  monsters' XP multiplied for their number (one step up for a small party,
  down for a big one). The numbers are not in the SRD, so they come from a
  book's `encounter_difficulty.toml` in your homebrew; without one the box
  shows only the XP. It shows
  the rating, what it means, the party's thresholds and the XP the fight is
  worth, in all and per character, and updates as fighters come and go.
- **2014 rules only:** the Goliath and Orc from SRD 5.2.1 (2024 rules) and
  their giant ancestries left the base content (the Volo's versions are in
  your own homebrew), and the visible "Species" wording became "Race".
- **Players roll their own dice:** the player app's Dice page has *Who
  rolls your dice*: the app or Manual (typed in). Away from the
  table always; at the table when the DM ticks *Players may roll their own dice*. The DM's server
  asks for each die in turn and records the roll once the last is in.
- **"Add to <game>" on the phone's character list:** shown only while the
  phone is joined to a game; it sends the character to that DM.
- **Manual dice in the DM app:** a Manual switch in the top bar, beside
  Roll (remembered in `view.toml`). With it on, every roll the
  DM makes in the app (the Roll box, initiative, attacks and their damage,
  spells and the saves against them) asks for each die in turn: a box that
  takes numbers only, with Accept and Cancel. The DM types what the die
  shows (damage dice as one total) and the app adds the bonuses and records
  the roll as usual; Cancel records nothing. Players' rolls are not affected.
- **Hide the characters not in the campaign:** a Hide / Show button on the
  DM app's Characters list, remembered in `view.toml`.
- **The dice roll offline in the player app:** checks, saves, skills,
  initiative, attacks and the Dice page roll on the phone, marked "not sent
  to the DM"; nothing is recorded.
- **Type to find:** a box above the race, class and background lists in the
  player app, and in the DM app's long drop-downs. Type part of a name and
  press Enter, or tap the one you want.
- **Death scenes and 2nd Chance:** text the DM writes for each way a death
  save can go, sent to that player alone (after the DM has looked at it, or
  at once), and a button that offers a dead character another go at life,
  with a consequence, for the player to accept or refuse.
- **Hidden death saves:** a campaign setting. Players roll at 0 hit points,
  but only the DM sees how it goes and whether the character is stable or
  dead.
- **Locked characters and Level Up:** a character's build locks when its
  first game starts. Players still change their story and picture; the DM can
  unlock a character to fix a mistake. **Level Up** on the Characters screen
  sends the player a message, and they pick what the new level brings.
- **Spells that stay on the map:** fog, a web, a wall of fire or an aura
  stays until its caster stops concentrating, its time is up, or its caster
  or the DM ends it. Moonbeam and the like can be moved. The spell editor has
  an **Animation** choice with a preview, and says whether a spell stays.
  The DM can drop anyone's concentration at any time with one button, and
  players their own.
- **Animated spells on the map:** a player puts a spell with an area on the
  map, sees who it catches and confirms; the DM casts for any token with
  **Cast a spell**. Bolts fly, blasts fill their squares, cones and lines
  sweep out, healing glows, coloured by damage type, for everyone who can see
  it. A spell's own picture is used too. Each player can turn it off.
- **A book's own character sheet:** a book can bring its sheet (pictures of
  the pages and a file saying what goes in each box), and both apps then
  offer it as an export, filled in, when the book is on.
- **Character photos from the player app:** the photo a player sets for the
  character they play goes to the DM app, shows on the Characters screen and
  printed sheets, and can be made into the character's token.
- **Circle tokens from photos:** drop photos on the Content screen's Tokens
  tab, fit each in the circle, give it a ring, a name and a size, see it on
  the map's squares, and save it in a book's `tokens/circle/` folder for any
  campaign.
- **Music and sound in the DM app:** drop an MP3, OGG, WAV or FLAC file on
  the window to keep it with a content entry (a creature, an item…), a
  setting entry or timeline event, the campaign (Campaign notes) or a battle
  map. Play, loop, set how loud, pause, stop and fade from where it's kept or
  from the Now playing bar; `[[audio:Name]]` in notes is a ▶ button. The
  Crooked Moon's music appendix can come in this way. The **Soundboard**
  screen keeps the DM's own pads in sections (one board for every
  campaign), with the open setting's sounds beside them.
- **New kinds of content a book can bring:** setting features (dark
  bargains, chaotic curses, given on the Characters screen and working like
  feats), a tarot deck with its own screen, encounter cards, fateweaving
  (Threads of Fate, in both apps), and **extras**: anyone's own decks, roll
  tables and lists, made with forms on the Content screen.
- **Pictures for everything, without AI:** drop a picture on the window to
  give any content entry, setting entry, extra, token, battle map or world
  map its picture. Battle maps can be saved into a book for any campaign.
- **Tokens on the map:** creatures and characters are drawn with the token
  picture named like them, in the campaign's style (circle, top-down turning
  the way it walks, or drawn figures), falling back to the other kind; the
  DM can pick any token by hand. Players' apps show them too, and get only
  the pictures of tokens in sight.
