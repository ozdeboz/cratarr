//! What the trait's methods from `store`'s `catalogue::artists` read of their own file, as it held it.
use cratarr_domain::ids::ArtistId;
use cratarr_domain::ids::FolderKey;
use std::collections::{BTreeSet, HashMap};

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};

#[cfg(test)]
use cratarr_store::catalogue::Catalogue;
use cratarr_core::now;
use cratarr_domain::ids::served as ids;
// SE2: an artist given, their number and the alias holder are the discography crate's.
use cratarr_store::artists::next_number;

/// What an artist is now (ENT.4): known, joined into another, forgotten since a time (its tombstone kept), or never made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtistState {
    Known,
    Merged { into: i64 },
    Forgotten { since: i64 },
    Never,
}

/// One credit of a record (`record_artists`'s row), as a join keeps what it took to put it back.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CreditKept {
    pub record: i64,
    pub position: i64,
    pub how: String,
    pub phrase: Option<String>,
    pub spelled: Option<String>,
    pub spelled_key: Option<String>,
    pub files: Option<i64>,
    pub folder: Option<FolderKey>,
    pub rank: Option<i64>,
}

/// What a hand join moved in the catalogue (MATCH.8), kept with its Change so its Undo puts each back where it was: `from`'s
/// credits re-keyed onto `into` (`moved`, the records) or let go where `into` was credited already (`dropped`); its references and
/// relations, now `into`'s; the aliases the join gave `into` (its name, by the hand).
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Joined {
    pub from: i64,
    pub into: i64,
    pub moved: Vec<i64>,
    pub dropped: Vec<CreditKept>,
    pub references: Vec<(String, String, String)>,
    pub relations: Vec<(String, String, String)>,
    pub aliases: Vec<String>,
    /// MATCH.11, MATCH.12: the hand credits' places (record, position) and the files' credits kept beside them that named it.
    #[serde(default)]
    pub hand: Vec<(i64, i64)>,
    #[serde(default)]
    pub files_kept: Vec<(i64, i64)>,
}

/// An artist as their page names them (C55): their name, their number among the artists of their name, and whether another
/// artist has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Named {
    pub id: i64,
    pub name: String,
    pub number: Option<i64>,
    pub namesakes: bool,
}

/// The artist a key names (T-NAMES-6): the one whose shown name it is, its key following its name (T-NAMES-14); among namesakes the
/// first, the lowest of those not forgotten (C55: a bare name from outside opens the first). An artist joined into another answers
/// none: its name is no one's any more.
pub(super) fn artist_by_key(db: &Connection, key: &str) -> Result<Option<i64>> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    Ok(db.prepare_cached("SELECT min(id) FROM artists WHERE key = ?1 AND merged_into IS NULL")?.query_row([key], |r| r.get(0))?)
}

/// Every key's artist, as a files' name with no id is credited by (C55's first of the shown name); a spelling no artist's shown name
/// has, the artist whose files spell it so (`record_artists.spelled_key`), so a renamed artist's files never make another of their
/// old name (NAMES.6, NAMES.9).
pub(super) fn every_artist(db: &Connection) -> Result<HashMap<String, i64>> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let mut st = db.prepare_cached(
        "SELECT key, min(id) FROM artists WHERE merged_into IS NULL GROUP BY key
         UNION ALL
         SELECT ra.spelled_key, min(ra.artist) FROM record_artists ra JOIN artists a ON a.id = ra.artist
         WHERE ra.spelled_key IS NOT NULL AND a.merged_into IS NULL AND ra.spelled_key NOT IN (SELECT key FROM artists WHERE merged_into IS NULL)
         GROUP BY ra.spelled_key",
    )?;
    let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Every artist's id by key, these names' among them, in the caller's transaction: at first start the migration's.
pub(super) fn artists_in(tx: &Connection, names: &BTreeSet<String>, born: i64) -> Result<HashMap<String, i64>> {
    let mut known = every_artist(tx)?;
    for name in names {
        let key = cratarr_domain::identity::artist_key(name);
        // Two spellings of a new name meet here: the first gives the id, the second finds it.
        if !known.contains_key(&key) {
            let id = crate::artists::give_artist(tx, name, born)?;
            known.insert(key, id);
        }
    }
    Ok(known)
}

