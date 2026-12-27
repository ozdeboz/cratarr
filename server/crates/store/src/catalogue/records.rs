//! A record's references (decision 0100, step 7 of docs/explanation/records-and-copies.md): its id at each source that knows it, and the
//! tracklist each gives, beside the record's own row. A record had or not, one a discography names, the same rows.
//!
//! - **A link finds its subject.** A source's release, album page, artist or label is one subject's alone, so the record a pasted
//!   link or a file's tag names is found by it. A release group or a master is not: a deluxe edition and the standard one are one
//!   group and one master, and two records by the same-record rule, so every record of one is found (G1).
//! - **Kept as found, the hand first.** A reference is kept with when it was first found and how (`files`, `link`, `search`,
//!   `hand`): found again it stays as it was, but for a surer way, and a hand never gives way to a guess. A reference one subject
//!   holds alone goes to another by hand, or to a certain match where no hand holds it; a retired record holds none.
//! - **The tracklist that counts** is the record's `counting`: worked out from the lists and the files (`identity::counting`)
//!   until one is chosen by hand (0.14's "Use this"), which a worked-out one never replaces.
//!
//! The table is `"references"`, quoted in every statement: REFERENCES is SQLite's keyword, with no fallback to a name.
#[cfg(any(test, feature = "test-utils"))]
use cratarr_domain::ids::FolderKey;
use anyhow::{Context, Result};
#[cfg(any(test, feature = "test-utils"))]
use rusqlite::params;
use rusqlite::Connection;
use super::Catalogue;
#[cfg(any(test, feature = "test-utils"))]
use cratarr_domain::ids::served as ids;

pub(super) const SCHEMA: &str = "
-- 0100: a record's, an artist's or a label's id at a source (`subject`: al-<record>, ar-<artist>, la-<label>): MusicBrainz's
-- release group or release, Discogs' master or release, a Bandcamp album page; an artist's or a label's at each. `how`: files,
-- link (another source's), search, hand. `confirmed`: a guess confirmed once (0.14). `read_at`: an artist's or a label's
-- listing at that source, read last. A release, an album, an artist or a label is one subject's alone; a release group or a
-- master is every edition's of it (G1).
CREATE TABLE IF NOT EXISTS \"references\" (
  subject TEXT NOT NULL, source TEXT NOT NULL, kind TEXT NOT NULL, value TEXT NOT NULL, at INTEGER NOT NULL, how TEXT NOT NULL,
  confirmed INTEGER NOT NULL DEFAULT 0, read_at INTEGER,
  PRIMARY KEY (source, kind, value, subject)) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS references_of ON \"references\" (subject);
CREATE UNIQUE INDEX IF NOT EXISTS references_one ON \"references\" (source, kind, value) WHERE kind IN ('release', 'album', 'artist', 'label');
-- The tracklist a record's reference gives at a source (JSON, `identity::RefTrack`), and when it was read: what judges a copy
-- whole and what the record's versions list. One row per reference (VR7 (b), H5): the release read (or the group or master read
-- through, where the record holds no release of it); kind and value empty for a list 0.17 kept, until 0.18's step keys it.
CREATE TABLE IF NOT EXISTS reference_tracks (
  record INTEGER NOT NULL, source TEXT NOT NULL, kind TEXT NOT NULL DEFAULT '', value TEXT NOT NULL DEFAULT '',
  tracks TEXT NOT NULL, at INTEGER NOT NULL,
  PRIMARY KEY (record, source, kind, value)) WITHOUT ROWID;
-- DSC-4: the tracklist a source has under a record's very names and year (`names`, `facts::by_names`), where no reference of the record
-- gave one, and what it was read from there. In a table of its own: no reference's list, so nothing that counts or judges by those
-- reads it, a version before it neither.
CREATE TABLE IF NOT EXISTS lists_by_name (
  record INTEGER PRIMARY KEY, names TEXT NOT NULL, source TEXT NOT NULL, kind TEXT NOT NULL, value TEXT NOT NULL,
  tracks TEXT NOT NULL, at INTEGER NOT NULL);
