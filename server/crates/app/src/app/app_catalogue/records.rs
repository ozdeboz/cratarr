//! What the trait's methods from `store`'s `catalogue::records` read of their own file, as it held it.
use cratarr_domain::ids::FolderKey;
use anyhow::Result;
use rusqlite::{Connection, OptionalExtension};

use cratarr_domain::ids::served as ids;

/// One edition a placement made joined to the record it was placed for, where `split_joins` says so (P24, K8): its tracks move to
/// that record (their ids stay, so their files, plays and favourites with them), then it merges in (`merge_records_in`: its
/// references, lists, credits, covers and placements follow, and its link goes). A search hit the record cannot take is let go of
/// alone and said in the log (P25); anything else refused leaves it whole. (edition, record) where it joined. In the caller's
/// transaction.
pub(super) fn join_split_in(tx: &Connection, split: i64, of: i64, how: &str) -> Result<Option<(i64, i64)>> {
    // SE2: the records' tables written here, made as the records.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    let (Some(split), Some(into)) = (cratarr_discography::records::merged_end(tx, split)?, cratarr_discography::records::merged_end(tx, of)?) else { return Ok(None) };
    if split == into {
        return Ok(None);
    }
    let holds: bool = tx
        .prepare_cached("SELECT EXISTS (SELECT 1 FROM files f JOIN tracks t ON t.id = f.track WHERE t.record = ?1 AND t.retired_at IS NULL AND f.gone_at IS NULL AND f.trashed IS NULL)")?
        .query_row([into], |r| r.get(0))?;
    if !cratarr_domain::identity::split_joins(how, holds, !retired(tx, &ids::record(into))?) {
        return Ok(None);
    }
    cratarr_catalogue::files::tracks_to_record(tx, split, into)?;
    tx.execute_batch("SAVEPOINT join_split")?;
    if let Err(e) = merge_records_in(tx, split, into) {
        tx.execute_batch("ROLLBACK TO join_split")?;
        let hits = cratarr_discography::discography_catalogue::records::let_go_hits(tx, &ids::record(split))?;
        tracing::info!(target: "library", split, into, hits, "a download's edition joined without its search hits, which its record cannot take: {e:#}");
        merge_records_in(tx, split, into)?;
    }
    tx.execute_batch("RELEASE join_split")?;
    Ok(Some((split, into)))
}

use cratarr_discography::discography_catalogue::records::Class;
use cratarr_discography::discography_catalogue::records::UNKNOWN_ALBUM;
use cratarr_discography::discography_catalogue::records::classes_of;
use cratarr_discography::discography_catalogue::records::contradicts;
use cratarr_discography::discography_catalogue::records::credited_or_named;
use cratarr_discography::discography_catalogue::records::first_ranked;
use cratarr_discography::discography_catalogue::records::joined_tracks_in;
use cratarr_discography::discography_catalogue::records::live_had;
use cratarr_discography::discography_catalogue::records::merge_records_in;
use cratarr_discography::discography_catalogue::records::refs_in;
use cratarr_discography::discography_catalogue::records::retired;
use cratarr_catalogue::catalogue_ext::records::two_copies_in;
use cratarr_discography::discography_catalogue::records::type_agrees;

/// Each record's tracks' places (`tracks.disc`, `tracks.number`) from its deciding copy (`first_ranked`: a main library's first; FA2,
/// D.1), in the record pass's transaction (SCENARIOS-COUPLING COU.5, COU.6, COU.19; T-COU-4, T-COU-10, T-COU-11; OQ-COU-1 (a)):
/// - **a list picked** orders the record: each of the copy's files at the place of the list's track it pairs with (COU.6 (c));
/// - **else your own files' numbers stand** (VR01: a record you have shows its files' list), each file's own (its tags', else its
///   name's leading number); a number changed outside Cratarr is read at the scan that sees its file change (COU.6 (d));
/// - **a file Cratarr placed, while as placed,** sits at the place it was placed for, between the files that pair with its
///   neighbours on the list it was fetched by where the copy numbers otherwise (T-COU-10), never at its own numbers (COU.5);
/// - a copy that no longer decides gives no place: the next one's numbers are read at that scan (COU.19).
/// Written where they differ, so a pass over a library as it was writes nothing. How many tracks moved.
#[expect(clippy::excessive_nesting, reason = "over the limit when it was set (decision 0117)")]
pub(super) fn record_places(tx: &Connection, albums: &[cratarr_catalogue::catalogue_ext::served::AlbumCopy], records: &[Option<i64>]) -> Result<usize> {
    // SE2: the catalogue's tables read here, made as the catalogue.
    let _catalogue = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Catalogue>();
    use cratarr_domain::facts::{Present, RefTrack, pairs_with};
    let mut moved = 0;
    // An album the pass gave no record (its tracks held by files gone a while elsewhere: another copy that went) is still its tracks'
    // record's copy: the one that decides once the other is gone (COU.19).
    let mut of_track = tx.prepare_cached("SELECT record FROM tracks WHERE id = ?1 AND retired_at IS NULL")?;
    let mut held: Vec<Option<i64>> = Vec::with_capacity(albums.len());
    for (a, record) in albums.iter().zip(records) {
        held.push(match record {
            Some(r) => Some(*r),
            None => match a.tracks.first() {
                Some((track, ..)) => of_track.query_row([track], |r| r.get::<_, Option<i64>>(0)).optional()?.flatten(),
                None => None,
            },
        });
    }
    for (record, a) in first_ranked(albums, &held) {
        let files: Vec<Present> = a.files.iter().map(|(folder, rel)| cratarr_catalogue::catalogue::provenance::present_in(tx, FolderKey::of_row(*folder), rel)).collect::<Result<_>>()?;
        let picked: Option<Vec<RefTrack>> = match cratarr_discography::discography_catalogue::lists::pick_in(tx, record)? {
            Some(p) => cratarr_discography::discography_catalogue::lists::lists_in(tx, record)?.into_iter().find(|l| l.reference == p).map(|l| l.tracks).filter(|t| !t.is_empty()),
            None => None,
        };
        let mut places: Vec<Option<(u32, Option<u32>)>> = vec![None; files.len()];
        match &picked {
            Some(list) => {
                for (t, f) in pairs_with(list, &files) {
                    places[f] = Some((list[t].disc, Some(list[t].position)));
                }
            }
            None => {
                // The list a placed file was fetched by, to find its neighbours on it (T-COU-10): the record's judging lists.
                let lists: Vec<Vec<RefTrack>> = cratarr_discography::discography_catalogue::lists::lists_in(tx, record)?.into_iter().filter(|l| !l.guessed && !l.tracks.is_empty()).map(|l| l.tracks).collect();
                for (i, f) in files.iter().enumerate() {
                    places[i] = Some(match f.told {
                        Some((disc, number)) => {
                            let mut at = (disc, Some(number));
                            for list in lists.iter().filter(|l| l.iter().any(|t| (t.disc, t.position) == (disc, number))) {
                                let pairs = pairs_with(list, &files);
                                let own = |position: u32| pairs.iter().find(|(t, _)| (list[*t].disc, list[*t].position) == (disc, position)).and_then(|(_, j)| files[*j].number);
                                if let Some(before) = number.checked_sub(1).filter(|n| *n > 0).and_then(own) {
                                    at = (disc, Some(before + 1));
                                    break;
                                }
                                if let Some(after) = own(number + 1).and_then(|n| n.checked_sub(1)) {
                                    at = (disc, Some(after));
                                    break;
                                }
                            }
                            at
                        }
                        None => (f.disc.unwrap_or(1), f.number),
                    });
                }
            }
        }
        for ((track, ..), place) in a.tracks.iter().zip(&places) {
            if let Some((disc, number)) = place {
                moved += cratarr_catalogue::files::track_placed(tx, *track, *disc, *number)?;
            }
        }
    }
    Ok(moved)
}

