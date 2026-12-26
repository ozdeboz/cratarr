//! What the trait's methods from `store`'s `catalogue::editions` read of their own file, as it held it.
use cratarr_domain::ids::ArtistId;
use std::collections::{BTreeSet, HashMap};

use anyhow::Result;
use rusqlite::Connection;

use cratarr_domain::ids::served as ids;

/// A record as editions are told apart (`groups_of`): its id, the artists credited on it, its title's key (`identity::title_key`),
/// its MusicBrainz release groups, how many live tracks it has, and whether a main library holds a copy of it.
#[derive(Debug, Clone, Default)]
pub struct Facts {
    pub id: i64,
    pub artists: BTreeSet<ArtistId>,
    pub key: String,
    pub groups: BTreeSet<String>,
    pub tracks: usize,
    /// Whether a list gives its tracks (`reference_tracks`): a record not had shown with what it holds.
    pub listed: bool,
    pub main: bool,
    /// The records it is linked to as an edition by evidence stored at a join (WM.12's placement: `edition_links`).
    pub linked: BTreeSet<i64>,
}

fn id_list(ids: &[i64]) -> String {
    ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}

/// These records' facts as `groups_of` tells editions apart, the live ones alone, each once, in their order: a few queries whatever
/// their number.
pub fn facts_in(db: &Connection, records: &[i64], mains: &[i64]) -> Result<Vec<Facts>> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    use cratarr_domain::identity::title_key;
    let mut seen = BTreeSet::new();
    let asked: Vec<i64> = records.iter().copied().filter(|r| seen.insert(*r)).collect();
    let list = id_list(&asked);
    let mut by_id: HashMap<i64, Facts> = HashMap::new();
    let mut st = db.prepare(&format!("SELECT id, COALESCE(title, '') FROM records WHERE id IN ({list}) AND merged_into IS NULL AND retired_at IS NULL"))?;
    for row in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
        let (id, title) = row?;
        by_id.insert(id, Facts { id, key: title_key(&title), ..Facts::default() });
    }
    let mut st = db.prepare(&format!("SELECT record, of FROM edition_links WHERE record IN ({list}) OR of IN ({list})"))?;
    for row in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))? {
        let (record, of) = row?;
        if let Some(f) = by_id.get_mut(&record) {
            f.linked.insert(of);
        }
        if let Some(f) = by_id.get_mut(&of) {
            f.linked.insert(record);
        }
    }
    let mut st = db.prepare(&format!("SELECT record, artist FROM record_artists WHERE record IN ({list})"))?;
    for row in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))? {
        let (record, artist) = row?;
        if let Some(f) = by_id.get_mut(&record) {
            f.artists.insert(ArtistId::from_raw(artist));
        }
    }
    let subjects = asked.iter().map(|r| format!("'{}'", ids::record(*r))).collect::<Vec<_>>().join(",");
    let mut st = db.prepare(&format!("SELECT subject, value FROM \"references\" WHERE source = 'musicbrainz' AND kind = 'release-group' AND subject IN ({subjects})"))?;
    for row in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
        let (subject, value) = row?;
        if let Some(f) = ids::record_number(&subject).and_then(|r| by_id.get_mut(&r)) {
            f.groups.insert(value.to_ascii_lowercase());
        }
    }
    let mut st = db.prepare(&format!("SELECT record, count(*) FROM tracks WHERE record IN ({list}) AND retired_at IS NULL GROUP BY record"))?;
    for row in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))? {
        let (record, n) = row?;
        if let Some(f) = by_id.get_mut(&record) {
            f.tracks = usize::try_from(n).unwrap_or(0);
        }
    }
    let mut st = db.prepare(&format!("SELECT DISTINCT record FROM reference_tracks WHERE record IN ({list})"))?;
    for row in st.query_map([], |r| r.get::<_, i64>(0))? {
        if let Some(f) = by_id.get_mut(&row?) {
            f.listed = true;
        }
    }
    if !mains.is_empty() {
        let mut st = db.prepare(&format!(
            "SELECT DISTINCT t.record FROM tracks t JOIN files f ON f.track = t.id WHERE t.record IN ({list}) AND t.retired_at IS NULL AND {} AND f.folder IN ({})",
            cratarr_store::catalogue::PRESENT_F,
            id_list(mains)
        ))?;
        for row in st.query_map([], |r| r.get::<_, i64>(0))? {
            if let Some(f) = by_id.get_mut(&row?) {
                f.main = true;
            }
        }
    }
    Ok(asked.into_iter().filter_map(|r| by_id.remove(&r)).collect())
}

/// RG6 (PA6, the libraries switched on): which of these records hold copies in the catalogue folders `off` alone (the libraries a
/// viewer has switched off, other accounts' own music among them where it is off): every present file of their live tracks there. One
/// holding no copy (a record not had) is not. Nothing off: none.
pub fn hidden_in(db: &Connection, records: &[i64], off: &[i64]) -> Result<BTreeSet<i64>> {
    if off.is_empty() || records.is_empty() {
        return Ok(BTreeSet::new());
    }
    let mut st = db.prepare(&format!(
        "SELECT t.record FROM tracks t JOIN files f ON f.track = t.id WHERE t.record IN ({}) AND t.retired_at IS NULL AND {} GROUP BY t.record HAVING sum(f.folder NOT IN ({})) = 0",
        id_list(records),
        cratarr_store::catalogue::PRESENT_F,
        id_list(off)
    ))?;
    let hidden = st.query_map([], |r| r.get::<_, i64>(0))?.collect::<rusqlite::Result<_>>()?;
    Ok(hidden)
}
