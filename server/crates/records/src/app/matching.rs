//! An album matched with a MusicBrainz release (0.9.7, the owner: as Picard does): its own release where its files name
//! one, else the releases MusicBrainz finds by its name and artist, each scored on its tracks: as many, each found by its
//! title with the closest length. Certain where every track is within `release_match::CERTAIN_SECS` and every title its
//! own; likely where every track is found and most lengths are close. What a match gives: the album artist, the release's and the tracks'
//! MusicBrainz ids (`fixes`: written only when an administrator applies them). Matching asks MusicBrainz a few times an
//! album, so it runs as a task, each album's result kept (`UserData::album_match`) and asked again after `AGAIN`. What it decides
//! is the pure core's (SCENARIOS-S3 SE4: `cratarr_domain::release_match`); here it asks, reads and keeps.

use std::sync::Arc;

use anyhow::{Context, Result};

use cratarr_base::app::fixes_base::Fix;
use crate::{app::references_door::Listing, app::references_door::References};
use cratarr_catalogue::catalogue::identity::Ref;
use cratarr_domain::facts::RefTrack;
use cratarr_domain::release_match::Match;
use cratarr_domain::release_match as decide;
use cratarr_runner::app::matching::KIND;
use cratarr_base::app::base_data::BaseData;
use cratarr_discography::discography_data::UserDataReleaseMatches;
/// Of the releases a search finds, how many are read (each a request).
const CANDIDATES: usize = 3;
/// A match is looked for again after this long.
const AGAIN: i64 = 30 * 86_400;

/// A release as matching reads it: what the decision scores (`release_match::Release`), and its list as a reference keeps it
/// (`reference_tracks`): MusicBrainz's own titles, lengths to the ms, recordings, each at its medium and place. A match keeps none
/// of the list, only its files' names.
#[derive(Debug, Clone)]
struct Release {
    scored: decide::Release,
    list: Vec<RefTrack>,
}

/// A release as the door read it (`references_door::Listing`): its list, and what it says of itself besides.
fn release_of(id: &str, l: Listing) -> Release {
    let about = l.about.unwrap_or_default();
    let tracks = l.tracks.iter().enumerate().map(|(i, t)| (t.title.clone(), t.length_ms.map(|ms| (ms + 500) / 1000), t.recording.clone().unwrap_or_default(), about.by.get(i).cloned().flatten())).collect();
    let scored = decide::Release { id: id.to_string(), group: about.group, title: about.title, artist: about.artist, artist_id: about.artist_id, year: about.year, format: about.format, tracks };
    Release { scored, list: l.tracks }
}

/// A MusicBrainz release read through the door (CU15.3): none where MusicBrainz has no such release.
async fn read(door: &dyn References, release: &str, by: cratarr_outside::app::outside::By) -> Result<Option<Release>> {
    Ok(door.tracklist(Ref::new("musicbrainz", "release", release), by).await?.map(|l| release_of(release, l)))
}

/// What `find` found: the match, the release's own list, and whether the files name that release.
pub type Found = (Match, Vec<RefTrack>, bool);

/// An album's best match: its own release where its files name one, else the best of what a search by its name and
/// artist finds (certain before likely, the first found among equals). Its files read from the library; asked through the door.
async fn find(library: Arc<cratarr_index::serve::library::Library>, door: Arc<dyn References>, album: &str, by: cratarr_outside::app::outside::By) -> Result<Option<Found>> {
    let a = album.to_string();
    let (tracks, release, artist, name) = cratarr_core::run::spawn_blocking(move || cratarr_base::app::renumber_base::tracks_of_in(&library, &a)).await??;
    let files: Vec<(String, String, i64)> = tracks.iter().map(|t| (t.file.clone(), t.title.clone(), i64::from(t.secs))).collect();
    find_in(door.as_ref(), &files, release.as_deref(), &artist, &name, by).await
}

