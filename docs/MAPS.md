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
fog = "vision"            # off | manual | vision
darkness = 1.0            # 0 daylight, 0.5 dim, 1 pitch black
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

## Tools for checking

```text
cargo run -p dnd-core --example demo_campaign -- content saves
cargo run --release -p dnd-mapview --example snapshot -- content saves/<campaign> out.bmp dm
```

The first writes a demo campaign with a dungeon, a cave and a forest road; the
second draws a campaign's map to a picture without opening a window.
