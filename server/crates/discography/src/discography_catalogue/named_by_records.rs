//! An artist here by name alone, linked by the records the house has (ART-5): a record had is tied to its release, and that release's
//! credit names its artists with their ids. Surer than MusicBrainz asked for the name, and nothing outside is asked.
use std::collections::{BTreeMap, BTreeSet, HashMap};

use anyhow::Result;
use cratarr_catalogue::catalogue::identity::Ref;
use cratarr_domain::identity::artist_key;
use cratarr_domain::ids::ArtistId;
use cratarr_domain::ids::served as ids;
use rusqlite::Connection;

/// The sources whose credits name an artist by an id of theirs.
const NAMING: [&str; 2] = ["musicbrainz", "discogs"];

/// Which id is theirs: the one id the credits of the records had give their name, where one artist here bears it. None where two
/// bear the name (which of them is meant, no name says), or where the records name two (two artists of one name). Pure.
pub fn theirs(bearers: usize, named: &BTreeSet<String>) -> Option<&str> {
    let mut ids = named.iter();
    match (bearers, ids.next(), ids.next()) {
        (1, Some(id), None) => Some(id),
        _ => None,
    }
}

/// Whether an artist holds an id at a source.
fn holds(db: &Connection, artist: ArtistId, source: &str) -> Result<bool> {
    Ok(db
        .prepare_cached("SELECT EXISTS (SELECT 1 FROM \"references\" WHERE subject = ?1 AND source = ?2 AND kind = 'artist')")?
        .query_row([&ids::artist(artist.number()), source], |r| r.get(0))?)
}

/// The artists here their records name (ART-5), one or (`only` none) all, each once a source with the id it is: those who bear their
/// name alone and hold no id at that source (`theirs`), the id held by no one else. Various Artists is no one. Every credit kept is
/// read, so on a reader; nothing is written, nothing asked outside.
pub fn named_in(db: &Connection, only: Option<ArtistId>) -> Result<Vec<(ArtistId, Ref)>> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    if let Some(one) = only
        && holds(db, one, NAMING[0])?
        && holds(db, one, NAMING[1])?
    {
        return Ok(Vec::new());
    }
    let mut bearers: HashMap<String, Vec<ArtistId>> = HashMap::new();
    let mut st = db.prepare_cached(
        "SELECT a.id, a.key FROM artists a WHERE a.merged_into IS NULL AND NOT EXISTS (SELECT 1 FROM forgotten g WHERE g.subject = 'ar-' || a.id)",
    )?;
    for row in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
        let (artist, key) = row?;
        bearers.entry(key).or_default().push(ArtistId::from_raw(artist));
    }
    if let Some(one) = only {
        bearers.retain(|_, a| a.contains(&one));
    }
    // Credits of a record had alone: one opened from a source's list was credited by the name in the first place.
    let mut named: BTreeMap<(String, String), BTreeSet<String>> = BTreeMap::new();
    let mut st = db.prepare_cached(
        "SELECT DISTINCT c.source, c.name, c.person FROM credits c
         WHERE c.word = 'artist' AND c.guess = 0 AND COALESCE(c.person, '') <> ''
           AND EXISTS (SELECT 1 FROM tracks t WHERE t.record = c.record AND t.retired_at IS NULL)",
    )?;
    for row in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))? {
        let (source, name, person) = row?;
        let key = artist_key(&name);
        if NAMING.contains(&source.as_str()) && bearers.contains_key(&key) && !cratarr_rules::crates::various(&name) {
            named.entry((key, source)).or_default().insert(person.to_ascii_lowercase());
        }
    }
    let mut out = Vec::new();
    for ((key, source), found) in &named {
        let bearing = bearers.get(key).map_or(&[][..], Vec::as_slice);
        let (Some(id), [artist]) = (theirs(bearing.len(), found), bearing) else { continue };
        let r = Ref::new(source, "artist", id);
        if !holds(db, *artist, source)? && super::records::subjects_in(db, &r)?.is_empty() {
            out.push((*artist, r));
        }
    }
    Ok(out)
}