/// `find` for these files (file name, title, length s): the release they name read through the door, else MusicBrainz's search by
/// the album's `name` and `artist` through the door, its candidates (a score of `release_match::LEAST_SCORE` and the files' count of tracks, the
/// first `CANDIDATES`) each read through it and scored (CU15.3). Nothing asked of MusicBrainz but through the door.
pub async fn find_in(door: &dyn References, files: &[(String, String, i64)], release: Option<&str>, artist: &str, name: &str, by: cratarr_outside::app::outside::By) -> Result<Option<Found>> {
    if let Some(r) = release {
        let read = read(door, r, by).await?.with_context(|| format!("MusicBrainz has no release {r}"))?;
        return Ok(decide::score(files, &read.scored).map(|m| (m, read.list, true)));
    }
    let ids: Vec<String> = door
        .find(artist, name, by.clone())
        .await?
        .into_iter()
        .filter(|c| decide::candidate(c.score, c.tracks, files.len()))
        .map(|c| c.id)
        .take(CANDIDATES)
        .collect();
    let mut best: Option<Found> = None;
    // How many editions fit with every track within a few seconds (the words' "several fit").
    let mut fits = 0;
    for id in ids {
        let Some(read) = read(door, &id, by.clone()).await? else { continue };
        let Some(m) = decide::score(files, &read.scored) else { continue };
        fits += m.fits;
        if decide::better(&m, best.as_ref().map(|(b, ..)| b)) {
            let certain = m.certain;
            best = Some((m, read.list, false));
            if certain {
                break;
            }
        }
    }
    Ok(best.map(|(m, list, named)| (decide::settled(m, fits, files), list, named)))
}

/// How the matching task finds an album's match through the door, its files read from the library (`find`; the tests' stand in for
/// it, V6).
pub type Finder = fn(Arc<cratarr_index::serve::library::Library>, Arc<dyn References>, String, cratarr_outside::app::outside::By) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<Option<Found>>> + Send>>;

/// Whether a matching failed because MusicBrainz refused it (asked Cratarr to wait, out of reach), not an answer. Switched off is no
/// refusal (SCENARIOS-S2.7): nothing is kept of it, so switched on again it is asked at once.
fn refused_by_musicbrainz(e: &anyhow::Error) -> bool {
    cratarr_store::app::switches::is_on(cratarr_store::app::switches::MUSICBRAINZ) && matches!(cratarr_outside::app::turn::class(e), cratarr_domain::failures::Failure::Away(_) | cratarr_domain::failures::Failure::Paused { .. })
}

/// Where a refused matching of an album is kept (SCENARIOS-S2.4).
pub fn refusal_key(album: &str) -> String {
    format!("matching:{album}")
}

/// The matches of these albums as kept; those never matched, or matched long ago, matched in a task (one at a time for
/// the account), each kept as it is found. One album (an intake card, a one-album fix) is a page's question (V6); a whole finding's
/// list goes behind the pages, as the background reads do, and stops at "Pause background reading" (U8). Blocking parts apart.
pub async fn kept_or_find(reader: &super::reader::RecordReader, albums: Vec<String>, acting: &cratarr_domain::serve::who::Acting) -> Result<Vec<(String, Match)>> {
    kept_or_find_by(reader, albums, |library, door, album, by| Box::pin(async move { find(library, door, &album, by).await }), acting).await
}

/// Tests (SCENARIOS-S2.4): `kept_or_find`, each album's match found by `finder`.
#[cfg(any(test, feature = "test-utils"))]
pub async fn kept_or_find_for_tests(reader: &super::reader::RecordReader, albums: Vec<String>, finder: Finder, acting: &cratarr_domain::serve::who::Acting) -> Result<Vec<(String, Match)>> {
    kept_or_find_by(reader, albums, finder, acting).await
}

