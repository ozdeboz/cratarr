# Playing

The living specification of the players, Play On, the queue, winding, the tape engine, Snapcast: what Cratarr does now, one rule
at a time. A rule cites the decision it comes from; a rule not built yet carries its target version ("Planned: 0.20") until it
ships.

## The queue

In the queue's examples, record A's track 3 of 10 plays: A1 and A2 played before it, A4 to A10 are to come, Autoplay's tail T1 T2
T3 is after them, and "Playing from" names A. Record B has 8 tracks.

### QUE-1 A queue always has an order, and holds 500 tracks at most

A queue is a list in one order. There is no shuffle mode: a shuffle is something done to the order once (QUE-11). A play queues at
most 500 tracks. Play, Play next and Add to queue take a collection's tracks in its own order, from the track asked for on, that
track first; the tracks before it are left out, so fewer follow it near the end. Shuffle draws its tracks evenly from the whole
collection, in a random order, the track asked for first when there is one.

- **Given:** a playlist of 800 tracks.
- **When:** Play on it; or Shuffle.
- **Then:** Play queues its first 500 tracks in their order. Shuffle queues 500 drawn evenly from all 800, mixed.
- **Never:** a queue with no order of its own; never more than 500 tracks from one play.

From: [decision 0059](../../decisions/0059-one-set-of-play-rules.md); the owner, 2026-10-23;
[decision 0033](../../decisions/0033-cratarr-holds-the-queues.md), amended 2026-12-04 (from the track asked for on).

### QUE-2 Each place in a queue is an entry of its own

