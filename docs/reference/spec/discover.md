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

## History

The decisions and scenarios this area's rules came from, linked as they move here.