/// `kept_or_find`, each album's match found by `finder`.
pub async fn kept_or_find_by(reader: &super::reader::RecordReader, albums: Vec<String>, finder: Finder, acting: &cratarr_domain::serve::who::Acting) -> Result<Vec<(String, Match)>> {
    let ud = reader.userdata.clone();
    let wanted = albums.clone();
    // Each album's match as kept, and its matching refused lately (SCENARIOS-S2.4: it waits its backoff, as a refused read does).
    type Kept = std::collections::HashMap<String, (i64, Option<String>)>;
    type Refusals = std::collections::HashMap<String, (i64, u32)>;
    let (kept, refused) = cratarr_core::run::spawn_blocking(move || -> Result<(Kept, Refusals)> {
        let refused: Refusals = wanted.iter().filter_map(|a| Some((a.clone(), ud.refusal(&refusal_key(a)).ok()??))).collect();
        Ok((ud.album_matches(&wanted)?, refused))
    })
    .await??;
    let now = cratarr_core::app::moment::now_secs();
    let waits = |a: &str| cratarr_domain::event_reads::waits(refused.get(a).map(|&(at, times)| cratarr_domain::event_reads::Refused { at, times }), now);
    let due: Vec<String> = albums.iter().filter(|a| kept.get(a.as_str()).is_none_or(|(at, _)| now - at >= AGAIN) && !waits(a)).cloned().collect();
    // MusicBrainz switched off: no matching begins, and nothing is kept of it (SCENARIOS-S2.7: a switch is no refusal).
    if !due.is_empty()
        && cratarr_store::app::switches::is_on(cratarr_store::app::switches::MUSICBRAINZ)
        && let Some(account) = acting.account().cloned()
    {
        let reader = reader.clone();
        // One running for the account already: it is left to finish (asked again later, it takes the rest).
        // A page started it: one album's questions (an intake card, a one-album fix) are a page's, never the background asker's (V6),
        // so "Pause background reading" does not refuse them (Y7). A whole finding's list (Health's "library:musicbrainz", every album
        // lacking ids) asks behind the pages, as the background reads do, and the pause holds it (U8). One album asked, not one left
        // of many by the matches kept (T13.4): a finding whose other albums are matched already is still the background's.
        let page = albums.len() == 1;
        // The door as installed here (CU15): every question of the matching goes through it.
        let door = crate::app::references_door::door(Some(&reader.userdata), Some(&reader.outside));
        let _ = cratarr_runner::spawn(KIND, account.as_str(), false, move |h| async move {
            // Asked for someone where a page started it, else as the background's own (V6, U8).
            let by = if page { cratarr_outside::app::outside::By::job(&reader.outside, h.job()) } else { cratarr_outside::app::outside::By::background(&reader.outside, h.job()) };
            let matching = match_each(h, due, reader, door, finder, by);
            // The background's `by` is held by the pause in the gate itself (OS2): no wrapper.
            matching.await
        });
    }
    Ok(kept.into_iter().filter_map(|(a, (_, json))| Some((a, serde_json::from_str(&json?).ok()?))).collect())
}

/// The matching task's work (`kept_or_find_by`): each album's match found by `finder` and kept, with the release's own list in its
/// references, as the task's steps say.
async fn match_each(h: std::sync::Arc<cratarr_runner::Running>, due: Vec<String>, reader: super::reader::RecordReader, door: Arc<dyn References>, finder: Finder, by: cratarr_outside::app::outside::By) -> Result<()> {
    let total = due.len() as u64;
    for (i, album) in due.into_iter().enumerate() {
        h.step("Matching albums with MusicBrainz", i as u64, Some(total));
        let found = match finder(reader.library.clone(), door.clone(), album.clone(), by.clone()).await {
            Ok(m) => m,
            Err(e) => {
                // Refused (asked Cratarr to wait, out of reach, switched off): kept, so it waits its backoff (SCENARIOS-S2.4).
                if refused_by_musicbrainz(&e) {
                    let (ud, key, at) = (reader.userdata.clone(), refusal_key(&album), cratarr_core::app::moment::now_secs());
                    cratarr_core::run::spawn_blocking(move || ud.file().write_blocking(|ud_tx| ud.refused(ud_tx, &key, at))).await??;
                }
                tracing::debug!("matching: {album}: {e:#}");
                continue;
            }
        };
        let (ud, library, catalogue, json) = (reader.userdata.clone(), reader.library.clone(), reader.catalogue.clone(), found.as_ref().map(|(m, ..)| serde_json::to_string(m)).transpose()?);
        let (kept, record) = (found.is_some(), cratarr_domain::ids::served::record_number(&album));
        cratarr_core::run::spawn_blocking(move || -> Result<()> {
            // An answer (found or none) clears a refusal kept (SCENARIOS-S2.4).
            ud.file().write_blocking(|ud_tx| ud.answered(ud_tx, &refusal_key(&album)))?;
            ud.file().write_blocking(|ud_tx| ud.set_album_match(ud_tx, &album, json.as_deref(), cratarr_core::app::moment::now_secs()))?;
            // In the references too (C43b), with the release's own list.
            if let Some((m, list, named)) = &found {
                crate::app::references::keep_match(&library, &catalogue, &album, m, list, *named)?;
            }
            Ok(())
        })
        .await??;
        // RN2.2: the reference newly kept begins the record's own reads, what is due of it, by the outside services the
        // matching's own questions go by (OWN-1 S7).
        if let (true, Some(record)) = (kept, record) {
            crate::app::references::event_reads(&reader, record, cratarr_domain::event_reads::Event::Kept).await;
        }
    }
    Ok(())
}

