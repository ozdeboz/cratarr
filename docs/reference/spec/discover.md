# Discover

The living specification of Discover and its suggestions: what Cratarr does now, one rule at a time. A rule cites the decision it
comes from; a rule not built yet carries its target version ("Planned: 0.20") until it ships.

## Rules

Not written yet: the rules move here from the decisions and the plan's scenarios, area by area; outside sources first. The
card rules below came first, from the owner's read of Fresh on the tablet (2026-12-11: 25 cards, seven kinds of
inconsistency; the credit spelled unlike its artist is CRD-5's, C11).

### CARD-1 A credit's artists joined one way

A card's credit line is built by the server from its credited artists, with one joining rule for every source: two
artists "A & B", more "A, B & C", a space after every comma. A join phrase that means something (feat., with, vs.)
stays as that word, between spaces; a plain list joiner a source wrote (",", ";", "/", "&", "and") becomes the rule's.

Planned: 0.20.x, with C11 (the owner, 2026-12-11, by question).

- **Given:** Fresh's cards credited "Izabella Effenberg with Lars Danielsson,Bugge Wesseltoft,Magnus Öström,Mulo
  Francel", "Hoteleins / Carsten Jost / Lawrence" and "Johannes Brahms; András Schiff" by MusicBrainz's join phrases.
- **When:** the cards are shown.
- **Then:** "Izabella Effenberg with Lars Danielsson, Bugge Wesseltoft, Magnus Öström & Mulo Francel", "Hoteleins,
  Carsten Jost & Lawrence"; the classical one as CARD-2.
- **Never:** a source's plain joiner shown raw; a comma with no space after it; two cards joining alike credits apart.

### CARD-2 A classical card credits its composer apart

A classical record's card names its composers first and its performers after them, in the shape the classical record
page uses, whatever joiners the source wrote.

Planned: 0.20.x, with C11 (the owner, 2026-12-11, by question).

- **Given:** "Violin Concerto, op. 77 / Horn Trio, op. 40" credited "Johannes Brahms, Augustin Dumay, Eliahu Inbal &
  Philharmonia Orchestra", and "Klavierstücke" credited "Johannes Brahms; András Schiff".
- **When:** the cards are shown.
- **Then:** both in one shape: Brahms as composer, then Dumay, Inbal and the Philharmonia Orchestra; Brahms, then Schiff.
- **Never:** a composer and a performer joined as if equals; two classical cards in two shapes.

### CARD-3 A card's genres from the one genre set

A card's genre chips are the genre set's (26 genres, then styles, then tags, in that set's words and case: 0.18's GEN), the
same chips a library record shows.

Planned: 0.20.x, with C11 (the owner, 2026-12-11, by question).

