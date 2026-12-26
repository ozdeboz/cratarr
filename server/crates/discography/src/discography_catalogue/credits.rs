//! What the trait's methods from `store`'s `catalogue::credits` read of their own file, as it held it.
use cratarr_domain::ids::FolderKey;
use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};

use cratarr_catalogue::catalogue::credits::CreditRow;
use cratarr_catalogue::catalogue::credits::Kept;
use cratarr_catalogue::catalogue::credits::Presents;
use cratarr_catalogue::catalogue::credits::ROLE_TAGS;
use cratarr_catalogue::catalogue_folder_rules::CatalogueFolderRules;

fn track_text(track: &[(u32, u32)]) -> Option<String> {
    (!track.is_empty()).then(|| track.iter().map(|(d, p)| format!("{d}-{p}")).collect::<Vec<_>>().join(","))
}

/// `disc-position` items read back.
pub fn track_of(text: Option<&str>) -> Vec<(u32, u32)> {
    text.unwrap_or_default()
        .split(',')
        .filter_map(|x| {
            let (d, p) = x.trim().split_once('-')?;
            Some((d.parse().ok()?, p.parse().ok()?))
        })
        .collect()
}

fn attributes_text(a: &[String]) -> Option<String> {
    (!a.is_empty()).then(|| a.join("\u{1f}"))
}

fn attributes_of(text: Option<String>) -> Vec<String> {
    text.map(|t| t.split('\u{1f}').map(str::to_string).filter(|a| !a.is_empty()).collect()).unwrap_or_default()
}

/// The rows a record keeps for a source and reference, in order.
fn kept_in(tx: &Connection, record: i64, source: &str, of: &str) -> Result<Vec<(CreditRow, bool)>> {
    // SE2: the records' tables read here, made as the records.
    let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    Ok(tx
        .prepare_cached(
            "SELECT track, tracks_said, person, name, credited_as, word, attributes, phrase, guess FROM credits WHERE record = ?1 AND source = ?2 AND ref = ?3 ORDER BY n",
        )?
        .query_map(params![record, source, of], |r| {
            Ok((
                CreditRow {
                    track: track_of(r.get::<_, Option<String>>(0)?.as_deref()),
                    tracks_said: r.get(1)?,
                    person: r.get(2)?,
                    name: r.get(3)?,
                    credited_as: r.get(4)?,
                    word: r.get(5)?,
                    attributes: attributes_of(r.get(6)?),
                    phrase: r.get(7)?,
                },
                r.get::<_, bool>(8)?,
            ))
        })?
        .collect::<rusqlite::Result<_>>()?)
}

/// `Catalogue::keep_credits` in the caller's transaction: whether anything changed.
pub fn keep_credits_in(tx: &Connection, record: i64, source: &str, of: &str, rows: Option<&[CreditRow]>, guess: bool, at: i64) -> Result<bool> {
    // SE2: the records' tables written here, made as the records.
    let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let now: Vec<(CreditRow, bool)> = rows.unwrap_or_default().iter().map(|r| (r.clone(), guess)).collect();
    let changed = kept_in(tx, record, source, of)? != now;
    if changed {
        tx.prepare_cached("DELETE FROM credits WHERE record = ?1 AND source = ?2 AND ref = ?3")?.execute(params![record, source, of])?;
        let mut ins = tx.prepare_cached(
            "INSERT INTO credits (record, source, ref, n, track, tracks_said, person, name, credited_as, word, attributes, phrase, guess, at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
        )?;
        for (n, (r, g)) in now.iter().enumerate() {
            ins.execute(params![
                record,
                source,
                of,
                n as i64,
                track_text(&r.track),
                r.tracks_said,
                r.person,
                r.name,
                r.credited_as,
                r.word,
                attributes_text(&r.attributes),
                r.phrase,
                g,
                at
            ])?;
        }
    }
    // FA15: the source asked, with its time; none where it found none (VR40). Its value names how many it gave.
    super::facts::said_in(tx, record, "credits", source, of, rows.map(|r| r.len().to_string()).as_deref(), at)?;
    Ok(changed)
}

