//! A record's picture in Cratarr's own store (SCENARIOS-COUPLING COU.11, COU.12, COU.20; SCENARIOS-DC1 FA14; T-COU-7, T-COU-8,
//! T-COU-15, T-COU-20, T-COU-21; the owner, 2026-11-20 21:42, "Cover in the database"): the chosen cover is kept as the picture's
//! bytes (T-COU-7: it shows with every service off), its type, its source, who and when, by record. Nothing is written into or beside
//! a file (GEN.58): the files keep their own pictures, and a copy shown as a copy shows its own.
//!
//! - **What shows** is the record's one picture resolver's (`cratarr_domain::picture`): the chosen cover; else the deciding copy's
//!   files' picture; else the first service's picture kept as it answered (`first`), until a hand picks.
//! - **How it was chosen** (`how`): `hand` (Change cover), `kept` (Replace's "keep the old one", a replaced file's picture kept
//!   before it went to the trash: T-COU-8, T-COU-15), `017` (a 0.17 Change cover carried at 0.18's step, its run kept in `run`:
//!   its Undo drops it, T-COU-21), `first` (a service's, where the files have none: below the files).
//! - **A merge keeps the later pick** (T-COU-20), the other a candidate; retention forgets them with their record (RT01).
//! - **The stamp** (`print`) changes with each pick, so every surface and the device's covers feed take it at once.


pub(super) const SCHEMA: &str = "
-- COU.11 (FA14, T-COU-7): a record's chosen cover, kept as its picture's bytes: its type, its source (`upload`, `coverartarchive`,
-- `discogs`, `files@<library>` for a copy's own picture kept), who and when, how it was chosen (`hand`, `kept`, `017`, `first`) and,
-- for a 0.17 pick carried at the step, the file run it came from. One a record.
-- `change`: the Change on the one path that picked it (its Undo's check).
CREATE TABLE IF NOT EXISTS record_covers (
  record INTEGER PRIMARY KEY, bytes BLOB NOT NULL, mime TEXT NOT NULL, source TEXT NOT NULL, who TEXT, at INTEGER NOT NULL,
  how TEXT NOT NULL, run INTEGER, change INTEGER);
-- T-COU-20 (FA14): a pick a merge set aside, kept as a candidate of the record it went into.
CREATE TABLE IF NOT EXISTS cover_candidates (
  record INTEGER NOT NULL, bytes BLOB NOT NULL, mime TEXT NOT NULL, source TEXT NOT NULL, who TEXT, at INTEGER NOT NULL, how TEXT NOT NULL,
  PRIMARY KEY (record, at, source)) WITHOUT ROWID;
";
/// Its table's start, as the catalogue file's open steps list it.
pub const OPEN: cratarr_core::db::step::Step = cratarr_core::schema_step!("creating the records' kept covers", SCHEMA);