/// F11.1 (the owner: "One record, two copies"): the had record `from` joined to the older had record `into`, where both are live, of
/// one title's key (`identity::title_key`) whose type agrees (RG1, `type_agrees`), credited to one artist (by id), holding no references
/// that contradict, one kept in Incoming alone and the other with a copy in a main library, neither in an account's own music (RG2,
/// `two_copies_in`: the one rule, at the upgrade's fold as when a copy arrives), and their copies' tracks pair one for one by the one
/// pairing for identity (`joined_tracks_in`: `assign` with X3's title rule, PAIR01.19 as amended): each of `from`'s tracks retires for good into its pair (`taken_for_good`: its files, and what names
/// it at the first build, `track_moved`), then `from`, holding none, merges into `into` (`merge_records_in`): its references, artists
/// and labels there, its id answering as `into`. A different tracklist stays another edition (Q8), two artist ids two records. Whether
/// it was joined. In the caller's transaction.
pub(super) fn join_had_in(tx: &Connection, from: i64, into: i64, at: i64, kinds: &[(i64, cratarr_domain::settings::LibraryKind)]) -> Result<bool> {
    // SE2: the records' tables written here, made as the records; the catalogue's rows in it as the catalogue.
    let _records = cratarr_core::db::owned::acting::<cratarr_core::db::marks::Records>();
    use cratarr_domain::identity::title_key;
    if from == into || !live_had(tx, from)? || !live_had(tx, into)? {
        return Ok(false);
    }
    let title = |r: i64| -> Result<String> { Ok(tx.prepare_cached("SELECT COALESCE(title, '') FROM records WHERE id = ?1")?.query_row([r], |row| row.get::<_, String>(0))?) };
    let (named, other) = (title(from)?, title(into)?);
    // WM.15 (b), T-WM-4: a record whose files name no album (none, or a site's stamp: "[Unknown Album]") has no title to compare;
    // its artist and every track, by its titles, decide. Two titles that differ never join (X8).
    let untitled = |t: &str| title_key(t).is_empty() || t == UNKNOWN_ALBUM;
    if untitled(&named) && untitled(&other) {
        return Ok(false);
    }
    if !untitled(&named) && !untitled(&other) && title_key(&named) != title_key(&other) {
        return Ok(false);
    }
    // RG1: titles that differ by "EP" or "LP" only where each record's class agrees with the other's words.
    let classes = classes_of(tx, &[from, into], &[from, into].into_iter().collect())?;
    let class = |r: i64| classes.get(&r).copied().unwrap_or(Class::Unknown);
    if !type_agrees(&named, &other, class(into)) || !type_agrees(&other, &named, class(from)) {
        return Ok(false);
    }
    let (by_from, by_into) = (credited_or_named(tx, from)?, credited_or_named(tx, into)?);
    let one_artist = by_from.iter().any(|a| by_into.contains(a));
    if !one_artist || contradicts(&refs_in(tx, &ids::record(from))?, &refs_in(tx, &ids::record(into))?) {
        return Ok(false);
    }
    let Some(main) = two_copies_in(tx, from, into, kinds)? else { return Ok(false) };
    let Some(pairs) = joined_tracks_in(tx, into, from, main, kinds)? else { return Ok(false) };
    for (goes, stays) in pairs {
        cratarr_catalogue::files::track_taken(tx, goes, false, at)?;
        crate::app::app_catalogue::identify::taken_for_good(tx, goes, stays)?;
    }
    merge_records_in(tx, from, into)?;
    Ok(true)
}
