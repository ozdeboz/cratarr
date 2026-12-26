# Home Assistant

The living specification of Home Assistant: Cratarr's integration and what it offers: what Cratarr does now, one rule at a time. A
rule cites the decision it comes from; a rule not built yet carries its target version ("Planned: 0.20") until it ships.

The routes and JSON fields Home Assistant relies on are its contract, written here and pinned by a server test in 0.21 (the
runway's "Home Assistant's contract"). The rules below are what it does with them.

## Connecting

### HA-1 Home Assistant connects with a key an administrator makes

An administrator connects Home Assistant in Settings' Connections, under Home Assistant. "Use Home Assistant" is its switch: off,
its keys are kept and refused until it is on again. A key is made there with the password asked again, and shown once; Cratarr
keeps only its hash. Each key acts for one account and is either "Control" or "Read only"; the list shows when each was last used,
and each is revoked alone. Home Assistant sends its key with every call, and asks for a new one when it is refused.

- **Never:** a key shown again after it is made, or kept as it was given.

From: [decision 0043](../../decisions/0043-sign-in-everywhere.md), amended (the owner, 2026-10-24: the key with what uses it);
[decision 0051](../../decisions/0051-several-users.md).

### HA-2 What a key may do

A key does what its account does with its own players, library and lists; the server's settings stay for an administrator
signed in. A read-only key changes nothing. A control key acting for an administrator may also do three things an administrator
otherwise does only signed in, for Home Assistant's voice commands: keep or delete a record in Incoming, change a record's tags,
and announce (HA-5).

From: [decision 0051](../../decisions/0051-several-users.md), amended 2026-11-05 (the fences the audit found open).

## Following and commanding

### HA-3 Home Assistant hears every change of the players

Home Assistant follows the players two ways. The players' stream is for a client that stays connected, the integration first: the
player list on every change, each position with the moment it was read, so a client counts on from there. And the webhooks saved
in Play On's settings: Cratarr posts the player list to each on every change, changes within 300 ms of each other as one, each
push numbered so a receiver drops one older than the last it took. A webhook gets 5 seconds to answer, and is never followed to
another address; the log names it by its scheme, host and port only, as its path is its secret. The webhooks carry the first
administrator's players, as Home Assistant's key acts for them; every player while sign-in is off.

From: [decision 0031](../../decisions/0031-android-app-and-play-on.md); [decision 0051](../../decisions/0051-several-users.md).

### HA-4 Home Assistant commands a player as a page does

Home Assistant commands Cratarr's players with the commands a page sends: play a playlist, a record, the favourites or the
library, shuffled or not; Play next and Add to queue; Radio and Autoplay; a queue taken up again; a handover; the transport and
the volume; joining and leaving a group. It reaches only its account's players. A place it names ("remove 3") is turned into the
entry there when the command arrives ([QUE-2](playing.md#que-2-each-place-in-a-queue-is-an-entry-of-its-own)). Its plays keep
the tracks added by hand, as no sheet can ask there
([QUE-7](playing.md#que-7-tracks-added-by-hand-still-to-come-are-kept-or-cleared)). Its shuffle mixes once
([QUE-11](playing.md#que-11-shuffle-mixes-once-and-can-be-undone)), so its shuffle switch shows off again. A command to a player
in a group is the group's, played by its leader.

From: [decision 0033](../../decisions/0033-cratarr-holds-the-queues.md), amended (the owner, 2026-10-19: "proper Home Assistant
integration"); [decision 0051](../../decisions/0051-several-users.md).

### HA-5 An announcement plays over the music

Home Assistant's speech (`tts.speak` with `announce`) plays as a clip over the music: the music ducks by the clip's own loudness,
word by word, and comes back after its last word. In a group, the leader plays it, mixed into the group's sound, so every member
hears it in step. The player reports it playing, then done or failed, under the caller's id; Home Assistant waits for that. An
announcement to a player whose music a handover moved goes where the music is now. Only an administrator, signed in or through a
control key, may announce, and only a clip at a web address (http or https). A Kodi cannot announce: it plays no clip over its
music.

- **Never:** a shared player made to say something by any other account.

From: the owner, 2026-10-24 (the announce channel, 0.9); the owner, 2026-10-30 (Home Assistant names its players); 0.17.0 (only
administrators and Home Assistant's key).

## What Home Assistant asks

### HA-6 A playlist found by what was said

For a voice command, Cratarr answers which playlist was meant, and Home Assistant plays it: the playlist and its tracks, in order
or shuffled, at most 100 (50 unless asked). What was said is matched loosely, surest first, and never guessed: the playlist's name
or one of its spoken names, with case, accents and punctuation set aside; then the one name that begins with what was said (three
letters at least), else the one name what was said begins with; then the closest name, when it is close and clearly closer than
the next. A word after a name ("music", "playlist", "songs", "tracks") is left out. A playlist's spoken names are set under
"Spoken as…" in its menu.

- **Given:** a playlist "Kokoro de Kiku", spoken as "japanese".
- **When:** "japanese music" is said.
- **Then:** Kokoro de Kiku and its tracks.
- **Never:** a guess between two names that fit as well: a tie is no answer.

From: [decision 0015](../../decisions/0015-playlists-by-spoken-name.md).

### HA-7 The weather for Home's moment

Home Assistant tells Cratarr the weather here: its weather entity's condition, the cloud cover and the temperature, the sun's
height and the clock's offset: at once when the condition changes, after any other change once ten minutes have passed, and
every half hour. Home's moment uses it for three hours after it was told; after that, until told again, the moment goes by the
time of day alone. Connections shows the weather last told, and Home Assistant as connected while it called or told the weather
within the hour. A device that cannot reach Cratarr can take its moment's weather
from Open-Meteo instead ("Weather for the moment crate" in This device, off at first), never asked while Cratarr answers.

From: the owner, 2026-10-23 (Home's moment); [decision
0101](../../decisions/0101-own-music-one-track-id-library-on-the-device.md), point 18.

## The integration

### HA-8 Each player a media player in Home Assistant

The integration, cratarr-ha, makes each Play On player a media player in Home Assistant: what plays, with its cover and position,
the transport, the volume, shuffle and repeat. It plays a playlist by name, a record, the favourites or the library, next or at
the end; starts a radio; takes up a queue played before; and browses the playlists, the records (the newest, and all of them by
artist), the favourites, the library and the player's queues. Each player has More music as the page's sheet has it: Queue,
Radio, Tracks after each track (1 to 10) and Autoplay to choose; Queue albums and Restart playlists (Autoplay's own, while it is
on) and Ignore favourites to switch; a Start radio button. A page's are there, switched off at first. Every player can be
grouped through Home Assistant: an app's player leads or follows, and a page or a Kodi follows
([SYNC-1](playing.md#sync-1-a-group-is-one-queue-on-several-players)). An app's player and a page's announce. The integration
follows the players' stream, and reads the list every 15 seconds while there is none. A player Cratarr no longer lists is
removed from Home Assistant, and added again when it comes back.

From: cratarr-ha 0.5.7 (the owner, 2026-10-19: queues, queue history, Radio and Autoplay; 2026-12-02: a player gone is removed;
2026-12-15: a page announces; 2026-12-24: a page follows a group).

## History

- [Decision 0043](../../decisions/0043-sign-in-everywhere.md)'s keys, as amended 2026-10-24, and
  [decision 0051](../../decisions/0051-several-users.md) with its amendment of 2026-11-05: HA-1, HA-2.
- [Decision 0031](../../decisions/0031-android-app-and-play-on.md)'s push and stream, with 0051: HA-3.
  [Decision 0033](../../decisions/0033-cratarr-holds-the-queues.md)'s Home Assistant amendment of 2026-10-19: HA-4.
- The announce channel (0.9) and its fence (0.17.0): HA-5. [Decision 0015](../../decisions/0015-playlists-by-spoken-name.md):
  HA-6. Home's moment (2026-10-23) and [decision 0101](../../decisions/0101-own-music-one-track-id-library-on-the-device.md),
  point 18: HA-7. The integration, cratarr-ha: HA-8.
- Not here yet: Home Assistant's contract, every route and JSON field it relies on, pinned by a server test (0.21); outside
  players' screens, which player a screen drives and a command to drive it (0.20.x); Home Assistant for any account, several
  people to one Home Assistant (later); a lone Kodi announcing over its music, Cratarr mixing the two (later: Kodi on Cratarr's
  stream).