/// An artist's shown name set to `name` (NAMES.1's rule's answer, or a hand's): its key follows (T-NAMES-14), and its number with
/// it, its own where that key never gave it to another, else the key's next (C55). Whether anything changed.
fn named_again(tx: &Connection, artist: ArtistId, name: &str) -> Result<bool> {
    // SE2: the records' tables written here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let key = cratarr_domain::identity::artist_key(name);
    let Some((was, was_key)): Option<(String, String)> = tx.prepare_cached("SELECT name, key FROM artists WHERE id = ?1")?.query_row([artist.number()], |r| Ok((r.get(0)?, r.get(1)?))).optional()? else {
        return Ok(false);
    };
    if was == name && was_key == key {
        return Ok(false);
    }
    tx.prepare_cached("UPDATE artists SET name = ?2, key = ?3 WHERE id = ?1")?.execute(params![artist.number(), name, key])?;
    if was_key != key {
        let own: Option<i64> = tx.prepare_cached("SELECT number FROM artist_numbers WHERE artist = ?1")?.query_row([artist.number()], |r| r.get(0)).optional()?;
        let theirs = |n: i64| -> Result<bool> {
            let given = tx.prepare_cached("SELECT artist FROM artist_numbers_given WHERE key = ?1 AND number = ?2")?.query_row(params![key, n], |r| r.get(0)).optional()?.map(ArtistId::from_raw);
            let held = tx.prepare_cached("SELECT artist FROM artist_numbers WHERE key = ?1 AND number = ?2")?.query_row(params![key, n], |r| r.get(0)).optional()?.map(ArtistId::from_raw);
            Ok(given.is_none_or(|a| a == artist) && held.is_none_or(|a| a == artist))
        };
        let n = match own {
            Some(n) if theirs(n)? => n,
            _ => next_number(tx, &key)?,
        };
        tx.prepare_cached("INSERT INTO artist_numbers (artist, key, number) VALUES (?1, ?2, ?3) ON CONFLICT (artist) DO UPDATE SET key = excluded.key, number = excluded.number")?
            .execute(params![artist.number(), key, n])?;
        tx.prepare_cached("INSERT OR IGNORE INTO artist_numbers_given (key, number, artist) VALUES (?1, ?2, ?3)")?.execute(params![key, n, artist.number()])?;
    }
    Ok(true)
}

/// What names each artist by its own id, as the catalogue keeps it (NAMES.1's inputs): the names its files spell it with beside its
/// own id (each with its files in main libraries and in the others; `library` the copy's folder), each source's kept answer, and the
/// hand's.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NameSaid {
    /// (name, folder, rank, files): rank 2 a main library's copy (`copies::keeping`).
    pub files: Vec<(String, i64, i64, u32)>,
    pub said: Vec<cratarr_domain::artist::Said>,
    pub hand: Option<String>,
}

/// Each artist's name inputs, these artists' or every one's.
pub(super) fn names_said(db: &Connection, only: Option<i64>) -> Result<HashMap<i64, NameSaid>> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let mut out: HashMap<i64, NameSaid> = HashMap::new();
    let filter = only.map_or(String::new(), |a| format!(" AND ra.artist = {a}"));
    let mut st = db.prepare(&format!(
        "SELECT ra.artist, ra.spelled, ra.rank, COALESCE(ra.folder, 0), sum(COALESCE(ra.files, 0)) FROM record_artists ra JOIN records r ON r.id = ra.record
         WHERE ra.how = 'files' AND ra.spelled IS NOT NULL AND r.merged_into IS NULL AND r.retired_at IS NULL{filter}
         GROUP BY ra.artist, ra.spelled, ra.rank, ra.folder ORDER BY ra.artist, ra.spelled"
    ))?;
    for row in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<i64>>(2)?, r.get::<_, i64>(3)?, r.get::<_, i64>(4)?)))? {
        let (artist, name, rank, folder, files) = row?;
        out.entry(artist).or_default().files.push((name, folder, rank.unwrap_or(2), u32::try_from(files).unwrap_or(u32::MAX)));
    }
    let filter = only.map_or(String::new(), |a| format!(" WHERE artist = {a}"));
    let mut st = db.prepare(&format!("SELECT artist, source, name, at FROM artist_said{filter} ORDER BY artist, source"))?;
    for row in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<String>>(2)?, r.get::<_, i64>(3)?)))? {
        let (artist, source, name, at) = row?;
        let e = out.entry(artist).or_default();
        if source == "hand" {
            e.hand = name;
        } else {
            e.said.push(cratarr_domain::artist::Said { source, name, at });
        }
    }
    Ok(out)
}

