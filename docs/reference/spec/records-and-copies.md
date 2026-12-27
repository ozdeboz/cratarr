# Records and copies

The living specification of records and their copies, matching a folder to its record, Incoming, tracklists and their versions,
and writing into files: what Cratarr does now, one rule at a time. A rule cites the decision it comes from; a rule not built yet
carries its target version ("Planned: 0.20") until it ships. How these rules are built, step by step, is [explained
apart](../../explanation/records-and-copies.md).

## Records

### REC-1 A record of Cratarr's own, mapped to every source

A record is Cratarr's own, had or not: its own id for life, its title, artist, year and type, and its references (a MusicBrainz
release group and release, a Discogs master and release, a Bandcamp album). No source is required. A record in the library is
such a record with its files; a missing record, a request and a Soulseek fetch point at the same record.

From: [decision 0100](../../decisions/0100-cratarrs-own-records-artists-labels.md).

### REC-2 Two sources' records are one by a link, else by their tracklist

Records from different sources are one record when a link says so, from either side: MusicBrainz's Discogs or Bandcamp link,
or the other way. A release or a Bandcamp album names one record; two release groups or masters that differ are two, and
sharing one says nothing (a deluxe edition shares its group). Without a link: the artist, the title and the tracklist (its count
and lengths), never a name alone. A list without track lengths never merges. What can't be told apart stays two.

From: [decision 0100](../../decisions/0100-cratarrs-own-records-artists-labels.md) (point 4, amended 2026-11-18).

### REC-3 Two records found to be one keep one id

When two records turn out to be one, the one with copies keeps its id, else the older one. The other id answers by it from then
on: whatever pointed at it (a playlist, a request, a link) still arrives.

From: [decision 0100](../../decisions/0100-cratarrs-own-records-artists-labels.md) (amended 2026-11-18).

### REC-4 A record not had is kept while something uses it

A record nobody has is made only when someone opens, wants or links it, never from a list's row alone. It's kept while
something uses it: a request, a choice by hand, a merge, a Soulseek item, a retired record. One that no list showed and nobody
opened for six months is forgotten, and a tombstone keeps its id. Its kept tracklists go after thirty days unopened.

From: [decision 0100](../../decisions/0100-cratarrs-own-records-artists-labels.md) (amended 2026-11-18).

### REC-5 A retired record is a record not had

A record whose last copy left the library is a record not had, with Want, and says "Was in Music until" its date. It keeps its
Bandcamp preview.

From: [decision 0100](../../decisions/0100-cratarrs-own-records-artists-labels.md) (amended 2026-11-18).

### REC-6 A Bandcamp page makes a record, as any reference does