-- X9: the record made for the first request by its names alone whose names several live albums of the artist share (X8), by
-- those names folded (`artist|title`): a later such request takes it, so two accounts asking for one name share one record.
CREATE TABLE IF NOT EXISTS shared_name_records (names TEXT PRIMARY KEY, record INTEGER NOT NULL) WITHOUT ROWID;
-- 0100: a label's id for life, served as `la-<id>`, kept when nothing names it any more, as an artist's (`catalogue::labels`).
-- `key`: one name, one row, by `ids::artist_key`.
CREATE TABLE IF NOT EXISTS labels (id INTEGER PRIMARY KEY AUTOINCREMENT, born INTEGER NOT NULL, name TEXT NOT NULL, key TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS labels_by_key ON labels (key);
-- A record's artists in the order its files credit them, the first its album's artist; and its labels, each with its
-- catalogue number ('' none). What an artist's and a label's pages list, had or not. `how`: `files` (the record pass's, which
-- each build replaces) or `listing` (a discography's or a label's list, which no build touches).
CREATE TABLE IF NOT EXISTS record_artists (
  record INTEGER NOT NULL, artist INTEGER NOT NULL, position INTEGER NOT NULL DEFAULT 0, how TEXT NOT NULL DEFAULT 'files',
  phrase TEXT,
  PRIMARY KEY (record, artist)) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS record_artists_by_artist ON record_artists (artist, record);
-- DC3a (NAMES.20, CRED.27, T-DC3-31): what a record's credit prints that is no main artist, the record pass's alone: its own
-- featuring (`artist` here, else a Listed `name` with `ref` 'source:id') and the text a placeholder keeps whole (`printed`), each
-- after the main artist at position `after`. `record_artists` stays the one store of its main artists; their phrases are its
-- `phrase`. Any other writer of a record's mains deletes its rows (`mains_changed`): the next pass writes them again.
CREATE TABLE IF NOT EXISTS record_credit_extra (
  record INTEGER NOT NULL, n INTEGER NOT NULL, after INTEGER NOT NULL, role TEXT NOT NULL, artist INTEGER, name TEXT NOT NULL,
  ref TEXT, phrase TEXT, PRIMARY KEY (record, n)) WITHOUT ROWID;
-- MATCH.11, MATCH.12 (3a-3; F2.9-hand): a record's main artists set by hand, each at its place with the phrase printed after it and
-- the key of the files' spelling it stands for (`replaces`), by the Change that set it. The record pass reads it before the files:
-- while it holds, the record's `record_artists` are these (`how` 'hand'), and what its files credit is kept beside it
-- (`record_credit_files`, the pass's) for its Reset. `credit_hands`: what each such Change moved, for its Undo.
CREATE TABLE IF NOT EXISTS record_credit_hand (
  record INTEGER NOT NULL, position INTEGER NOT NULL, artist INTEGER NOT NULL, phrase TEXT, replaces TEXT NOT NULL,
  change INTEGER, at INTEGER NOT NULL, PRIMARY KEY (record, position)) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS record_credit_hand_by_artist ON record_credit_hand (artist);
CREATE TABLE IF NOT EXISTS record_credit_files (
  record INTEGER NOT NULL, position INTEGER NOT NULL, artist INTEGER NOT NULL, phrase TEXT, spelled TEXT, spelled_key TEXT,
  by_id INTEGER NOT NULL DEFAULT 0, PRIMARY KEY (record, position)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS credit_hands (change INTEGER PRIMARY KEY, data TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS record_labels (
  record INTEGER NOT NULL, label INTEGER NOT NULL, catno TEXT NOT NULL DEFAULT '', how TEXT NOT NULL DEFAULT 'files',
  PRIMARY KEY (record, label, catno)) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS record_labels_by_label ON record_labels (label, record);
-- 0.17's step: a record whose certain match from 0.16 names a release whose list is still to be read (`references::read_lists`).
-- It counts nothing and waits off Health's references item until the list is read and held against its files.
-- `tries`: questions that failed for it; let go after a few (R7).
-- C50: a folder a fetcher placed for a record not had (`expect_record`): the album that arrives there, or in a folder under it,
-- is that record, its tracks given to it. By the folder's id, which is for life, and the album's folder in it; one record each;
-- forgotten a week after its last file landed, unclaimed.
CREATE TABLE IF NOT EXISTS expected (
  folder INTEGER NOT NULL, dir TEXT NOT NULL, record INTEGER NOT NULL, at INTEGER NOT NULL,
  PRIMARY KEY (folder, dir)) WITHOUT ROWID;
-- COU.18, WM.13 (T-WM-3, T-COU-16, T-COU-17): what Cratarr placed and for what, said before the files appear under their names. A
-- copy's placing folder (`path`, `track` and its place NULL) and its record; or a placed file (`path` its own), its record, the
-- track it was fetched for where the record has one, and its place on the list it was fetched by, with its size and time as
-- placed (filled at its first read). Kept for good: it outlives C50's week and the fetcher's item. A copy placed is gathered by it,
-- never by the tag hash (COU.17); an arrival joins its record by it, the strongest evidence (WM.8); a placed file pairs at its told
-- place while it is as placed (WM.25 (e)). It decides only for files under its own path.
-- `heard`: a placed file's tags as first read (T-COU-17: as placed is its size, time and tags as read at placing).
CREATE TABLE IF NOT EXISTS placements (
  folder INTEGER NOT NULL, path TEXT NOT NULL, record INTEGER NOT NULL, track INTEGER, disc INTEGER, number INTEGER,
  size INTEGER, mtime INTEGER, at INTEGER NOT NULL, heard TEXT,
  PRIMARY KEY (folder, path)) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS placements_record ON placements (record);
-- WM.12 (DOMAIN-CORE §12: an edition, one card): a record linked to another as its edition by evidence stored at the join (an
-- arrival fetched for `of` whose tracks differ from a copy already whole: `how` 'placement'). Display only, as editions are.
CREATE TABLE IF NOT EXISTS edition_links (record INTEGER PRIMARY KEY, of INTEGER NOT NULL, how TEXT NOT NULL, at INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS lists_to_read (record INTEGER PRIMARY KEY, release TEXT NOT NULL, at INTEGER NOT NULL, tries INTEGER NOT NULL DEFAULT 0);
-- RT01: what was forgotten and when, by its subject: `al-<record>` (a record not had nobody saw or opened for six months,
-- `Catalogue::forget_quiet`), `ar-<artist>` (an artist left with nothing, RT01b, `Catalogue::forget_quiet_artists`). Its id is
-- never given again (AUTOINCREMENT), and a link to it answers \"no longer known\".
CREATE TABLE IF NOT EXISTS forgotten (subject TEXT PRIMARY KEY, at INTEGER NOT NULL) WITHOUT ROWID;
-- RT01c: when the paced re-read last came to a library artist's list at a source, read or not (`Catalogue::reread_tried`): it
-- comes again a month later, so each comes once a month whatever came of it.
CREATE TABLE IF NOT EXISTS list_reread (artist INTEGER NOT NULL, source TEXT NOT NULL, at INTEGER NOT NULL, PRIMARY KEY (artist, source)) WITHOUT ROWID;
-- F2.9-hand: a row of an artist's own list joined to a had record by its names alone: its own record (answering as the had one
-- through `merged_into`), its list's artist, and the references it brought (JSON [source, kind, value]), so a type the had record is
-- had by that the row's kind contradicts gives it back (`give_back_joins_in`).
CREATE TABLE IF NOT EXISTS joined_by_names (record INTEGER PRIMARY KEY, artist INTEGER NOT NULL, refs TEXT NOT NULL);
-- Z10: when an artist's last credit went (`record_artists`: a build's retag, the forgetting of their last record), noted where
-- it went: the forgetting counts their day from it, not from their birth. A row of one credited again means nothing.
CREATE TABLE IF NOT EXISTS artists_bare (artist INTEGER PRIMARY KEY, since INTEGER NOT NULL) WITHOUT ROWID;
-- F15 (the release memory): each Discogs release's master as a read of the release gave it, and when. A label's and Beyond's rows
-- carry a release alone; its master, once known, makes the rows of one master one album and their records one record not had.
CREATE TABLE IF NOT EXISTS discogs_masters (release INTEGER PRIMARY KEY, master INTEGER NOT NULL, at INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS discogs_masters_by_master ON discogs_masters (master);
-- A1.1 (OQ-A1.1 (a)): a Discogs master's type as its main release's format says it (`kind`: album, ep; NULL: no record of the
-- artist's own), read once; and the master rows of artists' Discogs lists waiting for it, a cache as a label's rows are.
CREATE TABLE IF NOT EXISTS discogs_master_types (master INTEGER PRIMARY KEY, kind TEXT, at INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS artist_master_rows (
  artist INTEGER NOT NULL, master INTEGER NOT NULL, title TEXT NOT NULL, year INTEGER, cover TEXT, at INTEGER NOT NULL, tried INTEGER,
  PRIMARY KEY (artist, master)) WITHOUT ROWID;
-- Y12: the records of a name, by the names each row keeps folded (`names_of`); a rename makes them to be folded again.
CREATE INDEX IF NOT EXISTS records_by_names ON records (names);
DROP TRIGGER IF EXISTS records_names_unfolded;
CREATE TRIGGER records_names_unfolded AFTER UPDATE OF artist, title ON records WHEN OLD.artist IS NOT NEW.artist OR OLD.title IS NOT NEW.title
BEGIN UPDATE records SET names = NULL WHERE id = NEW.id; END;
";


impl Catalogue {
    /// Tests elsewhere (K3): a fence on the catalogue's statements, while the guard lives.
    #[cfg(any(test, feature = "test-utils"))]
    pub fn fence_for_tests(&self, fence: cratarr_core::db::fence::Fence) -> cratarr_core::db::fence::Fenced<'_> {
        self.catalogue_file.fence_for_tests(fence)
    }

    /// Tests elsewhere: SE1's fault hook on the catalogue's writer (`Store::fail_write_at_for_tests`): the `n`th write statement
    /// this thread runs on it from now interrupted, `None` lifting it.
    #[cfg(any(test, feature = "test-utils"))]
    pub fn fail_write_at_for_tests(&self, n: Option<usize>) {
        self.catalogue_file.fail_write_at_for_tests(n);
    }

    /// Tests elsewhere: the type a build kept on a record (RF1, `keep_types`).
    #[cfg(any(test, feature = "test-utils"))]
    pub fn typed_for_tests(&self, record: i64) -> Option<String> {
        // SE2: the records' tables read here, made as the records.
        let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        self.db().query_row("SELECT typed FROM records WHERE id = ?1", [record], |r| r.get(0)).unwrap()
    }

    /// Tests elsewhere: a record waiting for its release's list, as 0.17's step leaves a certain match.
    #[cfg(any(test, feature = "test-utils"))]
    pub fn wait_for_list_for_tests(&self, record: i64, release: &str) {
        // SE2: the records' tables written here, made as the records.
        let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
        self.db().execute("INSERT INTO lists_to_read (record, release, at) VALUES (?1, ?2, 1)", params![record, release]).unwrap();
    }
}

/// The records' tables on the catalogue's file: the lists keyed by reference around the records' references, and the phrase
/// printed after each of a record's main artists (DC3a, CRED.27, on a table 0.17 made).
fn open(conn: &Connection) -> Result<()> {
    let set_aside = super::lists::reshape_before(conn).context("keying the lists by reference")?;
    conn.execute_batch(SCHEMA).context("creating the records' references")?;
    // T-COU-17 (DC1a part 3b): a placed file's tags as first read, on a table part 3a made.
    if !conn.prepare("SELECT 1 FROM pragma_table_info('placements') WHERE name = 'heard'")?.exists([])? {
        conn.execute_batch("ALTER TABLE placements ADD COLUMN heard TEXT")?;
    }
    if !conn.prepare("SELECT 1 FROM pragma_table_info('record_artists') WHERE name = 'phrase'")?.exists([])? {
        conn.execute_batch("ALTER TABLE record_artists ADD COLUMN phrase TEXT")?;
    }
    super::lists::reshape_after(conn, set_aside).context("keying the lists by reference")
}

/// The records' tables' start, as the catalogue file's open steps list it.
pub const OPEN: cratarr_core::db::step::Step = cratarr_core::db::step::Step { name: "creating the records' references", run: open };

/// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use super::*;

    /// The records an artist is credited on, and how.
    pub fn credits_of(cat: &Catalogue, artist: i64) -> Vec<(i64, String)> {
        let db = cat.db();
        let mut st = db.prepare("SELECT record, how FROM record_artists WHERE artist = ?1 ORDER BY record").unwrap();
        st.query_map([artist], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(Result::unwrap).collect()
    }

    /// A had record of `title`, untagged (no reference), its files crediting `artist`.
    pub fn had_by(cat: &Catalogue, artist: i64, title: &str) -> i64 {
        let record = cat.record_for_tests(title, 3);
        cat.db().execute("UPDATE records SET artist = 'Kite Theory' WHERE id = ?1", [record]).unwrap();
        cat.db().execute("INSERT INTO record_artists (record, artist, position, how) VALUES (?1, ?2, 0, 'files')", params![record, artist]).unwrap();
        record
    }

    /// Minutes as a file's length is read (ms).
    pub fn minutes(m: f64) -> Option<i64> {
        Some((m * 60_000.0) as i64)
    }

    /// Records holding two values of one identifying kind (two release groups, two masters, two pages): never any.
    pub fn two_of_a_kind(cat: &Catalogue) -> Vec<String> {
        let db = cat.db();
        let mut st = db
            .prepare("SELECT subject FROM \"references\" WHERE subject LIKE 'al-%' AND kind IN ('release-group', 'release', 'master', 'album') GROUP BY subject, source, kind HAVING count(*) > 1")
            .unwrap();
        st.query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect()
    }

    /// A record not had of `title`, last seen `months` before `NOW`; none: never since 0.17.
    pub fn unseen_for(cat: &Catalogue, title: &str, months: Option<i64>) -> i64 {
        let record = cat.record_for_tests(title, 0);
        cat.db().execute("UPDATE records SET seen_at = ?2 WHERE id = ?1", params![record, months.map(|m| NOW - m * MONTH)]).unwrap();
        record
    }

    /// A had record of no kind (one the files made, as every had record on production is), titled `title`: a track for each of
    /// `lengths`, each a file read that long (ms; none, not read yet).
    pub fn untyped(cat: &Catalogue, title: &str, lengths: &[Option<i64>]) -> i64 {
        let record = cat.record_for_tests(title, lengths.len());
        cat.copy_for_tests(record, FolderKey::of_row(0));
        let db = cat.db();
        let tracks: Vec<i64> = db.prepare("SELECT id FROM tracks WHERE record = ?1 ORDER BY number").unwrap().query_map([record], |r| r.get(0)).unwrap().collect::<rusqlite::Result<_>>().unwrap();
        for (track, ms) in tracks.iter().zip(lengths) {
            db.execute("UPDATE files SET duration_ms = ?2 WHERE track = ?1", params![track, ms]).unwrap();
        }
        record
    }

    /// RT01's clock in the tests: now, and a month.
    pub const NOW: i64 = 1_800_000_000;

    /// A record of this title, not had.
    pub fn record(cat: &Catalogue, title: &str) -> String {
        let db = cat.db();
        db.execute("INSERT INTO records (born, title, artist) VALUES (1, ?1, 'Glass Harbour')", [title]).unwrap();
        ids::record(db.last_insert_rowid())
    }

    pub const MONTH: i64 = 30 * 86_400;

    pub const ID_B: &str = "00000000-0000-4000-8000-000000000a02";

    pub const ID_C: &str = "00000000-0000-4000-8000-000000000a03";
}
