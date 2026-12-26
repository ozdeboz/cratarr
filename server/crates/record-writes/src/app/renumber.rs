//! Renumber (0.9.6, the owner): an album's disc and track numbers set from its release's order. MusicBrainz's releases
//! of the album's release group first, then Discogs' of its master; a digital release preferred, else a CD, else vinyl
//! or a cassette. Discs are kept where they are CD-sized (the grouping makes sense, as a CD's does, not as a record's
//! sides do): a CD's are, a record's and a cassette's are put one after another on one disc, numbered from 01; a
//! digital release's are kept when a CD of the group has as many, or each runs over 40 minutes. With no release that
//! holds every track, the files' own order on their discs. Written into the tags (the audio untouched), the old numbers
//! kept first for Undo.

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
pub(super) use cratarr_base::app::renumber_base::file_name;
use cratarr_base::{app::renumber_base::files_in, app::renumber_base::ReleaseFacts, app::renumber_base::Track, app::renumber_base::tracks_of_in};
use cratarr_base::app::renumber_base::{choose, group_releases, keeps_discs, kind_of};
pub(super) use cratarr_base::{app::renumber_base::discogs_release, app::renumber_base::Release};
use cratarr_discography::discography_data::UserDataReleaseMatches;

/// Discogs releases read at most, the likeliest formats first (Discogs is paced: one a second).
const DISCOGS_RELEASES: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "RenumberAt"))]
pub struct At {
    pub disc: u32,
    pub track: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "RenumberNow"))]
pub struct Now {
    pub disc: Option<u32>,
    pub track: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "RenumberRow"))]
pub struct Row {
    pub id: String,
    pub file: String,
    pub title: String,
    pub now: Now,
    pub to: At,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "RenumberTotals"))]
pub struct Totals {
    pub discs: u32,
    /// Each disc's track count, disc 1 first.
    pub tracks_per_disc: Vec<u32>,
}

/// What Renumber numbers by: a MusicBrainz release, a Discogs one, else the files' own numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum NumberedBy {
    Musicbrainz,
    Discogs,
    Files,
}

impl NumberedBy {
    /// Every one, the first asked first.
    pub const ALL: &[Self] = &[NumberedBy::Musicbrainz, NumberedBy::Discogs, NumberedBy::Files];
}

/// What Renumber does with a release's discs: keeps them, or puts them one after another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "RenumberDiscs"))]
#[serde(rename_all = "lowercase")]
pub enum Discs {
    Kept,
    Flattened,
}

impl Discs {
    /// Both.
    pub const ALL: &[Self] = &[Discs::Kept, Discs::Flattened];
}

/// What Renumber would write.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(export, rename = "Renumbering"))]
pub struct Preview {
    pub from: NumberedBy,
    pub release: Option<ReleaseFacts>,
    pub discs: Discs,
    /// Why: "CD", "Vinyl", "Cassette", "Digital, CD-sized", "Digital", "files".
    pub why: String,
    pub tracks: Vec<Row>,
    pub totals: Totals,
}

/// The preview from a release the tracks are all on.
fn from_release(tracks: &[Track], r: &Release, places: &[(usize, usize)], group: &[Release], from: NumberedBy) -> Preview {
    let (kept, why) = keeps_discs(r, group);
    let lens: Vec<u32> = r.media.iter().map(|m| m.tracks.len() as u32).collect();
    let rows = tracks
        .iter()
        .zip(places)
        .map(|(t, &(m, p))| {
            let to = if kept { At { disc: m as u32 + 1, track: p as u32 + 1 } } else { At { disc: 1, track: lens[..m].iter().sum::<u32>() + p as u32 + 1 } };
            Row { id: t.id.clone(), file: t.file.clone(), title: t.title.clone(), now: Now { disc: t.disc, track: t.track }, to }
        })
        .collect();
    let totals = if kept { Totals { discs: lens.len() as u32, tracks_per_disc: lens } } else { Totals { discs: 1, tracks_per_disc: vec![lens.iter().sum()] } };
    Preview { from, release: Some(r.facts.clone()), discs: if kept { Discs::Kept } else { Discs::Flattened }, why, tracks: rows, totals }
}

