# Listening history

The living specification of the listening history, what Insights shows of it, scrobbling and imports: what Cratarr does now, one
rule at a time. A rule cites the decision it comes from; a rule not built yet carries its target version ("Planned: 0.20") until
it ships.

## The history

### LH-1 Every track heard is kept, for good

An account's listening history keeps a row for every track it heard: the track, when it started, how much of it was heard and
how long it is, how it ended (played to its end, left for another track, or stopped on), the player and the output it sounded
on, and what started it (a record, a playlist, a crate, the radio, a queue). Rows are only ever added, and kept as long as the
account: deleting the account deletes them. The history began empty on the day it shipped; listening from before is known only
as the play counts kept then, and from imports.

- **Given:** a track of four minutes, left for another after 40 seconds.
- **Then:** a row: left for another track, 40 seconds of its 240 heard.
- **Never:** a row changed or taken out after it is written, but by deleting the history (LH-6).

From: [decision 0064](../../decisions/0064-one-listening-history.md).

### LH-2 A track counts as played after half its length or four minutes

A track counts as played once it has been listened to for half its length or four minutes, whichever comes first; with its length
not known, after four minutes. Listening is the time the track actually played: a seek, forward or back, is never listening, nor
is a pause. The player that plays counts by this rule, from the rules crate. A play that counts adds to the track's play count and
its last played; one that does not is in the history all the same, with nothing counted.

- **Given:** a track of six minutes.
- **When:** two minutes heard, a seek forward to 5:00, then the last minute heard.
- **Then:** three minutes listened, half its length: it counts.
- **Never:** a seek counted as listening.