/// An artist's files' names as NAMES.1's rule reads them: a main library's apart from the others' (`library` names the folder).
pub fn files_names(files: &[(String, i64, i64, u32)], library: impl Fn(i64) -> String) -> Vec<cratarr_domain::artist::FilesName> {
    let mut out: Vec<cratarr_domain::artist::FilesName> = Vec::new();
    for (name, folder, rank, n) in files {
        let i = match out.iter().position(|f| &f.name == name) {
            Some(i) => i,
            None => {
                out.push(cratarr_domain::artist::FilesName { name: name.clone(), ..Default::default() });
                out.len() - 1
            }
        };
        let side = if *rank >= 2 { &mut out[i].main } else { &mut out[i].own };
        match side.iter_mut().find(|(l, _)| *l == library(*folder)) {
            Some((_, m)) => *m += n,
            None => side.push((library(*folder), *n)),
        }
    }
    out
}

/// Every artist's name worked out again from what names it (NAMES.1): the hand's, its files' beside its own id, the services' kept
/// answers, the names others hold by their own id. Those named anew follow it (`named_again`); one nothing names keeps the name it
/// was made by. The artists whose name changed. In the caller's transaction.
pub fn names_again(tx: &Connection) -> Result<Vec<i64>> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let all = names_said(tx, None)?;
    let held: Vec<(i64, &str)> = all
        .iter()
        .flat_map(|(a, s)| s.files.iter().map(move |f| (*a, f.0.as_str())).chain(s.said.iter().filter_map(move |x| x.name.as_deref().map(|n| (*a, n)))))
        .collect();
    let others = cratarr_domain::identity::held_by_others(&held);
    let merged: std::collections::HashSet<i64> = tx.prepare("SELECT id FROM artists WHERE merged_into IS NOT NULL")?.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    let mut changed = Vec::new();
    for (artist, said) in &all {
        if merged.contains(artist) {
            continue;
        }
        let files = files_names(&said.files, |f| f.to_string());
        let theirs = others.get(artist).cloned().unwrap_or_default();
        if let Some(name) = cratarr_domain::artist::resolve_name(said.hand.as_deref(), &files, &said.said, &theirs)
            && named_again(tx, ArtistId::from_raw(*artist), &name.shown.value)?
        {
            changed.push(*artist);
        }
    }
    files_aliases_again(tx)?;
    Ok(changed)
}

/// Every live artist's aliases from its files (MATCH.2; REL.7: search and matching only, never joining): each spelling its files give
/// beside its own id whose key is not its shown name's, kept as a relation of kind `alias` by `files`; one its files no longer give
/// goes. Only what changed is written (an artist's view owes nothing else). In the caller's transaction.
fn files_aliases_again(tx: &Connection) -> Result<()> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    const GIVEN: &str = "FROM record_artists ra JOIN records r ON r.id = ra.record JOIN artists a ON a.id = ra.artist
         WHERE ra.spelled_key IS NOT NULL AND ra.spelled_key <> a.key AND a.merged_into IS NULL AND r.merged_into IS NULL AND r.retired_at IS NULL";
    tx.execute(
        &format!(
            "DELETE FROM artist_relations WHERE kind = 'alias' AND source = 'files'
               AND NOT EXISTS (SELECT 1 {GIVEN} AND ra.artist = artist_relations.artist AND 'name:' || ra.spelled_key = artist_relations.ref)"
        ),
        [],
    )?;
    tx.execute(
        &format!(
            "INSERT OR IGNORE INTO artist_relations (artist, kind, ref, name, past, source, at)
             SELECT ra.artist, 'alias', 'name:' || ra.spelled_key, min(ra.spelled), 0, 'files', ?1 {GIVEN} GROUP BY ra.artist, ra.spelled_key"
        ),
        [now()],
    )?;
    Ok(())
}

