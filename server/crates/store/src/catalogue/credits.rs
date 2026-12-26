//! A record's credits as the services said them (SCENARIOS-CRED; DC3c): MusicBrainz's and Discogs' credits, one row per credit, by
//! record, source and the reference they were read for, in the source's own order (`n`), each with where the source places it, who
//! by the source's own id, the name and the credited-as name it gives, its word for the role, MusicBrainz's attributes, and the
//! phrase printed after it in an artist credit (CRED.24). A typed table, since it joins ids (G6, as REL's `artist_relations`). The
//! files' credits are not kept here: their home is the catalogue's tags, read with the record (`credits_read_in`). What a record's
//! credits are, merged by id with no source ranked, is the domain's (`cratarr_domain::credits::credits_of`).
//!
//! - **One source's answer at a time** (CRED.7): its rows for a reference replace what it said before, only where they differ, so
//!   the same answer writes nothing and owes nothing; a credit it no longer names goes. "Asked, none" is FA15's facts row (`credits`,
//!   value none), and takes that source's rows for the reference away.
//! - **A guess's credits** (T-CRED-13): kept, unshown (`guess`), merged with nothing, until the pairing or a hand confirms the match.
//! - **Every write owes the record's change-log row** (LV1): the triggers in `record_log`, on this table too; and a reference an
//!   artist comes to hold owes every record whose credits name it (CRED.8 (b): one credit once both ids are one artist's).
#[cfg(any(test, feature = "test-utils"))]
use rusqlite::params;

#[cfg(any(test, feature = "test-utils"))]
use super::Catalogue;

pub(super) const SCHEMA: &str = "
-- CRED (DC3c): a record's credits as each service said them, by the reference read for (`kind:value`), in the source's order (`n`).
-- `track`: where the source's list places it, `disc-position` items joined by ','; NULL on every track. `tracks_said`: the
-- source's own words for it (Discogs' \"A4, B3\"). `person`: the source's own id. `guess` 1: kept unshown (T-CRED-13).
CREATE TABLE IF NOT EXISTS credits (
  record INTEGER NOT NULL, source TEXT NOT NULL, ref TEXT NOT NULL DEFAULT '', n INTEGER NOT NULL,
  track TEXT, tracks_said TEXT, person TEXT, name TEXT NOT NULL, credited_as TEXT, word TEXT NOT NULL, attributes TEXT,
  phrase TEXT, guess INTEGER NOT NULL DEFAULT 0, at INTEGER NOT NULL,
  PRIMARY KEY (record, source, ref, n)) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS credits_by_person ON credits (source, person) WHERE person IS NOT NULL;
";

/// Its table's start, as the catalogue file's open steps list it.
pub const OPEN: cratarr_core::db::step::Step = cratarr_core::schema_step!("creating the records' credits", SCHEMA);


/// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use super::*;
    use cratarr_rules::holding::{Fetcher, Library};

    pub fn library(folder: i64) -> Library {
        match folder {
            IN => Library::Incoming { fetcher: Fetcher::Lidarr, uploader: None },
            OWN_A => Library::Own("alice".to_string()),
            _ => Library::Main,
        }
    }

    /// A record of `n` tracks, each with a file in every folder of `copies`, each file's tags `tags(folder)`: its id.
    pub fn record(cat: &Catalogue, n: u32, copies: &[(i64, Vec<(&str, &str)>)]) -> i64 {
        let db = cat.db();
        db.execute("INSERT INTO records (born, title, artist) VALUES (1, 'ALL', 'Yann Tiersen')", []).unwrap();
        let record = db.last_insert_rowid();
        for t in 1..=n {
            db.execute("INSERT INTO tracks (born, record, disc, number) VALUES (1, ?1, 1, ?2)", params![record, t]).unwrap();
            let track = db.last_insert_rowid();
            for (folder, tags) in copies {
                let rel = format!("r{record}/{folder}/{t:02}.flac");
                db.execute("INSERT INTO files (folder, rel, size, mtime, track, duration_ms, state) VALUES (?1, ?2, 1, ?3, ?4, 200000, 1)", params![folder, rel, 100 + folder, track]).unwrap();
                let title = format!("Track {t}");
                let mut all: Vec<(&str, &str)> = vec![("title", title.as_str())];
                all.extend(tags.iter().copied());
                for (i, (name, value)) in all.iter().enumerate() {
                    db.execute("INSERT INTO tags (folder, rel, n, raw, name, value) VALUES (?1, ?2, ?3, ?4, ?4, ?5)", params![folder, rel, i as i64, name, value]).unwrap();
                }
            }
        }
        record
    }

    pub const IN: i64 = 1;

    pub const OWN_A: i64 = 2;

    pub const MUSIC: i64 = 0;
}