/// The fixes a match gives a finding's albums (`library:album-artist`: the album artist; `library:musicbrainz`: the
/// release's and the tracks' ids). `at`: the copy written to, where they are one copy's and not the record's.
pub async fn fixes(reader: &super::reader::RecordReader, finding: &str, albums: Vec<String>, at: Option<(i64, String)>, acting: &cratarr_domain::serve::who::Acting) -> Result<Vec<Fix>> {
    let matched = kept_or_find(reader, albums, acting).await?;
    let (finding, library, catalogue) = (finding.to_string(), reader.library.clone(), reader.catalogue.clone());
    cratarr_core::run::spawn_blocking(move || -> Result<Vec<Fix>> {
        let mut out = Vec::new();
        for (album, m) in matched {
            out.extend(fix_of(&library, &catalogue, &finding, &album, &m, at.as_ref())?);
        }
        Ok(out)
    })
    .await?
}

/// A match's fix of one album, where `finding` has one (`release_match::fix_of`), its tags written to the files of the copy at
/// `at` (the record's where none): every file of a matched file's track there (`release_match::files_of_match`). Blocking.
pub fn fix_of(library: &Arc<cratarr_index::serve::library::Library>, catalogue: &Arc<cratarr_store::catalogue::Catalogue>, finding: &str, album: &str, m: &Match, at: Option<&(i64, String)>) -> Result<Option<Fix>> {
    let record = cratarr_base::app::renumber_base::files_in(library, catalogue, album, None)?;
    let written = if at.is_some() { cratarr_base::app::renumber_base::files_in(library, catalogue, album, at)? } else { record.clone() };
    let Some(fix) = decide::fix_of(finding, m) else { return Ok(None) };
    let named = |tracks: &[cratarr_base::app::renumber_base::Track]| -> Vec<(String, String)> { tracks.iter().map(|t| (t.id.clone(), t.file.clone())).collect() };
    let (record_named, written_named) = (named(&record), named(&written));
    let writes = match fix.tags {
        decide::Tags::EveryFile(tags) => written.iter().map(|t| (t.path.clone(), tags.clone())).collect(),
        decide::Tags::ByFile(by_file) => by_file
            .into_iter()
            .flat_map(|(file, tags)| decide::files_of_match(&record_named, &written_named, &file).into_iter().map(|i| (written[i].path.clone(), tags.clone())).collect::<Vec<_>>())
            .collect(),
    };
    Ok(Some(Fix {
        id: format!("{}:{album}", fix.field),
        album: album.to_string(),
        field: fix.field,
        from: None,
        to: fix.to,
        source: "MusicBrainz".into(),
        certainty: fix.certainty,
        why: fix.why,
        writes,
        candidates: Vec::new(),
    }))
}

/// Whether the account's matching runs now.
pub fn running(account: &str) -> bool {
    cratarr_runner::runner().of(account).iter().any(|t| t.kind == KIND && t.finished.is_none())
}

#[cfg(test)]
mod tests {
    use super::*;
    use cratarr_runner::app::matching::KIND;

    /// A match keeps its files' names; the release's list keeps MusicBrainz's own titles, to the ms, at their medium and place
    /// (a track with no place says its order), each with its recording.
    #[test]
    fn a_releases_list_is_its_own_titles() {
        let v = serde_json::json!({ "id": "r1", "media": [
            { "position": 1, "tracks": [{ "position": 1, "title": "Slack Water", "length": 181_234, "recording": { "id": "rec1" } }] },
            { "position": 2, "tracks": [{ "position": 1, "title": "Neap", "recording": { "id": "rec2" } }, { "title": "Ebb", "length": 90_000 }] }
        ]});
        let list = crate::app::references::list_of_release(&crate::app::track_fetch_records::release_of(&v));
        let rec = |disc: u32, position: u32, title: &str, length_ms: Option<i64>, recording: Option<&str>| RefTrack { side: None, disc, position, title: title.into(), length_ms, recording: recording.map(str::to_string) };
        assert_eq!(list, [rec(1, 1, "Slack Water", Some(181_234), Some("rec1")), rec(2, 1, "Neap", None, Some("rec2")), rec(2, 2, "Ebb", Some(90_000), None)]);
    }

    /// The runner's table names matching's job (Activity's "Matching", never "Working"): the kind matching runs as is the one the
    /// table lists, by its whole name.
    #[test]
    fn the_runners_table_names_matchings_kind() {
        let kind = cratarr_runner::kinds::of(KIND);
        assert_eq!((kind.kind, kind.named), (KIND, "Matching"));
    }
}