- **Given:** cards whose sources gave "Electronic, Techno, Ambient" (Discogs' styles), "electronic, techno", "hip hop, jazz
  rap, pop rap" and "berlin school, dark ambient" (tags).
- **When:** the cards are shown.
- **Then:** each chip is the set's word for it, cased as the set writes it, the genre before its styles.
- **Never:** a source's word or case shown raw on a card; two cards writing one genre two ways.

### CARD-4 A card's sources in a neutral order

The sources a card names are listed in one order that ranks none above another: by name, alphabetically (the owner's
rule that no source ranks above another).

Planned: 0.20.x, with C11 (the owner, 2026-12-11, by question).

- **Given:** a card known to MusicBrainz, ListenBrainz, Bandcamp and YouTube.
- **When:** it is shown.
- **Then:** Bandcamp, ListenBrainz, MusicBrainz, YouTube.
- **Never:** one source always first.

### CARD-5 One reason per artist, and the artist it names by its rule

A card gives each artist one reason: "Missing from X's albums" where the account has X's albums and this is missing,
else "New from X". On a shared credit it names the artist the reason is about (one the account has or follows), and
every card gives at least one reason.

Planned: 0.20.x, with C11 (the owner, 2026-12-11, by question).

- **Given:** "Sàmi Love Call", both missing from Greg Foat's albums and new from him; "Vibraphonissimo", new from Bugge
  Wesseltoft, fourth of its credit; "When the Sandbox Has No Edge", missing from Eomac's and from Saint Abdullah's.
- **When:** the cards are shown.
- **Then:** "Missing from Greg Foat's albums" alone; "New from Bugge Wesseltoft", as the artist the account has; both
  "Missing from" lines.
- **Never:** two reasons about one artist; an artist named whom no reason concerns.

### CARD-6 What is not read yet shows as being read

A card whose tracklist is not read yet says so where the tracks and length go, as every unresolved fact does (the data's
North Star: what is not yet resolved shows as being read).

Planned: 0.20.x, with C11 (the owner, 2026-12-11, by question).

- **Given:** "Mystic Meltdown", "Rapid Response", "all these places, together", "Klavierstücke" and "For Clarinets",
  whose tracklists are not read yet.
- **When:** the cards are shown.
- **Then:** each says its list is being read where the others show "9 tracks · 51 min", and shows them once read.
- **Never:** a card looking complete ("Album" alone) while its facts are still to come.

### LOOK-1 What a look learnt of a record stays until it is answered again

A look asks MusicBrainz, record by record, for each card's tracks, length and pages elsewhere. What an earlier look learnt of
a record is on its card from the start and stays until MusicBrainz answers for it again: its tracks and length, its Bandcamp and
YouTube pages, its kind and genres, how many listen to it, and what is known of an artist new to the library. A record not
answered is owed. A job of its own asks again every quarter of an hour, behind every other question to MusicBrainz, and an
answer goes on every account's card of that record. The log says once a look how many are owed and why. A record MusicBrainz
does not have is answered: it is not owed.

Three records in a row not answered end a look's questions to MusicBrainz, a person's look as the night's: the rest are owed too,
and the look ends with what it has. While a card is owed and no look runs, Discover says that MusicBrainz didn't answer for every
album and that what is missing follows by itself; with MusicBrainz switched off it doesn't, as nothing follows.

- **Given:** a card with 9 tracks, 51 minutes and a Bandcamp page from yesterday's look.
- **When:** today's look asks for it while MusicBrainz answers 503.
- **Then:** the card keeps all three, the log says it is owed and that MusicBrainz asked Cratarr to wait, and the job asks for it
  again within a quarter of an hour of MusicBrainz answering.
- **And:** a look of 500 cards while MusicBrainz answers nothing asks for three of them and ends; Discover shows the 500, and says
  that the missing tracks and links follow.
- **Never:** a refusal or an error read as "nothing"; every owed record asked for while MusicBrainz answers none; one record asked
  for twice in a round because two accounts have it.

### LOOK-2 A source that does not answer keeps its last good picks

A look asks ListenBrainz for three parts, each on its own: its recommendations, its Weekly Exploration and its new releases. A part
it answers replaces that part's picks, an empty answer too. A part it does not answer shows its last picks, with their day; what
was since added, dismissed or excluded still leaves them. A server error or a timeout is asked again up to twice, a few seconds
apart, once every part was asked; never after a limit answer, and never while ListenBrainz's turn holds, which three unanswered in
a row set as ever. The page says it plainly, once for all the parts missing for one reason and from one day, with no address and
no account name. A hold set because a source was out of reach says so, not that the source asked Cratarr to wait. Another account
on ListenBrainz never gets the picks of the one before, and forgetting the listening history forgets them. The notes with a day are
kept beside the others, so 0.20.1, gone back to, still reads the cards a later release kept.

- **Given:** picks of all three parts from 20 December.
- **When:** the look of 21 December gets 502 for the recommendations alone.
- **Then:** they are asked for three times, the picks of 20 December stay among the day's own, and the page says "ListenBrainz
  didn't answer. Showing its recommendations from 20 December."
- **Never:** one part's failure taking another's picks; a part asked again after "too many requests"; an address in a note.

### LOOK-3 Each page has its own room

A look decides which page each record it found is on before it leaves any out, and no page takes another's places. Fresh holds every
record of the last 90 days by the account's artists, however many, and others' new records in what those leave of 80. Gaps holds
240, at most 3 of an artist, so many artists have their turn. New artists holds 80, at most the 6 of an artist its row shows. Alike
holds 100. On a page the best fit comes first.

- **Given:** a library with 96 records missing from one composer's albums, hundreds from others', and 51 new records by its artists.
- **When:** a look is done.
- **Then:** Fresh shows all 51, Gaps 240 records with 3 of the composer's, and Alike and New artists what was found for them.
- **Never:** a new record of the account's artists left out because Gaps is full; a page's empty places given to another page.

### LOOK-4 A card takes its page from its artist's linked account

A card MusicBrainz links no Bandcamp page of takes the one its artist's own account lists by its title. The account is one the
artist is linked to by MusicBrainz, Discogs or hand; an artist is never looked for by name, and Bandcamp's search is never asked
(BC-2). The whole title counts, whatever its case and marks; "EP" or "LP" may stand in one of the two titles alone where the record
is of that type. One page or none: of two pages alike neither is taken, and a page two cards match goes to neither. A look reads at
most 25 artists' lists, those of the best cards first, and the next looks the rest. An artist's list stands for a month, as their
page's "Not in your library"; a new artist's for a day. Such a page is a guess: the card plays it, and the record the card is opened
or wanted as takes it for its own only once its tracks are the record's
([BC-14](outside-sources.md#bc-14-a-record-not-had-takes-its-page-from-its-artists-linked-account)).

- **Given:** a card "Night Walks" by an artist whose account lists "Night Walks" and "Answered", and a card "Pier" by the same.
- **When:** a look is done.
- **Then:** "Night Walks" plays from that account's page; "Pier" has no page.
- **Never:** a page of an artist no link leads to; one page on two cards; an account's page asked for twice in a day.

### LOOK-5 A look every night by itself

Between two and six at night where the account is, Cratarr looks for each account whose last look is half a day old or more, so
Discover is up to date when it is opened. It stops after two weeks in which the account did not open Discover, and goes on once it
does; an account that never opened it is not looked for.

The night goes by the clock. Until four it reads the library's artists' lists of albums that are a month old, those most played
first; a look somebody waits for reads 25. Then each account has its look, of the lists kept, and a record two accounts have a card
of is asked for once. At six it asks for no more records: those left are asked for later (LOOK-1), and an account with no look yet
keeps its last one.

It is one job, one line in Activity, behind every other question and at each source's own pace. "Pause background reading" holds it,
and so does MusicBrainz switched off. Bandcamp is read for somebody alone (BC-1): the night keeps the pages a card has and looks in
the lists already kept, and the account's next open reads the lists it left (LOOK-4), with no new look. A look by night that
MusicBrainz or Last.fm does not answer in leaves the last one as it is, and is tried again half an hour later while it is night. It
never takes the place of a look made since it began, and puts nothing back that was forgotten.

- **Given:** two accounts that opened Discover yesterday and one that last did a month ago.
- **When:** it is three at night.
- **Then:** the first two have a look of that night, in one job; the third has the look it had. In the morning Discover opens on the
  night's look and reads its cards' Bandcamp pages.
- **Never:** Bandcamp asked by night; a look somebody waits for held up by the night's; a night's look over a newer one; a setting for
  it.

From: the owner, 2026-12-26.

### LOOK-6 An artist's list of albums is read once for all of Cratarr

An artist's list of albums at MusicBrainz, whoever it is read for, a look, the artist's page or the monthly reread, is kept for
Discover's looks. A look asks for none that was read within the month.

- **Given:** an artist whose page was opened last week.
- **When:** Discover looks.
- **Then:** it shows the albums that page's read brought, and asks MusicBrainz nothing about that artist.

From: the owner, 2026-12-26.

## History

The decisions and scenarios this area's rules came from, linked as they move here.