/// A merged record's credits onto the record it went into (FA16): a source's rows for a reference the other holds too give way to
/// the later read. None left on `from`. In the caller's transaction.
pub(super) fn merge_in(tx: &Connection, from: i64, into: i64) -> Result<()> {
    // SE2: the records' tables written here, made as the records.
    let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    tx.execute(
        "DELETE FROM credits WHERE record = ?2 AND EXISTS (SELECT 1 FROM credits c WHERE c.record = ?1 AND c.source = credits.source AND c.ref = credits.ref
           AND c.at > (SELECT max(at) FROM credits d WHERE d.record = ?2 AND d.source = credits.source AND d.ref = credits.ref))",
        params![from, into],
    )?;
    tx.execute(
        "INSERT OR IGNORE INTO credits (record, source, ref, n, track, tracks_said, person, name, credited_as, word, attributes, phrase, guess, at)
         SELECT ?2, source, ref, n, track, tracks_said, person, name, credited_as, word, attributes, phrase, guess, at FROM credits c WHERE record = ?1
           AND NOT EXISTS (SELECT 1 FROM credits d WHERE d.record = ?2 AND d.source = c.source AND d.ref = c.ref)",
        params![from, into],
    )?;
    tx.execute("DELETE FROM credits WHERE record = ?1", [from])?;
    Ok(())
}

