# Campaign settings

A **setting** is a world that one or more campaigns are played in. It holds
what every campaign in that world shares: the calendar, the setting's own
words for things, its people, places and factions, its maps and its
timeline. Each campaign keeps its own date, so two parties can be at
different points of the same history.

Settings live in `campaigns/`, one folder each. Git ignores the folder: your
worlds stay on your machine. The folder name is the setting's id.

```
campaigns/ashen-reach/
  setting.toml     name, words, calendar
  entities.toml    NPCs, places, factions
  timeline.toml    history, secrets, sessions, planned events
  campaigns.toml   the campaigns played here, with their sessions' notes
  maps/<id>.toml   world maps; the pictures sit beside them
```

The DM app's **Campaign** tab picks the setting a campaign is played in,
makes new ones, copies one (for an alternate history), edits its name,
words and calendar, and moves the campaign's date along. Everything else
is edited in the files for now. The app reads them again when they
change, unless you have changes of your own in the app that aren't saved
yet. It saves a setting only when you changed it in the app.

## setting.toml

```toml
format_version = 1
name = "The Ashen Reach"
description = "A land of ash and old embers."

[terms]                 # shown in place of the usual words
session = "Chapter"
arc = "Saga"
region = "March"
currency = "crowns"
faction = "House"

[calendar]
weekdays = ["Moonday", "Ashday", "Forgeday", "Tideday", "Starday", "Restday"]
epoch_weekday = "Moonday"     # the weekday of the first day of year 1
festivals_in_week = false     # festival days have no weekday
date_format = "{weekday}, {day} of {month}, {year} {era}"

[[calendar.months]]
id = "thaw"             # what dates refer to; keep it when renaming
name = "Thaw"
days = 30

[[calendar.months]]
id = "emberwake"
name = "Emberwake Night"
days = 1
festival = true         # a festival day (or days) between months

[[calendar.eras]]
id = "be"
name = "Before Embers"
abbr = "BE"
ends_year = 0
counts_backward = true  # year 0 is 1 BE, year -1 is 2 BE, ...

[[calendar.eras]]
id = "ae"
name = "After Embers"
abbr = "AE"
starts_year = 1
```

Years are counted on one line: ..., -1, 0, 1, 2, ... Eras only change how a
year is written. An era that counts forward writes `starts_year` as its
year 1; one that counts backward writes `ends_year` as its year 1 and
counts up into the past.

`date_format` fills in `{weekday}`, `{day}`, `{month}`, `{year}`, `{era}`
(the short name, or the name if it has none) and `{era_name}`. On a
festival day with no weekday, `{weekday}` and the comma after it are left
out.

A new setting starts with a plain twelve-month calendar for you to rename.

## entities.toml

```toml
[[entities]]
id = "npc-varra"
type = "npc"            # npc, location, faction, organization, item, note, handout, ... anything
name = "Captain Varra Holt"
visibility = "lore"     # "lore": every campaign's players may know of it
description = "Commands the Cinderholm watch."
dm_notes = "Owes the Pale Abbot a debt."
tags = ["cinderholm", "watch"]
statblock = "veteran"   # a creature id from the content packs: its name in the app opens it
image = "pictures/npc-varra.png"   # relative to the setting folder; the DM can show it to the players. Dropping a picture on the window while the entry is open copies it into pictures/ and sets this

[[entities]]
id = "loc-saltcrypt"
type = "location"
name = "The Salt Crypt"
visibility = "dm"       # "dm": hidden until a campaign learns of it
```

A `handout` is something to show the players rather than a thing in the world:
a letter, a ticket, a scene of a place, a chart for the DM. It is an entry
like any other, with its picture in `image`, so it shows on the Files tab and
the DM shows it with "Show to players".