A record not had that's known only by a Bandcamp album page is opened like any other: the record that holds that page, else one
made holding it, as a link. Its tracklist is read at that open, as a job, on the person's behalf (BC-1). MusicBrainz is asked for
the release that links the page's address, as a job at that open: id to id, so what it finds is a link, never a guess. When
MusicBrainz or Discogs knows the album, its reference joins the same record, and two records that then hold one release are one
(REC-2, REC-3), by id, never by name. Bandcamp gives an artist's name and no id: the record's artist is linked to one of
Cratarr's artists only as an offered guess
([BC-13](outside-sources.md#bc-13-a-record-names-the-bandcamp-account-its-on)), until a MusicBrainz reference brings the id.

Planned: later (Discover and Want).

- **Never:** a record made from names alone; a second record for a page a record already holds; a Bandcamp page ranked above or
  below another reference for making a record: it's one door among four.

From: [decision 0109](../../decisions/0109-the-bandcamp-rule.md); the owner, 2026-12-02 (evening): "Bandcamp is just a reference,
like any other references", and MusicBrainz's lookup by the page's address, at the record's open, as a job.

Also: WU.1 (the plan's scenarios).

### REC-7 Every album opens as its record, never as a source's

Every album opens in the panel as its record (`album:cratarr/al-<n>`), Discover's cards included: by the record, else by its
references (REC-6), never as a source's album. Where the record has nothing held to play, its Play, Shuffle, Play next and Add to
queue play its Bandcamp preview (BC-5). Its row has Want or Requested
([WNT-1](requests.md#wnt-1-requested-takes-wants-place-and-does-one-thing)); its ⋮ is the record's sheet. Bandcamp stays a source
of preview tracks (in the player, the queue and Now playing's facts), and "Open on Bandcamp" a link on the record.

Planned: later (Discover and Want).

- **Given:** a suggestion in Discover's Fresh known only by its Bandcamp page.
- **When:** it's tapped.
- **Then:** its record's page opens; its row shows Want, then Play, Shuffle, Play next and Add to queue, which play the preview;
  Want makes the request, and Requested takes its place.
- **Never:** a page of any source's album (MusicBrainz, Discogs, Bandcamp); a Discover card opening anything but its record.

From: the owner, 2026-12-02 (evening): "There can only be a Bandcamp panel if there is also a MusicBrainz panel and a Discogs
panel, and there isn't."

Also: WU.2.

### REC-8 Every record not had has the record's menu

Every row or card of a record not had (search's Missing, Suggested, Requested and Beyond rows; an artist's "Not in your library";
a label's records not had; Spotify's missing rows; Discover's cards) opens the record's sheet on ⋮, a long-press or a right-click,
with Want or Requested in its Play row. A row with no record yet gets one first, as its tap does, then opens its sheet. When the
record is the account's current Discover suggestion, its sheet also holds Discover's answers: Not interested, Hide, and "Not
interested in {artist}" for a new artist. The Discover card's menu is that same sheet.

Planned: later (Discover and Want).

- **Never:** a record not had without a menu, or with a menu of its own kind; Not interested in an action row, or on a record
  that isn't a suggestion.

From: the owner, 2026-12-02 (evening): Want unified "as much as appropriate"; decided: make the record, then open its sheet.

Also: WU.4, WU.5.

### REC-9 Two records of one release are one; one group or master is offered

Two records holding one MusicBrainz release are one record with two copies: they're joined without asking, the older id staying
(REC-3), with an Activity line and an Undo. Two that share only a release group or a Discogs master may be two editions, so
Health offers them ("Looks like one album"): Join, or Not the same. An edition pair joins as editions, never as copies. Records
alike by name only are offered, never joined.

Why: on 2026-12-03, ten albums were two records each, eight of them sharing a release, a release group or a Discogs master by id;
most were a second library's copy made a record of its own (MTC-7).

Planned: 0.22.

- **Given:** Covert Coup, held as two records naming one MusicBrainz release; Jamie xx's "In Waves" as two records of one
  release group, of 17 tracks and 12.
- **Then:** Covert Coup is one record with two copies, with an Undo; "In Waves" is offered, never joined by itself.
- **Never:** a join by name applied by itself; an edition joined as a copy; a split made by hand undone by a join.

From: [decision 0110](../../decisions/0110-linked-by-id-is-named-by-it.md); the owner, 2026-12-03 (night): "Join by itself", for
two records of one release; what shares only a group or a master is offered, never joined.

Also: ID.2.

### REC-10 The identity rules are checked every day

Five rules say one thing is one thing, held in one place in the core:

- one MusicBrainz release: at most one record (REC-9);
- one MusicBrainz artist: at most one artist
  ([ART-1](artists-and-labels.md#art-1-one-artist-per-musicbrainz-id));
- one id never on two acts ([ART-2](artists-and-labels.md#art-2-an-id-on-two-acts-is-asked-about-once-per-id));
- a credit never names one artist twice;
- one song never twice at one place in a record (TRL-5).

A daily job checks them, and each record pass checks the records it touched. Health shows one group, Identity, with a row per rule
and its breaches, each opening its records or artists; diagnostics counts each rule's breaches a day, so a bug that starts making
duplicates shows as a rising number. The check only finds: REC-9, ART-1 and ART-2 say what is joined, offered or asked.

Why: on 2026-12-03, Health saw none of the duplicates. Its one duplicate finding lists the copies of one record, and two records
that should be one aren't copies.

Planned: 0.22.

- **Never:** a breach found only by looking at a card; a breach fixed by the check itself.

From: the owner, 2026-12-03 (night): "I want to know how prevalent this class of bug still is, in the broadest sense possible",
and "do we have any proper observability and health reporting for issues like this?"

Also: ID.1.

### REC-11 A record with no link is fingerprinted, and its release offered

A held record with no reference by id (none, or only a guess not confirmed) is fingerprinted by a job, while AcoustID is
connected: oldest first, one record at a time, its decoding declared as the analysis job's is. Each file's fingerprint
(Chromaprint, from the same decoding as the analysis) gets its MusicBrainz recordings from AcoustID, and the candidate is the
MusicBrainz release whose tracklist holds the record's recordings, by recording id; where several editions hold them, they rank
digital, then CD, then vinyl (TRL-5). Health offers it with what pairs: "Looks like *Symphonies 5 & 6* (its label, year and
format): 9 of 9 tracks by recording. Link?" Link, by an administrator, makes the reference, confirmed, and the record's read
begins (TRL-4): its works, credits (CRD-1), performers, covers and genres. Not this one is remembered for the record and that
candidate. A record is fingerprinted at most once a month unless it's asked for again. AcoustID and MusicBrainz are asked
through their turns (SRC-2), and this job asks each at most once every two seconds.

Why: on 2026-12-03, 317 of 3,538 held records (9%) had no link by id, and so none of what comes by id: works and composers,
credits and performers, the Cover Art Archive's covers, artists' pictures, related artists and Discover.

Planned: 0.22.

- **Given:** Blomstedt's "Symphonies 5 & 6", "Tabula Rasa" and Pichon's "Matthäus-Passion", none linked.
- **When:** the job reaches them.
- **Then:** each has a candidate in Health, linked only on a tap.
- **Never:** a link made by itself; a candidate from names; a partial pairing offered as whole (it says "7 of 9", and what's
  missing); a fingerprint a page waits on.

From: [decision 0110](../../decisions/0110-linked-by-id-is-named-by-it.md) (never by name alone: a fingerprint or a tracklist
proposes, a person links); the owner, 2026-12-03: "0.20 step 1, with name offer".

Also: BR.1.

### REC-12 Where no fingerprint answers, a tracklist proposes

A record with no link that AcoustID knows nothing of is looked for in MusicBrainz's release search by its title and credit, as a
job; the names only find candidates. A candidate is offered only where its tracklist pairs every file by title and length (the
pairing MTC-1 uses), with the pairing shown. Otherwise nothing is offered, and Health keeps "References missing".

Planned: 0.22.

- **Never:** a candidate offered on names alone; a guess counted as a link before it's confirmed.

From: [decision 0110](../../decisions/0110-linked-by-id-is-named-by-it.md); the owner, 2026-12-03: "0.20 step 1, with name
offer".

Also: BR.2.

### REC-13 An outside album the house has by its names opens as that record

A row of a source's list (Beyond, an artist's or a label's list, Discover) that no reference ties to a record is one album with a
record the house has when:
- the artist's key is the same (ART-4: every Various Artists spelling is one key);
- the title is the same, folded (case, punctuation and spacing aside);
- the record holds no reference that contradicts the row's;
- the name is one album's among the artist's own (two albums of one name stay two).

Such a row says it's in the library, and opening it joins that record rather than making one. A record not had is never joined so.
A row of the house's names whose artist the house holds under no such key stays a row of its own (REC-14).

An upgrade step joins each record not had that this rule would have joined at its opening into the held record, keeping the held
record's id (REC-3), its references following.

Why: this rule is built, but it keys the artist by spelling alone, so a source's "Various" missed the house's "Various
Artists". The upgrade step mends the records that miss made: on 2026-12-11, "Outro Tempo" was two records, 902 held and 19192
made by an open.

Planned: 0.21 (the Various Artists key and the step; the rest is built).

- **Given:** "Outro Tempo" as record 902, held, and record 19192, not had, made from Discogs' master under "Various".
- **When:** the upgrade step runs.
- **Then:** one record, 902, holding Discogs' master; 19192 answers by 902.
- **Given:** "III" held by Moderat; Lindstrøm & Prins Thomas's "III" in a source's list.
- **Then:** two albums: the artists differ.
- **Never:** a held record joined into a record not had; a join by title alone; a join across a contradicting reference.

From: [decision 0100](../../decisions/0100-cratarrs-own-records-artists-labels.md); the owner, 2026-12-11: duplicates merged by a
data step.

Also: F11.2, F2.8, Z6, Y1, RG4.

### REC-14 An outside album credited to part of a held record's credit

A source can credit an album to one of its artists, or a compilation to its headline act, where
the house's files name the whole credit. Such a row is one album with the held record of the same title when any of the row's
artists is on the record's credit (as [LBL-1](artists-and-labels.md#lbl-1-a-labels-page-shows-an-album-once) reads a
credit as a set of artists), or the record is Various Artists' and its tracks credit the row's artist; nothing contradicts it by
reference; and the name is one album's among that artist's. It's offered in Health ("Looks like one album"), never joined by
itself, as names only ever are (REC-9).

Why: on 2026-12-11, four albums the house has were also records not had under part of their credit, none of them sharing an id
with the held one.

Planned: later.

- **Given:** "Fair Exchange No Robbery" held by "Boldy James and Nicholas Craven"; a record not had of it by "Nicholas Craven".
- **Then:** offered as one album.
- **Given:** "Perspeeks" held by "Various Artists"; a record not had of it by "Kettel".
- **Then:** offered as one album where the held record's tracks credit Kettel; two albums otherwise.
- **Given:** "Lagniappe Sessions" held by Dungen; Sven Wunder's "Lagniappe Sessions" in a source's list.
- **Then:** two albums: no artist in common.
- **Never:** a join applied by itself; a join by a shared artist across different titles.
- **Given:** "Saul Williams meets Carlos Niño & Friends at TreePeople" held, and a record not had of it holding the same Discogs
  master.
- **Then:** REC-9's offer, by the id; not this rule's.

From: the owner, 2026-12-11, by question: any artist of the credit, offered only.

### REC-15 Every list shows a record as one row, which plays its Bandcamp preview

Every list of records (the Library, an artist's and a label's lists, search's rows Beyond included, Discover, Spotify's
missing, Requests, Health) shows each record as the one record row the server builds. A row carries the record's values,
its state line and its links. It carries no actions or sections: those are the record's sheet's (REC-8). Its first link is
the Bandcamp album page it plays as a preview (BC-5), for a record not had. That is a page Cratarr already holds (its own
reference, BC-2's links, a web search's checked hit, BC-8), shown through the one Bandcamp gate. The gate shows none while
Bandcamp is switched off (BC-4), and none for a page of which no track could be heard. The gate reads a whole list's pages
at once. A list never looks a page up: a record with none has no preview on its row.

Why: on 2026-12-11, a label page's rows played no Bandcamp preview: 41 records not had on 35 labels had a known page.
Search's Beyond rows had none either. Each list had grown its own row type, and the one row the server could build was used
by none in production. Its rule said a row carries no links, citing a finding about something else; the owner's rule was
"links in the rows".

Planned: 0.22.

- **Given:** a label's "Not in your library", one of its records holding a Bandcamp album page whose tracks play.
- **When:** the label's page opens.
- **Then:** that row shows the play mark and plays the preview, as the artist's list and Discover's cards do.
- **Given:** the same, with Bandcamp switched off.
- **Then:** no play mark on the row.
- **Given:** a record had, holding a Bandcamp page.
- **Then:** it plays the house's files (its own files first); the page is the record's, not its preview.
- **Never:** a list's own record row; a row's actions or sections; a page shown past the gate; a Bandcamp page looked up
  to fill a list.

From: the owner, 2026-12-11, by question: rows may carry links, the Bandcamp preview first, through its one gate; every
list onto the one row, the lists missing it first; for 0.20.

Also: RV5.

## Copies

### CPY-1 A track is the record's track

A track's id belongs to the record's track, whichever copy plays: playlists, plays, stars and every other reference point at it.
A copy (in Music, in someone's own music, an Incoming upgrade) is only files of the record. The id survives Keep, Move,
renames and tag fixes; Replace hands the record's track a new file and keeps the id. A path only says where a file is now.

From: [decision 0101](../../decisions/0101-own-music-one-track-id-library-on-the-device.md) (point 11, amended 2026-11-04).

### CPY-2 The same record is the same tracks

Two folders are copies of one record only when their tracklists match. A deluxe edition with bonus tracks is a record of its
own, and a track new to the record parts two copies, of one release too. One exception: a folder carrying a record's exact
MusicBrainz release id joins it at once, even with tracks still missing; without that id it waits for its last file.

From: [decision 0101](../../decisions/0101-own-music-one-track-id-library-on-the-device.md) (amended 2026-11-04 and
2026-11-07).

### CPY-3 The best copy plays

The best quality among the kept libraries the viewer has switched on plays. The viewer's own music counts as any kept library.
A whole copy plays before one short of tracks, whatever its quality. A copy in a library switched off never plays, and an
Incoming copy of a kept record never plays by itself (nobody has checked it): it plays once added, or when it's the only copy.

"Play from" starts a new queue of the record from another copy, once: nothing is remembered, and the next Play is the best copy
again. So Kodi hears what an account hears, unless that account's own music holds the better copy or a library is off for
it.

From: [decision 0101](../../decisions/0101-own-music-one-track-id-library-on-the-device.md) (amended 2026-11-06 and
2026-11-07).

### CPY-4 Each copy is its own files

Delete names the copy ("Delete from Music", "Delete from Your music"), and the record stays while one copy is left. Replace is
refused for a copy short of tracks. A file takes the track it is by its name and length, never by its place in the folder.

From: [decision 0101](../../decisions/0101-own-music-one-track-id-library-on-the-device.md) (amended 2026-11-04 and
2026-11-07).

### CPY-5 A record shows once, with its libraries' dots

In lists a record shows once. A dot names each library holding a copy other than home (the first kept library in the
libraries' order): every other kept library, and every Incoming one. A server of one library shows none.

From: [decision 0101](../../decisions/0101-own-music-one-track-id-library-on-the-device.md) (amended 2026-11-06).

### CPY-6 Who sets a record's facts

A record goes by a main library where it's in one, and a person's own copy never changes what others see. A record in a main
library or Incoming is the administrators' to edit; one only in people's own music is its first copy's owner's.

From: [decision 0101](../../decisions/0101-own-music-one-track-id-library-on-the-device.md) (amended 2026-11-07).

### CPY-7 Find a better copy for a record

Find a better copy is in the record's menu, beside the track's own. Where the flaw check has flagged tracks of the record
(HLT-1), it looks for those tracks alone; otherwise for the whole record, lossless first. It fetches through Soulseek only the
tracks it looks for, as a request fetches only a record's missing or refused tracks.

Each file it finds passes the gate, as any file coming in does, or is not placed. A placed file takes the old track's id, as
Replace does (INC-4), so plays, stars and playlist lines follow; the file it replaces goes to the trash, and Undo puts it back.
Tracks it found nothing for keep their files.

Who may ask it is who may change the copy (CPY-6): an administrator for a copy in a main library or Incoming, a person for
a copy in their own music.

Planned: later (0.18's polish and outside services), with the Soulseek fetching of only the missing or refused tracks it uses.

- **Never:** a file placed that the gate refused; an unflagged track replaced while the record has flagged ones; a track's id
  lost to a new file; a copy left short of a track it had.

From: [0.20](../../versions/0.20.md) (the owner, 2026-12-06, moved from 0.19 on 2026-12-07): a held MP3 record whose 7 of 14
tracks end in a pop, which the flaw check names exactly; [decision
0101](../../decisions/0101-own-music-one-track-id-library-on-the-device.md) (a single track's better copy hands its id over);
[decision 0013](../../decisions/0013-keep-and-replace.md).

### CPY-8 Adding or moving a copy never interrupts it

Adding a record to a library, moving its copy (Keep, Move) or replacing a copy never interrupts it. What plays from it goes on:
the same track, from where it was, from its new file. Its tracks keep their ids (CPY-1), so the player and every Play On
device go on by the same id and are never stopped for it. The served library is told the moved files at once, the old and the
new, and reads them in the same step; it never waits for the next folder pass. The record's page and its panel stay open on
the record: an added or moved copy is not a record gone. A track whose stream breaks because its file moved reopens at its
position from the new file.

Why: on 2026-12-11, adding "Earth Is Begging" to Music while it played stopped the player for over two minutes, and the panel
showed nothing playing. The move stopped the player first and waited, up to three minutes, for the library to know the moved
files: a step kept from when an outside server gave moved files new ids (decision 0013). The library was told only by the next
folder pass, and the page took the added record for one gone.

Planned: 0.20.x.

- **Given:** "Earth Is Begging" in Incoming, its third track playing at 1:10, its page open in the panel.
- **When:** it is added to Music.
- **Then:** the third track plays on without a stop, from the file in Music; the panel stays on the record, now in Music.
- **Given:** the same record playing on a Play On device.
- **When:** it is moved to another main library.
- **Then:** the device plays on; it is never stopped or told a new track.
- **Given:** a track whose stream breaks as its file moves.
- **Then:** it reopens from the new file at its position.
- **Never:** a player stopped for a move of Cratarr's own files; the library waiting for a pass to know a move; a panel closed
  by an add or a move.

From: the owner, 2026-12-11, by question: adding or moving never interrupts a record; the library told the moved files at
once; the panel stays on the record; the stop-and-wait dropped for Cratarr's own library; 0.20.x, after the move.

Also: CPY-1, INC-3, INC-4.

## Matching

### MTC-1 A folder is matched by its tracklist

A folder is matched when its files are read: once, or over its first day where it arrives file by file. Its tracklist must
match the record's: as many tracks, each one's length within 2 seconds, its title the same by the loose key, a guest in a title
counting as a guest ("Embrace (feat. X)" matches "Embrace", not "Embrace (feat. Y)"). With that, the same MusicBrainz release is
the same record and two different releases are two; without a release on either side, the same album artist and title is the
same record. Anything else is a record of its own.

From: [decision 0101](../../decisions/0101-own-music-one-track-id-library-on-the-device.md) (amended 2026-11-04), [decision
0100](../../decisions/0100-cratarrs-own-records-artists-labels.md) (point 4). How:
[explained](../../explanation/records-and-copies.md#the-same-record).

### MTC-2 A copy takes the record's track ids

A copy's files go to the record's tracks one by one through the same match, and the ids the files held retire for good. A taken id
never comes back to a file; `track_moved` keeps what it became, so its plays, stars, playlist lines, an Undo from before and an
old id in a queue all follow it. A take has no Undo.

From: [decision 0101](../../decisions/0101-own-music-one-track-id-library-on-the-device.md) (amended 2026-11-04). How:
[explained](../../explanation/records-and-copies.md#the-same-record).

### MTC-3 A folder arriving file by file joins the record held

A folder short of the record it will become is a record of its own while it arrives. A record less than a day old, alone in one
folder, sharing no track with anything, is held against the others and joins where it matches; older records never merge. A
folder carrying a record's exact MusicBrainz release id joins at once (CPY-2), each file taking the track it is by name and
length; two tracks alike, or a track the record doesn't list, keep it waiting for its last file.

From: [decision 0101](../../decisions/0101-own-music-one-track-id-library-on-the-device.md) (amended 2026-11-06 and 2026-11-07).
How: [explained](../../explanation/records-and-copies.md#a-folder-of-the-very-same-release).

### MTC-4 Who keeps the record goes by kind

When copies of one record part (a track new to one of them), the record, its id and what points at it stay with a main
library's copy, then someone's own music, then Incoming; between copies of one kind, the one with more tracks, the first on an
equal count. The other copy is matched again as a new folder. A file gone a while, a copy not read, or one an album action is
moving splits nothing.

From: [decision 0101](../../decisions/0101-own-music-one-track-id-library-on-the-device.md) (amended 2026-11-06). How:
[explained](../../explanation/records-and-copies.md#the-same-record).

### MTC-5 A gone file is found by its own facts first, never by a guess

A file looked for after it went is found first by its size, modified time and length, which a move keeps, then by tags and
names. Where two could fit, nothing is chosen. A library's folder has an id for life: a rename or a moved mount keeps its
switches, and a library out of use waits, however long, until other files are found at its path.

From: [decision 0101](../../decisions/0101-own-music-one-track-id-library-on-the-device.md) (amended 2026-11-07). How:
[explained](../../explanation/records-and-copies.md#where-things-stand-when-a-library-changes-place).

### MTC-6 What no rule could pair is named by hand

Health lists, for administrators, what Cratarr knows and has no file for: libraries out of use, tracks whose files are gone, and
retired tracks holding plays, stars or ratings, each with where it lay and since when. Nothing there is forgotten by itself. An
administrator can name the track a file is now; it goes as a take does (MTC-2), for good.

From: [decision 0101](../../decisions/0101-own-music-one-track-id-library-on-the-device.md) (amended 2026-11-07). How:
[explained](../../explanation/records-and-copies.md#missing-music).

### MTC-7 A copy in another library joins its release's record

A folder arriving in any library that names a release a live record already holds, by the MusicBrainz release id in its files or
by the record's confirmed reference, becomes a copy of that record (CPY-2, MTC-3), whichever library holds the first copy.
Health's "in two libraries at once" then lists it, as it lists every second copy.

Why: on 2026-12-03, most of the ten albums held as two records (REC-9) were a copy in a second library, mostly Lidarr's, made a
record of its own.

Planned: 0.22.

- **Given:** Covert Coup held in one library, and the same release arriving in Lidarr's library later.
- **Then:** one record with two copies.
- **Never:** a new record for a release a live record already holds.

From: [decision 0101](../../decisions/0101-own-music-one-track-id-library-on-the-device.md) (copies); the owner, 2026-12-03
(night).

Also: ID.3.

### MTC-8 A file that names no album or no artist is gathered by its folder

A file Cratarr did not place, naming no album (no ALBUM, or a site's stamp alone, WM.16) or no artist (no ARTIST, ALBUMARTIST
or MusicBrainz artist id), and no MusicBrainz album id, is gathered by its own folder in its library, never by its tags: two
such folders are never one record by what they leave out. A folder named for a disc ("CD 1", "Disc 2", "Disk 3", as Soulseek's
search reads them) is gathered with its sibling disc folders by their parent; once Cratarr writes the record's tags, its tags
gather it. Such a file has no vote where its folder's other files name an album: it joins theirs, and never wins a tie. A
record two such folders were glued into parts: the folder with more tracks keeps the record, its id and what points at it (the
first by path on an equal count, as MTC-4), and the other becomes a record with the next number never used. Every track keeps
its id, and its plays, hearts and playlist lines with it. A file naming an album and an artist, or a MusicBrainz album id, is
gathered as before, so one album over disc folders stays one record; a copy Cratarr placed, by its placing folder (COU.17).
Nothing is written.

Why: on 2026-12-18 "[Unknown Album]" held 29 tracks of two records in Soulseek's library, Burgundy Grapes' "Lagero" and a
recording of Debussy's Préludes on two discs, neither with a tag: every untagged file of a library was one group.

- **Given:** "Band A/Record A/" and "Band B/Record B/CD 1/" and ".../CD 2/", no tags, nothing placed.
- **Then:** two records: Record A, and Record B's two discs.
- **Given:** two folders whose files say ALBUM "Greatest Hits" and name no artist.
- **Then:** two records.
- **Given:** one file with no tags among a folder's files naming "Record C" by "Band C".
- **Then:** one record, "Record C", with every file of the folder.
- **Given:** a record glued from a folder of 24 tracks and one of 5.
- **Then:** the 24 keep it, and its id; the 5 are a new record, their tracks on their ids.
- **Never:** a file, tag or name written; a record whose files name an album and an artist gathered otherwise; a record or
  track id reused.

From: the owner, 2026-12-18 (by question: disc folders by their parent; a file naming no artist by its folder too).

## Incoming

### INC-1 Incoming is a library's setting, one per fetcher

Each fetcher (Lidarr, Soulseek, uploads) has an Incoming folder of its own, and only Incoming's records are new. The fetcher
stops watching what leaves its Incoming (Keep, Move, a delete there); Undo asks it to watch again. A delete in a main library
leaves Lidarr alone.

From: [decision 0096](../../decisions/0096-libraries-equal.md) (points 3 and 4), [decision
0101](../../decisions/0101-own-music-one-track-id-library-on-the-device.md) (points 5 and 10).

### INC-2 An Incoming copy stands against the kept copy

An Incoming copy of a record already kept says whether it's better than the kept copy that plays for most, and why: a whole
copy before one short of tracks, then quality. The badge says "Upgrade" where it's better, else names the kept copy's library.
A copy whose tracklist differs is another record ("Music has another edition"), with no action. An Incoming copy never plays by
itself (CPY-3).

From: [decision 0096](../../decisions/0096-libraries-equal.md) (point 4), [decision
0101](../../decisions/0101-own-music-one-track-id-library-on-the-device.md) (amended 2026-11-06). How:
[explained](../../explanation/records-and-copies.md#on-the-page).

### INC-3 Keep moves a record into a main library, by that library's rules

Keep moves an Incoming record into a main library: Incoming's default target, the requester's own music for a user's request,
changeable at each Keep. It takes the target's naming template and quality limit: lossless files above the limit are converted
to FLAC at it, and lossy files are never touched. Move between main libraries does the same. Each is one plan and one Undo
(WRT-1, WRT-2).

A file that turns out damaged while it's converted, a FLAC with sound missing among them, stops the Keep before anything is
moved. The record then waits in Incoming, whole, while a good copy of that track is looked for on Soulseek, and its row says which
track it is and that. The copy is found by the file's own names and length, and heard as every fetched track is (AID-1); the best is
taken without another tick, as the Keep was the yes to it, and the next one where it fails. In the damaged file's place, it lets the
Keep begin again by itself, and everything goes in at once. A record with two damaged tracks waits twice: the Keep meets the second
only once the first is mended. Cancel conversion takes the wish back.

- **Never:** a record in a main library with that track missing or damaged; a good copy put in after the wish was taken back.

Where no copy can be looked for (Soulseek not set up or switched off; a Replace, whose record has a copy in a main library already),
the page says which track it is, that it's damaged, and that nothing was moved. What the decoder said goes to the log.

From: [decision 0096](../../decisions/0096-libraries-equal.md) (point 4, amended 2026-11-02), [decision
0101](../../decisions/0101-own-music-one-track-id-library-on-the-device.md) (point 2), [decision
0013](../../decisions/0013-keep-and-replace.md) (amended 2026-12-26).

### INC-4 Replace swaps two copies of one record, keeping every track

Replace is offered where an Incoming copy is better than the record's copy in a main library. Each new file takes the old track's
id, so plays, stars and playlist lines follow; the old copy goes to the trash. It's refused when an old track has no match in the
new copy, which is also how a copy short of tracks is refused. It can only replace a copy in a main library, only where a copy
is there, and not while the copy is being converted. A Replace carries the sheet it was asked from, and is refused when the
album changed since. A missing year is asked for, then the Replace goes on; while the main library's layout is still being
learnt, the Replace waits in the queue. One whose new files don't fit is refused before anything is touched, saying how much more
room is needed, as Keep and Save to are (CPY-8).

From: [decision 0013](../../decisions/0013-keep-and-replace.md), [decision
0101](../../decisions/0101-own-music-one-track-id-library-on-the-device.md) (amended 2026-11-07).

### INC-5 An arrival's refused search is asked again after its wait

A record arriving in Incoming with no sure reference is searched by its names, MusicBrainz and Discogs each once. A source that
refuses (asks Cratarr to wait, or is out of reach) keeps that refusal for the record, and the other source is asked all the same.
The refused search is asked again once its wait has passed (a minute, doubling with each refusal, a day at most), with no new
build and no restart, as long as the record is still in Incoming. A source switched off is no refusal.

Why: on 0.18.8 a MusicBrainz pause of one second failed the whole search, Discogs' too, and nothing asked again until the next
restart, when every unsearched arrival asked at once (the audit of 0.18.8, 2026-12-03).

- **Never:** one source's refusal skipping the other; a refused arrival asked again before its wait; an arrival gone from
  Incoming asked again.

Also: S2.3, S2.5 (the plan's scenarios).

## Tracklists

### TRL-1 Agreeing sources are one list, disagreeing ones are versions

Sources whose tracklists agree make one list, with every source named. Sources that disagree are versions, none chosen: the
record's page shows each with its sources and its track count, and an administrator may pick one. The order sources are asked
in says only who's asked first, never whose answer wins (SRC-4); a busy or failing source is passed over and asked again later,
and its silence is never an answer.

From: [decision 0105](../../decisions/0105-no-source-ranks-above-another.md) (points 1 and 2).

### TRL-2 A record had shows its files' list

The hand wins, then the files, then the services as equals. A record that's had shows its files' tracklist; no source's list
counts for it until an administrator picks one.

Planned: 0.22: its order comes from its release linked by id, without a pick, where that release pairs every file (TRL-5).

From: [decision 0105](../../decisions/0105-no-source-ranks-above-another.md) (point 3).

### TRL-3 A list not the files' names its sources

A tracklist is the files' by default, and unmarked. Any other list names its sources, every agreeing one. So a record not had is
always marked, and a record had only after a pick.

From: [decision 0105](../../decisions/0105-no-source-ranks-above-another.md) (point 4).

### TRL-4 A held record's linked list is read

A held record whose files name a MusicBrainz release with no tracklist kept has that list read, as a job, through MusicBrainz's
turn (SRC-2): on a record's own events first, the rest as backfill. A record whose files name a release that isn't its reference
yet gets it as one, and is read too. TRL-5's pairing needs the list where recording ids are missing, and so do editions.

Why: on 2026-12-03, 2,625 of 3,520 held records named a release in their files, and only 144 had its tracklist kept: the
scheduled read took only records not had, and a held record's list was read only when someone opened it.

Planned: 0.22.

- **Never:** a page's read that asks MusicBrainz; a list read by name.

From: the owner, 2026-12-03 (night): "apparently we also have MusicBrainz releases in tags that we haven't read yet".

Also: ID.5.

### TRL-5 One rule numbers a record's tracks

A held record whose order comes from its files (no list picked by hand) takes its order from a release linked by id, where that
release's tracks pair with every file: by MusicBrainz recording id, else by title and length against a kept list. The order is
kept as the record's places, without asking, each change an Activity line with its Undo; nothing is written to the files.

- **Which list:** the best release linked by id: digital, then CD, then vinyl or cassette.
- **Discs:** one list numbered 1 to N, unless a CD edition in the release group really has two discs or more and one list would
  be longer than one CD holds (over 80 minutes). Vinyl's sides and LPs are never discs.

Renumber, which writes numbers into the files on an administrator's yes (WRT-1), numbers by the same rule: one rule, two users.

Why: on 2026-12-03, 38 records had two different songs on one number, all without disc tags, their numbering starting again on
each disc or each side of the vinyl.

Planned: 0.22.

- **Given:** The Doors' "Strange Days", a vinyl rip numbered 1 to 5 on each side, one disc on MusicBrainz; a two-CD set of two
  35-minute discs; a two-CD set of two 60-minute discs; Cypress Hill's "IV", whose Discogs list reads its vinyl sides as four
  discs.
- **Then:** "Strange Days" reads 1 to 10; the first set is one list, 1 to N; the second keeps disc 1 and disc 2; "IV" never has
  four discs.
- **Never:** a name search's guess ordering a record; a list that doesn't pair every file; a list or numbers set by hand
  overridden (the hand, then the id, then the files).

From: [decision 0110](../../decisions/0110-linked-by-id-is-named-by-it.md); the owner, 2026-12-03 (night): "Overriding files
without asking is fine if linked by ID is named by it"; "digital releases first, … CD, and lacking that, … vinyl track ordering.
But … I don't follow the discs that vinyl has, because it's always a digitalization anyway … if one list would become too long
and the release really does have multiple disks, then I use multiple disks"; on too long: "longer than one CD can hold is a good
one".

Also: ID.4.

### TRL-6 A record with no tracklist says every source and the next ask

A record not had whose list could not be read says so naming every counting source, in counting order: each one's reason, one
it has no reference for included ("Discogs: no reference"), and for a source that did not answer, when it is asked again.

Why: Leaf's Rob Ellis "Music for the Home" said only "MusicBrainz didn't answer": nothing of Discogs, nor that MusicBrainz is
asked again, nor when.

Planned: 0.22.

- **Never:** a counting source left unnamed; "didn't answer" without its next ask.

From: the owner, 2026-12-03 (evening).

## Writing into files

### WRT-1 One way to change files

Every change to the library's files is a plan: for each file, what changes, why, from which source, and what it held before.
Nothing is written without an administrator's yes to the plan: the tap that is the action (Keep, Replace, Renumber, an Edit
sheet's Save that writes files) or the tap on what's offered (Health's Fix, Write). It's applied one way: one album at a time,
one run at a time under a single lock, each file read again just before it's written, and one that changed since it was planned
set aside rather than written.

From: [decision 0092](../../decisions/0092-one-way-to-change-files.md).

### WRT-2 Recorded once, undone in one step

A run is one journal entry holding each file's before, kept as long as the trash keeps what it holds. One Undo per run, and per
album within it where the page offers that.

From: [decision 0092](../../decisions/0092-one-way-to-change-files.md).

### WRT-3 What Cratarr knows better is shown, not written

A name linked by id (NM-1), a year or title set by hand: these show from Cratarr's stored facts, and the files keep their own tags
until an administrator writes them through WRT-1.

From: [decision 0110](../../decisions/0110-linked-by-id-is-named-by-it.md),
[decision 0105](../../decisions/0105-no-source-ranks-above-another.md) (point 6).

## History

The rules above came from these, kept as they were:

- [Decision 0100](../../decisions/0100-cratarrs-own-records-artists-labels.md) and its amendment of 2026-11-18. Its
  "reference that counts" (MusicBrainz, then Discogs, then Bandcamp) gave way to 0105: no source's list wins by its order.
- [Decision 0101](../../decisions/0101-own-music-one-track-id-library-on-the-device.md): point 11 and its amendments of
  2026-11-04, 2026-11-06 (stored picks go) and 2026-11-07.
- [Decision 0105](../../decisions/0105-no-source-ranks-above-another.md), points 1 to 4 and 6.
- [Decision 0096](../../decisions/0096-libraries-equal.md), points 3 and 4 and its quality-limit amendment.
- [Decision 0013](../../decisions/0013-keep-and-replace.md): Keep and Replace. Its verdicts by folder name (new, upgrade,
  duplicate) gave way in 0.17 to a copy standing against the kept copy (INC-2); its one Music folder and CD format to 0096.
- [Decision 0092](../../decisions/0092-one-way-to-change-files.md), and how each writer moved onto it:
  [the writers onto one path](../../explanation/writers-onto-0092.md).
- [Decision 0110](../../decisions/0110-linked-by-id-is-named-by-it.md), and the owner's amendment of VR01 on 2026-12-03:
  "Overriding files without asking is fine if linked by ID is named by it".
- The plan's scenarios SCENARIOS-WU (2) (WU.1, WU.2, WU.4, WU.5) of 2026-12-02, as the owner decided them that
  evening; it replaced SCENARIOS-WU (1).
- The plan's scenarios SCENARIOS-ID (ID.1 to ID.5) and SCENARIOS-BR (BR.1, BR.2) of 2026-12-03, as the owner
  decided them that night and morning.