/// The ids `named_in` found given to their artists, kept as a link's (`link`), in the caller's transaction: how many. One who came to
/// hold an id there meanwhile, or an id someone else holds by now, stays as it is.
pub fn link_in(tx: &Connection, named: &[(ArtistId, Ref)], at: i64) -> Result<usize> {
    let mut linked = 0;
    for (artist, r) in named {
        if !holds(tx, *artist, &r.source)? && super::records::put_reference(tx, &ids::artist(artist.number()), r, "link", at, false)?.kept() {
            linked += 1;
        }
    }
    Ok(linked)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cratarr_catalogue::catalogue::credits::CreditRow;
    use cratarr_store::catalogue::Catalogue;
    use rusqlite::params;

    const NIGHT_MB: &str = "00000000-0000-4000-8000-00000000a501";

    /// A record, had (a track of it here) or not.
    fn record(db: &Connection, title: &str, had: bool) -> i64 {
        db.execute("INSERT INTO records (born, title) VALUES (1, ?1)", [title]).unwrap();
        let record = db.last_insert_rowid();
        if had {
            db.execute("INSERT INTO tracks (born, record, disc, number) VALUES (1, ?1, 1, 1)", [record]).unwrap();
        }
        record
    }

    /// `source`'s credit of a record: its artist `name` with the id `person`, on its fifth track where `on_a_track`.
    fn credit(db: &Connection, record: i64, source: &str, name: &str, person: &str, on_a_track: bool, guess: bool) {
        let track = if on_a_track { vec![(1, 5)] } else { Vec::new() };
        let row = CreditRow { track, person: Some(person.into()), name: name.into(), word: "artist".into(), ..Default::default() };
        super::super::credits::keep_credits_in(db, record, source, &format!("release:{record}-{person}"), Some(&[row]), guess, 1).unwrap();
    }

    fn artist(db: &Connection, name: &str) -> ArtistId {
        ArtistId::from_raw(crate::artists::give_artist(db, name, 1).unwrap())
    }

    /// Named and linked, one or all.
    fn linked(db: &Connection, only: Option<ArtistId>) -> Vec<(ArtistId, Ref)> {
        let named = named_in(db, only).unwrap();
        assert_eq!(link_in(db, &named, 7).unwrap(), named.len());
        named
    }

    fn held(db: &Connection, artist: ArtistId) -> Vec<(String, String, String)> {
        db.prepare("SELECT source, value, how FROM \"references\" WHERE subject = ?1 ORDER BY source, value")
            .unwrap()
            .query_map([ids::artist(artist.number())], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    }

    /// ART-5: an artist here by name alone (a track on a compilation) is linked by the compilation's own release, at each source that
    /// names them, with nothing asked. Red first: no one is.
    #[test]
    fn an_artist_is_linked_by_the_records_the_house_has() {
        let cat = Catalogue::open(None).unwrap();
        let db = &*cat.db();
        let night = artist(db, "Night Order");
        let (film, mixes) = (record(db, "Film Music", true), record(db, "Mixes 1", true));
        credit(db, film, "discogs", "Night Order", "3909", true, false);
        credit(db, mixes, "discogs", "Night Order", "3909", true, false);
        credit(db, film, "musicbrainz", "night order", &NIGHT_MB.to_uppercase(), true, false);
        assert_eq!(held(db, night), [], "by its name alone");
        assert_eq!(linked(db, Some(night)), [(night, Ref::new("discogs", "artist", "3909")), (night, Ref::new("musicbrainz", "artist", NIGHT_MB))]);
        let link = |source: &str, id: &str| (source.to_string(), id.to_string(), "link".to_string());
        assert_eq!(held(db, night), [link("discogs", "3909"), link("musicbrainz", NIGHT_MB)]);
        assert_eq!(linked(db, None), [], "once");
        assert_eq!(link_in(db, &[(night, Ref::new("discogs", "artist", "4000"))], 8).unwrap(), 0, "never a second id a source");
    }

    /// ART-5's Never: no id where the name could be another's, or the record is not the house's.
    #[test]
    fn a_name_alone_links_no_one() {
        let cat = Catalogue::open(None).unwrap();
        let db = &*cat.db();
        let (a, b, opened_only, d) = (record(db, "A", true), record(db, "B", true), record(db, "Opened", false), record(db, "D", true));
        // Two records name two artists of one name.
        let rone = artist(db, "Rone");
        credit(db, a, "discogs", "Rone", "11", false, false);
        credit(db, b, "discogs", "Rone", "12", false, false);
        // Two artists here bear the name.
        let twins = [artist(db, "Moonchild"), artist(db, "Moonchild")];
        credit(db, a, "musicbrainz", "Moonchild", "00000000-0000-4000-8000-00000000a511", true, false);
        // Named by a record not had alone, or by a guessed release.
        let (opened, guessed) = (artist(db, "Opened One"), artist(db, "Guessed One"));
        credit(db, opened_only, "discogs", "Opened One", "13", false, false);
        credit(db, d, "discogs", "Guessed One", "14", false, true);
        // The id is another artist's already; and one who holds an id there gets no second.
        let (holder, other, tied) = (artist(db, "Holder"), artist(db, "Other"), artist(db, "Tied"));
        for (who, id) in [(holder, "15"), (tied, "16")] {
            db.execute("INSERT INTO \"references\" (subject, source, kind, value, at, how) VALUES (?1, 'discogs', 'artist', ?2, 1, 'link')", params![ids::artist(who.number()), id])
                .unwrap();
        }
        credit(db, b, "discogs", "Other", "15", true, false);
        credit(db, a, "discogs", "Tied", "17", true, false);
        // Various Artists is no one.
        let various = artist(db, "Various Artists");
        credit(db, d, "discogs", "Various Artists", "194", false, false);
        assert_eq!(linked(db, None), []);
        for who in [rone, twins[0], twins[1], opened, guessed, other, various] {
            assert_eq!(held(db, who), [], "{who:?}");
        }
        assert_eq!(held(db, tied).len(), 1, "one id a source");
    }

    /// Which id is theirs, case by case.
    #[test]
    fn one_bearer_and_one_id_are_a_link() {
        let ids = |ids: &[&str]| ids.iter().map(|i| i.to_string()).collect::<BTreeSet<_>>();
        let rows: [(usize, &[&str], Option<&str>); 5] = [(1, &["3909"], Some("3909")), (1, &[], None), (1, &["1", "2"], None), (2, &["3909"], None), (0, &["3909"], None)];
        for (bearers, named, id) in rows {
            assert_eq!(theirs(bearers, &ids(named)), id, "{bearers} of the name, {named:?}");
        }
    }
}