/// Notes where each artist's id from before 0.16 went, in the transaction that gives them, as the map commits with what it
/// maps. The table alone says: `key` is what the hash was made of, so no name needs looking up. Safe to repeat. The count of
/// rows new here. Tests' only, through the catalogue's helper of the same name: 0.16's first start, its one other caller, went.
#[cfg(any(test, feature = "test-utils"))]
pub(super) fn note_artists_moved(tx: &Connection) -> Result<usize> {
    // SE2: the records' tables written here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let mut note = tx.prepare_cached("INSERT OR IGNORE INTO artist_moved (old, id) VALUES (?1, ?2)")?;
    let mut noted = 0;
    for (key, id) in every_artist(tx)? {
        noted += note.execute(params![ids::old_artist(&key), id])?;
    }
    Ok(noted)
}

/// Who an open of a source's id is before anything is asked (RF13, the review of runs 11 and 12, RB6): the artist who holds the id;
/// else the one live artist of the name holding no id at that source, whom the id goes to only where it is the source's first sure
/// match for the name: the one case its answer decides; else a new artist, whatever it would answer (no live artist of the name, two
/// or more, or one holding another id there).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opening {
    Held(i64),
    Decides(i64),
    New,
}

/// `Opening` as `db` reads it (a forgotten artist's row goes, RT01b, its tombstone kept).
pub fn opening_in(db: &Connection, r: &cratarr_catalogue::catalogue::identity::Ref, name: &str) -> Result<Opening> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let held: Vec<String> = db
        .prepare_cached("SELECT subject FROM \"references\" WHERE source = ?1 AND kind = ?2 AND value = ?3 ORDER BY subject")?
        .query_map(params![r.source, r.kind, r.value], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    if let Some(artist) = held.iter().find_map(|s| ids::artist_number(s)) {
        return Ok(Opening::Held(artist));
    }
    let named: Vec<(i64, bool)> = db
        .prepare_cached(
            "SELECT a.id, EXISTS (SELECT 1 FROM \"references\" f WHERE f.subject = 'ar-' || a.id AND f.source = ?2 AND f.kind = ?3)
             FROM artists a WHERE a.key = ?1 AND NOT EXISTS (SELECT 1 FROM forgotten g WHERE g.subject = 'ar-' || a.id) ORDER BY a.id",
        )?
        .query_map(params![cratarr_domain::identity::artist_key(name), r.source, r.kind], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(match named.as_slice() {
        [(only, false)] => Opening::Decides(*only),
        _ => Opening::New,
    })
}

/// `Catalogue::artist_by_reference` in the caller's transaction: the artist who holds `r`; else, where `sure`, the one live artist of
/// the name holding none of that source's ids; else one made (the name's next number); the one found or made given it, `how`.
pub(super) fn by_reference_in(tx: &Connection, r: &cratarr_catalogue::catalogue::identity::Ref, name: &str, how: &str, sure: bool, at: i64) -> Result<i64> {
    let artist = match opening_in(tx, r, name)? {
        Opening::Held(artist) => return Ok(artist),
        Opening::Decides(only) if sure => only,
        _ => crate::artists::give_artist(tx, name, at)?,
    };
    super::records::put_reference(tx, &ids::artist(artist), r, how, at, false)?;
    Ok(artist)
}

/// The artists 0.19.1's step joins (the owner, 2026-12-08: "the rows made so far are joined by the upgrade's step"): a second artist a
/// file's credit made of one artist's name (YIN YIN beside YĪN YĪN, Curren$y beside Curren$y), (`from`, `into`): `from` holds no
/// MusicBrainz id; exactly one artist holding one has a name alike (`identity::alike_key`); and every record crediting `from`
/// credits `into` too. Names alone join nothing elsewhere: two artists with ids are two (Salamanda), and one whose records stand
/// apart is left to Health's "maybe one artist". `artists`: (id, name, holds an id); `credited`: (record, artist). Pure.
pub fn id_twins(artists: &[(i64, String, bool)], credited: &[(i64, i64)]) -> Vec<(i64, i64)> {
    let key = |n: &str| cratarr_domain::identity::alike_key(n);
    let mut by_record: std::collections::HashMap<i64, std::collections::HashSet<i64>> = std::collections::HashMap::new();
    for (record, artist) in credited {
        by_record.entry(*record).or_default().insert(*artist);
    }
    let mut out = Vec::new();
    for (from, name, held) in artists.iter().filter(|(_, _, held)| !held) {
        let _ = held;
        let k = key(name);
        let holders: Vec<i64> = artists.iter().filter(|(id, n, held)| *held && id != from && !k.is_empty() && key(n) == k).map(|(id, ..)| *id).collect();
        let [into] = holders.as_slice() else { continue };
        let records: Vec<&std::collections::HashSet<i64>> = by_record.values().filter(|a| a.contains(from)).collect();
        if !records.is_empty() && records.iter().all(|a| a.contains(into)) {
            out.push((*from, *into));
        }
    }
    out.sort_unstable();
    out
}

#[cfg(test)]
mod apart_tests {
    use cratarr_store::catalogue::Catalogue;
    use crate::discography_catalogue::{CatalogueArtists, CatalogueArtistJoins, CatalogueHandCredits};

    /// Keep apart (the owner, 2026-12-08): every pair of the artists kept, smaller first, by its Change; a pair kept already keeps
    /// its first Change; the Undo lets its own pairs go, no other's.
    #[test]
    fn artists_kept_apart_are_kept_by_their_change_until_undone() {
        let cat = Catalogue::open(None).unwrap();
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.keep_apart(cat_tx, &[7, 3, 5].map(cratarr_domain::ids::ArtistId::from_raw), 41, 1_800_000_000)).unwrap(), 3);
        assert_eq!(cat.kept_apart().unwrap(), vec![(3, 5), (3, 7), (5, 7)]);
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.keep_apart(cat_tx, &[5, 3, 9].map(cratarr_domain::ids::ArtistId::from_raw), 42, 1_800_000_100)).unwrap(), 2, "(3, 5) kept already");
        assert!(cat.apart_kept_by(41).unwrap() && cat.apart_kept_by(42).unwrap());
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.unkeep_apart(cat_tx, 41)).unwrap(), 3);
        assert_eq!(cat.kept_apart().unwrap(), vec![(3, 9), (5, 9)], "42's own stay");
        assert!(!cat.apart_kept_by(41).unwrap());
    }

    /// The owner, 2026-12-08: a hand credit's new artist ("Sirius Mo" typed while "Siriusmo" is here) is kept apart from each
    /// artist alike by the hand's Change, never from one merely near ("Siriusmos"), never from itself; its Undo lets them go.
    #[test]
    fn a_hand_made_artist_is_kept_apart_from_those_alike_by_its_change() {
        let cat = Catalogue::open(None).unwrap();
        let (one, two, near) = (cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Siriusmo")).unwrap(), cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "SIRIUSMO!")).unwrap(), cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Siriusmos")).unwrap());
        let made = cat.file().write_blocking(|cat_tx| cat.artist_by_hand(cat_tx, "Sirius Mo", 1_800_000_000)).unwrap();
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.keep_made_apart(cat_tx, made, 77, 1_800_000_000)).unwrap(), 2);
        let mut want = vec![(one.min(made), one.max(made)), (two.min(made), two.max(made))];
        want.sort_unstable();
        assert_eq!(cat.kept_apart().unwrap(), want);
        assert!(!cat.kept_apart().unwrap().iter().any(|(a, b)| *a == near || *b == near));
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.unkeep_apart(cat_tx, 77)).unwrap(), 2, "undone with the hand's change");
        assert!(cat.kept_apart().unwrap().is_empty());
    }
}

