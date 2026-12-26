//! The catalogue's file rows as a pass writes them (SCENARIOS-S3 SE2): each statement a function on the caller's transaction,
//! made as the catalogue.

use std::collections::HashMap;

use anyhow::Result;
use cratarr_core::db::owned::acting;
use rusqlite::{Connection, params};

use crate::tags;

/// File states.
pub const PENDING: i64 = 0;
pub const READ: i64 = 1;
pub const FAILED: i64 = 2;

/// A newer tag reader's due files marked (each reader's note says which), and its version kept; `was` the reader before.
pub fn read_again(tx: &Connection, was: Option<u32>) -> Result<()> {
    let _catalogue = acting::<cratarr_core::db::marks::Catalogue>();
    // A row with nothing read has no format to go by, or it is served as read, with no tags, until it is read.
    tx.execute("UPDATE files SET state = ?1, format = NULL WHERE state = ?2", params![PENDING, FAILED])?;
    // Reader 5 names ID3v2's TBPM and MP4's tmpo "bpm" as it already named Vorbis's BPM: the tags read before.
    tx.execute("UPDATE tags SET name = 'bpm' WHERE raw IN ('TBPM', 'tmpo') AND name IS NULL", [])?;
    // Reader 6 names a file's mood, style and grouping (0.9.7, the library's words), which no reader before kept:
    // every file read before is read again, and served as it was read until then.
    // Reader 7 names the release type (0.13, written into files by decision 0092) and reads the fields lofty has
    // no key for (STYLE, unread since lofty 0.25): every file read again too.
    if was.is_some_and(|v| v < 7) {
        tx.execute("UPDATE files SET state = ?1 WHERE state = ?2", params![PENDING, READ])?;
    }
    // Reader 8 checks a FLAC's seek table (0.14, a broken one ended tracks on a far seek): the FLACs read again.
    if was.is_some_and(|v| v < 8) {
        tx.execute("UPDATE files SET state = ?1 WHERE state = ?2 AND format = 'FLAC'", params![PENDING, READ])?;
    }
    // Reader 9 keeps bit depth and rate (0.16): only lossless copies rank by them, so only they are read again (an
    // MP4 at a lossless rate is ALAC, as `export::kind_guessed` tells it). Served as read until then.
    if was.is_some_and(|v| v < 9) {
        tx.execute(
            "UPDATE files SET state = ?1 WHERE state = ?2 AND (format IN ('FLAC', 'WAV', 'AIFF', 'APE', 'WAVPACK') OR (format = 'MP4' AND bitrate >= 500))",
            params![PENDING, READ],
        )?;
    }
    // Reader 10 names every role tag and reads ID3v2's TIPL, TMCL and IPLS pairs (CRED.4, T-CRED-25): every read file is due
    // again, marked apart from its state, so one whose tags read the same owes nothing (T-CRED-26). Served as read until then.
    if was.is_some_and(|v| v < 10) {
        tx.execute("INSERT OR IGNORE INTO tags_due (folder, rel) SELECT folder, rel FROM files WHERE state = ?1", [READ])?;
    }
    // Reader 12 reads a field from the file's primary tag alone where it holds it (0.19.1: YIN YIN's v1 artist, Covert Coup's id read
    // twice): the MP3s whose kept tags hold one field under two keys (two tags' names for it: ID3v2's, an APE tag's, the v1 trailer's) are
    // due again, apart from their state as reader 10's are. A field with two values under one key is the file's own, and another
    // format's two keys are one tag's (a FLAC's DATE and YEAR, 2,108 of production's): neither owes a read. Served as read until then.
    if was.is_some_and(|v| v < 12) {
        tx.execute(
            "INSERT OR IGNORE INTO tags_due (folder, rel)
             SELECT DISTINCT t.folder, t.rel FROM tags t JOIN files f ON f.folder = t.folder AND f.rel = t.rel
             WHERE f.state = ?1 AND f.format = 'MP3' AND t.name IS NOT NULL GROUP BY t.folder, t.rel, t.name HAVING COUNT(DISTINCT t.raw) > 1",
            [READ],
        )?;
    }
    // Reader 13 (issue #4: a name in sort form folds as the plain one), as reader 12 did: the files whose kept tags give an artist
    // field two values that fold alike are read again.
    if was.is_some_and(|v| v < 13) {
        // The files whose kept tags give an artist field two values that fold alike (The Age of Aquarius: a FLAC's ALBUMARTIST
        // "Yin Yin" and "YĪN YĪN"), whatever their format: read again, their credit is worked out again as one artist. Two artists
        // under one field (a joint credit's) owe nothing.
        let mut st = tx.prepare(
            "SELECT t.folder, t.rel, t.name, t.value FROM tags t
             JOIN (SELECT folder, rel, name FROM tags WHERE name IN ('artist', 'albumartist', 'artists', 'albumartists')
                   GROUP BY folder, rel, name HAVING COUNT(DISTINCT value) > 1) g ON g.folder = t.folder AND g.rel = t.rel AND g.name = t.name
             JOIN files f ON f.folder = t.folder AND f.rel = t.rel WHERE f.state = ?1",
        )?;
        let mut said: HashMap<(i64, String, String), Vec<String>> = HashMap::new();
        for row in st.query_map([READ], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?)))? {
            let (folder, rel, name, value) = row?;
            said.entry((folder, rel, name)).or_default().push(value);
        }
        for ((folder, rel, _), values) in said {
            let mut seen: HashMap<String, &str> = HashMap::new();
            let twice = values.iter().any(|v| seen.insert(cratarr_domain::identity::alike_key(v), v).is_some_and(|before| before != v));
            if twice {
                tx.execute("INSERT OR IGNORE INTO tags_due (folder, rel) VALUES (?1, ?2)", params![folder, rel])?;
            }
        }
    }
    tx.execute("INSERT OR REPLACE INTO meta (key, value) VALUES ('reader', ?1)", [tags::READER_VERSION.to_string()])?;
    Ok(())
}
