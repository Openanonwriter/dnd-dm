# Maps

A campaign has any number of maps. One is **in play** (the party is there and
players see it); the rest sit on the shelf, grouped by chapter, and can be
opened and prepared without moving the party. Pressing ▶ next to a map moves
the game there: creatures on the old map stay behind with it, the ones
prepared on the new map come out, and the player characters arrive at its
start point (⚑).

## Where they are saved

```text
saves/<campaign>/campaign.toml      the map in play, under [map]
saves/<campaign>/maps/<id>.toml     every other map
saves/<campaign>/maps/pictures/     pictures dropped on the Map tab
```

Drop a map file into `maps/` and it is on the shelf the next time the
campaign loads. A map is plain text:

```toml
name = "Cellar"
chapter = "Chapter 1"
width = 7
height = 5
feet_per_square = 5
# grid = false          # draw no grid (a town or region drawn to a scale bar)
fog = "vision"            # off | manual | vision
darkness = 1.0            # 0 daylight, 0.5 dim, 1 pitch black
# open_air = true         # strong wind in the day's weather clears fog here
cells = [
  "#######",
  "#..#..#",
  "#.....#",
  "#..#~~#",
  "#######",
]

[start]
x = 1
y = 2

[[walls]]                 # measured in squares from the top-left corner
x1 = 3.0
y1 = 2.0
x2 = 3.0
y2 = 3.0
kind = "door"             # wall | window | door | secret_door
locked = true

[[lights]]
x = 5.5
y = 1.5
bright = 20               # feet; dim reaches `dim` feet
dim = 40
color = "ff9a2e"

[[props]]
kind = "chest"
x = 5.5
y = 3.5
hidden = true             # only the DM sees it until revealed

[[markers]]
x = 1
y = 1
text = "ambush here"
hidden = true
```

A map can have a picture under it, stretched over its `width` × `height`
squares in place of the terrain. The easy way is to drop a PNG, JPEG or WebP
file on the DM app's window while the Map tab is open. The app asks what it
is for: **New map from it** (a map on the shelf, its size worked out at 70
pixels a square; the party doesn't move) or **Put it under** the map open
(which keeps its size, walls and everything on it). Either way the picture is
copied into the campaign's folder first, as `maps/pictures/<file>`, so
moving or deleting the file you dropped loses nothing, and a picture already
there is never written over. Pictures over 4096 pixels a side are made
smaller. Under **Map**, **Size to picture** makes the map the picture's size
in squares, and **Remove picture** goes back to the terrain (the file stays).

By hand, `image` is `"pictures/cellar.jpg"` (in the campaign's `maps/`
folder), a full path (`"C:/maps/cellar.jpg"`), or the file name of a book
map's picture. The grid, walls, doors, lights, props, fog and tokens are drawn
over it as on any map, so draw walls along the picture's walls where
vision should stop. Players' apps fetch the picture from the server
(`GET /api/player/map/picture`). Keep it near 70 pixels a square and no more
than 4096 pixels a side, which phones can draw.

### Maps from a book

A book (a pack) can bring maps ready to play: a `maps/` folder with a map
file per map and its picture beside it, `image` naming the picture's file:

```toml
name = "Passenger Car"
chapter = "10. The Ghostlight Express"
width = 24
height = 7
image = "cm_passenger_car.jpg"
```

The Map tab's **From a book** list (by book, then chapter) puts a copy on
the campaign's shelf. The copy keeps the picture's file name and finds it in
the book again, so give a book's pictures names no other book uses.

To make a book's maps without writing these files, make the map on the Map
tab, then under **Save to a book** pick Homebrew or a book and press
**Save**. The map is written to the book's `maps/` folder with its picture
beside it, and shows up under **From a book** straight away. Creatures
waiting on the map and what the party has seen stay in the campaign. Saving
again writes a second copy (`cellar_2.toml`) rather than over the first;
delete the one you don't want from the folder.
Chapters that start with a number are listed in that order.

A map drawn to a scale bar instead of a grid, such as a town, sets
`grid = false` and a `feet_per_square` worked out from the bar. Neither the
DM nor the players see a grid on it, but tokens still stand on squares and
distances are still measured in them. The **Grid** tick beside the map's size
turns it off and on for any map; the strip's **Grid** button only hides the
grid on your own screen.

Terrain characters: `#` solid rock (a wall: blocks sight and movement), `.`
stone floor, `=` wooden floor, `:` dirt, `,` grass, `_` sand, `*` snow, `~`
water, `^` rubble, `%` lava. Water, rubble and snow cost double movement.

Props: chest, barrel, crate, table, chair, bed, bookshelf, pillar, statue,
altar, stairs, campfire, tree, bush, boulder, well, trap, rug, bones, portal.

## The Map tab

Everything sits to the right of the map. Against the canvas is the tool
strip: Move, Paint, Room, Wall, Door, Light, Prop, Note, Fog, Erase and
Start, then Undo and Redo, then the view switches (Players, Grid, Fit).
Beside it, top to bottom: the options of the tool in hand, who is on the
table, and the map's name, size, fog and darkness.

## Tokens

Creatures and characters on the map are drawn with a token picture when
one matches them, from any book's `tokens/` folder (see
[CONTENT_FORMAT.md](CONTENT_FORMAT.md)). A creature matches the token named
like the creature (its id or name); a character, the token named like the
character; "Bat Hound 2" finds the Bat Hound's. Under **Map**, **Tokens**
picks the campaign's style, for the DM and the players alike:

