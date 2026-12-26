//! What the trait's methods from `store`'s `catalogue::facts` read of their own file, as it held it.
use anyhow::Result;
use rusqlite::{Connection, params};


/// One source's value of a record's fact: the reference it was read for (`kind:value`, '' none), its value (none: asked, none
/// found, VR3, VR40), and when.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    pub fact: String,
    pub source: String,
    pub of: String,
    pub value: Option<String>,
    pub at: i64,
}

/// A reference as a fact row keys it: `kind:value`.
pub fn of_ref(kind: &str, value: &str) -> String {
    format!("{kind}:{value}")
}

/// `Catalogue::said` in the caller's transaction.
pub(super) fn said_in(tx: &Connection, record: i64, fact: &str, source: &str, of: &str, value: Option<&str>, at: i64) -> Result<()> {
    // SE2: the records' tables written here, made as the records.
    let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    tx.prepare_cached(
        "INSERT INTO facts (record, fact, source, ref, value, at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT (record, fact, source, ref) DO UPDATE SET value = excluded.value, at = excluded.at
         WHERE value IS NOT excluded.value OR at IS NOT excluded.at",
    )?
    .execute(params![record, fact, source, of, value, at])?;
    Ok(())
}

/// A merged record's facts onto the record it went into (FA16, VR41): each row moves; where both hold one source's value for one
/// reference, the later `at` stays, whichever way the merge runs. None left on `from`. In the caller's transaction.
pub(super) fn merge_in(tx: &Connection, from: i64, into: i64) -> Result<()> {
    // SE2: the records' tables written here, made as the records.
    let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    tx.execute(
        "INSERT INTO facts (record, fact, source, ref, value, at) SELECT ?2, fact, source, ref, value, at FROM facts WHERE record = ?1 AND true
         ON CONFLICT (record, fact, source, ref) DO UPDATE SET value = excluded.value, at = excluded.at WHERE excluded.at > facts.at",
        params![from, into],
    )?;
    tx.execute("DELETE FROM facts WHERE record = ?1", [from])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discography_catalogue::{CatalogueOwed, CatalogueRecordRows};
    use crate::discography_data::UserDataOverrides;

    const T1: i64 = 1_772_539_200;
    const T2: i64 = T1 + 86_400;
    const R1: &str = "release:R1";
    const D1: &str = "release:D1";

    fn said(fact: &str, source: &str, of: &str, value: &str, at: i64) -> Said {
        Said { fact: fact.into(), source: source.into(), of: of.into(), value: Some(value.into()), at }
    }

    /// FA15 (the store's data commit): a re-read replaces its source's value; another source's row stays, with its `at`, through a
    /// switch; the hand's stay in `record_overrides`, read as the hand's; each change is owed to the change log (LV1). Red first:
    /// no table for a fact by source (today a record keeps its winner only, `records.year`). Changed by design in its key alone
    /// (VR40, H4): a release's year lives on its reference, `R1`.
    #[test]
    fn a_reread_replaces_its_sources_value() {
        let cat = crate::discography_catalogue::testing::open_with_owed(None, Vec::new()).unwrap();
        let ud = cratarr_store::userdata::UserData::open(None).unwrap();
        let night_ferry = cat.record_for_tests("Night Ferry", 10);
        let owed = || cat.owed_records(10).unwrap().iter().filter(|o| o.record == night_ferry).count();
        let all = cat.owed_records(100).unwrap();
        cat.file().write_blocking(|cat_tx| cat.owed_moved(cat_tx, &all)).unwrap();
        // MusicBrainz's year, 2014 at t1; Discogs' 2014.
        cat.file().write_blocking(|cat_tx| cat.said(cat_tx, night_ferry, "year", "musicbrainz", R1, Some("2014"), T1)).unwrap();
        assert_eq!(owed(), 1, "logged");
        let all = cat.owed_records(100).unwrap();
        cat.file().write_blocking(|cat_tx| cat.owed_moved(cat_tx, &all)).unwrap();
        cat.file().write_blocking(|cat_tx| cat.said(cat_tx, night_ferry, "year", "discogs", D1, Some("2014"), T1)).unwrap();
        assert_eq!(owed(), 1, "logged");
        let all = cat.owed_records(100).unwrap();
        cat.file().write_blocking(|cat_tx| cat.owed_moved(cat_tx, &all)).unwrap();
        // A re-read at t2 gives 2015.
        cat.file().write_blocking(|cat_tx| cat.said(cat_tx, night_ferry, "year", "musicbrainz", R1, Some("2015"), T2)).unwrap();
        assert_eq!(owed(), 1, "logged");
        let all = cat.owed_records(100).unwrap();
        cat.file().write_blocking(|cat_tx| cat.owed_moved(cat_tx, &all)).unwrap();
        // The same again changes nothing, and owes nothing.
        cat.file().write_blocking(|cat_tx| cat.said(cat_tx, night_ferry, "year", "musicbrainz", R1, Some("2015"), T2)).unwrap();
        assert_eq!(owed(), 0, "nothing changed, nothing owed");
        // Then Discogs is switched off: nothing here reads the switch, and no row goes.
        assert_eq!(cat.facts_said(night_ferry).unwrap(), [said("year", "discogs", D1, "2014", T1), said("year", "musicbrainz", R1, "2015", T2)]);
        let rows: i64 = cat.db().query_row("SELECT count(*) FROM facts WHERE record = ?1 AND fact = 'year' AND source = 'musicbrainz'", [night_ferry], |r| r.get(0)).unwrap();
        assert_eq!(rows, 1, "never two rows of one source for one fact");
        // The hand's year stays the user data's, read as the hand's: none of it here.
        let album = cratarr_domain::ids::served::record(night_ferry);
        ud.file().write_blocking(|ud_tx| ud.set_overrides(ud_tx, std::slice::from_ref(&album), &[("year".into(), Some(serde_json::json!(2013)))], T2)).unwrap();
        assert!(ud.overrides().unwrap().contains_key(&album), "the hand's in record_overrides");
        assert!(cat.facts_said(night_ferry).unwrap().iter().all(|s| s.source != "hand"), "never a hand row here");
    }
}