#[cfg(test)]
mod id_twins_tests {
    use super::id_twins;

    #[test]
    fn a_no_id_artist_whose_every_record_credits_its_alike_id_holder_is_joined_into_it() {
        let artists = |v: &[(i64, &str, bool)]| v.iter().map(|(i, n, m)| (*i, n.to_string(), *m)).collect::<Vec<_>>();
        let a = artists(&[
            (3880, "YIN YIN", false),
            (3921, "YĪN YĪN", true),
            (4436, "Curren$y", false),
            (4478, "Curren$y", true),
            (3409, "The Alchemist", true),
            (3016, "Salamanda", true),
            (4069, "Salamanda", true),
            (10, "Bonobo", false),
            (11, "bonobo", true),
            (20, "Lone", false),
            (21, "LONE", true),
            (22, "Lone.", true),
            (30, "Gone", false),
            (31, "gone", true),
        ]);
        let credited = [
            (2583, 3921), (2583, 3880), (2782, 3880), (2782, 3921),
            (16942, 4436), (16942, 4478), (3356, 4478), (3356, 3409),
            (1, 3016), (2, 4069),
            (5, 10), (6, 11), (6, 10),
            (7, 20), (7, 21), (7, 22),
        ];
        assert_eq!(id_twins(&a, &credited), [(3880, 3921), (4436, 4478)]);
        // Bonobo: one of its records credits no id holder (a record apart, Health's). Lone: two id holders alike, which is not told.
        // Gone: no record credits it. Salamanda: both hold ids.
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discography_catalogue::{CatalogueArtists, CatalogueForgetting};
    use cratarr_catalogue::catalogue_ext::CatalogueServedRows;

    /// SE1 (SCENARIOS-S3: writes only inside `write(|tx| …)`, atomic by construction), a row and its number (`artist_for`:
    /// the artist, then its number among its name's, then the number given). The fault hook fails the second write. RED before
    /// SE1: the artist stands without its number, and a view of two artists of its name can't tell them apart.
    #[test]
    fn se1_an_artist_made_part_way_leaves_nothing() {
        let cat = Catalogue::open(None).unwrap();
        cat.catalogue_file().fail_write_at_for_tests(Some(2));
        assert!(cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Glass Harbour")).is_err(), "its second write was failed");
        cat.catalogue_file().fail_write_at_for_tests(None);
        let unnumbered: i64 = cat
            .db()
            .query_row("SELECT count(*) FROM artists a WHERE NOT EXISTS (SELECT 1 FROM artist_numbers n WHERE n.artist = a.id)", [], |r| r.get(0))
            .unwrap();
        assert_eq!(unnumbered, 0, "no artist without its number");
    }

    fn names(list: &[&str]) -> BTreeSet<String> {
        list.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn one_name_is_one_artist() {
        let cat = Catalogue::open(None).unwrap();
        let guns = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Guns N’ Roses")).unwrap();
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "guns n' roses")).unwrap(), guns, "case and typographic quotes are no other name");
        assert_ne!(cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Björk")).unwrap(), cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Bjork")).unwrap(), "a letter is");
        assert_eq!(cat.artist_of("GUNS N' ROSES").unwrap(), Some(guns));
        assert_eq!(cat.artist_of("Nobody Yet").unwrap(), None);
        assert_eq!(cat.artist_of("Nobody Yet").unwrap(), None, "looking gave no id");

        // Two spellings first met together are one too, by the first in order.
        let known = cat.file().write_blocking(|cat_tx| cat.artists_for(cat_tx, &names(&["THE ORB", "The Orb", "Björk"]))).unwrap();
        assert_eq!(known.len(), 4, "{known:?}");
        assert_eq!(known[&cratarr_domain::identity::artist_key("the orb")], cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "The Orb")).unwrap());
        let rows: Vec<(String, String)> = cat.db().prepare("SELECT name, key FROM artists ORDER BY id").unwrap().query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(Result::unwrap).collect();
        let written = |n: &str, k: &str| (n.to_string(), k.to_string());
        assert_eq!(rows, [written("Guns N’ Roses", "guns n' roses"), written("Björk", "björk"), written("Bjork", "bjork"), written("THE ORB", "the orb")]);
        assert_eq!(cat.artist_ids().unwrap(), known);
    }

    /// CR3, as for records: in a new file `ar-12` in a favourite or a crate must not quietly name another artist.
    #[test]
    fn a_fresh_start_numbers_artists_above_every_old_artist_id() {
        let cat = Catalogue::open(None).unwrap();
        cat.file().write_blocking(|cat_tx| cat.number_above(cat_tx, 3_000_000)).unwrap();
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "New")).unwrap(), 3_000_001);
        assert_eq!(cat.top_id().unwrap(), 3_000_001, "what the user data remembers next");
        let fresh = Catalogue::open(None).unwrap();
        assert_eq!(fresh.file().write_blocking(|cat_tx| fresh.artist_for(cat_tx, "New")).unwrap(), 1, "as any new catalogue");
        assert_eq!(fresh.top_id().unwrap(), 1, "an artist counts though no track was given");
    }

    /// A split leaves two rows of one key, and the name stays with the first (Q37: none is built yet, the table allows it).
    #[test]
    fn a_name_two_artists_share_means_the_first() {
        let cat = Catalogue::open(None).unwrap();
        let first = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Air")).unwrap();
        cat.db().execute("INSERT INTO artists (born, name, key) VALUES (1, 'Air', 'air')", []).unwrap();
        assert_eq!((cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Air")).unwrap(), cat.artist_of("Air").unwrap()), (first, Some(first)));
        assert_eq!(cat.artist_ids().unwrap()["air"], first);
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.artists_for(cat_tx, &names(&["Air"]))).unwrap()["air"], first);
    }

    /// C55 (the owner, 2026-11-16): each artist of a name gets a number once, in the order they were made, the first 1: those from
    /// before the numbers as the catalogue opens, those made since as they are made. A forgotten artist keeps theirs (RT01b), so
    /// it is never given again.
    #[test]
    fn same_name_artists_are_numbered_once_for_life() {
        let cat = Catalogue::open(None).unwrap();
        for name in ["Air", "Rone", "AIR"] {
            cat.db().execute("INSERT INTO artists (born, name, key) VALUES (1, ?1, ?2)", params![name, cratarr_domain::identity::artist_key(name)]).unwrap();
        }
        assert_eq!(crate::discography_catalogue::testing::number_all(&cat.db()).unwrap(), 3, "those from before");
        assert_eq!(crate::discography_catalogue::testing::number_all(&cat.db()).unwrap(), 0, "once");
        let number = |artist: i64| cat.db().query_row("SELECT number FROM artist_numbers WHERE artist = ?1", [artist], |r| r.get::<_, i64>(0)).optional().unwrap();
        assert_eq!([1, 2, 3].map(number), [Some(1), Some(1), Some(2)], "in the order they were made, a name's own count");
        let rone = cat.file().write_blocking(|cat_tx| cat.artist_apart(cat_tx, "Rone")).unwrap();
        assert_eq!(cat.artist_named(ArtistId::from_raw(rone)).unwrap().map(|n| (n.name, n.number, n.namesakes)), Some(("Rone".to_string(), Some(2), true)));
        assert_eq!(cat.artist_named(ArtistId::from_raw(3)).unwrap().map(|n| n.namesakes), Some(true), "AIR shares Air's name");
        let older: BTreeSet<i64> = [1, 2, 3].into();
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.forget_quiet_artists(cat_tx, now() + 2 * 86_400, &older)).unwrap(), [rone]);
        assert_eq!(cat.artist_named(ArtistId::from_raw(rone)).unwrap(), None, "forgotten");
        assert_eq!(number(rone), Some(2), "their number stays theirs");
        let next = cat.file().write_blocking(|cat_tx| cat.artist_apart(cat_tx, "rone")).unwrap();
        assert_eq!(number(next), Some(3), "and is not given again");
        assert_eq!(cat.artist_named(ArtistId::from_raw(2)).unwrap().map(|n| (n.number, n.namesakes)), Some((Some(1), true)));
    }

    /// NAMES.14 (OQ-NAMES-3 (a)): a source asked again that again answers none keeps its time, as the same name read again does, so
    /// the library's print is unchanged and nothing is built. Red first: none again took the new time, and each background read of
    /// an artist with no name there moved the print and owed a build of no folder (0.19's chain after an empty folder pass).
    #[test]
    fn none_read_again_keeps_its_time_and_the_print() {
        let cat = Catalogue::open(None).unwrap();
        let artist = ArtistId::from_raw(cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Nameless Elsewhere")).unwrap());
        cat.file().write_blocking(|cat_tx| cat.keep_artist_said(cat_tx, artist, "musicbrainz", None, 1_000)).unwrap();
        let print = cat.served_fingerprint().unwrap();
        assert!(!cat.file().write_blocking(|cat_tx| cat.keep_artist_said(cat_tx, artist, "musicbrainz", None, 2_000)).unwrap(), "no name shown changed");
        assert_eq!(cat.served_fingerprint().unwrap(), print, "none again: the print as it was");
        let said: (i64, i64) = {
            let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
            cat.db().query_row("SELECT at, read_at FROM artist_said WHERE artist = ?1", [artist.number()], |r| Ok((r.get(0)?, r.get(1)?))).unwrap()
        };
        assert_eq!(said, (1_000, 2_000), "said since the first none; read at the second");
        // A name after none is said from its read.
        cat.file().write_blocking(|cat_tx| cat.keep_artist_said(cat_tx, artist, "musicbrainz", Some("Nameless"), 3_000)).unwrap();
        assert_ne!(cat.served_fingerprint().unwrap(), print, "a name after none: built");
    }

    /// OQ-NAMES-3 (a): the first to answer *that still answers* stays shown, so a source's `at` is when it began to say what it says
    /// now. The same name read again keeps its time; another name is said from its read (a source renamed is no longer the first
    /// to answer its old name). Red first: another name kept the old time, so the renaming source stayed first and showed its new
    /// name above one that answered before it.
    #[test]
    fn another_name_is_said_from_its_read() {
        let cat = Catalogue::open(None).unwrap();
        let artist = ArtistId::from_raw(cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Night Harbour")).unwrap());
        let at = |cat: &Catalogue| -> i64 {
            let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
            cat.db().query_row("SELECT at FROM artist_said WHERE artist = ?1 AND source = 'musicbrainz'", [artist.number()], |r| r.get(0)).unwrap()
        };
        cat.file().write_blocking(|cat_tx| cat.keep_artist_said(cat_tx, artist, "musicbrainz", Some("Night Harbour"), 100)).unwrap();
        cat.file().write_blocking(|cat_tx| cat.keep_artist_said(cat_tx, artist, "musicbrainz", Some("Night Harbour"), 150)).unwrap();
        assert_eq!(at(&cat), 100, "the same name again: said since its first read");
        cat.file().write_blocking(|cat_tx| cat.keep_artist_said(cat_tx, artist, "musicbrainz", Some("Night Harbour (UK)"), 200)).unwrap();
        assert_eq!(at(&cat), 200, "another name: said from its read");
        // A re-spelling is the same name by the one rule agreement has (`identity::one_name`): case and typographic quotes.
        cat.file().write_blocking(|cat_tx| cat.keep_artist_said(cat_tx, artist, "musicbrainz", Some("NIGHT HARBOUR (uk)"), 300)).unwrap();
        assert_eq!(at(&cat), 200, "the same name by one_name: said since 200");
    }

    /// C55: a bare name from outside (Home Assistant, an old address) opens the first artist of it, the lowest number of those not
    /// forgotten, as it always meant the first id; one made since of the name is no answer to it.
    #[test]
    fn a_bare_name_opens_the_first() {
        let cat = Catalogue::open(None).unwrap();
        let first = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Rone")).unwrap();
        let second = cat.file().write_blocking(|cat_tx| cat.artist_apart(cat_tx, "RONE")).unwrap();
        assert_ne!(first, second);
        assert_eq!((cat.artist_of("rone").unwrap(), cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Rone")).unwrap()), (Some(first), first));
        assert_eq!(cat.artist_ids().unwrap()["rone"], first);
        assert_eq!([first, second].map(|a| cat.artist_named(ArtistId::from_raw(a)).unwrap().and_then(|n| n.number)), [Some(1), Some(2)]);
        let kept: BTreeSet<i64> = [second].into();
        assert_eq!(cat.file().write_blocking(|cat_tx| cat.forget_quiet_artists(cat_tx, now() + 2 * 86_400, &kept)).unwrap(), [first]);
        assert_eq!(cat.artist_of("Rone").unwrap(), Some(second), "the first left: the lowest number now");
    }
}
