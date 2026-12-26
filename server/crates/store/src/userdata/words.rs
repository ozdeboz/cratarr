//! The library's words as each source said them (0.9.7, `app::words`): by subject (`album:<its id>`,
//! `artist:<its id>`), source (musicbrainz, discogs, lastfm, files) and word, with what the source called it (genre,
//! style, mood, tag) and its own strength (0 to 1); and when each source was last asked about each subject, so the
//! harvest's passes ask again only when due. Household-wide, as the album tags are.
use cratarr_core::db::step::Step;
use anyhow::Result;

pub const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS words (
  subject TEXT NOT NULL, source TEXT NOT NULL, word TEXT NOT NULL, kind TEXT NOT NULL, weight REAL NOT NULL, at INTEGER NOT NULL,
  PRIMARY KEY (subject, source, word)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS words_asked (subject TEXT NOT NULL, source TEXT NOT NULL, at INTEGER NOT NULL, ok INTEGER NOT NULL,
  PRIMARY KEY (subject, source)) WITHOUT ROWID;
-- An album's match with a MusicBrainz release (0.9.7, app::matching; JSON, none where none was found), and when.
CREATE TABLE IF NOT EXISTS album_matches (album TEXT PRIMARY KEY, at INTEGER NOT NULL, found TEXT) WITHOUT ROWID;
-- An album held against its release group's releases (0.9.7, app::incomplete): what it misses (JSON; none: whole, or
-- no release holds it), and when. Added later (0.13): the discs its tracks are on in the release that holds it
-- (`discs`; none: no release holds it), and the rule it was looked at by (`rule`, `COMPLETE_RULE`).
CREATE TABLE IF NOT EXISTS album_complete (album TEXT PRIMARY KEY, at INTEGER NOT NULL, found TEXT) WITHOUT ROWID;
-- What Discogs says of a subject beyond its words (0.9.8, app::discogs_facts): an album's (`album:<its id>`),
-- an artist's (`artist:<name key>`), a release group's (`rg:<id>`); JSON, none where Discogs has nothing; and when.
CREATE TABLE IF NOT EXISTS discogs_facts (subject TEXT PRIMARY KEY, at INTEGER NOT NULL, facts TEXT) WITHOUT ROWID;
-- What hearing a record waiting in Incoming found (0.14, app::intake_card): each track decoded whole and its recordings
-- as AcoustID knows them (JSON), and when.
CREATE TABLE IF NOT EXISTS intake_heard (album TEXT NOT NULL, folder INTEGER NOT NULL DEFAULT -1, at INTEGER NOT NULL, heard TEXT NOT NULL, PRIMARY KEY (album, folder)) WITHOUT ROWID;
-- What was chosen of a record's references (0.14, app::references): the source that counts, links pasted, checked by
-- hand (JSON).
CREATE TABLE IF NOT EXISTS record_references (album TEXT PRIMARY KEY, chosen TEXT NOT NULL) WITHOUT ROWID;
-- A track's own words set by hand (0.15, decision 0097's track Edit): by its id and kind (genre, style, mood, tag), the
-- words (JSON), and when; none: its record's.
CREATE TABLE IF NOT EXISTS track_words (track TEXT NOT NULL, kind TEXT NOT NULL, words TEXT NOT NULL, at INTEGER NOT NULL,
  PRIMARY KEY (track, kind)) WITHOUT ROWID;
";

/// A word as a source said it.
#[derive(Debug, Clone, PartialEq)]
pub struct RawWord {
    pub word: String,
    /// genre, style, mood or tag, as the source has it.
    pub kind: String,
    pub weight: f64,
}

/// The rule an album is held against its releases by (0.13: 1, the discs its tracks are on kept too).
pub const COMPLETE_RULE: i64 = 1;

/// The albums held against their releases before the discs were kept get the columns (rule 0: looked at again).
/// Safe to repeat.
/// Each owner's start on the user data file kept here, as the top lists them (`open_steps`).
pub const ALBUM_COMPLETE_DISCS: Step = Step { name: "keeping the discs an album's tracks are on", run: add_album_complete_discs };
pub const HEARD_FOLDER: Step = Step { name: "keeping what was heard by the copy it was heard of", run: add_heard_folder };

pub(super) fn add_album_complete_discs(conn: &rusqlite::Connection) -> Result<()> {
    let has: bool = conn.prepare("SELECT 1 FROM pragma_table_info('album_complete') WHERE name = 'discs'")?.exists([])?;
    if !has {
        conn.execute_batch("ALTER TABLE album_complete ADD COLUMN discs INTEGER; ALTER TABLE album_complete ADD COLUMN rule INTEGER NOT NULL DEFAULT 0;")?;
    }
    Ok(())
}

/// What was heard before a record had copies: by album alone, the key a table cannot change in place. It goes for every copy
/// of its record. Safe to repeat.
pub(super) fn add_heard_folder(conn: &rusqlite::Connection) -> Result<()> {
    let has: bool = conn.prepare("SELECT 1 FROM pragma_table_info('intake_heard') WHERE name = 'folder'")?.exists([])?;
    if !has {
        conn.execute_batch(
            "BEGIN;
             ALTER TABLE intake_heard RENAME TO intake_heard_by_album;
             CREATE TABLE intake_heard (album TEXT NOT NULL, folder INTEGER NOT NULL DEFAULT -1, at INTEGER NOT NULL, heard TEXT NOT NULL, PRIMARY KEY (album, folder)) WITHOUT ROWID;
             INSERT INTO intake_heard (album, at, heard) SELECT album, at, heard FROM intake_heard_by_album;
             DROP TABLE intake_heard_by_album;
             COMMIT;",
        )?;
    }
    Ok(())
}
