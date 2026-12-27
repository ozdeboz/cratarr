# Artists and labels

The living specification of artists' and labels' identity, credits, relations and pages: what Cratarr does now, one rule at a
time. A rule cites the decision it comes from; a rule not built yet carries its target version ("Planned: 0.20") until it ships.

Not written yet: this area's other rules (artists' relations among them) move here from the decisions and the plan's
scenarios, area by area.

## Artists

An artist is Cratarr's own, with a MusicBrainz id where it has one; its name is that id's (MB-2), and a name set by hand wins.

### ART-1 One artist per MusicBrainz id

Two artists holding one MusicBrainz artist id are one artist: they're joined without asking, with an Activity line and an Undo,
and a credit that named both ("Curren$y & Curren$y") names one. Artists whose names differ only in punctuation or case ("Q-Tip"
and "Q Tip", "Loyle Carner" and "Loyle-Carner") and share no id are offered in Health as one, never joined by themselves.

Why: on 2026-12-03, two artists were two rows each under one MusicBrainz id (Curren$y; YIN YIN and YĪN YĪN), and 14 pairs differed
only in punctuation.

Planned: 0.22.

- **Given:** Curren$y as two artists holding one MusicBrainz id, one of them on Home's Artists to explore.
- **When:** the identity check runs ([REC-10](records-and-copies.md#rec-10-the-identity-rules-are-checked-every-day)).
- **Then:** one Curren$y, with both artists' records, and an Undo in Activity.
- **Never:** a join by name applied by itself; a split made by hand undone by a join.

From: [decision 0110](../../decisions/0110-linked-by-id-is-named-by-it.md); the owner, 2026-12-03 (night): what is certain by id
is joined by itself ("Join by itself").

Also: ID.2 (the plan's scenarios).

### ART-2 An id on two acts is asked about, once per id

Where one MusicBrainz artist id is on two different acts (a duo and one of its members, as Holden & Zimpel and James Holden),
Health asks which act the id belongs to, and the answer is kept for that id. Until it's answered, neither act's page uses that id
to gather the other's records.

Why: on 2026-12-03, four MusicBrainz ids were on two acts or more, most likely a member's id taken from the files' tags on a joint
credit.

Planned: 0.22.

- **Never:** an id moved by a rule; one act's records shown under the other through the id they share.

From: the owner, 2026-12-03 (night): "Ask me per id".

Also: ID.2.

### ART-3 A bare artist's one exact namesake is offered

An artist with no MusicBrainz id, none of whose records can be linked (REC-11 and REC-12 found nothing, or their offers were
turned down), is looked up as a job in MusicBrainz's artist search by its exact name. Only where exactly one MusicBrainz artist
has exactly that name is it offered in Health, with MusicBrainz's own description of it: "Raphaël Pichon: 'French conductor and
counter-tenor'. Link?" Link gives the artist that id, and with it its picture candidates
([decision 0107](../../decisions/0107-pictures-are-facts-with-one-picker.md)), relations and Discover. Not this one is
remembered. This is the one lookup by name in these rules, and it's only ever offered.

Planned: 0.22.

- **Given:** Raphaël Pichon, an artist with no id, whose records aren't linked.
- **When:** the job runs.
- **Then:** Health offers the one MusicBrainz artist of that name, linked only on a tap.
- **Never:** a folded, prefix or best-scoring name taken for a match; two namesakes offered as one; a joined credit ("A, B & C")
  searched as one artist; an offer for an artist whose record can still be linked (the record's credits give the id, which is
  surer).

From: [decision 0110](../../decisions/0110-linked-by-id-is-named-by-it.md) (names last, and only offered); the owner, 2026-12-03:
"0.20 step 1, with name offer", offered only for a single exact match.

Also: BR.3.

### ART-5 An artist is linked by the records the house has

An artist here by name alone is given the MusicBrainz and the Discogs id that the credits of a record in the house give that name:
the record is tied to its release, and the release names its artists by id. Only where one artist here bears the name, the artist
holds no id at that source, no one else holds the id, and all such records give the name one id. It's looked at when the artist's
page is opened, before anything is asked, and once a day for every artist. Nothing outside is asked for it, so it works while
MusicBrainz is busy; what follows (relations, members, pictures, lists) is read by the ids.

Why: on 2026-12-26, New Order's page had no members: known by name alone since November, from a track on two compilations, though
both compilations' releases name them by their ids, and MusicBrainz was too busy to say who the name is. On that library 211
artists were named so by Discogs' credits and 67 by MusicBrainz'; no two records named one artist twice.

- **Given:** an artist on one track of a compilation in the house, its MusicBrainz and Discogs releases crediting them by id;
  MusicBrainz knowing nothing, or busy.
- **When:** the artist's page is opened.
- **Then:** the artist holds both ids, and is read by them.
- **Never:** an id from a record not in the house, whose credit was read by the name in the first place, or from a release a search
  guessed; an id where two artists here bear the name, or where the records name two; an id moved from another artist, or a second
  one beside an artist's own; Various Artists linked.

From: the owner, 2026-12-26 ("All now", to the fix as proposed). It is what ART-3 calls surer: "the record's credits give the id".

### ART-4 Various Artists is one artist, however a source spells it

"Various Artists", "Various", "VA" and "Verschiedene Interpreten" are one artist, Various Artists, wherever Cratarr compares
artists: its one artist key gives them one key. This is the fixed list the rules already read as Various Artists, not a fold of
names, so ART-1's "never joined by name" still holds for every other artist. An upgrade step joins any artist of another
spelling into Various Artists, its credits following, with an Activity line. Records that are one album only through it join
as [REC-13](records-and-copies.md#rec-13-an-outside-album-the-house-has-by-its-names-opens-as-that-record) says.

Why: on 2026-12-11, Discogs credited "Outro Tempo" to "Various", and the library credits it to "Various Artists". Cratarr held two
Various artists, "Various Artists" on 153 records and "Various" on 5. Opening Discogs' row made a second record, and Search's
Beyond list and that record's page said "Not in your library" for an album the house has.

Planned: 0.21.

- **Given:** "Outro Tempo" held, credited to "Various Artists"; Discogs' master of it, credited to "Various".
- **When:** Beyond lists Discogs' row, and the row is opened.
- **Then:** the row says it's in the library, and opens the held record.
- **Given:** the artist "Various" on 5 records, beside "Various Artists".
- **When:** the upgrade step runs.
- **Then:** one Various Artists, credited on all of those records.
- **Never:** another name read as Various Artists by a fold, a prefix or a likeness; Various Artists' page asking a list of
  any source (it has none).

From: the owner, 2026-12-11: one artist by the artist key, with a data step; for 0.20.

## Credits

Who a record and its tracks are by. The credit is printed by one rule wherever it shows.

### CRD-1 A record linked to a release is credited as the release credits it

A record had whose files name a MusicBrainz release by id, with no credit set by hand, is credited as that release credits it:
each artist by their MusicBrainz id, with the release's join phrases. The files' credit is kept as the files', for Reset. Each
change is an Activity line with its Undo, and nothing is written to the files. The hand wins, then the id, then the files.

Why: Lidarr writes only the artist it follows into the album-artist tag, so "The Great Escape" by Larry June & The Alchemist
showed as Larry June's alone. A sample of 375 of the 2,620 records naming a release (2026-12-03) put about 28 records library-wide
in that case (95% range 11 to 71).

Planned: 0.22.

- **Given:** "The Great Escape", whose files say "Larry June" and name a release MusicBrainz credits to "Larry June & The
  Alchemist".
- **When:** its record is read.
- **Then:** it's credited to both, each by id, and shows on both artists' pages and in their "More from" rows.
- **Never:** a credit or a split set by hand overridden; a classical release's performers made its main artists (CRD-3); a
  credit taken from a release group alone, or from a name search's guess.
- **Given:** "Transsektoral" (2012), whose files say "Barker & Baumecker" as album artist and "Barker" on every track, and
  name a release MusicBrainz credits to "Barker" & "Baumecker" (Andreas Baumecker), each by id; Discogs knows the pair as one
  act.
- **When:** its record is read.
- **Then:** it's credited to Barker and Andreas Baumecker, two artists by id joined by "&", shown "Barker & Baumecker"; Andreas
  Baumecker has a page of his own.
- **Never:** "Barker & Baumecker" made one artist from the files' text, nor the track tag's "Barker" shown a second time beside
  it ("Barker & Baumecker & Barker", the owner, 2026-12-20: "These are two different artists. Not a bundle.").

From: [decision 0110](../../decisions/0110-linked-by-id-is-named-by-it.md); the plan's "a release's artist credit gives each
artist their id" (0.20); the owner, 2026-12-03 (night), on "an album that's missing an artist".

Also: ID.6.

### CRD-2 A track's composer is its linked work's, else its file's

A track's composers are:

1. the composers of the MusicBrainz work it's linked to, by id;
2. else its file's composer tag (`composer`, ID3's `TCOM`), as the files spell it, matched to an artist as any files' spelling is
   (one artist of that key; otherwise an artist of that spelling, with no id);
3. else none.

A record's composers are its tracks'. Once MusicBrainz links a track's work, the work's composer wins and the files' spelling
gives way, with an Activity line. This holds for every record, classical or not.

Planned: later (Classical by its works).

- **Given:** "Tabula Rasa", not linked, every file saying `composer = Arvo Pärt`; "After Bach", whose tracks are linked to works
  by J.S. Bach and by Brad Mehldau.
- **Then:** "Tabula Rasa" is Arvo Pärt's, under his Works "by the files" (APG-4); "After Bach" keeps MusicBrainz's composers,
  whatever its files say.
- **Never:** the files' tag over a linked work's composer; a composer tag cut on ",", "&" or "/" into several composers (a split
  by hand may); a composer made a main artist of the record by this rule.

From: [decision 0110](../../decisions/0110-linked-by-id-is-named-by-it.md) (the files only where no link of that kind exists);
the owner, 2026-12-03: "Yes, files where no link".

Also: AR.6.

### CRD-3 A classical record names its performers, by id

A classical record whose MusicBrainz release credits performers by id (soloists, conductor, orchestra, ensemble) names them on its
line and card after the composer: soloists, then the conductor, then the orchestra, at most two names and "+n" ("Brahms ·
Kempff"). A performer with a MusicBrainz id is an artist, whose page lists the records they perform on (APG-1). Nothing is
written to the files. Finding a record by its performers is FIND-1 and FIND-2.

Why: on 2026-12-03, 185 of 227 classical records would go from no performer shown to their performers.

Planned: later (Classical by its works).

- **Never:** a performer taken from a name where MusicBrainz gives an id; a performer in the composer's place; a performer joined
  to a namesake by name; a name shown twice ("Johannes Brahms & Emil Gilels" in the album-artist tag, Gilels again as a
  performer).

From: [decision 0110](../../decisions/0110-linked-by-id-is-named-by-it.md); the owner, 2026-12-03: classical in 0.20, with the
other identity work.

Also: CW.1.

### CRD-4 A joined credit resolves once its record is linked

A record not linked whose credit is one string of several performers (eight names in one artist) keeps it until the record is
linked (REC-11, REC-12). Then its credit is the release's (CRD-1), its performers MusicBrainz's (CRD-3), and a classical record's
composer CRD-2's. The joined artist, crediting nothing any more, leaves the artist lists, and is kept for the record credit's
Reset.

Planned: 0.22.

- **Given:** a Matthäus-Passion whose album artist is its eight performers in one name.
- **When:** it's linked.
- **Then:** Pygmalion, the soloists and Raphaël Pichon are credited each by id, and the joined artist credits nothing.
- **Never:** a joined string cut on "," or "&" before a link; a split by hand overridden.

From: [decision 0110](../../decisions/0110-linked-by-id-is-named-by-it.md); the owner, 2026-12-03: "0.20 step 1, with name
offer".

Also: BR.4.

### CRD-5 A credit shows its artist's one name; a record's credits show as one list

A credit linked to an artist here, by id, shows that artist's one name wherever Cratarr names it: a record's line, a track's
line, the player and its notification, cards, rows, search, About's credits, what the Subsonic connection answers other apps,
and scrobbles. In a joint credit each linked artist shows their own name, the phrases between them ("&", "x", "feat.") as
credited. The release's own spelling of a linked artist ("credited as brassica", Discogs' "anv") shows only in the record's
About and its sources. A credit linked to no artist here keeps its stored name, without a source's namesake mark: Discogs'
"(n)" is kept to tell people apart, never shown.

A record's About section shows its credits as the server merges them (one role a line, every source's people merged by id, in
the one order), never one source's raw list. There a linked person shows with Cratarr's own number where two artists here share
the name, and a person not here as the source credits them on this record, else by the source's name without its mark. The
server writes every name shown; the page never shortens or rewrites one.

Why: on 2026-12-11, the About section of "Outro Tempo" printed Discogs' credits as Discogs keeps them, "Marco Bosco (4)" and
"Maria Rita (4)": the server already merged every source's credits by role, but no page showed that list. The same day,
"Brassica" played as "brassica", as two releases credit them, while the artist here is "Brassica".

Planned: 0.20.x.

- **Given:** the artist "Brassica" here, and a record whose files credit "brassica", linked to them.
- **When:** the record is shown and one of its tracks plays.
- **Then:** its line, its card, the player and its notification say "Brassica"; About's sources say it is credited as
  "brassica".
- **When:** a Subsonic app asks for the record, or a play of it is scrobbled.
- **Then:** the artist is "Brassica".
- **Given:** "Outro Tempo", whose Discogs release credits "Marco Bosco (4)" on tracks 2-6 and 2-8, with no other name for him on
  this release, and no artist "Marco Bosco" here.
- **When:** its About section opens.
- **Then:** "Marco Bosco" under each role, with the tracks; no "(4)" anywhere on the page.
- **Given:** two people both named "Marco Bosco" credited on one record, neither an artist here.
- **Then:** both shown, as two people (by their ids), each "Marco Bosco".
- **Never:** a linked artist shown by a release's spelling outside About and its sources; a source's namesake mark shown; one
  source's list shown beside the merged one; the page shortening or rewriting a name itself.

From: the owner, 2026-12-11, by question: the merged Credits in place of Discogs' raw list; then a credit linked to an artist
shows that artist's one name everywhere, other apps and scrobbles included, the release's spelling only on About and its
sources, every surface in the same point release.

Also: T-CRED-16, CRED.2, CRED.15.

## Artist pages

### APG-1 An artist's page by the artist's role

An artist's page has up to four sections, each shown only when it holds something, in this order:

1. **Albums:** records credited to them as album artist that aren't classical;
2. **Works:** as a composer, their work families (WRK-1), each with the records holding it, by MusicBrainz's composer relation by
   id;
3. **Performs:** classical records they play on by MusicBrainz's credits by id (soloist, conductor, orchestra and ensemble
   alike), grouped by composer, the composers ordered by how many records, each with its records;
4. **Appears on:** every other record crediting them.

A record shows once in each section it qualifies for: a record of Brahms, Reger and Schumann is under each composer's Works,
counting only that composer's works there.

Why: the page's two lists came from the files' artist and album-artist tags, so the same kind of record (Brahms coupled with one
Schumann work) sat on either side, and performers had no section: on 2026-12-03, 718 performers were credited by id on the
classical records, 97 of them on two records or more.

Planned: later (Classical by its works).

- **Given:** Robert Schumann; Wilhelm Kempff; Herbert von Karajan.
- **Then:** Schumann has no Albums, and his Works lists Kreisleriana, the Piano Sonata no. 2, the Manfred overture and the rest,
  with Richter's and Andsnes's records side by side under the works they hold; Kempff's Performs lists Brahms › opp. 116–119;
  Karajan's Performs is grouped by composer.

From: the owner, 2026-12-03 (night), on sections by role rather than by genre: "Yes, this sounds pretty good, yes"; decided:
Performs grouped by composer, and an orchestra or ensemble a performer like any other.

Also: AR.1.

### APG-2 A composer who records keeps their albums

A composer who is also a recording artist (Max Richter, Nils Frahm, Ólafur Arnalds, Yann Tiersen, or Rachmaninoff playing his own
concertos) keeps their own records in Albums, credited as album artist, whatever the Classical index says; other people's
recordings of their music are under Works, and their own recording of their own work is in both.

Planned: later (Classical by its works).

- **Never:** a recording artist's own album moved out of Albums because it's classical.

Also: AR.2.

### APG-3 A classical work on a record that isn't classical is still a work

A jazz record of Chopin, or a soundtrack with a piece by Bach, whose tracks MusicBrainz links to the composer's works by id, is
under that composer's Works with the work, like any recording. The record isn't marked classical. Works lists only composers the
Classical index holds, never anyone MusicBrainz lists works for: a pop songwriter's songs are never Works.

Planned: later (Classical by its works).

Also: AR.3.

### APG-4 Arrangers, and records without MusicBrainz works

An arrangement or orchestration (Dvořák's orchestration of Brahms's Hungarian Dances nos. 17–21) is under the original
composer's Works, in its family (WRK-1); the arranger's page lists it under Appears on, its role said ("arranged by"), never
under Works.

A record whose tracks MusicBrainz doesn't link to works, where the files name the composer (CRD-2), is under that composer's Works
"by the files", below the families. It moves into its family once MusicBrainz links it, and it may be offered for a join by
catalog number (WRK-2), never joined by name.

Planned: later (Classical by its works).

- **Never:** a record dropped from a composer's page because MusicBrainz lacks its works.

From: [decision 0110](../../decisions/0110-linked-by-id-is-named-by-it.md) (no link of the right kind: the files); the owner,
2026-12-03 (night): records known only by their files go under Works, below the families, marked "by the files".

Also: AR.4.

### APG-5 One list for a composer, wherever it shows

A composer's list is one rule in the core, read by their page's Works and by Library › Classical alike, so the two can't differ.
The page's filter (whatever a record's line shows, its words find: FIND-2) and Out of an artist cover all four sections, and a
section's count never counts a record twice.

