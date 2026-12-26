//! A record's tracklists, one row per reference (SCENARIOS-VR01 VR7 (b), H5; OQ-VR-5 (b), the owner 2026-11-20: "one list per
//! release, agreeing ones folded"), and the administrator's pick among them, named by its reference (VR5, RV-4).
//!
//! - **A list's key** is the record, and the reference it was read for (source, kind, value): a release (or a Bandcamp page)
//!   read directly; a release read through a group or a master where the record holds that release (`how` "group"), else the
//!   group or master itself. A re-read of one reference replaces that row alone (VR6 (c)); another reference of the source
//!   leaves it be (VR23). 0.17's rows, one per source, come keyed by none (kind and value empty) until 0.18's step keys them
//!   (VR42).
//! - **A guess's list** is one whose reference was found by a name search alone and never confirmed (`how` "search",
//!   `confirmed` 0: VR8, H1). Today's one pairing confirms it (RV-22), stored by the rule and dropped by it when the files
//!   stop matching (`Catalogue::confirm_paired`, SCENARIOS-RV AC1-AC11); a hand's word (Confirm, That's it) is `how` "hand",
//!   which the rule never touches (AC10).
//! - **The pick** is the hand's alone (VR10): `records.counting` names its source and `counting_ref` its kind and value.
//!   Nothing works a count out.
use anyhow::Result;
use rusqlite::Connection;

/// Before the records' schema: 0.17's `reference_tracks` (one row per source) set aside to be carried, and the facts table of an
/// earlier 0.18 build (one row per source, its value never none) let go of, as nothing wrote it yet (H3, H4; no backwards
/// compatibility). Whether the lists were set aside.
pub(super) fn reshape_before(conn: &Connection) -> Result<bool> {
    // SE2: the records' tables read here, made as the records.
    let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let has = |table: &str, column: &str| -> Result<bool> {
        Ok(conn.prepare(&format!("SELECT 1 FROM pragma_table_info('{table}') WHERE name = ?1"))?.exists([column])?)
    };
    let exists = |table: &str| -> Result<bool> { Ok(conn.prepare("SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1")?.exists([table])?) };
    if exists("facts")? && !has("facts", "ref")? {
        conn.execute_batch("DROP TABLE facts;")?;
    }
    if exists("reference_tracks")? && !has("reference_tracks", "kind")? {
        conn.execute_batch("ALTER TABLE reference_tracks RENAME TO reference_tracks_017;")?;
        return Ok(true);
    }
    Ok(false)
}

/// After the records' schema: 0.17's lists carried whole into the table keyed by reference, each keyed by none until 0.18's step
/// keys it (VR42), its tracks and its `at` as they were.
pub(super) fn reshape_after(conn: &Connection, set_aside: bool) -> Result<()> {
    // SE2: the records' tables written here, made as the records.
    let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    if set_aside {
        conn.execute_batch(
            "INSERT OR IGNORE INTO reference_tracks (record, source, kind, value, tracks, at) SELECT record, source, '', '', tracks, at FROM reference_tracks_017;
             DROP TABLE reference_tracks_017;",
        )?;
    }
    Ok(())
}