/// The preview from the files' own order: each disc they are on (none: 1) kept, its tracks in file-name order from 01.
fn from_files(tracks: &[Track]) -> Preview {
    let mut order: Vec<&Track> = tracks.iter().collect();
    order.sort_by(|a, b| a.disc.unwrap_or(1).cmp(&b.disc.unwrap_or(1)).then_with(|| a.file.cmp(&b.file)));
    let discs = order.iter().map(|t| t.disc.unwrap_or(1)).max().unwrap_or(1);
    let mut per = vec![0u32; discs as usize];
    let rows = order
        .into_iter()
        .map(|t| {
            let d = t.disc.unwrap_or(1).max(1);
            per[d as usize - 1] += 1;
            Row { id: t.id.clone(), file: t.file.clone(), title: t.title.clone(), now: Now { disc: t.disc, track: t.track }, to: At { disc: d, track: per[d as usize - 1] } }
        })
        .collect();
    Preview { from: NumberedBy::Files, release: None, discs: Discs::Kept, why: "files".into(), tracks: rows, totals: Totals { discs, tracks_per_disc: per } }
}

// ---- MusicBrainz

/// The release group's releases with their tracks (one call, at most 100 releases).
async fn musicbrainz(userdata: &std::sync::Arc<cratarr_store::userdata::UserData>, release: &str, by: cratarr_outside::app::outside::By) -> Result<Vec<Release>> {
    let Some(rg) = cratarr_records::app::discogs::release_group_of(userdata, release, by.clone()).await? else { return Ok(Vec::new()) };
    group_releases(&rg, by).await
}

// ---- Discogs

/// The master's releases, the likeliest formats first (files, CDs, records), a few read.
async fn discogs(dc: &cratarr_records::app::discogs::Discogs, rg: Option<&str>, artist: &str, title: &str, tell: &(dyn Fn(u64, Option<u64>) + Sync), by: cratarr_outside::app::outside::By) -> Result<Vec<Release>> {
    let Some(master) = cratarr_records::app::discogs::master_of(dc, rg, artist, title, by.clone()).await? else { return Ok(Vec::new()) };
    let mut ids = cratarr_records::app::discogs::version_formats(dc, master, 50, by.clone()).await?;
    ids.sort_by_key(|(_, f)| kind_of(f));
    ids.truncate(DISCOGS_RELEASES);
    let total = Some(ids.len() as u64);
    let mut out = Vec::new();
    for (n, (id, _)) in ids.into_iter().enumerate() {
        tell(n as u64, total);
        if let Some(v) = cratarr_records::app::discogs::release_raw(dc, id, by.clone()).await? {
            out.push(discogs_release(&v));
        }
    }
    Ok(out)
}

// ---- The look and the writing

async fn look(library: &std::sync::Arc<cratarr_index::serve::library::Library>, userdata: &std::sync::Arc<cratarr_store::userdata::UserData>, album: &str, progress: &(dyn Fn(&str, u64, Option<u64>) + Send + Sync), by: cratarr_outside::app::outside::By) -> Result<Preview> {
    let (library2, a) = (library.clone(), album.to_string());
    let (tracks, release, artist, name) = cratarr_core::run::spawn_blocking(move || tracks_of_in(&library2, &a)).await??;
    if tracks.is_empty() {
        bail!("That album has no tracks");
    }
    progress("MusicBrainz", 0, Some(1));
    let group = match &release {
        Some(r) => musicbrainz(userdata, r, by.clone()).await.unwrap_or_else(|e| {
            tracing::info!("renumber: MusicBrainz: {e:#}");
            Vec::new()
        }),
        None => Vec::new(),
    };
    progress("MusicBrainz", 1, Some(1));
    if let Some((r, places)) = choose(&tracks, &group) {
        return Ok(from_release(&tracks, r, &places, &group, NumberedBy::Musicbrainz));
    }
    let rg = match &release {
        Some(r) => cratarr_records::app::discogs::release_group_of(userdata, r, by.clone()).await.unwrap_or_default(),
        None => None,
    };
    let tell = |n: u64, total: Option<u64>| progress("Discogs", n, total);
    let found = discogs(&cratarr_records::app::discogs::Discogs::with(userdata.clone()), rg.as_deref(), &artist, &name, &tell, by).await.unwrap_or_else(|e| {
        tracing::info!("renumber: Discogs: {e:#}");
        Vec::new()
    });
    if let Some((r, places)) = choose(&tracks, &found) {
        return Ok(from_release(&tracks, r, &places, &found, NumberedBy::Discogs));
    }
    Ok(from_files(&tracks))
}

