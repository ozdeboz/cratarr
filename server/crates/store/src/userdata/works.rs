//! What the library's records are as music (0.10, the owner, 2026-10-30: Classical as a kind, and Other versions):
//! each MusicBrainz release as the works' pass read it (its genres, its Discogs links, its performers, its tracks'
//! works), each work's title and composers, which artists are another's performance name ("is person") and their
//! Discogs page, Discogs' real names and aliases and its genres by a verified link, the household's marks (classical or
//! not, per record) and the composers' keys as the page addresses them. Household-wide, as the release types are;
//! what the passes keep is asked again in time, the marks only change by hand.

pub const SCHEMA: &str = "
-- A MusicBrainz release as the works' pass read it (0.10; JSON, app::works::Stored: its genres, its verified Discogs
-- links, its performers in order, whether someone is credited as performing, its tracks' works); `found` 0 where
-- MusicBrainz had no such release; when it was asked.
CREATE TABLE IF NOT EXISTS mb_releases (release TEXT PRIMARY KEY, found INTEGER NOT NULL, facts TEXT NOT NULL, at INTEGER NOT NULL) WITHOUT ROWID;
-- A MusicBrainz work (0.10): its title and its composers (JSON, app::works::Person), and when it was read.
CREATE TABLE IF NOT EXISTS mb_works (work TEXT PRIMARY KEY, title TEXT NOT NULL, composers TEXT NOT NULL, at INTEGER NOT NULL) WITHOUT ROWID;
-- The work a MusicBrainz work is a part of (0.12, decision 0086: a movement's symphony; MusicBrainz's \"parts\"): the
-- parent, its title, the part's number in it (the relation's ordering key; none where not given), and when it was read.
CREATE TABLE IF NOT EXISTS mb_work_parents (work TEXT PRIMARY KEY, parent TEXT NOT NULL, title TEXT NOT NULL, number INTEGER, at INTEGER NOT NULL) WITHOUT ROWID;
-- An artist by their MusicBrainz id (0.10): the person they are where they are a performance name (MusicBrainz's \"is
-- person\"; none: not one, or not known), that person's name, their Discogs artist (MusicBrainz's link; none: none),
-- and when the artist was asked (0: only seen from the person's side, not asked yet).
CREATE TABLE IF NOT EXISTS artist_person (artist TEXT PRIMARY KEY, person TEXT, name TEXT, discogs INTEGER, at INTEGER NOT NULL DEFAULT 0) WITHOUT ROWID;
-- A Discogs artist's real name and aliases (0.10; aliases joined by U+001F), asked only by MusicBrainz's link, and when.
CREATE TABLE IF NOT EXISTS discogs_names (discogs INTEGER PRIMARY KEY, realname TEXT, aliases TEXT NOT NULL, at INTEGER NOT NULL);
-- Discogs' genres and styles of a release or master MusicBrainz links (0.10; `release:<id>`, `master:<id>`; joined by
-- U+001F, empty: none), and when.
CREATE TABLE IF NOT EXISTS discogs_link_genres (link TEXT PRIMARY KEY, genres TEXT NOT NULL, at INTEGER NOT NULL) WITHOUT ROWID;
-- A record marked by hand (0.10, the owner): `classical` or `not`, by its id (as its tags), library-wide; no
-- pass changes it. Moved to `record_overrides` (0.13) as it opens; kept so an older file's marks are found.
CREATE TABLE IF NOT EXISTS classical_marks (album TEXT PRIMARY KEY, mark TEXT NOT NULL, at INTEGER NOT NULL) WITHOUT ROWID;
-- Every composer key the page was given (0.10): a MusicBrainz artist or `name:<loose name>`, the name shown, and the key
-- it is now (`alias_of`, once a name was found to be a MusicBrainz artist); kept, so an address keeps leading there.
CREATE TABLE IF NOT EXISTS composer_keys (key TEXT PRIMARY KEY, name TEXT NOT NULL, alias_of TEXT, at INTEGER NOT NULL) WITHOUT ROWID;
-- A track named by the one work it's linked to (decision 0110, SCENARIOS-MN MN.1): the song, its work, the work's title. Written by
-- the work-titles job alone, from the classical index; never a works fact (outside `works_stamp`).
CREATE TABLE IF NOT EXISTS work_titles (song TEXT PRIMARY KEY, work TEXT NOT NULL, title TEXT NOT NULL) WITHOUT ROWID;
";

/// Its tables made: its owner's start on the user data file (`open_steps`).
pub const OPEN: cratarr_core::db::step::Step = cratarr_core::schema_step!("creating the works' tables", SCHEMA);