Planned: later (Classical by its works).

- **Never:** a second list built in the page.

Also: AR.5.

### APG-6 Every way to a composer opens their artist's page

Every way to a composer (Library › Classical's list of composers, search, a record's credit, a work's composer) opens their
artist's page in the panel, over what was there, as a step back returns from. There is no composer page apart from it: Library ›
Classical stays a list of composers, each a way in. A composer is found by MusicBrainz id where their key is one, else by the name
key the catalog holds. An old address (`#/library?composer=<key>`) opens the same page, following a key that moved. For a
composer, Works comes first, sectioned by forces over 12 families (WRK-3).

Planned: later (Classical by its works).

- **Never:** a composer page apart from the artist's page; a key that's only a name resolved to an artist by a loose match; an
  old link that leads nowhere.

From: [decision 0110](../../decisions/0110-linked-by-id-is-named-by-it.md) (names last); the owner, 2026-12-03 (night):
"probably composers do not deserve a page"; decided: no composer page, every way in opens the artist's page.

Also: WP.1.

## Labels

### LBL-1 A label's page shows an album once

A label's page lists an album once, however many sources list it. Rows join by four rules, each one rule in the core:

1. **The catalog number, within one label,** case and punctuation aside: "5025" is "ALC-5025" where one is digits only and the
   label's other numbers carry the prefix.
2. **MusicBrainz's links:** a MusicBrainz row and a Discogs row join where the release group's releases link that Discogs
   release, id to id.
3. **The credit as a set of artists, for display only:** two rows of one title on one label join where their credits name the
   same artists, with order, "x", "&", ",", "/", "feat.", "The", Discogs' "\*" and "(n)" aside, accents and dots folded, and
   "Various" read as "Various Artists". It's never stored, never applied across labels, never identity.
4. **One type per joined row,** by the usual order of sources, never "album" on one row and "EP" on another.

A joined row keeps each source's catalog numbers and editions.

Why: ALC Records showed "Spiral Staircases" four times and "The Good Book III" three times. Across 27 labels, about 65 to 82 rows
repeated an album on 2026-12-03; after these rules about 22 remain, most of them different records of one title (a single and
its album, a reissue and its original).

Planned: 0.22.

- **Given:** ALC Records' list; Smallville's "Thirtyfive Ways", credited "Various" by one source and "Various Artists" by
  another; Mo Wax's three "Headz 2 Sampler" parts.
- **Then:** "Spiral Staircases" is one row (ALC-5025, ALC-5059, its editions) and so is "The Good Book III" (ALC-5024);
  "Thirtyfive Ways" is one row; the three "Headz 2" parts stay three rows.
- **Never:** a record had merged into another by a display join (that is
  [REC-9](records-and-copies.md#rec-9-two-records-of-one-release-are-one-one-group-or-master-is-offered)'s, by release id); two
  release groups or two Discogs masters joined; a join by title alone.

From: the owner, 2026-12-03 (night), on a label's duplicated rows: "Yes, due diligence and proceed ASAP".

Also: ID.7.

### LBL-2 A label's page has the Library's types picker and sort

A label's page takes the Library's own types picker and its sort, the same controls with the same rules, over the label's list
(its records had and not had). An artist's page keeps its words filter alone.

Why: on 0.18.8 a label's page could neither be narrowed by type nor sorted (Leaf: 22 records).

Planned: 0.22.

- **Never:** a picker or sort of the label page's own; an artist's page with them.

From: the owner, 2026-12-03 (evening): "Label pages have no way to filter types, and they have no way to sort the list."

## History

The rules above came from these, kept as they were:

- [Decision 0110](../../decisions/0110-linked-by-id-is-named-by-it.md) (linked by id is named by it; names last, only offered).
- The plan's scenarios SCENARIOS-AR (AR.1 to AR.6), SCENARIOS-ID (ID.2, ID.6, ID.7), SCENARIOS-BR (BR.3, BR.4), SCENARIOS-CW
  (CW.1) and SCENARIOS-WP (WP.1) of 2026-12-03, as the owner decided them that night and morning.