/// Looks up the album's order as a task (Discogs is paced); its result is the `Preview`. A look running for the album is
/// that one.
pub fn start(library: std::sync::Arc<cratarr_index::serve::library::Library>, userdata: std::sync::Arc<cratarr_store::userdata::UserData>, services: std::sync::Arc<cratarr_outside::app::outside::Outside>, account: &str, album: &str) -> Result<cratarr_runner::Task, String> {
    let kind = format!("renumber:{album}");
    if let Some(t) = cratarr_runner::runner().of(account).into_iter().find(|t| t.kind == kind && t.finished.is_none()) {
        return Ok(t);
    }
    let (a, outside) = (album.to_string(), services.clone());
    cratarr_runner::spawn(&kind, account, false, move |h| async move {
        // Its questions are its job's (OS2), asked as they were before the gate: for someone, so the pause never stops one midway.
        let by = cratarr_outside::app::outside::By::job(&outside, h.job());
        let progress = move |name: &str, done: u64, total: Option<u64>| h.step(name, done, total);
        let preview = look(&library, &userdata, &a, &progress, by).await?;
        // Matched to a release (the owner, 2026-10-26): its gaps are tracks not held; Health leaves them out.
        if preview.from != NumberedBy::Files {
            let (ud, album) = (userdata.clone(), a.clone());
            cratarr_core::run::spawn_blocking(move || ud.file().write_blocking(|ud_tx| ud.set_renumber_matched(ud_tx, &album, cratarr_core::app::moment::now_secs()))).await??;
        }
        Ok(preview)
    })
}

/// Renumber on the one path (decision 0092's writers' map, 0.14): its kind of change, `renumber:<album>`.
pub const KIND: &str = "renumber";

/// The numbers a look's preview gives each track (its JSON, as the task keeps it), with the totals, as the tag reader
/// names the fields: each track's tracknumber, totaltracks, discnumber and totaldiscs.
#[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
fn planned(preview: &serde_json::Value) -> (Vec<(String, Vec<(String, u32)>)>, String) {
    let totals = &preview["totals"];
    let discs = totals["discs"].as_u64().unwrap_or(1) as u32;
    let per: Vec<u32> = totals["tracks_per_disc"].as_array().map(|a| a.iter().filter_map(|n| n.as_u64()).map(|n| n as u32).collect()).unwrap_or_default();
    let tracks = preview["tracks"]
        .as_array()
        .map(|rows| {
            rows.iter()
                .filter_map(|r| {
                    let (disc, track) = (r["to"]["disc"].as_u64()? as u32, r["to"]["track"].as_u64()? as u32);
                    let mut fields = vec![("tracknumber".to_string(), track)];
                    if let Some(total) = per.get(disc.saturating_sub(1) as usize).copied().filter(|n| *n >= track) {
                        fields.push(("totaltracks".to_string(), total));
                    }
                    fields.push(("discnumber".to_string(), disc));
                    fields.push(("totaldiscs".to_string(), discs.max(disc)));
                    Some((r["id"].as_str()?.to_string(), fields))
                })
                .collect()
        })
        .unwrap_or_default();
    let r = &preview["release"];
    let title = match (r["format"].as_str(), r["year"].as_u64()) {
        (Some(f), Some(y)) => format!("Renumber · the {y} {f} release"),
        (Some(f), None) => format!("Renumber · the {f} release"),
        _ => "Renumber · the files' order".to_string(),
    };
    (tracks, title)
}

