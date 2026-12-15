# Roadmap

Things planned for later, so they aren't forgotten. Not promises of how
they'll be built: each gets designed when its turn comes.

## Token creation

Make a token in the apps from a picture (a character's portrait, a
creature's art), in either kind: crop it to a circle and add a frame for a
circle token, or cut out the figure for a top-down one; set its size, and
save it in a book's `tokens/circle/` or `tokens/top_down/` folder.

## Character photos from the player app

A photo a player sets for their character in the player app goes to the DM
app too, so the DM sees the same picture on the character (and can use it
for the character's token). Until then a character's token is one named
like the character, or one the DM picks on the Map screen.

## Player app audio

Play sound on the players' devices too, through the game server: the DM
starts a track (a theme, the storm outside) and it plays in every player's
app, or only on the device of one player. The DM app already keeps and plays
tracks (see Done); this adds sending them out, and a volume control in the
player app. Tracks from an optional book play only for players who have
turned that book on.

## Animated spells on the VR map

When a spell is cast, play it on the VR map: a fireball blooming over its
area, a wall rising, a cloud drifting. The spell's `area` already gives the
shape and size to animate. Spells can also keep a picture (`picture`, such
as a book's spell card) for showing alongside. Waits on the AR table, which
is off by default.

## The Crooked Moon: odds and ends

The book (`Crooked Moon/`, kept off git) is in: the world, player options,
monsters and treasure, dark bargains, chaotic curses, tarot, encounter
cards, fateweaving, maps and tokens. Text is kept in the book's own words
(personal use). Left in its folders, if wanted:

- the chapter header banners
- the item and familiar reference cards
- the book's logo
- the Fateweaving player-options introduction

## Done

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