Each entry in a queue has an id of its own, never reused and apart from its track's id, so a track can be in a queue twice. Every
change names entries: insert after this one, remove that one, move it after another, jump to it. A place sent from outside (Home
Assistant's "remove the third") becomes the entry at that place when the command arrives. A queue has a version, one up on every
change, and is saved after every change, so an app update or a crash loses nothing.

- **Given:** a queue that holds the same track twice.
- **When:** one of the two is removed.
- **Then:** only that entry goes; the other stays where it was.
- **Never:** both entries removed when one was.

From: [decision 0033](../../decisions/0033-cratarr-holds-the-queues.md).

### QUE-3 Every track in a queue is in a lane

The queue's own tracks are those of the record, playlist or collection played. The others are in one of four lanes: added by Play
next, added by Add to queue, Radio's inserts, and Autoplay's tail. The set is closed: any other lane name is no lane.
Play next and Add to queue each have a lane of their own, so neither is taken for the other; both count as added by hand. A track
asked for by a guest is added by hand too.

From: [decision 0033](../../decisions/0033-cratarr-holds-the-queues.md), amended 2026-12-14;
[decision 0036](../../decisions/0036-radio.md), amended.

### QUE-4 Play next and Add to queue go to two places

Play next puts its tracks right after the playing track, the newest batch first. Add to queue puts them after everything still to
come but Autoplay's tail: after the queue's own tracks, Radio's inserts and those added before. With nothing playing, both go to
the end.

- **Given:** the queue in the examples.
- **When:** Play next on X, then Play next on Y, then Add to queue on Z.
- **Then:** the queue reads A1 A2 A3 Y X A4 … A10 Z T1 T2 T3.
- **Never:** Add to queue putting a track right after the playing one because nothing else was added.

From: [decision 0033](../../decisions/0033-cratarr-holds-the-queues.md), amended 2026-12-04.

Also: PB.5.

### QUE-5 A Play or a Shuffle makes a new queue

Every Play and Shuffle button makes a new queue: on a record, a playlist, a crate, a card, a ticked selection, an artist or a
work, and the Play and Shuffle entries of their menus. So does "Play from here" in a track's menu: its list from that track on,
the tracks before it left out. The tracks played are the queue, the first of them starting, and "Playing from" names them. Radio's
inserts and Autoplay's tail go with the queue they were for; Autoplay chooses again, from the new one. A list of one track is a
Play like any other. A Shuffle mixes the new list once. The queue left is kept whole among the queues (QUE-15).

- **Given:** the queue in the examples.
- **When:** Play on record B.
- **Then:** the queue is B1 to B8, B1 starts, and "Playing from" names B. A1 to A10 are no longer in it, so Back has nothing
  before B1.
- **When:** "Play from here" on B4 instead.
- **Then:** the queue is B4 to B8, and B4 starts.
- **Never:** B's tracks put in after A3 with A4 to A10 kept after them; never B1 to B8 added after the queue; never a Shuffle
  that mixes B into A's queue; never a one-track Play that keeps A's queue.

From: [decision 0033](../../decisions/0033-cratarr-holds-the-queues.md), amended 2026-12-14.

Also: PB.1, PB.2, PB.7.

### QUE-6 A new queue can be undone

When a Play makes a new queue while a track is current, playing or paused, a short notice says so ("New queue"), with Undo. Undo
brings the queue left back as it stood: its tracks in their order, the current track at the moment it was at, "Playing from",
Autoplay and repeat as they were, playing if it was. After QUE-7's sheet, whichever was chosen, the queue comes back whole, the
tracks added by hand in their places.

- **Given:** QUE-5's Play on record B.
- **When:** Undo, while the notice shows.
- **Then:** A's queue, with A3 at the moment it was at.
- **Given:** no track current.
- **Then:** no Undo: there is nothing to bring back.
- **Never:** an Undo that brings A back from its first track, or without its played tracks.

From: [decision 0033](../../decisions/0033-cratarr-holds-the-queues.md), amended 2026-12-14.

Also: PB.3.

### QUE-7 Tracks added by hand still to come are kept or cleared

Before a Play makes a new queue, tracks added by hand that have not played yet are kept or cleared. A sheet asks first: Keep,
Clear, and "Always do this". Closed with no choice, nothing plays and the queue stays as it was. Kept, each goes where it would go
if added again now: Play next's right after the new queue's first track, Add to queue's after the new tracks, before Autoplay's
tail. With none waiting, no sheet asks.

"Always do this" remembers the choice in Settings' Player part, as Ask, Keep or Clear; the choice is the account's, on each of its
devices. Where no sheet can show (Home Assistant, a voice ask, a Subsonic app, a car, the lock screen, Play On's own commands),
the tracks are kept, whatever the choice remembered.

- **Given:** the queue in the examples, with X1 and X2 added by Play next (X2 the newer) and Y1 by Add to queue, none played.
- **When:** Play on record B, and Keep.
- **Then:** B1 X2 X1 B2 … B8 Y1, then Autoplay's tail.
- **When:** Clear instead.
- **Then:** QUE-5's queue: B's tracks alone.
- **Given:** the same queue on a Play On player.
- **When:** Home Assistant plays record B.
- **Then:** B1 X2 X1 B2 … B8 Y1: kept, with no one asked.
- **Never:** a track added by hand dropped without the sheet asking or the remembered choice saying so.

From: [decision 0033](../../decisions/0033-cratarr-holds-the-queues.md), amended 2026-12-14.

Also: PB.8, PB.9, PB.10.

### QUE-8 A tap on a track plays it now and keeps the queue

A tap on a track in any list of tracks (a record, a playlist, a crate, search results), or a track's Play now, plays that one
track right after the playing one. What was to come stays after it, in its order and its lanes; "Playing from" and Autoplay stay.
It shows no notice and has no Undo. With nothing playing, the track plays alone, a queue of its own. A track already in the queue
is QUE-9's.

- **Given:** the queue in the examples.
- **When:** a tap on record C's track 5.
- **Then:** C5 goes in right after A3 and starts. A4 to A10 stay after it, still A's own: none is added by hand.
- **Never:** the queue replaced by C; never a "New queue" notice.

From: [decision 0033](../../decisions/0033-cratarr-holds-the-queues.md), amended 2026-12-04 and 2026-12-14.

Also: PB.4, PB.11k.

### QUE-9 A tap on a track already queued moves the queue to it

A tap on a track that is still to come in the queue starts its entry where it is, rather than adding a copy. Of several entries
ahead, the nearest wins. What lay between is taken out, whatever its lane, but for tracks added by hand: each stays, moved to
where it would go if added again now. The next track starts with nothing taken out. The playing track starts again from 0:00, in
its place. "Playing from" and Autoplay stay; there is no notice and no Undo. An entry matches by its track's source and id
together. A track that is only behind the playing one is QUE-10's.

- **Given:** the queue in the examples.
- **When:** a tap on A7 in any list of tracks.
- **Then:** A7 starts where it is, and A4 to A6 are taken out: A1 A2 A3 A7 A8 A9 A10 T1 T2 T3. Next plays A8; Back plays A3.
- **Given:** the same queue with X added by Play next and Y by Add to queue: A3 X A4 … A10 Y T1.
- **When:** a tap on A7.
- **Then:** A3 A7 X A8 A9 A10 Y T1 T2 T3: A4 to A6 taken out, X kept right after A7, Y where it was.
- **When:** a tap on T2 in Autoplay's tail instead.
- **Then:** A3 T2 X Y T3: A4 to A10 and T1 taken out; Autoplay goes on choosing after T3.
- **Never:** a copy of A7 put in after A3 with A4 to A10 kept after it; never a match by name, or across sources; never a track
  added by hand taken out by a tap.

From: [decision 0033](../../decisions/0033-cratarr-holds-the-queues.md), amended 2026-12-14; the owner, 2026-12-17 and 2026-12-18,
by question.

Also: PB.11, PB.11a, PB.11b, PB.11d, PB.11e, PB.11f, PB.11g, PB.11h, PB.11i.

### QUE-10 The queue's past only grows

The tracks before the playing one are tracks that played; a skipped track played, however briefly. No change puts a track there
that did not play, and none takes a played one out, but for the oldest when a queue would go over 500 tracks. A tap on a track
that is only behind the playing one, in a list or in the queue's played part, plays it again as a new entry, right after the
playing one; it never moves the queue back to the entry that played. A queue that ended has its last track as the playing one.
Back and Previous still step back through the queue.

In the queue sheet, a tap on an entry still to come moves it to right after the playing one, where it starts: the entries it
passes stay to come. A tap on the playing entry starts it again, in its place.

- **Given:** the queue in the examples.
- **When:** a tap on A1.
- **Then:** a new entry of A1 goes in right after A3 and starts: A1 A2 A3 A1 A4 … A10. Next plays A4; Back plays A3.
- **Given:** A's queue played to its end, Autoplay off.
- **When:** a tap on A4; or on C5, a track not in the queue.
- **Then:** the track goes in after A10 and starts; A1 to A10 stay above it.
- **Given:** the queue sheet open on the queue in the examples.
- **When:** a tap on A7 there.
- **Then:** A3 A7 A4 A5 A6 A8 … A10: A7 starts, and A4 to A6 stay to come.
- **Never:** a tap that puts the queue back on an entry that played; never the played part losing or reordering an entry.

From: [decision 0033](../../decisions/0033-cratarr-holds-the-queues.md), amended 2026-12-04; the owner, 2026-12-18, by question.

Also: PB.11c, PB.11j, PB.14.

### QUE-11 Shuffle mixes once, and can be undone

A shuffle mixes the queue's own tracks still to come, once. The playing track stays; tracks added by hand stay right after it,
Radio's inserts after them, Autoplay's tail last, each in its order. With nothing playing, or fewer than two of the queue's own
tracks to come, there is nothing to mix. Undo puts back the order from before, less what played since. A shuffle switch elsewhere
(Home Assistant, a car, a headset, the phone's own controls) gives the same one-time shuffle and shows shuffle off again: nothing
reports a shuffle state.

From: [decision 0033](../../decisions/0033-cratarr-holds-the-queues.md), amended 2026-10-23;
[decision 0059](../../decisions/0059-one-set-of-play-rules.md).

### QUE-12 Clear takes out what is to come, and can be undone

Clear takes out the tracks after the playing one, or the whole queue when nothing plays. Undo brings back those that were to come,
less those played since, in place of whatever is to come by then. From 0.20.2, a sheet asks first when repeat or Autoplay would
fill the queue again (MORE-9).

From: [decision 0033](../../decisions/0033-cratarr-holds-the-queues.md), amended 2026-10-23;
[decision 0059](../../decisions/0059-one-set-of-play-rules.md).

### QUE-13 A crate's Play keeps a record's tracks apart

A crate's Play and Shuffle keep the tracks of one record apart. From the track that plays first on, each step takes the first
track left whose record has not come in the last four tracks, or fewer when the crate holds fewer records; when none may come, the
one whose record came longest ago. The crate's order, or the shuffle's, stays the base.

From: the owner, 2026-10-31 (a crate's Play "had too much repetition of records in the queue").

### QUE-14 One rule for every player

The page's own player, the Android app, Cratarr's players and Play On take the same queue from the same rule for the same ask, a
Play from Home Assistant or a voice ask included. The rules are one pure crate, which the server links, the page runs as
WebAssembly and the app calls. Its shared cases (`server/rules/tests/vectors/`) are checked by every build. Play On applies a
rule's answer by entry. A change to a rule is a change to the crate and its cases, never to one player.

- **Never:** a player that merges a Play into its queue while another replaces it; never a copy added on one player while
  another moves its queue.

From: [decision 0059](../../decisions/0059-one-set-of-play-rules.md).

Also: PB.6, PB.13.

### QUE-15 The queues left are kept

A queue left is kept whole: on a Play of something new, a stop, a handover (the player left keeps it), or a switch to another
queue. Kept are its tracks with their entries, the entry that played and its position, whether it played, repeat, Radio and
Autoplay. Each is named as the one who played it gave it (the record's or the playlist's name), else by what its tracks share,
and keeps the last four players or outputs it was heard on (a car's Bluetooth by its name). A player keeps 20 queues with the one
that plays; the oldest not renamed goes first.

A tap on a kept queue takes it up whole where it was left, playing if it played: nothing of the queue left comes along. A name
takes at most 100 characters; the queue that plays cannot be deleted. Cratarr keeps each player's list: the app's, a player's
driven from a page, and a browser's or the desktop app's own, from what it reports. A browser playing by itself also keeps its own
list, which it reads only while Cratarr is out of reach.

From: [decision 0033](../../decisions/0033-cratarr-holds-the-queues.md), amended 2026-10-16 and 2026-10-19; the owner,
2026-10-30 (a browser's queues kept by Cratarr too).

## More music

What plays besides what was chosen: Radio, between the queue's own tracks, and Autoplay, after them. Both are set in the More
music sheet, and both choose by the one similarity: what makes music alike, the same for every list and every player.

### MORE-1 Radio puts tracks like each of the queue's own tracks after it

Radio is a switch, with a choice of what its tracks are like and how many come. While it is on, each of the queue's own tracks
that starts playing gets tracks like it, right after it and the tracks Play next put there, before the queue's next own track.
Like what: similar to the track (its artist counting double), the same artist, or the same era (within five years). How many: 3, 5
or 10 after each track, 5 unless chosen. Radio's tracks are in its lane (QUE-3) and get none of their own. Radio puts in only
tracks alike enough by something telling, so it may put in fewer, or none.

Turning Radio off takes out its tracks not yet played. Another choice or count while it is on takes out its tracks still to come,
and the playing track gets them anew; one set while it is off is kept for the next time. Radio lives with Autoplay and repeat.

- **Given:** the queue in the examples, Radio on, similar to the track, 5 after each.
- **When:** A4 starts.
- **Then:** up to five tracks like A4 go in right after it, before A5. A5 gets its own when it starts.
- **Never:** tracks put in for one of Radio's own tracks; never Radio's tracks left to come once it is off.

From: [decision 0036](../../decisions/0036-radio.md), amended 2026-10-16 (Radio and Autoplay apart; Radio's choice and count);
the owner, 2026-11-21 (Radio's tracks alike enough, the similarity's floor).

### MORE-2 Autoplay goes on when the queue runs out

Autoplay chooses what plays once the queue runs out: Stop (off), Similar, Same artist, Same era, Random, or Your taste. When fewer
than three tracks are left after the playing one, the player that plays asks for five more and adds them at the end, in
Autoplay's lane. With Queue albums on, it adds one whole record instead: the closest to what it follows, with nothing of it in the
queue. Similar, Same artist and Same era follow Autoplay's seed: what radio was started from (MORE-3), else the queue's own
tracks. Same artist and Same era fill up with Similar when they run dry, so Autoplay does not run out. Your taste follows the
account's taste; with no taste yet, it is Similar.

A Play of something new keeps Autoplay on, choosing again from the new queue (QUE-5). Repeat all and Autoplay rule each other
out: turning one on turns the other off.

- **Given:** A's queue with nothing after A10, Autoplay on Similar.
- **When:** A8 starts, with A9 and A10 left after it.
- **Then:** five tracks like A's go in after A10, in Autoplay's lane.
- **Never:** Autoplay's tracks before those of Add to queue (QUE-4); never Autoplay and repeat all on together.

From: [decision 0036](../../decisions/0036-radio.md), amended 2026-10-16 and 2026-10-24 (no restart of a playlist at its end);
[decision 0094](../../decisions/0094-taste-in-sequences-and-lists.md) (Your taste).

### MORE-3 Radio started from a list

"Start radio" on a crate, a playlist, a record, an artist or a selection opens one radio sheet, on the listener's last choices.
It asks where: only inside this list, endlessly, or beyond it, like it. It asks how it moves on: Similar, Same artist, Same era,
Random or Your taste. And whole records, or not. It sets Autoplay, with the list as its seed, or as its bound. Beyond the list,
the list's own tracks are left out. Inside it, they play, and once all have been queued a new round begins, those queued longest
ago first and not the last few again. A crate seeds with up to 300 of its tracks, drawn from all of it.

From: [decision 0094](../../decisions/0094-taste-in-sequences-and-lists.md), point 5 (one radio sheet, amending 0036);
[decision 0036](../../decisions/0036-radio.md).

### MORE-4 What Radio and Autoplay leave out

Radio and Autoplay never pick a track already in the queue, nor one the listener excluded from automatic picks. With Ignore
favourites on, they leave out every hearted track. They pick only from the libraries chosen in More music's From (all, unless
chosen); a seed from another library still seeds. Tracks played in the last seven days come only when there is not enough else,
those played longest ago first. No two tracks of one record come in one batch, and never the same artist twice in a row; Radio's
tracks may keep to the artist. While skips are switched on in the account's taste, a skipped track and those very like it come
later and less often, never left out. Similar follows the listener's own order of what makes music alike (Similar by), else all
of it equally, with favourites a little closer.

From: [decision 0036](../../decisions/0036-radio.md), amended 2026-10-16 (Ignore favourites) and 2026-10-25 (a library choice of
its own); [decision 0024](../../decisions/0024-crates.md), amended 2026-10-19 (exclusions);
[decision 0094](../../decisions/0094-taste-in-sequences-and-lists.md), point 4 (skips).

### MORE-5 Bandcamp's previews among the picks

With Bandcamp on in More music's From, Discover's suggestions that play on Bandcamp join what Similar and Radio choose from, on
likeness alone, never inside a list. Each, the most alike first, takes the place of a pick it is more alike than. Such a pick is
one track of its record, chosen at random and streamed as a preview: it is never a play and never scrobbled.

From: [decision 0036](../../decisions/0036-radio.md), amended 2026-10-25;
[decision 0071](../../decisions/0071-listening-before-want.md) (a preview is not listening).

### MORE-6 When nothing is found, a notice says so once

When Radio or Autoplay finds nothing for the playing track, an amber notice says so once, and the reason goes to the log: the
seed is not in Cratarr's library, everything like it is queued already, Ignore favourites left it all out, nothing is alike by
this choice, or none of it plays on this device. It is not asked again while the track, the queue and the choice stand. A device
that cannot choose offline says so as an error, with its log line.

From: the owner, 2026-11-26 (the RD1 scenarios: Radio says so when it finds nothing).

Also: RD1.1, RD1.2, RD1.3, RD1.4, RD1.5.

### MORE-7 One picker on every device

The server, the page and the app choose by the same picker in the rules crate. A device with Cratarr away chooses from its own
library and picks only what plays there, leaving out with no notice what cannot; what is not there still seeds, and still counts
as played.

From: [decision 0036](../../decisions/0036-radio.md), amended;
[decision 0101](../../decisions/0101-own-music-one-track-id-library-on-the-device.md), point 19; the owner, 2026-11-06.

### MORE-8 Repeat is one of Autoplay's choices, its next round a lane ahead

Repeat one goes, everywhere: to hear the playing track again, Play next on it. Repeat is one of Autoplay's choices in the More
music sheet, beside Stop and the others, and its chip shows it. Its next round waits marked in a lane of its own, one round ahead,
and the round played makes way, so the queue keeps its length (a second exception, after QUE-10's, to a past that only grows). Off
takes out the round ahead. The round ahead copies the queue as it stands, in the order the queue holds it, a shuffle's order
included, and is made again when that order changes; to hear another order, shuffle again. Radio's tracks go on under it. On a
Kodi, Cratarr plays the round as on every player, adding it to Kodi's playlist a round ahead, Kodi's own repeat off; repeat all set
on Kodi itself (its remote, a Home Assistant automation) is taken as Cratarr's, as a car's or a controller's repeat is in the app.

The round ahead is made when fewer than three tracks are to come, as early as Autoplay asks, so one goes into the other without a
gap. It holds each of the queue's own tracks once; those added by hand play once. A shuffle mixes it too, by itself. A track taken
out of it is not in the next round. A tap in a list on a track that waits in it plays the round from there, those passed at its end;
in the queue sheet it moves up as any track to come (QUE-10). Previous on the queue's first track goes to its last. Something new
played keeps Repeat on, as it does Autoplay's other choices.

- **Given:** a playlist of six tracks, with Repeat chosen.
- **When:** its sixth track plays.
- **Then:** its six tracks wait marked after it, in the order the queue holds them; once they start, the round played makes way:
  the queue says 1 of 6.
- **Never:** a queue that grows by a round each time; never the chip saying Off while the queue repeats; never a repeat one.

From: [decision 0033](../../decisions/0033-cratarr-holds-the-queues.md), amended 2026-12-21 (repeat one goes; repeat all is
Autoplay's, in a lane).

### MORE-9 Before the queue fills itself again, a sheet asks

When the last track still to come is taken out, or the queue is cleared, and repeat or Autoplay would fill it again, a sheet asks
first: "Stop after this track" turns off what would fill it; "Keep going" lets it fill the queue. Clear always asks: there is no
remembered answer. A command (from Home Assistant, a voice ask or the API) never waits on a sheet no one sees: it says itself
which, stop or keep going.

- **Given:** a queue with Autoplay on Similar.
- **When:** Clear.
- **Then:** the sheet asks; "Stop after this track" turns Autoplay off, and the playing track is the last.
- **Never:** a queue that fills itself again right after a Clear with no one asked; never a command left waiting on a sheet.

From: [decision 0033](../../decisions/0033-cratarr-holds-the-queues.md), amended 2026-12-21.

## Play On

Cratarr plays on its players and holds each one's queue, so a page, the app or Home Assistant can steer any of them.

### PON-1 A player is a device Cratarr plays on

The Android app, a page in a browser while it is open, and a Kodi that Cratarr drives are players, each under a name of its own,
set on the device. A page and a Kodi can follow a group playing in step, but never lead one (SYNC-1). A browser lets a page's
sound start only once the page has been touched, so a play before that asks for a tap first.

From: [decision 0031](../../decisions/0031-android-app-and-play-on.md), amended 2026-10-16 (a page in a browser is a player while
it is open); [decision 0033](../../decisions/0033-cratarr-holds-the-queues.md); [decision
0037](../../decisions/0037-sync-play.md), amended 2026-10-23 (a page follows).

### PON-2 A player not heard from for 75 seconds is offline

A player reports what it plays on every change, and sends a heartbeat every 30 seconds. One not heard from for 75 seconds is
offline, even if its connection still looks open: a device that lost power or its network leaves the connection open until a
write fails, minutes later. A page of the same account may take up the name of a player not heard from for 35 seconds.

From: [decision 0031](../../decisions/0031-android-app-and-play-on.md);
[decision 0033](../../decisions/0033-cratarr-holds-the-queues.md) (the 75-second lease).

### PON-3 A player back without its queue gets it back

An app that was updated, or stopped and started again, comes back without its queue. Cratarr gives the queue back where it was:
playing on if it played and the player was heard from in the last five minutes, else paused. What the player reports before the
queue reaches it is not taken, so it never empties Cratarr's queue; its first report with the queue given back counts again.

- **Given:** the salon tablet playing, its app updated.
- **When:** it is back a minute later, without its queue.
- **Then:** the queue is given back, and plays on from where it was.
- **Given:** the app stopped while it played, and started again hours later.
- **Then:** the queue is given back, paused.
- **Never:** a player that starts playing by itself hours after it was stopped; never a queue emptied by a report made before it
  was given back.

From: [decision 0033](../../decisions/0033-cratarr-holds-the-queues.md); the owner, 2026-10-15 (it plays on) and 2026-11-04
(paused after five minutes).

### PON-4 A player's report counts once it has Cratarr's latest change

A player's report is taken as the queue the player holds, unless it was made before Cratarr's latest change reached the player:
that change is on its way, and the player reports again once it has it. So a late report never undoes a change. A report of
another queue (one the player names itself, something new it started, or none at all) makes that the player's queue, and the one
before is kept as it stood, among the queues (QUE-15).

From: [decision 0033](../../decisions/0033-cratarr-holds-the-queues.md), amended 2026-10-19 (queue history as built).

### PON-5 Handing over moves the music to another player

A handover is one action at Cratarr: the queue, the entry that plays and its position move to another player, which plays on
from there with the queue's repeat, Radio and Autoplay. The player left is stopped, not paused, and keeps the queue among its
queues. A handover works from a player that is offline too: Cratarr stops that player as the stop would have left it. Back
without a queue, it is given nothing. Back still playing an entry of the queue that moved, it is told to stop; music started on it
since plays on.

- **Given:** the phone playing, then dropping off the network.
- **When:** Home Assistant moves its music to the tablet, and the phone comes back minutes later without a queue.
- **Then:** the music plays on the tablet, and the phone is given nothing.
- **Never:** the music that moved given back to the phone, playing in two places.

From: [decision 0031](../../decisions/0031-android-app-and-play-on.md);
[decision 0033](../../decisions/0033-cratarr-holds-the-queues.md), amended 2026-10-17 (a handover from a player that is offline).

### PON-6 A device's controls point at one place: sounding here means controls here

In the app, where the device's controls point is kept in one place, the app's player service: the device's own player, or one of
Cratarr's players it drives. The page, the notification, the lock screen, the output chip and the volume keys all show and steer
that one place. The moment the device's own player starts, whatever started it (Play On, a car, the lock screen, a restart), the
controls point here again, and the page is told why. To point away, the app pauses its own player first. A group the device
follows (SYNC-1) counts as sounding here. Every change goes to the app's link log with its reason. In a browser, the page is the
one owner, and its own player starts only from the page or from a Play On command, which points its controls here first.

- **Given:** the phone's controls pointing at the salon tablet.
- **When:** Home Assistant plays music on the phone.
- **Then:** the phone's controls point at the phone, and its page says why.
- **Never:** a device sounding its own music while its controls steer another player.

From: [decision 0062](../../decisions/0062-the-app-owns-where-its-controls-point.md); 0.12 (the media server's player gone from
where controls point).

### PON-7 A Kodi is a player Cratarr drives

An administrator adds a Kodi in Settings' Devices part, under Kodi, by its address, user and password; its password is never shown
again. Kodi needs its "Allow remote control via HTTP" on, and nothing is installed on it. The Kodi becomes one of the players,
under the name it's given, and it's the administrator's who added it. Cratarr fills Kodi's music playlist with its tracks'
addresses, plays, pauses, skips and seeks it, and reads what Kodi plays every second while it plays. A Kodi out of reach is
offline, and Cratarr tries it again every few seconds. What Kodi plays by itself, a film say, isn't Cratarr's: the player shows
nothing playing then. Radio and Autoplay don't run on a Kodi, nor do announcements
([HA-5](home-assistant.md#ha-5-an-announcement-plays-over-the-music)). In a group a Kodi follows and never leads (SYNC-1), playing
the group's sound as one stream; its speaker delay can be as long as the group's whole buffer, as a Kodi buffers too.

From: the owner, 2026-10-16 (Play on Kodi) and 2026-10-25 (players are called devices);
[decision 0051](../../decisions/0051-several-users.md) (whose a Kodi is); [decision 0037](../../decisions/0037-sync-play.md),
amended (a Kodi follows).

### PON-8 A Kodi's playlist is kept playable

A Kodi signs in to nothing: its tracks' addresses are signed links, good for a day. Cratarr keeps Kodi's playlist playable: an
address with less than half a day left is signed again in place, the next to play first, a few at a time. A long queue reaches
Kodi in parts, as Kodi looks up every address it's given: at once the tracks the playing one needs, then the rest 50 at a time.
"Cratarr for Kodi" is for a Kodi that reaches Cratarr at another address than the pages use; it starts as the pages' own.

From: [decision 0043](../../decisions/0043-sign-in-everywhere.md), amended 2026-12-03 (the signature in the path, and Kodi's
playlist kept good); the owner, 2026-10-16.
## Playing in step

Sync play: one queue heard on several of Cratarr's players at once, in step, over Snapcast's protocol and its way of keeping time.

### SYNC-1 A group is one queue on several players

A group plays one queue on several players: the queue of the player it was formed from, its leader. The others follow and keep no
queue of their own while grouped; a player that leaves keeps nothing of the group's. A command to any player of a group is the
group's: play, pause, next, previous, seek, the queue's changes, the sleep timer. Volume stays each player's own, with a group
slider that moves each in proportion. Playing something on a follower takes it out of the group. A player that goes offline leaves
the group, which plays on; back, it does not join again by itself. When the leader leaves, the longest-joined player that stays
leads, as a handover without a stop. Only the app leads: a page and a Kodi follow, never lead, since their sound cannot be sent
on.

- **Given:** the salon tablet leading a group, the phone and a Kodi following.
- **When:** pause on the phone.
- **Then:** the group pauses, on all three.
- **When:** the tablet goes offline instead.
- **Then:** the phone leads, the music going on from where it was.
- **Never:** a page or a Kodi leading a group; never a player that was offline joining again by itself.

From: [decision 0037](../../decisions/0037-sync-play.md), amended 2026-10-16 and 2026-10-23.

### SYNC-2 The leader's app plays; Cratarr times and sends the sound

The leader plays the queue as it plays alone (Radio, Autoplay, the sleep timer, plays counted), its own speaker silent, and sends
its decoded sound to Cratarr. Cratarr stamps each piece with the time it played, on its own clock, and sends it to every player of
the group, the leader's own too, to sound a buffer (one second) later. A break (a seek, a jump, a pause, a stop) silences the
group at once, and the new sound is heard as it starts. A track in another format waits until the sound before it has played
everywhere: a short pause between the two. Sync play needs its port (see the [configuration
reference](../configuration.md#environment)).

From: [decision 0037](../../decisions/0037-sync-play.md), amended 2026-10-16 (the leader's app decodes, Cratarr times and sends).

### SYNC-3 A speaker's delay is set once, for that speaker

Settings' Players hold each player's speaker delay: how late that speaker sounds, 0 to 500 ms in steps of 5, set for any player
from any device and heard at once. That player plays so much earlier. The buffer and the correction of drift stay out of sight.

From: [decision 0037](../../decisions/0037-sync-play.md), amended 2026-10-16 (how the group and its settings are shown).

### SYNC-4 A page follows by the group's stamped sound

A page that joins a group stops its own music and plays the group's sound, each piece at its stamped moment by the browser's audio
clock, less its speaker delay. Lost, it opens the sound again after two seconds. Its screen shows the group's, as an app following
does.

From: [decision 0037](../../decisions/0037-sync-play.md), amended 2026-10-23 (a page in a browser follows).

## Winding

### WIND-1 Previous, Next and a seek can wind the tape

With "Tape winding" on (in This device's Tape settings, also opened by a long press on the play button; off at first, marked
experimental), Previous, Next and a seek move through the track as a tape deck winds, instead of jumping. There are six motions:
Previous tapped winds back to the track's start, and a second tap while it winds goes to the track before; Next tapped winds on to
the track's end; a seek winds back or forward to the place sought; Previous or Next held winds back or forward while held, faster
and faster, then brakes and plays on from where the tape got to. Each motion is set on its own; at its lowest setting it's off,
and its control works as it does without winding. A wind to a place takes its setting's seconds for each minute wound (one at
first), 12 seconds at most; a hold takes its setting's time to reach top speed (4.5 seconds at first). On the app, a headset's, a
car's or another Bluetooth device's Previous or Next held, and its Rewind or Fast forward held, wind the same way.

- **Given:** winding on, 3:00 into a track, Previous's setting at one second a minute.
- **When:** Previous is tapped.
- **Then:** the tape winds back to 0:00 in three seconds, then plays on from the start.

From: [decision 0074](../../decisions/0074-winding.md) (the owner, 2026-10-27: reverse play as close to normal play as possible;
holding Previous and Next as a deck's rewind and fast forward; a double tap), with its settings as the owner changed them
(2026-10-28: each motion on its own, one setting each, its lowest off).

### WIND-2 The server makes the wind; each player spins it up and brakes it

The server makes a wind from the track's own sound, backwards or forwards at a steady speed, without aliasing, quieter than the
music by the device's wind volume (6 dB at first). A wind to a place is fitted to its time: when the speed can't cover the way in
time, the middle is cut into pieces spread evenly along it, crossfaded where they join; when it would arrive early, the speed is
lowered. Each player adds the ramps itself, as a deck spins up and brakes: Spin-up and Brake (0.8 seconds each at first), the same
for every motion.

- **Never:** a wind faster than asked, or cut where it needn't be.

From: [decision 0074](../../decisions/0074-winding.md); the owner, 2026-10-31 ("better defaults": spin-up and brake 0.8 s, the
wind at -6 dB).

### WIND-3 At a track's edge, a hold stops or carries on

A hold that reaches the track's start or end stops there. With "Track boundary" set to Continue, it carries on through the queue
into the previous or next track.

From: [decision 0074](../../decisions/0074-winding.md) (the queue as one tape).

### WIND-4 Winding is never listening

No wind counts as listening, backwards or forwards, tapped, held or sought: its time adds nothing to the time heard
([LH-2](listening.md#lh-2-a-track-counts-as-played-after-half-its-length-or-four-minutes)), nor do the tracks a wind passes
through in the queue. Hearing starts again where the wind lands.

- **Never:** a play counted, or a scrobble sent, for a track a wind only passed through.

From: [decision 0074](../../decisions/0074-winding.md); [decision 0064](../../decisions/0064-one-listening-history.md).

### WIND-5 Where nothing can be wound, it jumps

The server can't wind a Bandcamp preview or the device's own music, nor a track whose length isn't known: there, each control
works as it does with winding off. A hold aimed at the app's player or a page from another device is wound by that player itself,
with its own settings. A group's followers hear what its leader plays, a wind too.

From: [decision 0074](../../decisions/0074-winding.md) (its fallbacks; other players and groups).

### WIND-6 Play and pause can ramp, as on a turntable

Start and stop, at the top of the same Tape settings, sets how play and pause begin and end: Off, at once (the default); Vinyl,
the speed rising and falling as a turntable's does, the pitch with it; or Fade, the volume rising and falling; each with a time
for the start and one for the stop. With "Also for next and previous" on, Next and Previous end the track the same way, and the
next track starts at full speed and volume.

From: Start and stop (0.9.6), which [decision 0074](../../decisions/0074-winding.md) builds on; the owner, 2026-10-26 (no wind-up
on a skip) and 2026-10-27 (the tape's settings on one page, Start and stop first).
## History

- [Decision 0033](../../decisions/0033-cratarr-holds-the-queues.md) (Cratarr holds the queues) and its amendments to 2026-12-14;
  [decision 0059](../../decisions/0059-one-set-of-play-rules.md) (one set of play rules).
- The rules crate's scenarios, `server/rules/src/SCENARIOS-PB.md`: PB.1 to PB.11 and PB.13 to PB.14 are QUE-4 to QUE-10 and
  QUE-14. PB.12, what a tap tells as played or skipped, is the listening history's
  [LH-4](listening.md#lh-4-what-a-tap-tells-as-played-or-skipped).
- [Decision 0036](../../decisions/0036-radio.md) (Radio) and its amendments, with
  [decision 0094](../../decisions/0094-taste-in-sequences-and-lists.md)'s radio sheet, Your taste and skips: MORE-1 to MORE-5.
  The plan's RD1 scenarios (2026-11-26) are MORE-6.
- [Decision 0031](../../decisions/0031-android-app-and-play-on.md) (the app and Play On) and 0033's handing over: PON-1 to PON-5;
  [decision 0062](../../decisions/0062-the-app-owns-where-its-controls-point.md): PON-6. 0033's step 4 (the app's offline edit
  log, lease numbers, the 24-hour rule) is not built, and no version holds it. Nor is
  [decision 0055](../../decisions/0055-android-auto.md) (Android Auto): a design, built when a car with Android Auto comes.
- [Decision 0037](../../decisions/0037-sync-play.md) (sync play) and its amendments: SYNC-1 to SYNC-4. Its correction of drift
  (the amendment of 2026-10-23: measured first, then Snapcast's kind) is not written here yet.
- 0033's amendment of 2026-12-21 (repeat as one of Autoplay's choices), built in 0.20.2: MORE-8 and MORE-9.
- The owner's Play on Kodi (2026-10-16), with [decision 0043](../../decisions/0043-sign-in-everywhere.md)'s amendment of
  2026-12-03 (signed links kept good) and 0051: PON-7, PON-8.
- [Decision 0074](../../decisions/0074-winding.md) (winding), with the owner's changes to its settings, 2026-10-27 to 2026-10-31,
  and 0.9.6's Start and stop: WIND-1 to WIND-6.
- Not here yet: the one similarity's own rules (the plan's SIM scenarios); one engine (0057); the tape engine on every device
  (0075).
