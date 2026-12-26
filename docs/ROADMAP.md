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

## DM remotely

### Player app audio

Play sound on the players' devices too, through the game server: the DM
starts a track (a theme, the storm outside) and it plays in every player's
app, or only on the device of one player. The DM app already keeps and plays
tracks (see Done); this adds sending them out, and a volume control in the
player app. Tracks from an optional book play only for players who have
turned that book on.

## Done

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
  asking the players and exhaustion for those who fail.
- **Attunement and curses:** at most three attuned items (the player app
  and server hold players to it; the DM can go past it), a warning when an
  item is for someone else ("requires attunement by a paladin"), and cursed
  items: attuning reveals the curse and binds the character to the item
  until the DM removes it. The SRD's cursed items are known by their
  "Curse." paragraph; the DM can curse any carried item by hand.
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
  sorts by any of them under headings. The spells fill the large space as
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
  creatures as the Dungeon Master's Guide does: each level's Easy / Medium /
  Hard / Deadly thresholds, the monsters' XP multiplied for their number
  (one step up for a party under three, down for six or more). It shows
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