An entry can have other names, and a box for each campaign that sent its
findings (the DM app's Campaign > Files):

```toml
[[entities.aliases]]
id = "a1"               # unique within the entry; campaigns refer to it
name = "Old Marta"      # [[Old Marta]] links to the entry too
description = "A stooped herb seller."   # for the DM
told = "She sells herbs by the well."    # for players who only know this name

[[entities.campaign_notes]]
campaign = "ash_road"   # the campaign's id in campaigns.toml
text = "She sheltered the party after the bandits."
```

`visibility` is `"dm"` (the default) or `"lore"`. Older files that say
`"players"` read as `"lore"`. What one party has learned is kept by its
campaign (`files` in `campaign.toml`), not here, because two parties in
the same world know different things.

Entries and timeline events can keep sound tracks, to play in the DM app.
Their files sit in the setting's `audio/` folder; drop an MP3, OGG, WAV or
FLAC file on the window with the entry (Files tab) or event (Timeline tab)
open and it's copied there and added:

```toml
[[entities.audio]]
file = "audio/harbour.ogg"
name = "Harbour at dusk"   # leave out to use the file's name
loop = true
volume = 60                # percent (default 100)
```

`[[audio:Harbour at dusk]]` in an entry's or event's text, or in the
campaign's notes, is a button that plays it.

## campaigns.toml

Written by the DM app: each campaign played in the setting, and its sessions'
notes to read on the timeline. The notes belong to the campaign (its
`campaign.toml`, where each session also has its prep, which never comes
here), so change them on the Campaign screen: changes made in this file are
replaced the next time that campaign is opened.

```toml
[[campaigns]]
id = "webb_crooked_moon"     # what its events on the timeline say
name = "Webb of the Moon"

[[campaigns.sessions]]
number = 1
title = "The mill"
date = { year = 1042, month = "frostfall", day = 1 }
notes = "They saved the miller."
```

## timeline.toml

```toml
[[events]]
id = "evt-chapter-12"
title = "Party arrives in Cinderholm"
date = { year = 1042, month = "frostfall", day = 1 }
kind = "session"        # history, secret, session, planned, ... anything
visibility = "lore"
campaign = "webb_crooked_moon"   # the campaign's id in campaigns.toml; leave out for world history
session = 12
entities = ["loc-cinderholm", "npc-varra"]
description = "They came in through the ash gate."
```

The app saves events in date order. On the Campaign tab, events of kind
`planned` whose date the campaign has reached are flagged, and the next few
events after the campaign's date are listed.

## maps/&lt;id&gt;.toml

```toml
name = "The Ashen Reach"
image = "maps/ashen-reach.png"  # relative to the setting folder

[scale]
pixels_per_mile = 12.0

[[layers]]
id = "secrets"
name = "Hidden places"
visibility = "dm"

[[pins]]
entity = "loc-saltcrypt"
layer = "secrets"
x = 655.0
y = 140.0
```

What a party has explored (the fog of war) belongs to the campaign, not
the map.

The Settings screen's **Maps** tab shows them: scroll to zoom, drag to move
around. Pick an entry under **Pin** and click the map to pin it there (`x`
and `y` are pixels of the picture); click a pin to open its entry on the
Files tab, drag it to move it, right-click it to take it off. A pin is red
when its entry is DM-only. **Show to players** pops the picture up in every
player's app, without the pins, as an entry's picture does. A picture put in
the `maps/` folder with no map file yet is offered there as a new map. Or
drop a PNG, JPEG or WebP file on the window while the Maps tab is open: it is
copied into `maps/` (a picture already there is never written over; over 4096
pixels a side it is made smaller) and becomes a map named after the file.

## In a campaign

`saves/<campaign>/campaign.toml` names its setting and holds its date:

```toml
setting = "ashen-reach"
date = { year = 1042, month = "frostfall", day = 3 }
revealed = ["loc-saltcrypt"]
```

A campaign without a setting keeps its free-text in-game date as before.

A campaign keeps its own sound tracks too (scenes, fights, a session's
playlist), in `saves/<campaign>/audio/`, listed as `[[audio]]` in
`campaign.toml`. Add them by dropping files on the window on the Campaign
notes tab; a battle map's tracks are kept the same way, dropped on the Map
screen.