- **Circle pictures** (the default): portraits in a round frame, edged in
  blue (characters), red (creatures) or grey.
- **Top-down pictures**: the creature seen from above on a thin base of the
  same colour, turned to face the way it walks.
- **Drawn figures**: the app's own little figures, no pictures.

A creature with no picture of the style's kind uses the other kind, and one
with none at all is a drawn figure. To choose by hand, select the token:
its panel shows its picture and a **Token** list to search every book's
tokens, set it back to *Matched by name*, or make it a *Drawn figure*. A
token chosen this way stays, whatever the style. The health ring, names,
conditions and the turn and selection rings are drawn over the picture as
over a figure.

Players' apps fetch a token's picture from the server
(`GET /api/player/token/{key}`), which hands it out only while that token is
on their map and in sight, so a hidden creature gives nothing away.

### 3D tokens

A character or creature with a 3D model (see
[CONTENT_FORMAT.md](CONTENT_FORMAT.md)) stands on the map as that miniature,
in the colours it was painted, in place of its picture. It is seen at a
slant from above, fills its squares by its size, and turns to face the way
it walks. It stands on a base of its side's colour, with the health, turn
and selection rings round the base. One that is down or dead lies on its side,
and a dead one goes grey. Every creature of a kind uses that kind's model.
**3D tokens** under **Map** turns them off for the campaign, for you and the
players (`model_tokens = false` under `[settings]`); tokens without a model
are drawn as before.

The DM app draws each model on the map once, in 16 ways it can face, on a
thread of its own, and saves the pictures beside the model
(`goblin.facings.png` for `goblin.stl`: four rows of four, 256 pixels each,
east first and then clockwise). It draws them again when the model or its
paint changes. Until they are ready the token looks as it did. Players' apps
fetch these pictures (`GET /api/player/model/{key}`), only for a token on
their map and in sight. The STL itself never leaves the DM's computer.

A photo a player set in their app shows on the DM's Characters screen, with
**Make a token** beside it: the photo opens in the token maker, named and
sized for the character. A token is its own picture: when the player changes
the photo, make it again.

## Sound

Drop an MP3, OGG, WAV or FLAC file on the Map screen to keep it with the
map in play (rain on the roof, battle music): it's copied into the
campaign's `audio/` folder and listed under Sound in the side panel, where
it plays, loops and fades. A map saved to a book leaves its sound behind.

## Health and conditions on the map

Click a token (or its name under *On the table*) to select it. Its panel
sets hit points directly, takes an amount to **Hurt** or **Heal**, marks it
**Dead** (or not dead after all) and switches conditions on and off.

On the map a token shows a health ring, and under its name `bloodied` at
half hit points or less, `DOWN` at 0, `DEAD` when marked dead (drawn grey
with a heavy cross), and its conditions. Players see the same labels for
tokens they can see; `bloodied` only where they are allowed to know the hit
points. Dead is kept as the condition `dead`, so it saves with the campaign.
Changes to a player character are copied to its character sheet.

## Spells on the map

Select a token and press **Cast a spell** in its panel. A creature offers
the spells its stat block names, with its save DC and attack bonus read from
there (both can be changed), and any other spell by typing its name; what it
has left to cast isn't counted. A player character offers its own spells and
spends its slots.

- **A spell with an area** is shown on the map in orange. Click or drag to
  move it, or to turn one that starts at its caster. Everyone in it is
  listed; untick whoever is left out. Walls stop it, unless the spell says
  it spreads around corners.
- **Any other spell**: click the tokens it is cast at.