/// Every credit a record keeps, every source's, in order. On the caller's connection.
pub fn credits_in(db: &Connection, record: i64) -> Result<Vec<Kept>> {
    // SE2: the records' tables read here, made as the records.
    let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    Ok(db
        .prepare_cached(
            "SELECT source, ref, track, tracks_said, person, name, credited_as, word, attributes, phrase, guess FROM credits WHERE record = ?1 ORDER BY source, ref, n",
        )?
        .query_map([record], |r| {
            Ok(Kept {
                source: r.get(0)?,
                of: r.get(1)?,
                row: CreditRow {
                    track: track_of(r.get::<_, Option<String>>(2)?.as_deref()),
                    tracks_said: r.get(3)?,
                    person: r.get(4)?,
                    name: r.get(5)?,
                    credited_as: r.get(6)?,
                    word: r.get(7)?,
                    attributes: attributes_of(r.get(8)?),
                    phrase: r.get(9)?,
                },
                guess: r.get(10)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
}

/// Whether a stored credit names this source's id (T-CRED-9: an open of a Listed person a credit names; T-CRED-10: an artist a
/// credit names is kept). On the caller's connection.
pub fn credited_in(db: &Connection, source: &str, person: &str) -> Result<bool> {
    // SE2: the records' tables read here, made as the records.
    let _discography = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    Ok(db.prepare_cached("SELECT 1 FROM credits WHERE source = ?1 AND person = ?2 AND guess = 0 LIMIT 1")?.query_row(params![source, person], |_| Ok(())).optional()?.is_some())
}

/// The copy whose files speak for a record's credits (FA2, T-CRED-3): a main library's, then Incoming's, then someone's own music
/// (where no other names the record), the first added within each; none where it has no present file.
fn deciding(present: &Presents, added: &std::collections::HashMap<i64, i64>, library: &dyn Fn(i64) -> cratarr_rules::holding::Library) -> Option<i64> {
    use cratarr_rules::holding::Library;
    present
        .keys()
        .filter(|f| **f >= 0)
        .min_by_key(|f| {
            let rank = match library(**f) {
                Library::Main => 0,
                Library::Incoming { .. } => 1,
                Library::Own(_) => 2,
            };
            (rank, added.get(f).copied().unwrap_or(i64::MAX), **f)
        })
        .copied()
}

/// The deciding copy's files' credits, track by track (CRED.4): each role tag's value as the file gives it, named `files@<folder>`
/// (an ID3v2 pair's instrument from its raw key: T-CRED-25), and its artist credit as an ordered list (CRED.24: ARTISTS, else ARTIST
/// as the library's separators split it, its ids, its title's guest, F54's placeholder). One query for every file's tags (CRED.22).
fn files_said(
    folder: FolderKey,
    files: &[(i64, cratarr_domain::facts::Present)],
    by_rel: &std::collections::HashMap<String, Vec<(String, String, String)>>,
    number_of: &std::collections::HashMap<i64, u32>,
    rules: &cratarr_store::catalogue::normalise::FolderRules,
) -> Vec<cratarr_domain::credits::Said> {
    use cratarr_domain::credits::{ListRole, On, Said, files_list};
    let source = format!("files@{}", folder.number());
    let keep = rules.encoding(folder).artist_keep.clone();
    let mut out = Vec::new();
    for (track, file) in files {
        let Some(&n) = number_of.get(track) else { continue };
        let tags = by_rel.get(&file.key).map(Vec::as_slice).unwrap_or_default();
        let all_of = |name: &str| tags.iter().filter(|(_, n, _)| n == name).map(|(_, _, v)| v.clone()).collect::<Vec<_>>();
        let on = On::Tracks(vec![n]);
        for (raw, name, value) in tags.iter().filter(|(_, n, _)| ROLE_TAGS.contains(&n.as_str())) {
            let word = match raw.split_once(':') {
                Some(("TIPL" | "TMCL", key)) if name == "performer" => format!("performer:{}", key.trim().to_lowercase()),
                _ => name.clone(),
            };
            // CRED.19 (c): a role value names each person its library's separators part ("Kerys Lae / Yann Tiersen"), and never more:
            // the library's rule, read as an artist list is (F54: no split of CRED's own).
            // CRED.19 (the owner, 2026-12-11): composer, lyricist, writer and remixer by the separators as written, a bare "/" too.
            let field = if cratarr_domain::list_values::ROLE_LIST_FIELDS.contains(&name.as_str()) { name.as_str() } else { "artist" };
            for person in rules.values(folder, field, std::slice::from_ref(value)) {
                out.push(Said { source: source.clone(), person: None, name: person, credited_as: None, word: word.clone(), attributes: Vec::new(), on: on.clone() });
            }
        }
        let line = all_of("artist").into_iter().next().unwrap_or_default();
        let listed = all_of("artists");
        let ids: Vec<String> = all_of("musicbrainz_artistid").iter().flat_map(|v| v.split(['/', ';']).map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect::<Vec<_>>()).collect();
        // SCENARIOS-JA: the list as every reader takes it (a join of the others, backed by nothing, out).
        let parts = if listed.is_empty() { rules.values(folder, "artist", &all_of("artist")) } else { rules.artists_listed(listed, &ids, &line) };
        let title = all_of("title").into_iter().next();
        for e in files_list(&line, &parts, &ids, title.as_deref(), &keep, &cratarr_rules::crates::placeholder) {
            let word = if e.role == ListRole::Featuring { "featuring" } else { "artist" };
            out.push(Said { source: source.clone(), person: e.person, name: e.name, credited_as: None, word: word.into(), attributes: Vec::new(), on: on.clone() });
        }
    }
    out
}

/// `?1, ?2, …` for `n` values.
fn marks(n: usize) -> String {
    (1..=n).map(|i| format!("?{i}")).collect::<Vec<_>>().join(", ")
}

/// The artists here a record's credits may name (T-CRED-4): those holding the ids they name, those of the names they give (each with
/// C55's number where another has the name), and the record's own artists. A query for the ids and one for the names, never one per
/// person (CRED.22).
fn here_in(tx: &Connection, record: i64, said: &[cratarr_domain::credits::Said]) -> Result<cratarr_domain::credits::Here> {
    // SE2: the records' tables read here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    use cratarr_domain::credits::{Artist, Here, Listed};
    let mut here = Here::default();
    const ARTIST: &str = "SELECT a.id, a.name, CASE WHEN EXISTS (SELECT 1 FROM artists b WHERE b.key = a.key AND b.id <> a.id) THEN n.number END
        FROM artists a LEFT JOIN artist_numbers n ON n.artist = a.id";
    let artist = |r: &rusqlite::Row, at: usize| -> rusqlite::Result<Artist> { Ok(Artist { id: cratarr_domain::ids::served::artist(r.get(at)?), name: r.get(at + 1)?, number: r.get(at + 2)? }) };
    let persons: Vec<Listed> = said.iter().filter_map(|s| s.person.clone()).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    if !persons.is_empty() {
        let values: Vec<String> = persons.iter().map(|p| p.id.clone()).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
        let sql = format!(
            "SELECT f.source, f.value, x.* FROM \"references\" f JOIN ({ARTIST}) x ON 'ar-' || x.id = f.subject WHERE f.kind = 'artist' AND f.value IN ({})",
            marks(values.len())
        );
        let mut st = tx.prepare(&sql)?;
        let found: Vec<(Listed, Artist)> = st
            .query_map(rusqlite::params_from_iter(values.iter()), |r| Ok((Listed { source: r.get(0)?, id: r.get(1)? }, artist(r, 2)?)))?
            .collect::<rusqlite::Result<_>>()?;
        here.by_ref = found.into_iter().filter(|(l, _)| persons.contains(l)).collect();
    }
    let keys: Vec<String> = said
        .iter()
        .flat_map(|s| std::iter::once(cratarr_domain::identity::artist_key(&s.name)).chain(s.credited_as.as_deref().map(cratarr_domain::identity::artist_key)))
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    if !keys.is_empty() {
        let sql = format!("SELECT x.* FROM ({ARTIST}) x JOIN artists k ON k.id = x.id WHERE k.key IN ({}) ORDER BY x.id", marks(keys.len()));
        let mut st = tx.prepare(&sql)?;
        here.by_name = st.query_map(rusqlite::params_from_iter(keys.iter()), |r| artist(r, 0))?.collect::<rusqlite::Result<_>>()?;
    }
    here.record_artists = tx
        .prepare_cached("SELECT artist FROM record_artists WHERE record = ?1 ORDER BY position")?
        .query_map([record], |r| r.get::<_, i64>(0))?
        .map(|r| r.map(cratarr_domain::ids::served::artist))
        .collect::<rusqlite::Result<_>>()?;
    Ok(here)
}

/// What a record's credits are worked out from, in the view's one read (HD14; CRED.2, CRED.22: one read per answer, never a query
/// per track or per person): the deciding copy's files' credits (`files_said`), every service's credits kept (a guess's left out:
/// T-CRED-13), each placed on the record's tracks by its list's pairing with the deciding copy (VR01, PAIR01; a MusicBrainz
/// release with no list kept, by disc and position), else at its own positions as written (T-CRED-6); the artists here
/// (`here_in`); the record's track numbers, in disc and place order (T-CRED-20).
pub fn credits_read_in(
    tx: &Connection,
    record: i64,
    library: &dyn Fn(i64) -> cratarr_rules::holding::Library,
    rules: &cratarr_store::catalogue::normalise::FolderRules,
) -> Result<cratarr_domain::credits::Credits> {
    use cratarr_domain::credits::{Credits, Listed, On, Said};
    use std::collections::{BTreeSet, HashMap};
    let tracks: Vec<(i64, i64, i64)> = tx
        .prepare_cached("SELECT id, COALESCE(disc, 1), COALESCE(number, 0) FROM tracks WHERE record = ?1 AND retired_at IS NULL ORDER BY COALESCE(disc, 1), COALESCE(number, 0), id")?
        .query_map([record], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let number_of: HashMap<i64, u32> = tracks.iter().enumerate().map(|(i, (id, _, _))| (*id, i as u32 + 1)).collect();
    let mut by_place: HashMap<(u32, u32), u32> = tracks.iter().enumerate().map(|(i, (_, d, n))| ((*d as u32, *n as u32), i as u32 + 1)).collect();
    let mut all: Vec<u32> = (1..=tracks.len() as u32).collect();
    let lists = super::lists::lists_in(tx, record)?;
    // A record not had has no tracks: its numbers are its first kept list's (the sources in the order asked).
    let not_had = tracks.is_empty();
    if not_had && let Some(l) = lists.iter().filter(|l| !l.tracks.is_empty() && !l.guessed).min_by_key(|l| cratarr_domain::facts::asked_at(&l.reference.source)) {
        by_place = l.tracks.iter().enumerate().map(|(i, t)| ((t.disc, t.position), i as u32 + 1)).collect();
        all = (1..=l.tracks.len() as u32).collect();
    }
    // The record's present files by folder (one query), and the deciding copy's named tags (one query): each of its files as the
    // pairing reads it (`TrackFacts::of`, its header's length), never a query per file (CRED.22).
    let mut present: Presents = Presents::new();
    let mut added: HashMap<i64, i64> = HashMap::new();
    let mut rels: HashMap<(i64, String), (i64, Option<i64>)> = HashMap::new();
    let mut st = tx.prepare_cached(&format!(
        "SELECT f.folder, f.rel, f.track, f.duration_ms, f.mtime FROM files f JOIN tracks t ON t.id = f.track WHERE t.record = ?1 AND t.retired_at IS NULL AND {} ORDER BY f.folder, f.rel",
        cratarr_store::catalogue::PRESENT_F
    ))?;
    for row in st.query_map([record], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?, r.get::<_, Option<i64>>(3)?, r.get::<_, i64>(4)?)))? {
        let (folder, rel, track, ms, mtime) = row?;
        let first = added.entry(folder).or_insert(mtime);
        *first = (*first).min(mtime);
        present.entry(folder).or_default().push((track, cratarr_domain::facts::Present { key: rel.clone(), ..Default::default() }));
        rels.insert((folder, rel), (track, ms));
    }
    let decides = deciding(&present, &added, library);
    let mut by_rel: HashMap<String, Vec<(String, String, String)>> = HashMap::new();
    if let Some(folder) = decides {
        let mut st = tx.prepare_cached(
            "SELECT t.rel, t.raw, t.name, t.value FROM tags t JOIN files f ON f.folder = t.folder AND f.rel = t.rel JOIN tracks k ON k.id = f.track
             WHERE k.record = ?1 AND t.folder = ?2 AND t.name IS NOT NULL ORDER BY t.rel, t.n",
        )?;
        for row in st.query_map(params![record, folder], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?)))? {
            let (rel, raw, name, value) = row?;
            by_rel.entry(rel).or_default().push((raw, name, value));
        }
    }
    let files: Vec<(i64, cratarr_domain::facts::Present)> = decides
        .and_then(|f| present.get(&f).map(|v| (f, v)))
        .map(|(folder, v)| {
            v.iter()
                .map(|(track, p)| {
                    let read: Vec<(String, String)> = by_rel.get(&p.key).into_iter().flatten().map(|(_, n, v)| (n.clone(), v.clone())).collect();
                    let ms = rels.get(&(folder, p.key.clone())).and_then(|(_, ms)| *ms);
                    (*track, cratarr_domain::incoming::TrackFacts::of(&cratarr_domain::naming::Tags(read), &p.key, None).side(p.key.clone(), ms))
                })
                .collect()
        })
        .unwrap_or_default();
    let mut said: Vec<Said> = match decides {
        Some(folder) => files_said(FolderKey::of_row(folder), &files, &by_rel, &number_of, rules),
        None => Vec::new(),
    };
    let sides: Vec<cratarr_domain::facts::Present> = files.iter().map(|(_, p)| p.clone()).collect();
    let mut placing: std::collections::BTreeMap<(String, String), HashMap<(u32, u32), u32>> = std::collections::BTreeMap::new();
    for kept in credits_in(tx, record)?.into_iter().filter(|k| !k.guess) {
        let place = placing.entry((kept.source.clone(), kept.of.clone())).or_insert_with(|| {
            let (kind, value) = kept.of.split_once(':').unwrap_or(("", ""));
            let reference = cratarr_domain::facts::Reference::new(&kept.source, kind, value);
            match lists.iter().find(|l| l.reference == reference && !l.tracks.is_empty()) {
                // A record not had: its source's own list's places, as the record's numbers read them.
                Some(l) if not_had => l.tracks.iter().enumerate().map(|(i, t)| ((t.disc, t.position), i as u32 + 1)).collect(),
                Some(l) => cratarr_domain::facts::pairs_with(&l.tracks, &sides)
                    .into_iter()
                    .filter_map(|(t, f)| Some(((l.tracks[t].disc, l.tracks[t].position), *number_of.get(&files[f].0)?)))
                    .collect(),
                None if kept.source == "musicbrainz" => by_place.clone(),
                None => HashMap::new(),
            }
        });
        let on = if kept.row.track.is_empty() {
            On::Every
        } else {
            let placed: BTreeSet<u32> = kept.row.track.iter().filter_map(|p| place.get(p).copied()).collect();
            if placed.is_empty() {
                On::Unplaced(kept.row.tracks_said.clone().unwrap_or_else(|| kept.row.track.iter().map(|(d, p)| format!("{d}-{p}")).collect::<Vec<_>>().join(", ")))
            } else {
                On::Tracks(placed.into_iter().collect())
            }
        };
        said.push(Said {
            source: kept.source.clone(),
            person: kept.row.person.clone().map(|id| Listed { source: kept.source.clone(), id }),
            name: kept.row.name,
            credited_as: kept.row.credited_as,
            word: kept.row.word,
            attributes: kept.row.attributes,
            on,
        });
    }
    let said = split_by_sources(said);
    let here = here_in(tx, record, &said)?;
    Ok(Credits { said, here, all })
}

/// CRED.19 (b), through F54's one rule (`credit_parts`): a files' role value naming several people as one ("Kerys Lae & Yann Tiersen")
/// is each of them where a source names each on the same track in that role, their names joined the value; else it stays one. Never a
/// cut of CRED's own.
fn split_by_sources(said: Vec<cratarr_domain::credits::Said>) -> Vec<cratarr_domain::credits::Said> {
    use cratarr_domain::credits::{On, Said, role_of};
    let on_track = |on: &On, n: u32| match on {
        On::Every => true,
        On::Tracks(t) => t.contains(&n),
        On::Unplaced(_) => false,
    };
    let mut out: Vec<Said> = Vec::with_capacity(said.len());
    for s in &said {
        let (On::Tracks(t), true, Some(role)) = (&s.on, s.source.starts_with("files") && s.person.is_none(), role_of(&s.source, &s.word)) else {
            out.push(s.clone());
            continue;
        };
        let Some(&n) = t.first() else {
            out.push(s.clone());
            continue;
        };
        let parted = said
            .iter()
            .filter(|x| !x.source.starts_with("files") && role_of(&x.source, &x.word) == Some(role) && on_track(&x.on, n))
            .map(|x| cratarr_rules::names::Part { name: x.name.clone(), id: x.person.as_ref().map(|p| p.id.clone()), phrase: None })
            .collect::<Vec<_>>();
        let parts = cratarr_rules::names::credit_parts(&[cratarr_rules::names::Part { name: s.name.clone(), ..Default::default() }], &[], &parted).parts;
        if parts.len() > 1 {
            out.extend(parts.into_iter().map(|p| Said { name: p.name, ..s.clone() }));
        } else {
            out.push(s.clone());
        }
    }
    out
}

/// SCENARIOS-JA's backings by artist key: (JA.2 (b)) the live artists here tied to a MusicBrainz or Discogs artist, a reference
/// of any `how` but 'search' (MATCH.5's "tied": a search hit is none); (JA.2 (c)) those credited whole on a record by more than a
/// track's ARTISTS: a `record_artists` row of `how` 'listing' or 'hand', or a hand's credit (`record_credit_hand`). A row of `how`
/// 'files' is none: the record pass writes it from the album credit and the tracks' ARTISTS alike, so it cannot tell them apart.
pub fn join_backing_in(db: &Connection) -> Result<(std::collections::BTreeSet<String>, std::collections::BTreeSet<String>)> {
    const LIVE: &str = "a.merged_into IS NULL AND NOT EXISTS (SELECT 1 FROM forgotten g WHERE g.subject = 'ar-' || a.id)";
    let keys = |backed: &str| -> Result<std::collections::BTreeSet<String>> {
        let mut st = db.prepare(&format!("SELECT DISTINCT a.key FROM artists a WHERE {LIVE} AND ({backed})"))?;
        let out = st.query_map([], |r| r.get::<_, String>(0))?.collect::<rusqlite::Result<std::collections::BTreeSet<String>>>()?;
        Ok(out)
    };
    let tied = keys(
        "EXISTS (SELECT 1 FROM \"references\" r WHERE r.subject = 'ar-' || a.id AND r.source IN ('musicbrainz', 'discogs') AND r.kind = 'artist'
         AND r.how <> 'search')",
    )?;
    let own = keys(
        "EXISTS (SELECT 1 FROM record_artists ra WHERE ra.artist = a.id AND ra.how IN ('listing', 'hand'))
         OR EXISTS (SELECT 1 FROM record_credit_hand h WHERE h.artist = a.id)",
    )?;
    Ok((tied, own))
}