/// The proposal of a finished look: each track's numbers now → as the release has them, only where they differ.
/// Blocking.
pub fn proposal(library: &std::sync::Arc<cratarr_index::serve::library::Library>, catalogue: &std::sync::Arc<cratarr_store::catalogue::Catalogue>, album: &str, preview: &serde_json::Value) -> Result<cratarr_base::app::file_runs_base::Proposal> {
    let (_, artist, name) = library.album_names(album)?.context("No such album in Cratarr's own library")?;
    let tracks = files_in(library, catalogue, album, None)?;
    let (numbers, title) = planned(preview);
    let mut p = cratarr_base::app::file_runs_base::Proposal { kind: format!("{KIND}:{album}"), title, ..Default::default() };
    for (id, fields) in numbers {
        // Every copy of the track: each file says for itself what it holds now.
        for t in tracks.iter().filter(|t| t.id == id) {
            let names: Vec<&str> = fields.iter().map(|(n, _)| n.as_str()).collect();
            let now = cratarr_file_changes::app::file_runs::fields_of(&t.path, &names)?;
            let (mut before, mut after, mut from) = (Vec::new(), Vec::new(), Vec::new());
            for (n, v) in &fields {
                let had = now.get(n).cloned().unwrap_or_default();
                let want = vec![v.to_string()];
                if cratarr_base::app::file_runs_base::flat(&had) != want {
                    before.push((n.clone(), had));
                    after.push((n.clone(), want));
                    from.push((n.clone(), preview["from"].as_str().unwrap_or("files").to_string()));
                }
            }
            if !after.is_empty() {
                p.files.push(cratarr_store::journal::FileWrite { album: album.to_string(), path: t.path.clone(), track: Some(t.title.clone()), before, after, from, undone: false, whole: None });
            }
        }
    }
    if !p.files.is_empty() {
        p.records.push(cratarr_store::journal::RunRecord { album: album.to_string(), title: name, artist });
    }
    Ok(p)
}

/// The look's task for the album, started where none is (Discogs is paced); its preview once found.
fn looked(library: std::sync::Arc<cratarr_index::serve::library::Library>, userdata: std::sync::Arc<cratarr_store::userdata::UserData>, outside: std::sync::Arc<cratarr_outside::app::outside::Outside>, account: &str, album: &str) -> Result<Option<serde_json::Value>> {
    let t = start(library, userdata, outside, account, album).map_err(|e| anyhow::anyhow!(e))?;
    if t.finished.is_none() {
        return Ok(None);
    }
    if let Some(e) = t.error {
        bail!("{e}");
    }
    t.result.context("The look found nothing").map(Some)
}

/// Renumber's review sheet: each track's disc and number now → after; `making` while the release is looked up (the
/// sheet asks again).
pub async fn plan(reader: Option<&cratarr_records::app::reader::RecordReader>, account: &str, album: &str) -> Result<cratarr_base::app::file_runs_base::PlanView> {
    let reader = reader.context("Cratarr's own library is not open")?;
    let Some(preview) = looked(reader.library.clone(), reader.userdata.clone(), reader.outside.clone(), account, album)? else {
        return Ok(cratarr_base::app::file_runs_base::PlanView { kind: format!("{KIND}:{album}"), title: "Renumber".into(), records: Vec::new(), making: true });
    };
    let (library, catalogue, a) = (reader.library.clone(), reader.catalogue.clone(), album.to_string());
    let p = cratarr_core::run::spawn_blocking(move || proposal(&library, &catalogue, &a, &preview)).await??;
    Ok(cratarr_base::app::file_runs_base::view(Some(&reader.catalogue), &p.kind, &p.title, &p.records, &p.files, false))
}

/// The numbers as the sheet showed them written (an administrator's yes): a run on the one path, set aside where the
/// files changed since (its stamp).
pub async fn apply_plan<H: super::file_facts::RecordWritesHost>(app: &std::sync::Arc<H>, account: &str, album: &str, stamps: Option<std::collections::HashMap<String, String>>, acting: &cratarr_domain::serve::who::Acting) -> Result<cratarr_base::app::file_runs_base::Status> {
    apply_plan_on(app.clone(), account, album, stamps, acting).await
}

/// `apply_plan`, on its host.
async fn apply_plan_on(app: std::sync::Arc<dyn super::file_facts::RecordWritesHost>, account: &str, album: &str, stamps: Option<std::collections::HashMap<String, String>>, acting: &cratarr_domain::serve::who::Acting) -> Result<cratarr_base::app::file_runs_base::Status> {
    let kind = format!("{KIND}:{album}");
    anyhow::ensure!(!app.run_busy(&kind), "Already writing");
    let library = app.index().cloned().context("Cratarr's own library is not open")?;
    let catalogue = app.cat().cloned().context("Cratarr's own library is not open")?;
    let userdata = app.userdata().cloned().context("Cratarr's own library is not open")?;
    let outside = app.services().cloned().context("Cratarr's own library is not open")?;
    let preview = looked(library.clone(), userdata.clone(), outside.clone(), account, album)?.context("The release is still being looked up")?;
    let a = album.to_string();
    let p = cratarr_core::run::spawn_blocking(move || -> Result<cratarr_base::app::file_runs_base::Proposal> { Ok(cratarr_base::app::file_runs_base::ticked(proposal(&library, &catalogue, &a, &preview)?, &[a.clone()], stamps.as_ref())) }).await??;
    anyhow::ensure!(!p.files.is_empty() || !p.failed.is_empty(), "Its numbers are as the release has them already");
    Ok(cratarr_file_changes::app::file_runs::start_on(app, p, acting))
}