**Cast** rolls it, the same as a player's cast, and the spell goes off on
the map. How it looks follows its damage type (fire, cold, lightning, acid,
poison, radiant, necrotic and so on), else healing, else its school of
magic. A bolt that misses goes by. Nothing flashes.

A spell with a `picture` shows it: a tall one is a spell card, held up by
its caster before the spell goes off; a square or wide one (best with a
see-through background) flies as the bolt, pointing right, or fills the area.

Players see a spell only in the squares their character can see. When its
caster is hidden, the players see the blast but not where it came from, what
it is called or its picture. If a player's spell covers a creature hidden
from them, the DM's log says so and nothing is rolled for it.

**Show spells going off** under Map turns the animations off on this screen;
each player has the same switch in their app's Settings. Spells that stay
are still drawn then, without moving.

### Spells that stay

Fog, a web, a wall of fire or a moonbeam stays on the map, under the tokens,
with a line around its squares. One that starts at its caster (spirit
guardians, an aura) goes where they go, also to another map. It is saved
with the map, and ends when

- its caster stops concentrating: casts another concentration spell, drops
  to 0 hit points, or you press **Drop concentration** (below);
- its time is up: a round is counted at the start of each of its caster's
  turns in a fight, and a rest takes an hour (short) or eight (long) off
  what the one resting has cast. Outside a fight no other time is counted;
- you or its caster end it. *Spells in effect* in the panel on the right
  lists each with its caster and the time left, **Move** (then click where
  to; one that starts at its caster turns that way) and **End**, or **Drop
  concentration** when its caster holds it.

A caster may stop concentrating at any time, not only on their turn. **Drop
concentration** is in that list, also for spells that aren't on the map
(bless, hold person); in the panel of a selected token; and beside
*Concentrating on* on the Encounters screen. Unticking `concentrating` on a
character does the same. Players have the button too, for their own
character.

In a fight, a spell that stays does what its text says to whoever is caught
in it later (Campaign → *Spell areas hurt*, on unless you turn it off):

- when a creature **starts its turn** there (moonbeam, spirit guardians,
  cloudkill), **ends its turn** there (wall of fire, incendiary cloud), or
  **walks in** (a token moved by its player or by you), once a turn each;
