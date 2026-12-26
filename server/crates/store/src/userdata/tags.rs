//! Album tags (decision 0030): household-wide labels on albums ("gig", "summer"), as Jellyfin's album tags were, kept
//! in the user data database. An album's tags are kept under its id as it is (or would be) in Music, so they follow an
//! album kept from Incoming. Tags are stored lower-case and trimmed, so they compare without regard to case. Every
//! change is one statement, so two at once cannot lose each other's work.

pub const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS album_tags (album TEXT NOT NULL, tag TEXT NOT NULL, at INTEGER NOT NULL, PRIMARY KEY (album, tag)) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS album_tags_by_tag ON album_tags (tag, album);
";

/// Its tables made: its owner's start on the user data file (`open_steps`).
pub const OPEN: cratarr_core::db::step::Step = cratarr_core::schema_step!("creating the album tag table", SCHEMA);