/// What is off in an album's discs (0.13, for the owner's review with an assistant: albums that lost their disc
/// numbers), none when nothing is: its track numbers start again at 1 on one disc (1–10, then 1–9: two discs' tracks
/// without their disc numbers), or the release that holds it has its tracks on more discs (`released`, `incomplete`)
/// than its files say. `numbers`: each track's (disc, track).
pub fn discs_off(numbers: &[(Option<u32>, Option<u32>)], released: Option<u32>) -> Option<String> {
    let on: std::collections::BTreeSet<u32> = numbers.iter().map(|(d, _)| d.unwrap_or(1).max(1)).collect();
    let local = on.len().max(1) as u32;
    let mut seen = std::collections::BTreeMap::<u32, u32>::new();
    for n in numbers.iter().filter_map(|(_, t)| *t).filter(|n| *n > 0) {
        *seen.entry(n).or_default() += 1;
    }
    // Every number from 1 up to at least 2 there twice or more: the numbers start again.
    let again = (1..).take_while(|n| seen.get(n).is_some_and(|c| *c > 1)).count() >= 2;
    let restarts = local == 1 && again;
    let more = released.filter(|r| *r > local);
    match (restarts, more) {
        (true, Some(r)) => Some(format!("Numbers start again at 1; MusicBrainz has it on {r} discs")),
        (true, None) => Some("Numbers start again at 1 without disc numbers".into()),
        (false, Some(r)) => Some(format!("On {r} discs at MusicBrainz; the files say {local}")),
        (false, None) => None,
    }
}