From: [decision 0022](../../decisions/0022-the-local-player.md), amended (the owner, 2026-12-12, by question: the scrobble
services' standard).

### LH-3 One way in for every play

Every play heard live comes in one way: from the page's own player, the app, Play On's reports (a Kodi's too) and the Subsonic
apps' scrobbles. It is written first, in one step: its row, the counts when it counts, and its place in each connected service's
scrobble queue. Only then is it told to what listens (now playing, the scrobbler). A play a player tells again, by its own id, is
kept once. A Subsonic app tells only the plays it counts, kept as played to their end, with nothing known of skips. Imports write
the history themselves and tell nothing.

From: [decision 0068](../../decisions/0068-one-way-in-for-listening.md);
[decision 0064](../../decisions/0064-one-listening-history.md).

### LH-4 What a tap tells as played or skipped

The track a tap cuts short ([QUE-9](playing.md#que-9-a-tap-on-a-track-already-queued-moves-the-queue-to-it),
[QUE-10](playing.md#que-10-the-queues-past-only-grows)) is told as played for the time it got, when that was at least a second,
never as a skip. Tracks a tap takes out of the queue are told as nothing: they never started. A track that plays again as a new
entry is a new hearing, told when it plays; its earlier hearing stays told as it was.

- **Never:** a skip told for the track cut short, or for each track taken out; never a new hearing folded into the earlier one.

From: the owner, 2026-11-02, kept 2026-12-14 (the rules crate's SCENARIOS-PB).

Also: PB.12.

### LH-5 Listening along counts for the history, not for one's taste

A track heard while listening along to another person's player is in the history, scrobbled, and counted in the library's play
counts, but it is not one's own play: the taste, Discover, Home's picks and the radio leave it out.

From: the owner, 2026-10-30 (following, 0.10).

### LH-6 An account's history can be switched off, and deleted

"Keep play history", in Settings' Tracking part, is on unless switched off. Off is all of it: no play is kept, from any player or
import; nothing is sent to the listening services, and what was queued for them is dropped; there is no taste profile, and
Insights' listening is empty. Discover, Radio and Autoplay learn nothing from plays, though they still use favourites, ratings,
exclusions and the library. The history kept before stays, unread, and switching on again carries on from it. "Delete play
history", asked once more, removes the account's history, its play counts, its plays waiting to be sent and its last Discover
look; its favourites, ratings and exclusions stay.

From: [decision 0064](../../decisions/0064-one-listening-history.md), amended 2026-10-25;
[decision 0068](../../decisions/0068-one-way-in-for-listening.md), amended 2026-10-25.

### LH-7 A preview is not listening

A Bandcamp preview played in Cratarr's player (from Discover, or among Radio's and Autoplay's picks) is never a play: not in the
history, not counted, never scrobbled.

From: [decision 0071](../../decisions/0071-listening-before-want.md).

### LH-8 Older listening counts less

What reads a taste from the history (the taste profile, Sounds like your week) weighs each listen not skipped by its age: half as
much three days back, a quarter six days back. A track only skipped is there with nothing.

From: [decision 0064](../../decisions/0064-one-listening-history.md).

### LH-9 Insights' Listening shows a period's time, taste and tops

Insights' Listening reads the history over the period chosen for all of Insights: the past week, month or year, or all of it, five
years back at most. It shows the time listened, as the headline and in columns: a day each for a week or a month, a week each for
a year or all; a skip's time counts in it. Taste over time draws a line for each of the four genres heard longest, its share of
the time listened at each step: a week's days, a month's weeks, a year's months, all's years. The tops are the period's ten
artists, records and tracks played most, with how often and how long; a play here is a listen not skipped, as the play counts have
it. Listening along to someone else's player counts here, as it does in the history
([LH-5](#lh-5-listening-along-counts-for-the-history-not-for-ones-taste)); only the taste profile leaves it out.

- **Given:** the week chosen, and a track skipped after a minute on Tuesday.
- **Then:** Tuesday's column holds that minute; the plays don't count it.

From: [decision 0065](../../decisions/0065-insights-collection-listening-map.md) (the owner, 2026-10-23: one period for all of
Insights, taste over time bound by it).

### LH-10 Nothing is made up before the history begins

The history begins at its first listen, or where the players began telling Cratarr what they play, whichever is earlier. Listens
an import brought count as history ([IMP-3](#imp-3-imported-listens-are-history-never-counted-plays)), so an imported past reaches
back further. Where a period starts before the history, Insights shows what there is and notes the day the history begins.

- **Never:** a figure filled in or guessed for the time before the history begins.

From: [decision 0065](../../decisions/0065-insights-collection-listening-map.md);
[decision 0064](../../decisions/0064-one-listening-history.md), amended (history imported from ListenBrainz, from before the
players told, is still history heard).
## Scrobbling

### SCR-1 Each account chooses: from each device, or through the server

Settings' Tracking part holds where an account's plays are scrobbled from: from each device, which keeps its own sign-ins to
ListenBrainz and Last.fm, or through the server, signed in once for all devices. A new account starts on from each device. One
that had a service connected on the server when the choice came stays through the server until it is changed, so no one's
scrobbling stopped unannounced.

From: [decision 0091](../../decisions/0091-scrobbling-from-the-device.md) (the owner, 2026-10-31: "This also makes more sense
privacy wise").

### SCR-2 The player that sounded a play tells it, once

A play is scrobbled by the player that sounded it: in a group, its leader, never its followers; on Play On, the player it played
on, never the device that started it. Each scrobble carries its play's id, so a play is never sent twice, whichever way it goes.
Subsonic apps and Kodi, which play without Cratarr's app, follow the account's choice: through the server, the server scrobbles
their plays; from each device, they scrobble themselves or not at all.

From: [decision 0091](../../decisions/0091-scrobbling-from-the-device.md).

### SCR-3 From each device

Each device keeps its sign-ins in its own store, never sent to Cratarr's server: ListenBrainz's user token, and Last.fm's key and
secret with the session they are traded for. It queues its plays while offline (Last.fm takes them up to 14 days late,
ListenBrainz any time), sends them in batches, and again later when a service is down; "now playing" is sent best effort. The
server holds no keys for the account and sends nothing for it.

From: [decision 0091](../../decisions/0091-scrobbling-from-the-device.md).

### SCR-4 Through the server

The server scrobbles the plays of its own tracks that it counts, each queued in the step that keeps it (LH-3), and sends them in
batches, oldest first, again later with a growing pause while a service is down. A service whose sign-in fails stops until it is
connected again, and the settings say so. A device hands the server its plays of other servers' tracks, at most 500 at a time,
each by its id so that it is queued once; they are sent, never written to the history. A play older than 14 days goes to
ListenBrainz only. "Now playing" is sent best effort, never queued.

From: [decision 0068](../../decisions/0068-one-way-in-for-listening.md);
[decision 0091](../../decisions/0091-scrobbling-from-the-device.md).

### SCR-5 Switching between the two

Switching to each device, the server first sends what it holds, then forgets each service's keys for good: switching back means
signing in again, which the switch says before it is made. Switching to the server, each device hands over its plays of other
servers' tracks and drops those of Cratarr's own, which the server counted and sends itself.

From: [decision 0091](../../decisions/0091-scrobbling-from-the-device.md).

### SCR-6 With several servers, one choice

A person with accounts on several servers makes one choice: from this device, or through the one Cratarr server they signed in to
the services on, which then sends the plays of every other server's tracks. A Jellyfin or Subsonic server that scrobbles by itself
is marked so in its settings ("This server scrobbles for me", off at first), and the device then leaves that server's tracks to
it, so a play is never sent twice.

From: [decision 0091](../../decisions/0091-scrobbling-from-the-device.md), amended 2026-10-31 (several independent servers).

### SCR-7 With the history off, nothing is scrobbled

With "Keep play history" off (LH-6), nothing is scrobbled on any path. A device goes by the account's setting as it last read it,
and reads it again before it sends its queue; what it queued while the history was off is dropped, never sent later.

From: [decision 0091](../../decisions/0091-scrobbling-from-the-device.md);
[decision 0068](../../decisions/0068-one-way-in-for-listening.md), amended 2026-10-25.

## Imports

### IMP-1 One import brings in what was done elsewhere

Cratarr imports what someone did elsewhere: listens with their times, play counts and last played, favourites, ratings, added
dates and playlists, each source bringing what it has. One's own imports, from ListenBrainz, Last.fm and files, are in Settings'
Import part, into one's own history; an administrator imports from a music server into any account, in Import from a server.
Each import is previewed first: what would come in, and what wasn't found, listed, before anything is written. It can run again
and again, bringing only what's new. Its undo takes out the listens and plays it brought, and the favourites and ratings it set
where they're still as it set them; added dates stay. Imports from ListenBrainz, Last.fm and files run as the server's tasks, so
their progress and results show after the page is left.

- **Given:** an import whose source names 4,388 tracks, 4,210 of them in the library.
- **Then:** the preview says so and lists the 178 not found; nothing is written until the import runs.
- **Never:** an item guessed where it isn't found; never a listen brought in twice.

From: [decision 0067](../../decisions/0067-one-import.md) (the owner, 2026-10-24: "We should most definitely make these generic
import functions"); the owner, 2026-10-26 (importing is a personal concern, not the server's).

### IMP-2 One matcher finds each track in the library

Every import finds what a source names the same way. An import from a server whose files Cratarr also sees finds its tracks
through the catalogue's links to that server's own ids. Otherwise a track is found by its MusicBrainz recording, then by its
artist and title, then by its record and title: each exactly first, then loosely, with accents folded, "&" read as "and", and
anything in brackets, a "feat." part and a leading "the" left out. Of several tracks of one name, the one nearest in length is
taken. A record is found by its name and artist, then loosely, then by its name alone where only one record has it. What isn't
found is counted and listed.

- **Given:** a scrobble of "Hey Jude (Remastered 2015)" by The Beatles, without a recording, and the library's "Hey Jude".
- **Then:** found loosely, the part in brackets left out.
- **Never:** a track matched by a part of its title.

From: [decision 0067](../../decisions/0067-one-import.md), checked against beets (the owner, 2026-10-24: "compare it with beets").

### IMP-3 Imported listens are history, never counted plays

A listen an import brings is written to the history as heard to its end, not counted (a server's import brings the counts), with
its source named, which is how its undo finds it. A listen the history already has from anywhere, the same track within a minute,
isn't added twice: a scrobbler that fed two services brings each listen once. Imported listens are never scrobbled. With "Keep
play history" off ([LH-6](#lh-6-an-accounts-history-can-be-switched-off-and-deleted)), ListenBrainz's import is refused, Last.fm's
scrobbles are refused while its loved tracks still come in, and a file's history is refused, saying so, while its playlists and
lists still come in.

From: [decision 0067](../../decisions/0067-one-import.md); [decision 0064](../../decisions/0064-one-listening-history.md),
amended; the audit of 2026-11-06, finding 17 (one routine for every import's listens).

### IMP-4 From a music server

An administrator imports an account's plays, favourites, ratings and added dates from a music server into any Cratarr account: a
server Cratarr has as a source, or a Subsonic server (Navidrome, gonic, Airsonic and the like) given by its address and login, its
tracks found in the library by name, its password asked for each run and kept nowhere. Run again, an import adds the plays counted
on the server since the last one, keeps the later last played and the earlier added date, and takes a favourite or a rating only
where the server's has changed since it was last imported, so a change made in Cratarr since stays. A first import takes no
favourite away. An import that would take away more than a tenth of the favourites it brought in, and more than 20, leaves them as
they are: more likely the server lost track than someone changed their mind. One import runs at a time, a page after another with
a pause between, so the server goes on answering everyone else.

From: [decision 0030](../../decisions/0030-cratarr-serves-opensubsonic.md), amended 2026-10-15;
[decision 0067](../../decisions/0067-one-import.md), step 2.

### IMP-5 From ListenBrainz and Last.fm

From ListenBrainz, an import brings the listens ListenBrainz kept for the user named. From Last.fm, with the API key the person
made there (kept for their account, never shown again), it brings the scrobbles, the loved tracks, or both: a loved track becomes
a favourite, kept as the import's. With "Sync un-loving" on (it's off at first, and goes with the loved tracks), a track no longer
loved on Last.fm stops being a favourite here at the next import. The undo takes back only the favourites still as the import set
them.

From: [decision 0067](../../decisions/0067-one-import.md), steps 1 and 3; the owner, 2026-10-25 ("choose what comes in", "leave
unstarring off").

### IMP-6 From files

A file of up to 256 MB is read and kept nowhere. A listening history: ListenBrainz's export (its zip, or the JSON in it),
Spotify's streaming history (a play under 30 seconds is no listen, as Spotify counts it), or Last.fm's, as the usual export tools
write it. A playlist: `.m3u` or `.m3u8` (each entry by its artist and title, else by its path's folders and file name), `.xspf`,
or Exportify's CSV of a Spotify playlist; each becomes a new playlist of the tracks found, under the name the file gives it, made
unique among one's own. Spotify's account data brings the account's Spotify lists too. A file's listens are undone with the other
imports of their kind; a playlist made from a file is removed as any playlist is.

From: [decision 0067](../../decisions/0067-one-import.md), step 4; [decision 0073](../../decisions/0073-spotify-library.md)
(Spotify's library).
## History

- [Decision 0064](../../decisions/0064-one-listening-history.md) (one listening history) and
  [decision 0068](../../decisions/0068-one-way-in-for-listening.md) (one way in), with their amendments of 2026-10-25: LH-1, LH-3,
  LH-6, LH-8. [Decision 0022](../../decisions/0022-the-local-player.md)'s counted play, as amended 2026-12-12: LH-2.
- The rules crate's SCENARIOS-PB, PB.12: LH-4. [Decision 0071](../../decisions/0071-listening-before-want.md): LH-7.
- [Decision 0091](../../decisions/0091-scrobbling-from-the-device.md) (scrobbling from the device) and its amendment: SCR-1 to
  SCR-7.
- [Decision 0065](../../decisions/0065-insights-collection-listening-map.md)'s Listening: LH-9, LH-10.
- [Decision 0067](../../decisions/0067-one-import.md) (one import), its steps and the audit's finding 17 of 2026-11-06, with
  [decision 0030](../../decisions/0030-cratarr-serves-opensubsonic.md)'s server import as amended 2026-10-15: IMP-1 to IMP-6.
- Not here yet: Insights' Profile, the taste as the one similarity reads it, with the similarity's own rules.