- spike growth for **every 5 feet** moved inside it;
- its damage (with the slot it was cast at), half on a made save where the
  spell says so, Evasion and resistances counted, and its condition (a
  web's restrained). One that only acts later catches no one as it is cast.

The caster's player rolls the damage of their spell on a card; a
character's player rolls their own save. Monsters' rolls are your app's.
Spirit guardians leaves alone the party its caster could see as it was cast:
not one invisible, behind a wall, or any while the caster is blinded.

Players get the same under their map for their own spells; they can move only
one whose text says so, on their turn. A hidden caster's fog is seen without
its name, and an aura around a hidden creature isn't shown to them at all.

Which spells stay follows from their duration and description. When that is
wrong for one, or it should look different, set **Animation** in the spell
editor (Content → Spells): the look, and whether it stays, with a preview
playing under it.

What a spell does to those in it (a web that slows, fog that hides) is still
the DM's to run: fog on the map doesn't block anyone's sight.

## Fog of war

- **Off**: players see the whole map.
- **Painted by me** (`manual`): players see only what the DM reveals with the
  Fog brush.
- **What characters see** (`vision`): rock, walls and closed doors block
  sight; in the dark a character sees only lit squares and as far as its
  darkvision. Each player sees through their own character; squares seen
  before stay on the map, dimmed. The party's memory is `explored` in the file.

The server works this out and sends each player app only what that player may
know (`GET /api/player/map`): unseen squares are `?`, hidden props, DM notes,
closed secret doors and out-of-sight creatures are not sent at all.

## Players moving

A player drags their own token (or taps a square). The server finds a way
round walls, rock and closed doors and refuses if there is none, if it is
further than the character's speed (four times that when no fight is on), or
if it is not their turn. Tapping a door next to the character opens or closes
it unless it is locked. Both can be switched off with
`players_move_tokens = false` under `[settings]`.

## The map on a screen at the table

**Open table map** (on the Map tab, right side) opens the map in a window of
its own, for a touch screen at the table or one lying flat as the table top.
Drag it to that screen and tick **Full screen** (or press F11 there; Esc
leaves it). It opens in the same place next time.

It shows what the party as a whole can see, and nothing of the DM's: solid
fog, no hidden creatures, and no invisible ones, players' characters
included, unless the campaign shows invisible creatures.

- **Touch moves tokens**: a finger drags a character, and a tap opens or
  closes a door beside one. The rules are the phones': walls and closed
  doors stop them, and in a fight only the character whose turn it is moves,
  as far as its movement goes. Outside a fight anyone can move any
  character, as the screen can't tell who touches it. Creatures stay the
  DM's to move. One character moves at a time. Unticked, or with the
  campaign's setting for players moving tokens off, nobody moves there.
- **The view**: it follows whose turn it is (outside a fight, whoever
  moved), stays where it is put, or is held still so touch can't move it.
  Dragging empty floor pans and pinching zooms. **Whole map** shows it all.
- **Turn** turns the picture a quarter at a time.
- **Squares are 1 inch** is for miniatures. **Show the ruler line** puts a
  line on the screen: change the number until it is 6 inches long.
- **Bring it to this screen** fetches a window left on a screen that isn't
  there any more.

Nothing is rolled there: rolls stay on the phones and with the DM.

## Drawing your own maps

The **Draw maps** screen is for maps made from scratch: a world, a region, a
town. Press **New**, give it a name, a size and a paper, and draw:

- **Stamp** puts the chosen brush down where you click. Ctrl and the wheel
  change its size, Shift and the wheel turn it.
- **Scatter** strews the chosen brushes where you drag: a forest, a mountain
  range. Ctrl-click brushes to mix several. With *Stay on this ground*, trees
  started on the land stay out of the sea.
- **Pen** draws lines: plain, dashed, dotted, or a river that widens from
  where you start it to where you end.
- **Area** fills what you draw around: land on a sea, a lake, a field.
- **Name** writes a name where you click.
- **Move** changes what is there: click it for its size, turn and colours,
  drag it, copy it, or delete it. Shift picks several.

Every stamp, line and name stays apart, so anything can be changed later.
Dragging beside things, or with the right button, moves the paper; the wheel
zooms. The drawing saves itself.

**Use this map** puts it on the setting's *Maps* tab (to pin places on),
makes it a map on the *Map* screen (70 pixels a square, for tokens, walls and
fog), or saves it as a PNG in `exports/maps/`. Change the drawing and send it
again, and the map is updated with its pins, walls and tokens kept.

### Brush packs

Drop brush packs (`.abr` files, the kind made for Photoshop and GIMP) on the
Draw maps screen and their brushes are in the library, under the names the
pack gives them. The pack itself isn't changed or needed afterwards. The app
uses each brush as a stamp; spacing, pen pressure and other brush settings
are not used. A brush is only lines, so the app works out the inside of each
drawing and fills it with the colour of the ground, which lets a mountain
hide the trees behind it. **Behind** changes that for a stamp: *Nothing*
leaves only the lines. A very open drawing may be filled only in part.

With one pack chosen, **Save this pack as PNG pictures** writes its brushes
to `exports/brushes/` as see-through pictures for other drawing apps.

```text
homebrew/brushes/<pack>/pack.toml   the pack's name, and its brushes' names
homebrew/brushes/<pack>/*.png       a picture a brush
homebrew/drawings/<id>.toml         a drawing
```

To take a pack out of the library, delete its folder. Drawings that use it
show a red box where its stamps were. Both folders are the DM's: they aren't
packed for players, so check a pack's licence before sharing it yourself.

A drawing is plain text. Places and sizes are in pixels, colours are
`rrggbb`, and later items are on top of earlier ones:

```toml
name = "The Broken Coast"
width = 3200
height = 2400
paper = "parchment"       # or plain
color = "a4c6ce"

[[items]]
kind = "area"
points = [[300.0, 400.0], [2800.0, 500.0], [2500.0, 2000.0], [400.0, 1900.0]]
fill = "f0deb6"
width = 8.0               # its outline; 0 for none
color = "261e18"

[[items]]
kind = "stamp"
brush = "coasts/018_island"
x = 900.0                 # its middle
y = 700.0
size = 400.0              # its longer side
turn = 10.0
flip = true
behind = "ground"         # ground | nothing | a colour

[[items]]
kind = "line"
points = [[900.0, 800.0], [1200.0, 1500.0]]
width = 20.0
color = "6898ac"
dash = "river"            # solid | dashed | dotted | river

[[items]]
kind = "label"
text = "Saltmarsh"
x = 1500.0
y = 1600.0
size = 90.0
edge = true               # a ground-coloured edge around the letters
```

## Tools for checking

```text
cargo run -p dnd-core --example demo_campaign -- content saves
cargo run --release -p dnd-mapview --example snapshot -- content saves/<campaign> out.bmp dm
```

The first writes a demo campaign with a dungeon, a cave and a forest road; the
second draws a campaign's map to a picture without opening a window.