/// What is off in an album's numbering, per disc (none when nothing is): numbers twice, numbers missing below the
/// highest (`gaps`: not for an album a renumber look matched to a release, whose gaps are tracks not held; the owner,
/// 2026-10-26), tracks without one. `numbers`: each track's (disc, track).
pub fn off(numbers: &[(Option<u32>, Option<u32>)], gaps: bool) -> Option<String> {
    let mut discs: std::collections::BTreeMap<u32, Vec<Option<u32>>> = std::collections::BTreeMap::new();
    for (d, t) in numbers {
        discs.entry(d.unwrap_or(1).max(1)).or_default().push(*t);
    }
    let several = discs.len() > 1;
    let mut parts = Vec::new();
    for (disc, tracks) in &discs {
        let mut said = Vec::new();
        let mut seen = std::collections::BTreeMap::<u32, u32>::new();
        for n in tracks.iter().flatten().filter(|n| **n > 0) {
            *seen.entry(*n).or_default() += 1;
        }
        let twice: Vec<String> = seen.iter().filter(|(_, c)| **c > 1).map(|(n, _)| n.to_string()).collect();
        if !twice.is_empty() {
            said.push(format!("track {} twice", twice.join(", ")));
        }
        let top = seen.keys().max().copied().unwrap_or(0);
        let missing: Vec<String> = (1..top).filter(|n| !seen.contains_key(n)).map(|n| n.to_string()).collect();
        if gaps && !missing.is_empty() {
            said.push(format!("{} missing", if missing.len() > 6 { format!("{} numbers", missing.len()) } else { missing.join(", ") }));
        }
        let unnumbered = tracks.iter().filter(|n| n.is_none_or(|n| n == 0)).count();
        if unnumbered > 0 {
            said.push(format!("{unnumbered} unnumbered"));
        }
        if !said.is_empty() {
            let text = said.join("; ");
            parts.push(if several { format!("Disc {disc}: {text}") } else { text });
        }
    }
    let line = parts.join(" · ");
    let mut c = line.chars();
    (!line.is_empty()).then(|| c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    /// What Renumber numbers by and what it does with discs are each one set, named as the page names them.
    #[test]
    fn what_renumber_numbers_by_and_its_discs_are_named_as_the_page_names_them() {
        use super::{Discs, NumberedBy};
        assert_eq!(serde_json::to_value(NumberedBy::ALL).unwrap(), serde_json::json!(["musicbrainz", "discogs", "files"]));
        assert_eq!(serde_json::to_value(Discs::ALL).unwrap(), serde_json::json!(["kept", "flattened"]));
    }

    use super::*;
    use cratarr_base::app::renumber_base::{discs_from, medium_of, Kind, Medium};
            use cratarr_base::{app::renumber_base::ReleaseFacts, app::renumber_base::Track};

    #[test]
    fn an_album_that_lost_its_disc_numbers_is_told() {
        let one = |n: u32| (None, Some(n));
        let restarted: Vec<_> = (1..=10).chain(1..=9).map(one).collect();
        assert_eq!(discs_off(&restarted, None).as_deref(), Some("Numbers start again at 1 without disc numbers"));
        assert_eq!(discs_off(&restarted, Some(2)).as_deref(), Some("Numbers start again at 1; MusicBrainz has it on 2 discs"));
        let whole: Vec<_> = (1..=12).map(one).collect();
        assert_eq!(discs_off(&whole, Some(2)).as_deref(), Some("On 2 discs at MusicBrainz; the files say 1"));
        assert_eq!(discs_off(&whole, Some(1)), None);
        let numbered: Vec<_> = (1..=10).map(|n| (Some(1), Some(n))).chain((1..=9).map(|n| (Some(2), Some(n)))).collect();
        assert_eq!(discs_off(&numbered, Some(2)), None, "its disc numbers kept");
        let twice = [one(1), one(2), one(3), one(3)];
        assert_eq!(discs_off(&twice, None), None, "one number twice: Track numbers, not discs");
    }

    fn track(id: &str, title: &str, secs: u32) -> Track {
        Track { id: id.into(), path: PathBuf::from(format!("{id}.flac")), place: (0, format!("{id}.flac")), file: format!("{id}.flac"), title: title.into(), secs, disc: None, track: None }
    }

    fn release(format: &str, media: &[&[(&str, u32)]]) -> Release {
        Release {
            id: String::new(),
            facts: ReleaseFacts { title: "R".into(), format: format.into(), country: None, year: None },
            media: media.iter().map(|m| Medium { format: format.into(), tracks: m.iter().map(|(t, s)| (t.to_string(), Some(*s))).collect() }).collect(),
        }
    }

    #[test]
    fn what_is_off_is_said_per_disc() {
        assert_eq!(off(&[(None, Some(1)), (None, Some(2)), (None, Some(3))], true), None);
        assert_eq!(off(&[(None, Some(1)), (None, Some(3)), (None, Some(3)), (None, None)], true).as_deref(), Some("Track 3 twice; 2 missing; 1 unnumbered"));
        assert_eq!(off(&[(Some(1), Some(1)), (Some(2), Some(1)), (Some(2), Some(1))], true).as_deref(), Some("Disc 2: track 1 twice"));
        assert_eq!(off(&[(None, Some(1)), (None, Some(4))], false), None, "matched to a release: its gaps are tracks not held");
        assert_eq!(off(&[(None, Some(1)), (None, Some(4)), (None, None)], false).as_deref(), Some("1 unnumbered"));
    }

    #[test]
    fn health_s_discs_are_the_ones_renumber_would_number_on() {
        let tracks = [track("a", "One", 200), track("b", "Two", 181), track("c", "Three", 240), track("d", "Four", 100)];
        let sides: &[&[(&str, u32)]] = &[&[("One", 201), ("Two", 180)], &[("Three", 240), ("Four", 99)]];
        assert_eq!(discs_from(&tracks, &[release("CD", sides)]), Some(2), "a CD keeps its discs");
        assert_eq!(discs_from(&tracks, &[release("12\" Vinyl", sides)]), Some(1), "a double LP stays one disc");
        assert_eq!(discs_from(&tracks[..2], &[release("CD", sides)]), Some(1), "its tracks on one of them");
        assert_eq!(discs_from(&tracks, &[]), None, "no release holds it");
    }

    #[test]
    fn a_record_is_put_on_one_disc_and_a_cd_keeps_its_discs() {
        let tracks = [track("a", "One", 200), track("b", "Two (Remastered)", 181), track("c", "Three", 240), track("d", "Four", 100)];
        let vinyl = release("12\" Vinyl", &[&[("One", 201), ("Two", 180)], &[("Three", 240), ("Four", 99)]]);
        let (r, places) = choose(&tracks, std::slice::from_ref(&vinyl)).unwrap();
        let p = from_release(&tracks, r, &places, &[], NumberedBy::Musicbrainz);
        assert_eq!((p.discs, p.why.as_str()), (Discs::Flattened, "Vinyl"));
        assert_eq!(p.tracks.iter().map(|r| (r.to.disc, r.to.track)).collect::<Vec<_>>(), [(1, 1), (1, 2), (1, 3), (1, 4)]);
        let cd = release("CD", &[&[("One", 200), ("Two", 181)], &[("Three", 240), ("Four", 100)]]);
        let (r, places) = choose(&tracks, std::slice::from_ref(&cd)).unwrap();
        let p = from_release(&tracks, r, &places, &[], NumberedBy::Musicbrainz);
        assert_eq!(p.tracks.iter().map(|r| (r.to.disc, r.to.track)).collect::<Vec<_>>(), [(1, 1), (1, 2), (2, 1), (2, 2)]);
        assert_eq!(p.totals, Totals { discs: 2, tracks_per_disc: vec![2, 2] });
    }

    #[test]
    fn a_digital_release_is_preferred_and_keeps_its_discs_when_cd_sized() {
        let tracks = [track("a", "One", 200), track("b", "Two", 181)];
        let digital = release("Digital Media", &[&[("One", 200)], &[("Two", 181)]]);
        let cd = release("CD", &[&[("One", 200)], &[("Two", 181)]]);
        let all = [cd.clone(), digital.clone()];
        let (r, places) = choose(&tracks, &all).unwrap();
        assert_eq!(r.kind(), Kind::Digital, "digital first");
        let p = from_release(&tracks, r, &places, &all, NumberedBy::Musicbrainz);
        assert_eq!((p.discs, p.why.as_str()), (Discs::Kept, "Digital, CD-sized"), "a CD of the group has as many discs");
        let p = from_release(&tracks, &digital, &places, &[], NumberedBy::Musicbrainz);
        assert_eq!(p.discs, Discs::Flattened, "short and no CD like it");
    }

    #[test]
    fn a_track_not_on_the_release_leaves_the_files_order() {
        let tracks = [track("b", "Two", 181), track("a", "One", 200), track("x", "Bonus", 50)];
        assert!(choose(&tracks, &[release("CD", &[&[("One", 200), ("Two", 181)]])]).is_none());
        let p = from_files(&tracks);
        assert_eq!(p.tracks.iter().map(|r| (r.id.as_str(), r.to.track)).collect::<Vec<_>>(), [("a", 1), ("b", 2), ("x", 3)]);
    }

    #[test]
    fn discogs_positions_make_its_media() {
        let v = serde_json::json!({ "title": "R", "formats": [{ "name": "Vinyl" }], "tracklist": [
            { "position": "A1", "title": "One", "duration": "3:20", "type_": "track" },
            { "position": "", "title": "Side B", "type_": "heading" },
            { "position": "B1", "title": "Two", "duration": "1:00:05", "type_": "track" }] });
        let r = discogs_release(&v);
        assert_eq!(r.media.len(), 2);
        assert_eq!(r.media[1].tracks[0], ("Two".to_string(), Some(3605)));
        assert_eq!(medium_of("2-5"), "2");
    }

    #[test]
    fn a_look_s_preview_is_each_track_s_numbers() {
        let preview = serde_json::json!({
            "from": "musicbrainz", "release": { "title": "A", "format": "CD", "year": 1998 },
            "tracks": [{ "id": "s1", "to": { "disc": 1, "track": 1 } }, { "id": "s2", "to": { "disc": 2, "track": 1 } }],
            "totals": { "discs": 2, "tracks_per_disc": [1, 1] }
        });
        let (tracks, title) = planned(&preview);
        assert_eq!(title, "Renumber · the 1998 CD release");
        let n = |v: &[(&str, u32)]| v.iter().map(|(k, x)| (k.to_string(), *x)).collect::<Vec<_>>();
        assert_eq!(tracks[1], ("s2".to_string(), n(&[("tracknumber", 1), ("totaltracks", 1), ("discnumber", 2), ("totaldiscs", 2)])));
    }
}
