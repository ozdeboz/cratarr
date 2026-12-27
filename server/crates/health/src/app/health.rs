//! One health report (decision 0063): every domain's check says what it finds now, in one shape; the Health page
//! shows it all, Home's System status the most critical and the most recent. A check that fails is a finding itself, never a
//! missing report. When each finding was first found is kept while it stays, so "the most recent" means something.

use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use cratarr_domain::issues::{Service, ServiceKind, Trouble};
use serde::Serialize;

use super::health_host::HealthHost;
use cratarr_catalogue::app::health_base::clock;
use cratarr_catalogue::app::health_base::short_cause;
use cratarr_catalogue::app::health_base::SHORT_SLACK_MS;
use cratarr_domain::app::health_findings::Finding;
use cratarr_domain::app::health_findings::IssuePage;
use cratarr_domain::app::health_findings::IssueSubject;
use cratarr_domain::app::health_findings::Item;
use cratarr_domain::app::health_findings::Open;
use cratarr_domain::issues::Level;
use cratarr_domain::{
    app::health_findings::finding, app::health_findings::ITEMS, app::health_findings::n, count::thousands,
};
use cratarr_domain::app::health_findings::queue_set_aside;
use super::health_host::{Arrived, Failed, LibraryNamed};

/// At most this many files an item names.
const FILES: usize = 30;

/// Health's Missing list (A4): what Cratarr knows of and has no file for, none of it forgotten by itself. A library out of use, and the
/// tracks with no file to play: those with files gone a while, and of those retired, the ones `held` says an account has something on,
/// as the rest is nobody's loss. A track's row says where it lay, and takes a person's word for what it is now (`Catalogue::reconnect`).
/// `rules`: the install's tag rules, which a retired track's artist, kept as its file wrote it, is read by (the 0.19 foundation's
/// "List values split": its folder is no longer known).
fn missing_list(m: cratarr_catalogue::catalogue_ext::folders::Missing, held: &std::collections::HashSet<String>, rules: &cratarr_domain::list_values::Rules) -> Option<Finding> {
    let track = |t: cratarr_catalogue::catalogue_ext::folders::MissingTrack| {
        let artist = t.artist.as_deref().and_then(|a| {
            let names = rules.values("artist", &[a.to_string()]);
            cratarr_domain::credits::credit_line(a, &names, t.title.as_deref(), &rules.encoding.artist_keep)
        });
        let by: Vec<String> = [artist, t.album].into_iter().flatten().collect();
        let named = t.title.or_else(|| t.rel.as_deref().map(|r| r.rsplit('/').next().unwrap_or(r).to_string()));
        // A gone file's row may lack its tags: said so, in the page's words, never its id (the owner, testing 0.16.0).
        let line = (!by.is_empty()).then(|| by.join(" · ")).or_else(|| named.is_none().then(|| "Nothing kept of it".to_string()));
        let title = named.unwrap_or_else(|| "A track".to_string());
        Item { title, line, files: t.rel.into_iter().collect(), track: Some(cratarr_rules::ids::song(t.track)), since: Some(t.since), ..Item::default() }
    };
    let libraries = m.parked.into_iter().map(|l| Item { line: Some(n(l.files, "file, its library out of use", "files, their library out of use")), since: l.since, title: l.path, ..Item::default() });
    // A retired track shows while it holds plays or favourites and anything of it is kept to look for: one with nothing kept (no
    // title, artist, album or file: S4.14's orphans, the bare ones from before 0.16) never shows (the owner, 2026-12-03).
    let kept = |t: &cratarr_catalogue::catalogue_ext::folders::MissingTrack| t.title.is_some() || t.artist.is_some() || t.album.is_some() || t.rel.is_some();
    let retired = m.retired.into_iter().filter(|t| kept(t) && held.contains(&cratarr_rules::ids::song(t.track)));
    let items: Vec<Item> = libraries.chain(m.gone.into_iter().chain(retired).map(track)).collect();
    if items.is_empty() {
        return None;
    }
    let count = items.len() as u64;
    let mut f = finding("library", "library:missing", Level::Info, count, n(count, "thing is missing", "things are missing"));
    f.detail = Some("Libraries out of use, files gone, and tracks that hold plays or favourites with no file to play. Nothing here is forgotten by itself.".into());
    f.items = items;
    Some(f)
}

#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export, rename = "HealthReport"))]
pub struct Report {
    /// Worst first, the most recent first among equals.
    pub findings: Vec<Finding>,
    /// When each domain was last checked (epoch s).
    pub checked: BTreeMap<&'static str, i64>,
}

/// A record's own problems (0.14): the findings that name it, as Health's rows say them, each with only its items.
#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct RecordHealth {
    /// Worst first.
    pub findings: Vec<RecordFinding>,
}

/// The albums of Cratarr's own these items are about, each once (GOTO.S1).
fn own_albums<'a>(items: impl Iterator<Item = &'a Item>) -> Vec<String> {
    let mut ids: Vec<String> = items.filter_map(|i| i.album.as_ref().filter(|(s, _)| s == cratarr_core::source::cratarr::KIND.id).map(|(_, a)| a.clone())).collect();
    ids.sort();
    ids.dedup();
    ids
}

/// An item with its record's type, where it is about one of Cratarr's own (GOTO.S1).
fn typed(i: &mut Item, types: &HashMap<String, (Option<String>, Vec<String>)>) {
    if let Some((kind, secondary)) = i.album.as_ref().filter(|(s, _)| s == cratarr_core::source::cratarr::KIND.id).and_then(|(_, a)| types.get(a)) {
        (i.album_type, i.album_secondary) = (kind.clone(), secondary.clone());
    }
}

/// A finding as one record has it: its kind (the report's key), its short name and row, how much it asks, and the
/// record's items in it (its tracks', where it is about files).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct RecordFinding {
    pub key: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub thing: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub state: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub detail: Option<String>,
    pub level: Level,
    pub items: Vec<Item>,
}

/// What the findings say of one record (server, album id): each that names it, with only its items; and its files'
/// problems (kind, its track's item), a finding of each kind as `files` makes them. Worst first.
pub fn record(findings: &[Finding], album: &(String, String), wrong: &[(String, Item)]) -> RecordHealth {
    let of = |f: &Finding, items: Vec<Item>| RecordFinding { key: f.key.clone(), name: f.name.clone(), thing: f.thing.clone(), state: f.state.clone(), detail: f.detail.clone(), level: f.level, items };
    let mut out: Vec<RecordFinding> = findings
        .iter()
        .filter_map(|f| {
            let items: Vec<Item> = f.items.iter().filter(|i| i.album.as_ref() == Some(album)).cloned().collect();
            (!items.is_empty()).then(|| of(f, items))
        })
        .collect();
    let mut counts: BTreeMap<String, u64> = BTreeMap::new();
    for (kind, _) in wrong {
        *counts.entry(kind.clone()).or_default() += 1;
    }
    for f in files(&counts) {
        let kind = f.key.trim_start_matches("files:");
        out.push(of(&f, wrong.iter().filter(|(k, _)| k == kind).map(|(_, i)| i.clone()).collect()));
    }
    out.sort_by(|a, b| a.level.cmp(&b.level).then_with(|| a.key.cmp(&b.key)));
    RecordHealth { findings: out }
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// When each finding (by key) was first found; those no longer found are forgotten.
static FIRST_SEEN: Mutex<Option<HashMap<String, i64>>> = Mutex::new(None);

/// A check's answer: its findings, or the one that says it could not look: critical, as Cratarr is blind there (the
/// owner, 2026-11-04: a library that could not be checked is no warning).
fn or_failed(domain: &'static str, r: anyhow::Result<Vec<Finding>>) -> Vec<Finding> {
    r.unwrap_or_else(|e| {
        let mut f = finding(domain, format!("{domain}:check"), Level::Critical, 1, format!("The {domain} could not be checked"));
        f.detail = Some(format!("{e:#}"));
        vec![f]
    })
}

/// The findings in the report's order, each with when it was first found (kept from earlier reports).
pub fn ordered(mut findings: Vec<Finding>, at: i64) -> Vec<Finding> {
    let mut seen = FIRST_SEEN.lock().unwrap_or_else(|p| p.into_inner());
    let seen = seen.get_or_insert_with(HashMap::new);
    seen.retain(|k, _| findings.iter().any(|f| &f.key == k));
    for f in &mut findings {
        f.since = *seen.entry(f.key.clone()).or_insert(at);
    }
    findings.sort_by(|a, b| a.level.cmp(&b.level).then(b.since.cmp(&a.since)).then_with(|| a.key.cmp(&b.key)));
    findings
}

/// The library's files the catalogue could not read properly (decision 0025): its own counts.
pub fn files(issues: &BTreeMap<String, u64>) -> Vec<Finding> {
    let health = || Some(Open { page: "health", switch: None, thing: None });
    let mut out = Vec::new();
    for (kind, &count) in issues {
        if count == 0 {
            continue;
        }
        let (level, title) = match kind.as_str() {
            "broken" => (Level::Critical, n(count, "file can't be read", "files can't be read")),
            "damaged_tag" => (Level::Warning, n(count, "file has a damaged tag", "files have a damaged tag")),
            "no_tags" => (Level::Warning, n(count, "file has no tags", "files have no tags")),
            "no_length" => (Level::Info, n(count, "file has no length", "files have no length")),
            "bad_seektable" => (Level::Warning, n(count, "file has a broken seek table", "files have a broken seek table")),
            other => (Level::Info, format!("{count} files: {other}")),
        };
        let mut f = finding("files", format!("files:{kind}"), level, count, title);
        f.open = health();
        out.push(f);
    }
    out
}

/// A record's issue kinds in Health's order, each with its row's title: one record, many.
const RECORD_KINDS: [(&str, &str, &str); 6] = [
    ("library:references", "record no reference speaks for", "records no reference speaks for"),
    ("library:genre", "record without a genre", "records without a genre"),
    ("library:year", "record without a year", "records without a year"),
    ("library:cover", "record without a cover", "records without a cover"),
    ("library:album-artist", "record crediting no one", "records crediting no one"),
    ("library:incomplete", "record missing tracks", "records missing tracks"),
];

/// The records' issues as Health's findings (IS.10: each item exactly the rule's issue, its words and level): a finding per kind
/// with every record it names, by artist then title (T-HS01-6: none cut here), each item opening its record; Tracks missing's with
/// its release group and the request already out (`marks`), No genre's with the sources asked (RI.4 (b)). Pure.
pub fn record_findings(issued: Vec<super::record_issues::Issued>, marks: Option<&cratarr_base::app::requests_base::Marks>) -> Vec<Finding> {
    let mut out = Vec::new();
    for (key, one, many) in RECORD_KINDS {
        let mut hit: Vec<&super::record_issues::Issued> = issued.iter().filter(|i| i.issue.key == key).collect();
        let Some(first) = hit.first() else { continue };
        let level = first.issue.level;
        hit.sort_by(|a, b| a.artist.to_lowercase().cmp(&b.artist.to_lowercase()).then_with(|| a.issue.title.cmp(&b.issue.title)).then_with(|| a.record.cmp(&b.record)));
        let count = hit.len() as u64;
        let mut f = finding("library", key, level, count, n(count, one, many));
        f.items = hit
            .into_iter()
            .map(|i| Item {
                title: i.issue.title.clone(),
                line: Some(i.issue.line.clone()),
                album: Some((cratarr_core::source::cratarr::KIND.id.to_string(), i.record.clone())),
                missing: i.issue.missing.clone(),
                request: marks.and_then(|m| cratarr_base::app::requests_base::mark_of(m, i.release_group.as_deref(), &i.artist, &i.issue.title)),
                release_group: i.release_group.clone(),
                asked: i.asked.iter().map(|(source, answered)| cratarr_domain::app::health_findings::Asked { source: source.clone(), answered: *answered }).collect(),
                ..Item::default()
            })
            .collect();
        out.push(f);
    }
    out
}

/// Records arrived in Incoming and waiting to be added (W4; 0.14's "Records waiting for you", the intake cards' list): an item each,
/// its intake card opened from it ("Before adding" in it). Those a verdict names (an upgrade, a duplicate) are on that verdict's
/// item. None waiting, no finding. Pure.
pub fn arrived(waiting: &[Arrived]) -> Option<Finding> {
    let items: Vec<Item> = waiting
        .iter()
        .filter(|w| !w.judged)
        .map(|w| Item { title: w.title.clone(), line: Some(w.artist.clone()).filter(|a| !a.is_empty()), album: Some((w.source.clone(), w.album.clone())), ..Item::default() })
        .collect();
    if items.is_empty() {
        return None;
    }
    let count = items.len() as u64;
    let mut f = finding("incoming", "incoming:arrived", Level::Info, count, n(count, "record arrived, waiting to be added", "records arrived, waiting to be added"));
    f.items = items;
    Some(f)
}

/// Incoming's albums as they stand to the other libraries (decision 0034): better copies of Music's (Replace), the rest
/// in two libraries at once (an upgrade of another Incoming library's copy among them: Replace is Music's alone); and
/// the conversions that failed. Dealt with on their items' own pages (the comparison, the album's menu), not the
/// Library, whose own filter could hide them (the owner, 2026-10-24): no `open`.
pub fn incoming(upgrades: u64, duplicates: u64, failed: u64) -> Vec<Finding> {
    let mut out = Vec::new();
    if upgrades > 0 {
        // Said as what the library holds (the owner, 2026-10-25: duplicates on an artist's page went unnoticed under
        // "duplicates waiting"). Both are decisions waiting on the owner, so warnings (the owner, 2026-11-04).
        out.push(finding("incoming", "incoming:upgrades", Level::Warning, upgrades, n(upgrades, "better copy waits to replace Music's", "better copies wait to replace Music's")));
    }
    if duplicates > 0 {
        out.push(finding("incoming", "incoming:duplicates", Level::Warning, duplicates, n(duplicates, "record is in two libraries at once", "records are in two libraries at once")));
    }
    if failed > 0 {
        out.push(finding("incoming", "incoming:failed", Level::Warning, failed, n(failed, "conversion failed", "conversions failed")));
    }
    out
}

/// The records whose move was given up after a stop (CPY-8), each with why. Pure.
pub fn not_moved(given_up: &[Failed]) -> Option<Finding> {
    let count = given_up.len() as u64;
    let mut f = finding("incoming", "incoming:not-moved", Level::Warning, count, n(count, "record was not moved", "records were not moved"));
    f.items = failed_items(given_up);
    (count > 0).then_some(f)
}

/// Each with its record and why.
fn failed_items(failed: &[Failed]) -> Vec<Item> {
    failed.iter().map(|j| Item { title: j.title.clone(), line: j.why.clone(), album: Some((j.source.clone(), j.album.clone())), ..Item::default() }).collect()
}

/// The conversion queue as the start left it (the audit of 2026-12-10, server outside 7; as Soulseek's, P7): the queues set aside
/// beside its file (`aside`, the latest first), said while any lies there: a warning, its detail how to put the latest back. And
/// one that could be neither read nor set aside at this start (`frozen`), to which nothing is written: critical. Pure.
pub fn conversion_queue(aside: &[(String, Option<i64>)], frozen: bool) -> Vec<Finding> {
    let mut out = Vec::new();
    if frozen {
        // No count: it is kept or not ("Conversion queue · not kept").
        let mut f = finding("incoming", "incoming:conversions-frozen", Level::Critical, 0, "The conversion queue can't be kept");
        f.detail = Some(
            "convert-queue.json in the data folder could not be read nor set aside, so Cratarr writes nothing to it, and the \
             conversion queue is not kept over a restart. Make the data folder writable, or move the file out of it, and start \
             Cratarr again."
                .into(),
        );
        out.push(f);
    }
    out.extend(queue_set_aside("incoming", "incoming:conversions-set-aside", "The conversion queue was set aside", aside, |latest| {
        format!(
            "It could not be read at a start, so Cratarr set it aside as {latest} and began an empty queue. A record converted just \
             before may need it to go back to its originals. To put it back: stop Cratarr, rename {latest} in the data folder to \
             convert-queue.json, and start Cratarr. Or remove {latest}."
        )
    }));
    out
}

/// The gap items' rule is the domain's (RI.9): the pin's tests read it there.
#[cfg(test)]
use cratarr_domain::issues::gaps_in;
use cratarr_catalogue::catalogue_ext::{CatalogueFolders, CatalogueScan, CatalogueFiles, CatalogueProblems, CatalogueCrateFacts};
use cratarr_listening::app::listening_data::UserDataPlays;
use cratarr_catalogue::catalogue_folder_rules::CatalogueFolderRules;
use cratarr_discography::discography_catalogue::{CatalogueArtists, CatalogueArtistJoins};

/// Where an Incoming copy's kept copy is, for an item's line: its library as named.
fn paired_in<'a>(v: &cratarr_core::source::Against, libraries: &'a [LibraryNamed]) -> &'a str {
    libraries.iter().find(|l| l.id == v.library).map_or("another library", |l| l.name.as_str())
}

/// Incoming's copies of records kept elsewhere, as Health's two items list them (C37a): the better copies Replace can take, and
/// the records in two libraries at once, by their stand against the copy that plays the record for most (`AlbumCopy.against`).
/// Each item opens the record, its line naming the kept copy's library and folder, and why; by title. Pure.
fn standing<'a>(sources: impl Iterator<Item = (&'a str, &'a [LibraryNamed], &'a [cratarr_core::source::Album])>) -> (Vec<Item>, Vec<Item>) {
    let (mut better, mut twice) = (Vec::new(), Vec::new());
    for (source, libraries, albums) in sources {
        for a in albums {
            for v in a.copies.iter().filter_map(|c| c.against.as_ref()) {
                let line = [a.artist.clone(), Some(format!("in {} as {}", paired_in(v, libraries), v.dir)), Some(v.why.clone()).filter(|w| !w.is_empty())]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join(" · ");
                let item = Item { title: a.title.clone(), line: Some(line), album: Some((source.to_string(), a.id.clone())), ..Item::default() };
                if v.replaces { better.push(item) } else { twice.push(item) }
            }
        }
    }
    for items in [&mut better, &mut twice] {
        items.sort_by_key(|a| a.title.to_lowercase());
    }
    (better, twice)
}

/// The connections failing (0.9.6, the owner: each one's signal): a service Cratarr calls out to that failed a few
/// times in a row, or for a quarter of an hour, with no answer since; a switched-off one says nothing. Each a warning:
/// it retries by itself (the owner, 2026-11-04, "broken or blind"; MusicBrainz was critical until then, as the
/// background pass and Find more music stop while it fails).
/// `down`: the fetchers out of reach past their hour, each since when (`HealthHost::fetchers_down`).
pub fn check_connections(outside: &cratarr_outside::app::outside::Outside, down: &[(&'static str, i64)], at: i64) -> Vec<Finding> {
    connection_rows(outside, down, at).into_iter().map(|(_, f)| f).collect()
}

/// Settings › Connections' list (HS01 HL.1's One state, T-HS01-10): every service it names (`issues::CONNECTIONS`) with the state word
/// Health's own row for it says, read from `check_connections`' rows; none where Health holds none. One state, by construction.
pub fn connection_states(outside: &cratarr_outside::app::outside::Outside, down: &[(&'static str, i64)], at: i64) -> Vec<(&'static str, Option<String>)> {
    let rows = connection_rows(outside, down, at);
    let said: Vec<(&str, &str)> = rows.iter().filter_map(|(name, f)| Some(((*name)?, f.state.as_deref()?))).collect();
    cratarr_domain::issues::connections(&said).into_iter().map(|(name, word)| (name, word.map(str::to_string))).collect()
}

/// Health's connection rows (`check_connections`), each with the service it is of: none for the house's own (background reading
/// paused).
/// `outside`: the App's outside services, whose turns' holds are read.
fn connection_rows(outside: &cratarr_outside::app::outside::Outside, down: &[(&'static str, i64)], at: i64) -> Vec<(Option<&'static str>, Finding)> {
    let tz = cratarr_crates::app::moment::tz(cratarr_crates::app::moment::told(at).as_ref());
    let clock = |t: i64| {
        let s = (t + tz).rem_euclid(86_400);
        format!("{:02}:{:02}", s / 3600, (s % 3600) / 60)
    };
    let switched_off = |name: &str| match name {
        "musicbrainz" => !cratarr_store::app::switches::is_on(cratarr_store::app::switches::MUSICBRAINZ),
        "discogs" => !cratarr_store::app::switches::is_on(cratarr_store::app::switches::DISCOGS),
        "lastfm" => !cratarr_store::app::switches::is_on(cratarr_store::app::switches::LASTFM),
        _ => false,
    };
    // Bandcamp's bot check (O4): Cratarr stopped asking it for a day.
    let day = |t: i64| (t + tz).div_euclid(86_400);
    let held = cratarr_outside::bandcamp::held_until(outside, at).filter(|_| cratarr_store::app::switches::is_on(cratarr_store::app::switches::BANDCAMP)).map(|until| {
        let when = if day(until) > day(at) { format!("tomorrow {}", clock(until)) } else { clock(until) };
        let mut f = finding("connections", "connections:bandcamp-check", Level::Warning, 1, format!("Bandcamp asked for a browser check; Cratarr stopped asking until {when}"));
        f.name = "Bandcamp".to_string();
        (f.thing, f.state) = (Some(f.name.clone()), Some("paused".into()));
        // Bandcamp's own page in Settings › Connections, its switch there (G9).
        f.open = Some(Open { page: "settings", switch: None, thing: Some("bandcamp") });
        f
    });
    let bandcamp_held = held.is_some();
    // SCENARIOS-LF LF.3: Last.fm refusing a key's reads, said once, while Last.fm is on.
    let pro = lastfm_pro_row(!cratarr_listening::app::lastfm::refused_keys().is_empty() && !switched_off("lastfm"));
    // The background reading paused by an administrator (O5).
    let paused = cratarr_store::app::switches::background_paused().then(|| {
        let mut f = finding("connections", "connections:background-paused", Level::Info, 1, "Background reading is paused: Cratarr asks no service anything on its own".to_string());
        f.name = "Background reading".to_string();
        (f.thing, f.state) = (Some(f.name.clone()), Some("paused".into()));
        // Its switch is on Settings' Connections list itself (G9).
        f.open = Some(Open { page: "connections", switch: None, thing: None });
        f
    });
    // HL.1 and RN2.4 (TP5, TP7): one row per service in trouble, read from the two places that know it: reach's notes, and a turned
    // service's hold (its limit answer's or its unreachability's, `Turn::out`), the hold winning where both say it. The row is the one
    // `issues::service_in_trouble` decides (IS.10): Health only reads it. Lidarr's row is `check_servers`'.
    let mut services: BTreeMap<&'static str, Service> = BTreeMap::new();
    // From its first unanswered request (TP7): "not answering" (Info) until reach's failing (`issues::failing`), then a Warning.
    for (name, s, failing) in cratarr_core::app::reach::troubled(at) {
        let trouble = Trouble { since: s.failing_since, failing, error: s.last_error.map(|(_, why)| why) };
        services.insert(name, service(name, ServiceKind::Reach, Some(trouble)));
    }
    // Every source's turn, the App's, one a policy (OS4; the five paced in PC4 too).
    for turn in outside.turns() {
        if let Some(out) = turn.out() {
            let why = if out.unreachable { "could not be reached" } else { "asked Cratarr to wait" };
            let trouble = Trouble { since: out.since, failing: true, error: Some(format!("{why} · until {}", clock(out.until))) };
            services.insert(turn.source(), service(turn.source(), ServiceKind::Reach, Some(trouble)));
        }
    }
    // slskd, by reach's rule (T-HS01-10): its "out of reach" past the fetchers' hour, as `requests:fetcher-down` said it (folded here).
    for &(fetcher, since) in down {
        if fetcher == "slskd" {
            services.insert("slskd", service("slskd", ServiceKind::Fetcher, Some(Trouble { since, failing: true, error: None })));
        }
    }
    let rows = services
        .into_iter()
        .filter(|(name, _)| !switched_off(name) && !(*name == "bandcamp" && bandcamp_held))
        .filter_map(|(name, s)| Some((Some(name), service_row(&s)?)));
    rows.chain(held.map(|f| (Some("bandcamp"), f))).chain(pro.map(|f| (Some("lastfm"), f))).chain(paused.map(|f| (None, f))).collect()
}

/// Health's row of a Last.fm key refused its reads (SCENARIOS-LF LF.3): one, Info, saying what still works; none while none is.
pub fn lastfm_pro_row(refused: bool) -> Option<Finding> {
    refused.then(|| {
        let mut f = finding("connections", "connections:lastfm-pro", Level::Info, 1, "Last.fm reads need a Pro account. Scrobbling still works.");
        f.name = "Last.fm".to_string();
        (f.thing, f.state) = (Some(f.name.clone()), Some("reads off".into()));
        f.open = Some(Open { page: "settings", switch: None, thing: Some("lastfm") });
        f
    })
}

/// A service as HL.1's rule reads it (`issues::Service`): its name, its label, its kind, switched on (a switched-off one is left out
/// before), its trouble.
fn service(name: &str, kind: ServiceKind, trouble: Option<Trouble>) -> Service {
    Service { name: name.to_string(), label: cratarr_core::app::reach::label(name).to_string(), kind, on: true, trouble }
}

/// A service's Health row: the issue `issues::service_in_trouble` decides (IS.10), said as a finding: its key `<kind>:<name>`, its
/// level, its name and line, what it means, and its Settings page where one exists. None: no row.
pub fn service_row(s: &Service) -> Option<Finding> {
    let i = cratarr_domain::issues::service_in_trouble(s)?;
    let domain = if i.key == "connections" { "connections" } else { "servers" };
    let mut f = finding(domain, format!("{}:{}", i.key, s.name), i.level, 1, format!("{} · {}", i.title, i.line));
    f.name = i.title.clone();
    // Its state word, the one Settings › Connections says too (T-HS01-10).
    (f.thing, f.state) = (Some(f.name.clone()), Some(cratarr_domain::issues::service_state(&i).into()));
    f.detail = Some(i.detail.into());
    f.open = match s.kind {
        ServiceKind::Lidarr | ServiceKind::MediaServer => Some(Open { page: "settings", switch: None, thing: None }),
        _ => settings_of(&s.name).map(|thing| Open { page: "settings", switch: None, thing: Some(thing) }),
    };
    Some(f)
}

/// The services with a Settings page of their own (HL.1): its name there.
fn settings_of(name: &str) -> Option<&'static str> {
    ["musicbrainz", "discogs", "lastfm", "bandcamp", "acoustid", "slskd"].into_iter().find(|n| *n == name)
}

/// Whether two paths name one folder as two containers mount it: the same, or the longer ending with the shorter at
/// a folder's edge (Lidarr's `/data/media/lidarr-music`, Cratarr's `/media/lidarr-music`: the paths differ in front, as
/// lib/incoming's `incoming_dir` has it).
fn same_folder(a: &str, b: &str) -> bool {
    let (a, b) = (a.trim_end_matches('/'), b.trim_end_matches('/'));
    if a.is_empty() || b.is_empty() {
        return false;
    }
    let (long, short) = if a.len() >= b.len() { (a, b) } else { (b, a) };
    long == short || (long.ends_with(short) && (short.starts_with('/') || long.as_bytes()[long.len() - short.len() - 1] == b'/'))
}

/// Lidarr's root folder `root` (one of `roots`, its root folders) as against `folders`, those of `incoming` (Lidarr's
/// Incoming library): none when it is one of them. Else where it is dealt with: Connections' Lidarr page, choosing
/// the root folder that is Incoming's where Lidarr has one, else adding one in Lidarr.
fn lidarr_root_finding(root: &str, roots: &[String], incoming: &str, folders: &[String]) -> Option<Finding> {
    if folders.iter().any(|f| same_folder(root, f)) {
        return None;
    }
    let mut f = finding("servers", "servers:lidarr-root", Level::Warning, 1, format!("Lidarr adds albums outside {incoming}"));
    f.thing = Some("Lidarr".into());
    f.state = Some(format!("outside {incoming}"));
    let shown = root.trim_end_matches('/');
    f.detail = Some(match roots.iter().find(|r| folders.iter().any(|x| same_folder(r, x))) {
        Some(fit) => format!("Its root folder is {shown}, not {incoming}'s folder, so what it fetches skips Incoming. Choose {} as its root folder.", fit.trim_end_matches('/')),
        None => format!("Its root folder is {shown}, and none of its root folders is {incoming}'s folder. Add that folder in Lidarr, then choose it here."),
    });
    f.open = Some(Open { page: "settings", switch: None, thing: Some("lidarr") });
    Some(f)
}

/// The catalogue's track ids lost (0101, the owner 2026-11-04: Cratarr stops and says so): a catalogue made anew while
/// the user data remembers another. No new ids until it is restored from the nightly backup, or an administrator starts
/// afresh (`POST /api/catalogue/fresh-ids`).
pub fn track_ids(lost: bool) -> Option<Finding> {
    if !lost {
        return None;
    }
    // No count: they are lost or not ("Track ids · lost"; the page leaves a 0 out).
    let mut f = finding("library", "library:ids-lost", Level::Critical, 0, "The track ids were lost");
    f.detail = Some(
        "catalogue.sqlite was made anew, so no new track ids are given out. Restore it from the nightly backup, or start the \
         track ids afresh: what named an old track then shows it missing."
            .into(),
    );
    Some(f)
}

/// The artists whose MusicBrainz id a list was fetched by and the one their files give disagree, no reference settling it (the
/// owner, 2026-12-08: Bach was given a singer's id by his files; neither is chosen silently, a hand settles it): one warning, an
/// item per artist, by name. `rows`: (name, the list's id, the files' id). Pure.
pub fn artist_ids_unsettled(rows: &[(String, String, String)]) -> Option<Finding> {
    let mut apart: Vec<&(String, String, String)> = rows.iter().filter(|(_, listed, files)| !listed.eq_ignore_ascii_case(files)).collect();
    if apart.is_empty() {
        return None;
    }
    apart.sort_by_key(|a| a.0.to_lowercase());
    let count = apart.len() as u64;
    let mut f = finding("library", "library:artist-ids", Level::Warning, count, n(count, "artist whose ids disagree", "artists whose ids disagree"));
    f.detail = Some(
        "Each was found by one MusicBrainz id and its files give another, so its picture and About may be another artist's. Open it \
         and set its MusicBrainz id by hand."
            .into(),
    );
    f.items = apart
        .into_iter()
        .map(|(name, listed, files)| Item { title: name.clone(), line: Some(format!("Listed by MusicBrainz id {listed}; its files say {files}")), ..Item::default() })
        .collect();
    Some(f)
}

/// Artists whose names fold alike (class 1 of the 0.19.1 artist audit, the owner 2026-12-08: "maybe one artist", by
/// `identity::alike_key`: accents, case, punctuation, a leading "The" and "&"/"and" aside), no two of them holding different
/// MusicBrainz ids (two ids are two artists): one note, an item per group, each artist offered to keep (the others joined into
/// it), the one with an id first, then a plain spelling before one in sort form (issue #4, SF2), then the one on most records. Never joined here: a hand decides (Siriusmo and Sirius Mo may be
/// one; RZA and The RZA are). A group whose every two are kept apart by hand (Keep apart) is left out; one more artist alike, it
/// is listed again. `rows`: every served artist (`ar-<n>`, name, MusicBrainz id, records); `apart`: the pairs kept apart. Pure.
pub fn artists_alike(rows: &[(String, String, Option<String>, u32)], apart: &[(String, String)]) -> Option<Finding> {
    let kept: std::collections::BTreeSet<(&str, &str)> = apart.iter().flat_map(|(a, b)| [(a.as_str(), b.as_str()), (b.as_str(), a.as_str())]).collect();
    type Row = (String, String, Option<String>, u32);
    let id = |r: &Row| r.2.as_deref().map(str::trim).filter(|m| !m.is_empty()).map(str::to_lowercase);
    let mut groups: std::collections::BTreeMap<String, Vec<&Row>> = std::collections::BTreeMap::new();
    for r in rows {
        let key = cratarr_domain::identity::alike_key(&r.1);
        if !key.is_empty() {
            groups.entry(key).or_default().push(r);
        }
    }
    let mut items: Vec<Item> = Vec::new();
    for mut g in groups.into_values() {
        let ids: std::collections::BTreeSet<String> = g.iter().filter_map(|r| id(r)).collect();
        if g.len() < 2 || ids.len() > 1 {
            continue;
        }
        let all_apart = g.iter().enumerate().all(|(i, a)| g[i + 1..].iter().all(|b| kept.contains(&(a.0.as_str(), b.0.as_str()))));
        if all_apart {
            continue;
        }
        let sorted = |r: &Row| cratarr_rules::names::in_sort_form(&r.1);
        g.sort_by(|a, b| id(b).is_some().cmp(&id(a).is_some()).then(sorted(a).cmp(&sorted(b))).then(b.3.cmp(&a.3)).then_with(|| a.1.cmp(&b.1)).then_with(|| a.0.cmp(&b.0)));
        let first = &g[0].1;
        let mut others: Vec<&str> = g[1..].iter().map(|r| r.1.as_str()).filter(|n| *n != first.as_str()).collect();
        others.dedup();
        let line = if others.is_empty() { "Listed more than once".to_string() } else { format!("Also spelled {}", others.join(", ")) };
        items.push(Item { title: first.clone(), line: Some(line), artists: g.iter().map(|r| (r.0.clone(), r.1.clone())).collect(), ..Item::default() });
    }
    if items.is_empty() {
        return None;
    }
    items.sort_by_key(|a| a.title.to_lowercase());
    let count = items.len() as u64;
    let mut f = finding("library", "library:artists-alike", Level::Info, count, n(count, "artist perhaps listed twice", "artists perhaps listed twice"));
    f.detail = Some(
        "Their names differ only in accents, case, punctuation, a leading \"The\", sort form (\"Beatles, The\") or \"&\" for \"and\". \
         Where they are one artist, \
         keep the name that stays: the others are joined into it, their records with them. Two artists who only share a name: leave \
         them: Keep apart lists them no more."
            .into(),
    );
    f.items = items;
    Some(f)
}

/// The crate facts failing to build three times in a row or more (SCENARIOS-FB FB4, the owner 12-04): a warning with how many tries,
/// the last error's first line, and that the version before is still in use; gone at a build that succeeds. Pure.
pub fn facts_failing(failing: Option<&cratarr_domain::facts_due::Failing>) -> Option<Finding> {
    let failing = failing?;
    // No count: failing or not ("Crate facts · failing"; the page leaves a 0 out).
    let mut f = finding("library", "library:facts-failing", Level::Warning, 0, "The crate facts could not be built");
    f.detail = Some(format!(
        "Tried {} times in a row: {}. The version built before is still in use; it is tried again, at most an hour apart.",
        failing.failures, failing.error
    ));
    Some(f)
}

/// SE1b (`changes:stuck`; the owner 12-02: a stuck step shown in Health, still tried, for a person to retry it or drop its
/// change): each change whose step failed five times or more, with what its step does and why it failed, Try again on each, Drop
/// on those still being taken on (a dropped one's stuck undo: Try again alone); then each waiting behind one of them. Counted by
/// the stuck. Pure.
pub fn changes_stuck(stuck: &[cratarr_base::app::commands::Stuck]) -> Option<Finding> {
    let count = stuck.iter().filter(|s| s.what.is_some()).count() as u64;
    if count == 0 {
        return None;
    }
    let mut f = finding("changes", "changes:stuck", Level::Warning, count, n(count, "stuck change", "stuck changes"));
    f.detail = Some("A step of each failed five times; it is still tried. Try it again now, or drop the change to undo what it did.".into());
    f.items = stuck
        .iter()
        .map(|s| match &s.what {
            Some(what) => {
                let what = if s.undoing { format!("Undoing: {what}") } else { what.clone() };
                Item {
                    title: s.name.clone(),
                    line: Some(s.cause.as_ref().map_or_else(|| what.clone(), |c| format!("{what} · {c}"))),
                    retry: Some(s.token.clone()),
                    drop: (!s.undoing).then(|| s.token.clone()),
                    ..Item::default()
                }
            }
            None => Item { title: s.name.clone(), line: s.behind.as_ref().map(|b| format!("Waits behind {b}")), ..Item::default() },
        })
        .collect();
    Some(f)
}

/// A record's files' own problems, of every copy, each by its kind: a file wrong in one copy is that record's, whichever
/// plays. Blocking.
pub fn files_wrong(library: &cratarr_index::serve::library::Library, catalogue: &cratarr_store::catalogue::Catalogue, id: &str) -> anyhow::Result<Vec<(String, Item)>> {
    let (tracks, files) = (library.album_tracks(id)?, library.files_of_record(id)?);
    let folders: std::collections::BTreeSet<i64> = files.iter().map(|f| f.1).collect();
    let mut out = Vec::new();
    for folder in folders {
        let rels: Vec<String> = files.iter().filter(|f| f.1 == folder).map(|f| f.2.clone()).collect();
        for p in catalogue.problems_in(cratarr_domain::ids::FolderKey::of_row(folder), &rels)? {
            let Some((song, ..)) = files.iter().find(|f| f.1 == folder && f.2 == p.rel) else { continue };
            let file = p.rel.rsplit('/').next().unwrap_or(&p.rel).to_string();
            let item = Item {
                title: tracks.iter().find(|t| t.0 == *song).map_or_else(|| file.clone(), |t| t.3.clone()),
                line: p.detail,
                album: Some((cratarr_core::source::cratarr::KIND.id.to_string(), id.to_string())),
                files: vec![file],
                track: Some(song.clone()),
                ..Item::default()
            };
            out.push((p.kind.as_str().to_string(), item));
        }
    }
    Ok(out)
}

/// Health's checks on the app that hosts them (`HealthHost`): the app answers its report and a record's by them
/// (`App::health_report`, `App::record_health`).
pub struct Checks<'a>(pub &'a dyn HealthHost);

impl Checks<'_> {
    /// Every domain's findings now (decision 0063), worst first, the most recent first among equals.
    pub async fn health_report(&self, acting: &cratarr_domain::serve::who::Acting) -> Report {
        let (mut findings, checked) = self.whole(acting).await;
        for f in &mut findings {
            f.items.truncate(ITEMS);
        }
        // Each item about a record of Cratarr's own with its type (GOTO.S1, F31.1: its Go to names it), one read for them all.
        self.typed(findings.iter_mut().flat_map(|f| &mut f.items).collect()).await;
        Report { findings: ordered(findings, now()), checked }
    }

    /// Every domain's findings now, each with every item its check found (T-HS01-6: only the report's answer cuts), and when each
    /// domain was checked.
    async fn whole(&self, acting: &cratarr_domain::serve::who::Acting) -> (Vec<Finding>, BTreeMap<&'static str, i64>) {
        let at = now();
        let (files, playlists, incoming, analysis, servers, library) = tokio::join!(
            self.check_files(),
            self.check_playlists(acting),
            self.check_incoming(None, acting),
            self.check_analysis(),
            self.check_servers(acting),
            self.check_library()
        );
        let mut findings = Vec::new();
        let mut checked = BTreeMap::new();
        for (domain, found) in
            [("files", files), ("playlists", playlists), ("incoming", incoming), ("analysis", analysis), ("servers", servers), ("library", library)]
        {
            findings.extend(or_failed(domain, found));
            checked.insert(domain, at);
        }
        findings.extend(self.check_players(acting));
        checked.insert("players", at);
        findings.extend(or_failed("changes", self.check_changes().await));
        findings.extend(or_failed("requests", self.check_handovers().await));
        checked.insert("changes", at);
        findings.extend(or_failed("library", self.check_missing().await));
        findings.extend(or_failed("library", self.check_held().await));
        let down = self.0.fetchers_down(at);
        for (domain, found) in [("sign-in", check_sign_in(at)), ("server", check_server(at, self.0.short_of_space())), ("requests", self.0.requests_findings().map(|mut v| {
            // HL.1 (TP5): its fetchers out of reach are their own service rows (slskd in `check_connections`, Lidarr in
            // `check_servers`), never a second row.
            v.retain(|f| f.key != "requests:fetcher-down");
            v
        })), ("connections", Ok(check_connections(self.0.outside(), &down, at)))] {
            findings.extend(or_failed(domain, found));
            checked.insert(domain, at);
        }
        (findings, checked)
    }

    /// These items, each about a record of Cratarr's own, with its record's type (GOTO.S1, F31.1), one read for them all.
    async fn typed(&self, mut items: Vec<&mut Item>) {
        let Some((library, catalogue)) = self.0.index().cloned().zip(self.0.cat().cloned()) else { return };
        let ids = own_albums(items.iter().map(|i| &**i));
        let types = cratarr_core::run::spawn_blocking(move || cratarr_discography::facts::record_types(&library, &catalogue, &ids)).await.unwrap_or_default();
        for i in &mut items {
            typed(i, &types);
        }
    }

    /// An issue's own read (RI.3, T-HS01-6): the finding `key` as its check found it, every subject, paged (`offset`, `limit`) and
    /// searched (`q`: a subject whose title or line holds it, any case). None where the report holds no such finding now.
    pub async fn issue(&self, key: &str, offset: usize, limit: usize, q: Option<&str>, acting: &cratarr_domain::serve::who::Acting) -> Option<IssuePage> {
        let (findings, _) = self.whole(acting).await;
        let f = ordered(findings, now()).into_iter().find(|f| f.key == key)?;
        let q = q.map(str::trim).filter(|q| !q.is_empty()).map(str::to_lowercase);
        let mut items: Vec<Item> =
            f.items.into_iter().filter(|i| q.as_ref().is_none_or(|q| i.title.to_lowercase().contains(q) || i.line.as_ref().is_some_and(|l| l.to_lowercase().contains(q)))).collect();
        let matched = items.len() as u64;
        let mut page: Vec<Item> = items.drain(..).skip(offset).take(limit).collect();
        self.typed(page.iter_mut().collect()).await;
        Some(IssuePage { key: f.key, count: f.count, matched, offset: offset as u64, items: page.into_iter().map(IssueSubject::from).collect() })
    }

    /// A record's own problems (0.14, the owner, 2026-11-02: on its page and in its menu): its issues by the one rule (IS.10, the
    /// same reader and rule as Health's: `record_findings`), the checks that name records as the report runs them, and its tracks'
    /// files as the catalogue read them. Not the report's other domains, and not through `ordered`: what the report found first
    /// stays its own. Its own rows alone are read, of the copies waiting and of its issues (0.20.2: ten records asked about at once held
    /// ten whole libraries, 150 MB on 36,900 songs).
    pub async fn record_health(&self, source: &str, album: &str, acting: &cratarr_domain::serve::who::Acting) -> anyhow::Result<RecordHealth> {
        let library = self.0.index().cloned().filter(|_| source == cratarr_core::source::cratarr::KIND.id);
        let catalogue = self.0.cat().cloned().filter(|_| source == cratarr_core::source::cratarr::KIND.id);
        let userdata = self.0.userdata().cloned().filter(|_| source == cratarr_core::source::cratarr::KIND.id);
        let issues = async {
            match library.as_ref().zip(catalogue.as_ref()).zip(userdata.as_ref()) {
                Some(((library, catalogue), userdata)) => self.record_findings(library, catalogue, userdata, Some(album)).await,
                None => Ok(Vec::new()),
            }
        };
        // A file is Cratarr's own library's alone, so another server's album has none that sounds short.
        let short = async { if library.is_some() { self.check_short(Some(album)).await } else { Ok(Vec::new()) } };
        let (short, incoming, issues) = tokio::join!(short, self.check_incoming(Some((source, album)), acting), issues);
        let found = [short?, incoming?, issues?].concat();
        let mut wrong = Vec::new();
        // Its files' problems: only the own library's records have files Cratarr read.
        if let Some((library, catalogue)) = library.zip(catalogue) {
            let id = album.to_string();
            wrong = cratarr_core::run::spawn_blocking(move || files_wrong(&library, &catalogue, &id)).await??;
        }
        let mut health = record(&found, &(source.to_string(), album.to_string()), &wrong);
        // Its items with their record's type (GOTO.S1, F31.1).
        self.typed(health.findings.iter_mut().flat_map(|f| &mut f.items).collect()).await;
        Ok(health)
    }

    /// Health's Missing list, the report's alone: a record's own page has no use for it (`record_health`).
    async fn check_missing(&self) -> anyhow::Result<Vec<Finding>> {
        let Some((catalogue, userdata)) = self.0.cat().cloned().zip(self.0.userdata().cloned()) else { return Ok(Vec::new()) };
        let (c, ud) = (self.0.library().catalogue(), userdata.clone());
        let rules = catalogue.folder_rules();
        let (missing, held) = cratarr_core::run::spawn_blocking(move || -> anyhow::Result<_> { Ok((c.missing()?, ud.songs_held()?)) }).await??;
        Ok(missing_list(missing, &held, rules.install()).into_iter().collect())
    }

    /// The walks the guard holds (CU17, LS13): `library:held`, an item per held folder, each its library's own issue as the rule
    /// decided it, level and words alike (IS.10: Health only reads). The report's alone, as the Missing list.
    async fn check_held(&self) -> anyhow::Result<Vec<Finding>> {
        let library = self.0.library().clone();
        let issues = cratarr_core::run::spawn_blocking(move || library.held_issues()).await??;
        let Some((_, _, first)) = issues.first() else { return Ok(Vec::new()) };
        let count = issues.len() as u64;
        let mut f = finding("library", first.key, first.level, count, n(count, "library held", "libraries held"));
        f.detail = Some(first.detail.into());
        f.items = issues.into_iter().map(|(_, _, i)| Item { folder: i.folder().map(str::to_string), title: i.title, line: Some(i.line), since: i.since, ..Item::default() }).collect();
        Ok(vec![f])
    }

    async fn check_files(&self) -> anyhow::Result<Vec<Finding>> {
        let c = self.0.library().catalogue();
        let status = cratarr_core::run::spawn_blocking(move || c.status()).await??;
        let mut out = files(&status.issues);
        out.extend(self.check_short(None).await?);
        Ok(out)
    }

    /// Tracks whose sound ends before the length they give (0.9.14, the owner: different causes, different fixes, offer
    /// all): a player asked past their sound's end fails. By cause, from what each file says of itself:
    /// - **read wrong**: its MP3 info frame gives its true length; Cratarr read another (read again);
    /// - **guessed**: an MP3 without an info frame, its length guessed from its first frame's bitrate (its sound whole);
    /// - **cut off**: its info frame tells of more frames or bytes than the file holds (its sound missing: replace it,
    ///   or play it to its end);
    /// - **breaking off**: any other (a FLAC's damaged frames, decoding stopped): replace it, or play it to where it
    ///   breaks off.
    ///
    /// `only`: the files of that album of Cratarr's own, of every copy.
    async fn check_short(&self, only: Option<&str>) -> anyhow::Result<Vec<Finding>> {
        let c = self.0.library().catalogue();
        let (library, only) = (self.0.index().cloned(), only.map(str::to_string));
        let found = cratarr_core::run::spawn_blocking(move || -> anyhow::Result<Vec<(&'static str, Item, i64)>> {
            let mut out = Vec::new();
            let short = match only {
                Some(album) => {
                    let files = library.as_ref().map(|library| library.files_of_record(&album)).transpose()?.unwrap_or_default();
                    files.iter().map(|(_, folder, rel, _)| c.shorter_than_heard(SHORT_SLACK_MS, Some((*folder, rel)))).collect::<anyhow::Result<Vec<_>>>()?.concat()
                }
                None => c.shorter_than_heard(SHORT_SLACK_MS, None)?,
            };
            for (folder, rel, path, given, heard) in short {
                let cause = short_cause(&path, heard);
                let song = library.as_ref().and_then(|library| library.song_at(cratarr_domain::ids::FolderKey::of_row(folder), &rel).ok().flatten());
                let (dir, file) = rel.rsplit_once('/').unwrap_or(("", rel.as_str()));
                let item = Item {
                    title: song.as_ref().map_or_else(|| file.to_string(), |s| s.2.clone()),
                    line: Some(format!("Sounds {} of {} · {dir}", clock(heard), clock(given))),
                    album: song.as_ref().map(|s| (cratarr_core::source::cratarr::KIND.id.to_string(), s.1.clone())),
                    track: song.map(|s| s.0),
                    files: vec![file.to_string()],
                    ..Item::default()
                };
                out.push((cause, item, given - heard));
            }
            Ok(out)
        })
        .await??;
        let mut out = Vec::new();
        for (key, level, one, many, detail) in [
            ("files:length-misread", Level::Warning, "track's length is read wrong", "tracks' lengths are read wrong", "Their files give their true length; Cratarr read another. Read them again."),
            ("files:length-guessed", Level::Warning, "track's length is guessed", "tracks' lengths are guessed", "Their files do not give their length, so it was guessed; their sound is whole. Write their true length into them."),
            ("files:cut-short", Level::Critical, "file is cut off", "files are cut off", "Their files hold less than they say: the end of their sound is missing. Replace them, or play them to where they end."),
            ("files:sound-breaks", Level::Critical, "track's sound breaks off", "tracks' sound breaks off", "Their sound cannot be decoded to its end (damaged). Replace them, or play them to where they break off."),
        ] {
            let mut items: Vec<(Item, i64)> = found.iter().filter(|(c, ..)| *c == key).map(|(_, i, short)| (i.clone(), *short)).collect();
            if items.is_empty() {
                continue;
            }
            items.sort_by_key(|i| std::cmp::Reverse(i.1));
            let count = items.len() as u64;
            let mut f = finding("files", key, level, count, n(count, one, many));
            f.detail = Some(detail.to_string());
            f.open = Some(Open { page: "health", switch: None, thing: None });
            f.items = items.into_iter().map(|(i, _)| i).collect();
            out.push(f);
        }
        Ok(out)
    }

    /// SE1b: the changes whose steps are stuck, and those waiting behind them (`changes_stuck`).
    /// The Wants' hand-overs (DW6, DW17): Lidarr's refusals on its row, the Wants nothing fetches; nothing without Cratarr's library.
    async fn check_handovers(&self) -> anyhow::Result<Vec<Finding>> {
        let Some(((library, catalogue), userdata)) = self.0.index().cloned().zip(self.0.cat().cloned()).zip(self.0.userdata().cloned()) else { return Ok(Vec::new()) };
        self.0.handover_findings(&library, &catalogue, &userdata).await
    }

    async fn check_changes(&self) -> anyhow::Result<Vec<Finding>> {
        let path = self.0.commands().clone();
        let stuck = cratarr_core::run::spawn_blocking(move || path.stuck()).await??;
        Ok(changes_stuck(&stuck).into_iter().collect())
    }

    /// The library's own findings: its track ids lost, and every record's issues (`record_findings`).
    async fn check_library(&self) -> anyhow::Result<Vec<Finding>> {
        let Some(((library, catalogue), userdata)) = self.0.index().cloned().zip(self.0.cat().cloned()).zip(self.0.userdata().cloned()) else { return Ok(Vec::new()) };
        let mut out: Vec<Finding> = track_ids(catalogue.ids_lost())
            .into_iter()
            .chain(facts_failing(catalogue.facts_failing().as_ref()))
            .collect();
        // The artists whose list's MusicBrainz id and files' disagree, no reference settling it (the owner, 2026-12-08).
        let library2 = library.clone();
        let catalogue2 = catalogue.clone();
        let unsettled = cratarr_core::run::spawn_blocking(move || -> anyhow::Result<Vec<(String, String, String)>> {
            let mut rows = Vec::new();
            for (artist, listed) in catalogue2.artists_listed_unsettled()? {
                if let Some(a) = library2.artist(&cratarr_domain::ids::served::artist(artist))?
                    && let Some(files) = a.music_brainz_id.filter(|m| !m.is_empty())
                {
                    rows.push((a.name, listed, files));
                }
            }
            Ok(rows)
        })
        .await??;
        out.extend(artist_ids_unsettled(&unsettled));
        // The artists whose names fold alike, perhaps one (class 1 of the 0.19.1 artist audit, the owner 2026-12-08).
        let library2 = library.clone();
        let catalogue2 = catalogue.clone();
        type Alike = (Vec<(String, String, Option<String>, u32)>, Vec<(String, String)>);
        let (every, apart) = cratarr_core::run::spawn_blocking(move || -> anyhow::Result<Alike> {
            let every = library2.artists_every()?.into_iter().map(|a| (a.id, a.name, a.music_brainz_id, a.album_count)).collect();
            let apart = catalogue2.kept_apart()?.into_iter().map(|(a, b)| (cratarr_domain::ids::served::artist(a), cratarr_domain::ids::served::artist(b))).collect();
            Ok((every, apart))
        })
        .await??;
        out.extend(artists_alike(&every, &apart));
        out.extend(self.record_findings(&library, &catalogue, &userdata, None).await?);
        Ok(out)
    }

    /// Every record's issues (IS.10: decided by `cratarr_domain::issues::record_issues` alone, `record_issues::of` only reading the
    /// stores), a finding per kind with every record it names, none cut (T-HS01-6); `only`: one record's. An open request's mark on
    /// a record missing tracks rides along.
    async fn record_findings(&self, library: &std::sync::Arc<cratarr_index::serve::library::Library>, catalogue: &std::sync::Arc<cratarr_store::catalogue::Catalogue>, userdata: &std::sync::Arc<cratarr_store::userdata::UserData>, only: Option<&str>) -> anyhow::Result<Vec<Finding>> {
        let (short, held) = (self.0.records_still_short(library, userdata, only).await?, self.0.records_held_complete(userdata, only).await?);
        let (library2, catalogue2, userdata2, only) = (library.clone(), catalogue.clone(), userdata.clone(), only.map(str::to_string));
        let issued = cratarr_core::run::spawn_blocking(move || super::record_issues::of(&library2, &catalogue2, &userdata2, only.as_deref(), &short, &held)).await??;
        let marks = if issued.iter().any(|i| i.issue.key == "library:incomplete") { self.0.request_marks(library, catalogue, userdata).await.ok() } else { None };
        let found = record_findings(issued, marks.as_deref());
        Ok(found)
    }

    /// One's own playlists' tracks whose file is gone (the Repair view, one playlist at a time).
    async fn check_playlists(&self, acting: &cratarr_domain::serve::who::Acting) -> anyhow::Result<Vec<Finding>> {
        let lists = self.0.playlists().view(None, acting).await?;
        let broken: Vec<_> = lists.iter().filter(|p| p.mine && p.dead > 0).collect();
        let missing: u64 = broken.iter().map(|p| p.dead as u64).sum();
        if missing == 0 {
            return Ok(Vec::new());
        }
        let title = format!("{} in {}", n(missing, "missing track", "missing tracks"), n(broken.len() as u64, "playlist", "playlists"));
        let mut f = finding("playlists", "playlists:missing", Level::Warning, missing, title);
        let mut most: Vec<_> = broken.clone();
        most.sort_by(|a, b| b.dead.cmp(&a.dead).then_with(|| a.name.cmp(&b.name)));
        f.items = most
            .iter()
            .take(ITEMS)
            .map(|p| Item { title: p.name.clone(), line: Some(n(p.dead as u64, "missing track", "missing tracks")), playlist: Some(p.name.clone()), ..Item::default() })
            .collect();
        f.open = Some(Open { page: "playlists", switch: None, thing: None });
        Ok(vec![f])
    }

    /// Incoming's own findings: its copies that stand against a kept one (`only`, a server and its album: that one's), its conversions
    /// failed, its moves given up and its arrivals.
    async fn check_incoming(&self, only: Option<(&str, &str)>, acting: &cratarr_domain::serve::who::Acting) -> anyhow::Result<Vec<Finding>> {
        let copies = self.0.incoming_copies(only, acting).await;
        // Every copy waiting stood against the library's, off the async workers (SCENARIOS-S3 (d)).
        let (mut better, mut twice) = cratarr_core::run::spawn_blocking(move || {
            cratarr_core::run::noted("health standing");
            standing(copies.iter().map(|s| (s.source.as_str(), s.libraries.as_slice(), s.albums.as_slice())))
        })
        .await?;
        let jobs = self.0.conversions_failed();
        let mut out = incoming(better.len() as u64, twice.len() as u64, jobs.len() as u64);
        // Each copy waiting, with the copy it stands against; each conversion failed, with why.
        for f in &mut out {
            match f.key.as_str() {
                "incoming:upgrades" => f.items = std::mem::take(&mut better),
                "incoming:duplicates" => f.items = std::mem::take(&mut twice),
                "incoming:failed" => f.items = failed_items(&jobs),
                _ => {}
            }
        }
        out.extend(not_moved(&self.0.moves_given_up().await?));
        out.extend(arrived(&self.0.arrived(only.map(|(_, album)| album)).await));
        // The conversion queue set aside or not kept (server outside 7), from its folder: said after a restart too.
        let (aside, frozen) = self.0.conversion_queue_aside();
        out.extend(conversion_queue(&aside, frozen));
        Ok(out)
    }

    /// How far AudioMuse has heard the library (decision 0054): while it has not heard all of it.
    async fn check_analysis(&self) -> anyhow::Result<Vec<Finding>> {
        let cat = self.0.library().catalogue();
        // The last complete version (SCENARIOS-S3.1); before the first, no analysis finding yet rather than a wait.
        let facts = match cratarr_core::run::spawn_blocking(move || cratarr_catalogue::app::facts_job::facts_for_request(&cat)).await? {
            Ok(facts) => facts,
            Err(cratarr_core::app::error::ToggleError::Preparing) => return Ok(Vec::new()),
            Err(e) => return Err(e.into()),
        };
        let tracks = facts.iter().filter(|f| f.track.is_some()).count() as u64;
        let heard = facts.iter().filter(|f| f.track.is_some() && f.sound.is_some()).count() as u64;
        if tracks == 0 || heard >= tracks {
            return Ok(Vec::new());
        }
        let mut f = finding("analysis", "analysis:audiomuse", Level::Info, heard, format!("{} of {} tracks analysed", thousands(heard), thousands(tracks)));
        f.of = Some(tracks);
        // AudioMuse's, imported from the PC (RN's AC5): no job of Cratarr's, and nothing of its own analysis pass (Activity's).
        f.detail = Some(AUDIOMUSE.into());
        // The album folders with the most tracks not heard yet.
        let mut by: HashMap<&str, (u64, u64)> = HashMap::new();
        let mut unheard: HashMap<&str, Vec<String>> = HashMap::new();
        for x in facts.iter().filter(|x| x.track.is_some()) {
            let (dir, file) = x.rel.rsplit_once('/').unwrap_or(("", x.rel.as_str()));
            let e = by.entry(dir).or_default();
            e.1 += 1;
            if x.sound.is_none() {
                e.0 += 1;
                let names = unheard.entry(dir).or_default();
                if names.len() < FILES {
                    names.push(file.to_string());
                }
            }
        }
        let mut left: Vec<_> = by.into_iter().filter(|(_, (not, _))| *not > 0).collect();
        left.sort_by(|a, b| b.1.0.cmp(&a.1.0).then_with(|| a.0.cmp(b.0)));
        f.detail = Some(format!("{} not heard yet, in {}", n(tracks - heard, "track", "tracks"), n(left.len() as u64, "folder", "folders")));
        f.items = left
            .into_iter()
            .take(ITEMS)
            .map(|(dir, (not, all))| {
                let mut files = unheard.remove(dir).unwrap_or_default();
                files.sort();
                Item { title: dir.rsplit('/').next().unwrap_or(dir).trim_start_matches("../").to_string(), line: Some(format!("{not} of {all} not heard · {dir}")), files, ..Item::default() }
            })
            .collect();
        Ok(vec![f])
    }

    /// Each server switched on that cannot be reached, and Lidarr; and settings that cannot be saved (no data folder:
    /// About showed it until the owner, 2026-10-24).
    async fn check_servers(&self, acting: &cratarr_domain::serve::who::Acting) -> anyhow::Result<Vec<Finding>> {
        let view = self.0.settings().view(acting).await?;
        let mut out = Vec::new();
        if view.settings_file.is_none() {
            let mut f = finding("server", "server:settings-file", Level::Critical, 1, "Settings can't be saved");
            f.detail = Some("Cratarr has no data folder: set CRATARR_DATA_DIR.".into());
            out.push(f);
        }
        // HL.1 (TP5): a media server and Lidarr are each one row, the one `issues::service_in_trouble` decides (IS.10).
        let at = now();
        for s in view.sources.iter().filter(|s| s.enabled && !s.status.connected) {
            let error = s.status.error.clone().or_else(|| s.error.clone());
            let server = Service { name: s.id.to_string(), label: s.label.to_string(), kind: ServiceKind::MediaServer, on: true, trouble: Some(Trouble { since: at, failing: true, error }) };
            out.extend(service_row(&server));
        }
        // Lidarr: its settings check's error, or out of reach past the fetchers' hour (`requests:fetcher-down`'s Lidarr, folded here).
        let down = self.0.fetchers_down(at).into_iter().find(|(f, _)| *f == "lidarr").map(|(_, since)| since);
        let error = view.lidarr.as_ref().and_then(|l| l.error.clone());
        if error.is_some() || down.is_some() {
            let trouble = Trouble { since: down.unwrap_or(at), failing: true, error };
            let lidarr = Service { name: "lidarr".into(), label: "Lidarr".into(), kind: ServiceKind::Lidarr, on: true, trouble: Some(trouble) };
            out.extend(service_row(&lidarr));
        } else if let Some(f) = self.check_lidarr_root().await? {
            out.push(f);
        }
        Ok(out)
    }

    /// Lidarr's root folder (0101 point 10: Connections' choice, else its artists', else its first) against the folder
    /// of Lidarr's Incoming, the library it fetches into: what it fetches comes to Incoming only from there. Nothing to
    /// say while Lidarr is off or no library is Lidarr's.
    async fn check_lidarr_root(&self) -> anyhow::Result<Option<Finding>> {
        let (cfg, client) = self.0.lidarr();
        let (Some(cfg), Some(client)) = (cfg.filter(|c| c.enabled), client) else { return Ok(None) };
        let live = self.0.library().live();
        let incoming = live.iter().find_map(|a| {
            let id = a.cfg.libraries.fetched_by("lidarr")?;
            a.placement.libraries.iter().find(|l| l.id == id).map(|l| (l.name.clone(), l.folders.clone()))
        });
        let Some((name, folders)) = incoming else { return Ok(None) };
        let roots = client.options().await?.roots;
        let root = match cfg.root_folder.clone() {
            Some(r) => Some(r),
            None => client.artists_root().await?,
        };
        Ok(root.and_then(|root| lidarr_root_finding(&root, &roots, &name, &folders)))
    }

    /// Cratarr's own players: a sound held back, one of the app's not heard from for a day (but within a month: one long
    /// gone is no news), and one Cratarr stopped on a run-out link of its own in the last hour (0.19.2), each by its name.
    fn check_players(&self, acting: &cratarr_domain::serve::who::Acting) -> Vec<Finding> {
        let at = now();
        let mut out = Vec::new();
        let players = self.0.players(acting);
        for p in &players {
            if let Some(why) = &p.held {
                let mut f = finding("players", format!("players:held:{}", p.name), Level::Warning, 1, format!("{} held back a play", p.name));
                f.thing = Some(p.name.clone());
                f.detail = Some(why.clone());
                out.push(f);
            }
            let away = at - p.seen as i64;
            if !p.online && p.kind == "app" && (24 * 3600..30 * 24 * 3600).contains(&away) {
                let days = away / (24 * 3600);
                // No count: a player is silent or not ("Salon · silent"; the page leaves a 0 out).
                let mut f = finding("players", format!("players:away:{}", p.name), Level::Info, 0, format!("{} not heard from for {}", p.name, n(days as u64, "day", "days")));
                f.thing = Some(p.name.clone());
                out.push(f);
            }
        }
        // Those it stopped on a run-out link of Cratarr's own: of the players this account sees (a failed read, as every check's).
        let seen: Vec<&str> = players.iter().map(|p| p.name.as_str()).collect();
        out.extend(or_failed("players", stuck_in_log(at)).into_iter().filter(|f| f.thing.as_deref().is_none_or(|n| seen.contains(&n))));
        out
    }
}

/// The last hour's players stuck on a run-out link of Cratarr's own, and those that strayed from their queue (`stuck_players`), from the log.
fn stuck_in_log(at: i64) -> anyhow::Result<Vec<Finding>> {
    let Some(d) = cratarr_core::diagnostics::get() else { return Ok(Vec::new()) };
    let q = cratarr_core::diagnostics::Query { area: Some("playon".into()), level: Some("warn".into()), since: Some((at - 3600) * 1000), limit: Some(1000), ..Default::default() };
    Ok(stuck_players(&d.query(&q)?))
}

/// The last hour of an event, as the diagnostics log counted it.
fn last_hour(area: &str, what: &str, at: i64) -> anyhow::Result<u64> {
    let Some(d) = cratarr_core::diagnostics::get() else { return Ok(0) };
    d.count_since(area, what, (at - 3600) * 1000)
}

/// What the log's rows say of players: one finding a player and a kind, by its name, counting its rows. Those Cratarr stopped, each
/// stuck on a run-out link of its own (kodi.rs's `unstick`; 0.19.2, the owner 2026-12-10: Health naming the device); those sent their
/// queue again, each playing a track it had let go of (`playon.rs`, the owner 2026-12-26). Pure.
fn stuck_players(rows: &[cratarr_core::diagnostics::Row]) -> Vec<Finding> {
    use cratarr_base::app::playon_base::{STOPPED_STUCK, STRAYED};
    let kinds = [
        (STOPPED_STUCK, "stuck", "stopped on an expired link", "It kept asking for a link of Cratarr's that had expired. Its playlist is kept and signed anew."),
        (STRAYED, "strayed", "played on a track its queue had let go of", "It was sent its queue again. An older app or page on it may be why: update it."),
    ];
    let of_kind = |(what, key, said, detail): (&str, &str, &str, &str)| -> Vec<Finding> {
        let mut times: BTreeMap<&str, u64> = BTreeMap::new();
        for r in rows.iter().filter(|r| r.area == "playon" && r.what == what) {
            *times.entry(r.place.as_str()).or_default() += u64::try_from(r.count).unwrap_or(0).max(1);
        }
        times
            .into_iter()
            .map(|(name, count)| {
                let mut f = finding("players", format!("players:{key}:{name}"), Level::Warning, count, format!("{name} {said}"));
                f.thing = Some(name.to_string());
                f.detail = Some(detail.into());
                f
            })
            .collect()
    };
    kinds.into_iter().flat_map(of_kind).collect()
}

/// The last hour's events of a kind, grouped by `by` (a field, as the log keeps it): per group how often, the largest
/// `ms`, and the clients; the most first.
fn grouped(area: &str, what: &str, by: &str, at: i64) -> anyhow::Result<Vec<Item>> {
    let Some(d) = cratarr_core::diagnostics::get() else { return Ok(Vec::new()) };
    let rows = d.query(&cratarr_core::diagnostics::Query { area: Some(area.into()), since: Some((at - 3600) * 1000), limit: Some(1000), ..Default::default() })?;
    let mut groups: HashMap<String, (i64, u64, std::collections::BTreeSet<String>)> = HashMap::new();
    for r in rows.iter().filter(|r| r.what == what) {
        let key = r.fields.get(by).and_then(|v| v.as_str().map(str::to_string).or_else(|| Some(v.to_string()))).unwrap_or_else(|| "—".into());
        let g = groups.entry(key).or_default();
        g.0 += r.count;
        g.1 = g.1.max(r.fields.get("ms").and_then(serde_json::Value::as_u64).unwrap_or(0));
        if let Some(c) = r.fields.get("client").and_then(|v| v.as_str()) {
            g.2.insert(c.to_string());
        }
    }
    let mut list: Vec<_> = groups.into_iter().collect();
    list.sort_by(|a, b| b.1.0.cmp(&a.1.0).then_with(|| a.0.cmp(&b.0)));
    Ok(list
        .into_iter()
        .take(ITEMS)
        .map(|(key, (count, ms, clients))| {
            let mut line = vec![format!("{count}×")];
            if ms > 0 {
                line.push(format!("up to {ms} ms"));
            }
            if !clients.is_empty() {
                line.push(format!("from {}", clients.into_iter().collect::<Vec<_>>().join(", ")));
            }
            Item { title: key, line: Some(line.join(" · ")), ..Item::default() }
        })
        .collect())
}

fn check_sign_in(at: i64) -> anyhow::Result<Vec<Finding>> {
    let refused = last_hour("signin", "request refused", at)?;
    let throttled = last_hour("signin", "sign-in throttled", at)?;
    let mut out = Vec::new();
    if refused > 0 {
        let mut f = finding("sign-in", "sign-in:refused", Level::Warning, refused, format!("{} in the last hour", n(refused, "request refused", "requests refused")));
        f.items = grouped("signin", "request refused", "path", at)?;
        out.push(f);
    }
    if throttled > 0 {
        let mut f = finding("sign-in", "sign-in:throttled", Level::Warning, throttled, format!("{} in the last hour", n(throttled, "sign-in throttled", "sign-ins throttled")));
        f.items = grouped("signin", "sign-in throttled", "client", at)?;
        out.push(f);
    }
    Ok(out)
}

/// The server's own: slow answers and runaway clients (decision 0045, amended 2026-10-23), and the disk floor (AL03): short of space.
/// `short`: the disk floor's finding, where Cratarr's own library is short of space (`HealthHost::short_of_space`).
fn check_server(at: i64, short: Option<Finding>) -> anyhow::Result<Vec<Finding>> {
    let slow = last_hour("server", "slow response", at)?;
    let runaway = last_hour("server", "client requests too often", at)?;
    let mut out: Vec<Finding> = short.into_iter().collect();
    if slow > 0 {
        let mut f = finding("server", "server:slow", Level::Info, slow, format!("{} in the last hour", n(slow, "slow answer", "slow answers")));
        f.detail = Some("Answers that took longer than a second, by page: how often, the slowest, and who asked.".into());
        f.items = grouped("server", "slow response", "path", at)?;
        out.push(f);
    }
    if runaway > 0 {
        let mut f = finding("server", "server:runaway", Level::Warning, runaway, format!("A client asked far too often in the last hour ({runaway}×)"));
        f.items = grouped("server", "client requests too often", "client", at)?;
        out.push(f);
    }
    Ok(out)
}

/// What AudioMuse's row says it is (AC5): AudioMuse's sound of the tracks, imported from the PC, not Cratarr's own analysis.
pub const AUDIOMUSE: &str = "AudioMuse's analysis, imported from the PC. Cratarr's own analysis pass is in Activity.";

/// Test support, for the tests here and the crates' above (SPLIT-PLAN 5.4).
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    /// A data folder of the test's own.
    pub fn data_folder(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("cratarr-health-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// The queue's files set aside in a data folder, by name.
    pub fn set_aside_in(d: &std::path::Path) -> Vec<String> {
        let mut names: Vec<String> =
            std::fs::read_dir(d).unwrap().flatten().filter_map(|e| e.file_name().to_str().map(str::to_string)).filter(|n| n.starts_with("soulseek.json.unreadable-")).collect();
        names.sort();
        names
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The owner, 2026-12-08: an artist whose list's id and files' id disagree is flagged for a hand, with both ids; one whose two
    /// agree (any case) is not; none at all, no finding.
    #[test]
    fn artists_whose_ids_disagree_are_flagged_for_a_hand() {
        let row = |n: &str, l: &str, f: &str| (n.to_string(), l.to_string(), f.to_string());
        let f = artist_ids_unsettled(&[row("Johann Sebastian Bach", "24f1766e", "1bdc5968"), row("Air", "AB", "ab"), row("Burnt Friedman", "b1", "b2")]).expect("a finding");
        assert_eq!((f.key.as_str(), f.level, f.count), ("library:artist-ids", Level::Warning, 2));
        let items: Vec<(&str, Option<&str>)> = f.items.iter().map(|i| (i.title.as_str(), i.line.as_deref())).collect();
        assert_eq!(items, [
            ("Burnt Friedman", Some("Listed by MusicBrainz id b1; its files say b2")),
            ("Johann Sebastian Bach", Some("Listed by MusicBrainz id 24f1766e; its files say 1bdc5968")),
        ]);
        assert!(artist_ids_unsettled(&[row("Air", "ab", "ab")]).is_none(), "agreeing: nothing");
        assert!(artist_ids_unsettled(&[]).is_none());
    }

    /// Class 1 (the owner, 2026-12-08: "maybe one artist"): artists whose names fold alike are one note's items, each group
    /// with its artists, the one with an id first, else the one on most records; two different ids are two artists, never
    /// listed; one alone, nothing.
    #[test]
    fn artists_whose_names_fold_alike_are_offered_to_join() {
        let row = |id: &str, name: &str, mbid: Option<&str>, records: u32| (id.to_string(), name.to_string(), mbid.map(str::to_string), records);
        let f = artists_alike(&[
            row("ar-1", "Fat Freddys Drop", None, 0),
            row("ar-2", "Fat Freddy's Drop", Some("d451395a"), 5),
            row("ar-3", "The RZA", None, 0),
            row("ar-4", "RZA", None, 2),
            row("ar-5", "Air", Some("a1"), 3),
            row("ar-6", "AIR", Some("a2"), 1),
            row("ar-7", "Kettel", Some("k1"), 4),
            row("ar-8", "YIN YIN", Some("0b336c55"), 2),
            row("ar-9", "Y\u{12a}N Y\u{12a}N", Some("0b336c55"), 5),
        ], &[])
        .expect("a finding");
        assert_eq!((f.key.as_str(), f.level, f.count), ("library:artists-alike", Level::Info, 3));
        assert_eq!(f.name, "Artists perhaps one");
        let items: Vec<(&str, Vec<(&str, &str)>)> =
            f.items.iter().map(|i| (i.title.as_str(), i.artists.iter().map(|(a, n)| (a.as_str(), n.as_str())).collect())).collect();
        assert_eq!(items, [
            ("Fat Freddy's Drop", vec![("ar-2", "Fat Freddy's Drop"), ("ar-1", "Fat Freddys Drop")]),
            ("RZA", vec![("ar-4", "RZA"), ("ar-3", "The RZA")]),
            ("Y\u{12a}N Y\u{12a}N", vec![("ar-9", "Y\u{12a}N Y\u{12a}N"), ("ar-8", "YIN YIN")]),
        ]);
        assert_eq!(f.items[0].line.as_deref(), Some("Also spelled Fat Freddys Drop"));
        assert!(artists_alike(&[row("ar-5", "Air", Some("a1"), 3), row("ar-6", "AIR", Some("a2"), 1)], &[]).is_none(), "two ids: two artists");
        assert!(artists_alike(&[row("ar-7", "Kettel", None, 4)], &[]).is_none());
    }

    /// Issue #4 (SF2, the owner: the plain spelling wins unless an id decides): a name in sort form groups with the plain one; the
    /// spelling offered first is the one with a MusicBrainz id, and where neither or both have one, the plain one before the sort
    /// form, whatever their records. Red first.
    #[test]
    fn a_name_in_sort_form_is_offered_after_the_plain_one_unless_an_id_decides() {
        let row = |id: &str, name: &str, mbid: Option<&str>, records: u32| (id.to_string(), name.to_string(), mbid.map(str::to_string), records);
        let f = artists_alike(&[
            row("ar-20", "Hawk and a Hacksaw, A", None, 9),
            row("ar-21", "A Hawk and a Hacksaw", None, 1),
            row("ar-22", "Beatles, The", Some("b1"), 1),
            row("ar-23", "The Beatles", None, 5),
            row("ar-24", "Mutantes, Os", Some("m1"), 7),
            row("ar-25", "Os Mutantes", Some("m1"), 2),
        ], &[]);
        let firsts: Vec<(&str, &str)> = f.iter().flat_map(|f| &f.items).map(|i| (i.title.as_str(), i.artists[0].0.as_str())).collect();
        assert_eq!(firsts, [("A Hawk and a Hacksaw", "ar-21"), ("Beatles, The", "ar-22"), ("Os Mutantes", "ar-25")]);
    }

    /// Keep apart (the owner, 2026-12-08): a group whose every two are kept apart by hand is listed no more, either order; a third
    /// artist alike, not kept apart from them, lists it again.
    #[test]
    fn artists_kept_apart_are_listed_no_more() {
        let row = |id: &str, name: &str, records: u32| (id.to_string(), name.to_string(), None, records);
        let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
        let two = [row("ar-3", "The RZA", 0), row("ar-4", "RZA", 2), row("ar-10", "Sirius Mo", 1), row("ar-11", "Siriusmo", 3)];
        let f = artists_alike(&two, &[pair("ar-4", "ar-3")]).expect("Siriusmo still");
        assert_eq!(f.items.iter().map(|i| i.title.as_str()).collect::<Vec<_>>(), ["Siriusmo"]);
        assert!(artists_alike(&two, &[pair("ar-3", "ar-4"), pair("ar-10", "ar-11")]).is_none(), "both kept apart");
        let three = [row("ar-3", "The RZA", 0), row("ar-4", "RZA", 2), row("ar-12", "R.Z.A.", 1)];
        let f = artists_alike(&three, &[pair("ar-3", "ar-4")]).expect("a third alike");
        assert_eq!(f.items[0].artists.len(), 3);
    }
            use cratarr_domain::{app::health_findings::Item, app::health_findings::Open};
            use cratarr_domain::issues::Level;
            use cratarr_requests::app::health_requests::soulseek_queue;
    use super::testing::{data_folder, set_aside_in};

    /// SCENARIOS-LF LF.3: a Last.fm key refused its reads is one connections row, Info, that says scrobbling still works.
    #[test]
    fn a_refused_last_fm_is_one_health_row() {
        assert!(lastfm_pro_row(false).is_none());
        let f = lastfm_pro_row(true).expect("refused");
        assert_eq!((f.key.as_str(), f.title.as_str()), ("connections:lastfm-pro", "Last.fm reads need a Pro account. Scrobbling still works."));
        assert_eq!((f.level, f.state.as_deref(), f.name.as_str()), (Level::Info, Some("reads off"), "Last.fm"));
        assert_eq!(f.open.as_ref().and_then(|o| o.thing), Some("lastfm"));
    }

    /// P7.2 (W7): a queue that can be neither read nor set aside, its data folder refusing the rename, is frozen as before, nothing
    /// written over it, and Health says so as critical. The tests run as root in the container, whom no mode refuses: the start's
    /// load runs on a thread of its own as another account (`setresuid` by the system call, that thread alone, as moves.rs's test).
    #[cfg(target_os = "linux")]
    #[test]
    fn a_queue_neither_read_nor_set_aside_is_critical() {
        use std::os::unix::fs::PermissionsExt;
        let d = data_folder("frozen");
        let p = d.join("soulseek.json");
        let cut = br#"{"next": 3, "items": ["#;
        std::fs::write(&p, cut).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o644)).unwrap();
        std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o555)).unwrap();
        let q = p.clone();
        let loaded = std::thread::spawn(move || {
            // SAFETY: plain numbers to a system call that changes the calling thread's account alone; the thread ends with the load.
            if unsafe { libc::geteuid() } == 0 {
                let nobody: libc::uid_t = 65_534;
                let done = unsafe { libc::syscall(libc::SYS_setresuid, nobody, nobody, nobody) };
                assert_eq!(done, 0, "another account: {}", std::io::Error::last_os_error());
            }
            cratarr_requests::app::soulseek_list::load_for_tests(&q)
        })
        .join()
        .unwrap();
        std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(loaded, (0, true), "frozen, as before");
        assert_eq!(std::fs::read(&p).unwrap(), cut, "nothing written over it");
        assert!(set_aside_in(&d).is_empty(), "nothing set aside");
        let found = soulseek_queue(&d, loaded.1);
        assert_eq!(
            found.iter().map(|f| (f.domain, f.key.as_str(), f.level, f.title.as_str())).collect::<Vec<_>>(),
            [("requests", "requests:soulseek-frozen", Level::Critical, "Soulseek's queue can't be kept")]
        );
        std::fs::remove_dir_all(&d).ok();
    }

    /// Server outside 7 (the audit of 2026-12-10): the conversion queue set aside is a warning of Incoming's while any file set
    /// aside lies there, counting them, naming each with its time, its detail how to put the latest back; one not kept (`frozen`)
    /// is critical, said first. Nothing set aside and kept: nothing said.
    #[test]
    fn a_conversion_queue_set_aside_is_said_while_it_lies_there() {
        assert_eq!(conversion_queue(&[], false), Vec::new(), "nothing to say");
        let aside = [
            ("convert-queue.json.unreadable-1700000200".to_string(), Some(1_700_000_200)),
            ("convert-queue.json.unreadable-1700000100".to_string(), Some(1_700_000_100)),
        ];
        let found = conversion_queue(&aside, false);
        assert_eq!(
            found.iter().map(|f| (f.domain, f.key.as_str(), f.level, f.count, f.title.as_str())).collect::<Vec<_>>(),
            [("incoming", "incoming:conversions-set-aside", Level::Warning, 2, "The conversion queue was set aside")]
        );
        let f = &found[0];
        assert_eq!((f.thing.as_deref(), f.state.as_deref(), f.name.as_str()), (Some("Conversion queue"), Some("set aside"), "Conversion queue"));
        assert_eq!(
            f.items.iter().map(|i| (i.title.as_str(), i.since)).collect::<Vec<_>>(),
            [(aside[0].0.as_str(), aside[0].1), (aside[1].0.as_str(), aside[1].1)],
            "each file and its time"
        );
        let detail = f.detail.as_deref().unwrap_or_default();
        let rename = "rename convert-queue.json.unreadable-1700000200 in the data folder to convert-queue.json";
        for words in ["began an empty queue", "stop Cratarr", rename, "and start Cratarr"] {
            assert!(detail.contains(words), "{words:?} in {detail:?}");
        }
        let frozen = conversion_queue(&[], true);
        assert_eq!(
            frozen.iter().map(|f| (f.domain, f.key.as_str(), f.level, f.title.as_str())).collect::<Vec<_>>(),
            [("incoming", "incoming:conversions-frozen", Level::Critical, "The conversion queue can't be kept")]
        );
        assert_eq!((frozen[0].thing.as_deref(), frozen[0].state.as_deref()), (Some("Conversion queue"), Some("not kept")));
        let both = conversion_queue(&aside, true);
        assert_eq!(both.iter().map(|f| f.key.as_str()).collect::<Vec<_>>(), ["incoming:conversions-frozen", "incoming:conversions-set-aside"]);
    }

    /// O5: the background reading paused by an administrator is said on Health.
    #[test]
    fn background_reading_paused_shows_on_health() {
        let one = cratarr_store::app::switches::TEST_STATE.blocking_write();
        let shown = || check_connections(&cratarr_outside::app::outside::Outside::for_tests(), &[], cratarr_core::app::moment::now_secs()).into_iter().find(|f| f.key == "connections:background-paused");
        let was = cratarr_store::app::switches::set_for_tests(&one, cratarr_store::app::switches::BACKGROUND, false);
        let paused = shown();
        cratarr_store::app::switches::set_for_tests(&one, cratarr_store::app::switches::BACKGROUND, true);
        let on = shown();
        cratarr_store::app::switches::set_for_tests(&one, cratarr_store::app::switches::BACKGROUND, was);
        assert!(on.is_none());
        assert_eq!(paused.expect("shown").open, Some(Open { page: "connections", switch: None, thing: None }), "G9: opens Settings' Connections list");
    }

    /// HL.1 (TP7, red first): a service not answering has its row from its first unanswered request, Info (no level word), before
    /// it is failing (three over five minutes: a Warning); the row goes once it answers.
    #[test]
    fn a_service_not_answering_has_its_row_before_failing() {
        let _one = cratarr_store::app::switches::TEST_STATE.blocking_write();
        let rows = || check_connections(&cratarr_outside::app::outside::Outside::for_tests(), &[], cratarr_core::app::moment::now_secs()).into_iter().filter(|f| f.key == "connections:wikimedia").collect::<Vec<_>>();
        cratarr_core::app::reach::failed("wikimedia", "Wikimedia did not answer in time".into());
        let once = rows();
        cratarr_core::app::reach::answered_for_tests("wikimedia");
        let answered = rows();
        assert_eq!(once.len(), 1, "its first unanswered request: one row");
        assert_eq!((once[0].level, once[0].state.as_deref()), (Level::Info, Some("not answering")));
        assert!(once[0].title.starts_with("Wikimedia · Not answering · Wikimedia did not answer in time"), "{}", once[0].title);
        assert!(answered.is_empty(), "it answers: no row");
    }

    /// HL.1 and RN2.4 (TP5): MusicBrainz's turn held for its unreachability is one Health row, the one `issues::service_in_trouble`
    /// decides (IS.10), opening its Settings page; it goes when the hold does. Lidarr's row and slskd's are their own (`service_row`),
    /// one each; a switched-off service has none.
    #[test]
    fn a_held_service_is_one_row_decided_by_its_rule() {
        let _one = cratarr_store::app::switches::TEST_STATE.blocking_write();
        let shared = cratarr_outside::app::outside::Outside::for_tests();
        let turn = shared.turn(cratarr_outside::app::outside::Source::MusicBrainz);
        let rows = || check_connections(&cratarr_outside::app::outside::Outside::for_tests(), &[], cratarr_core::app::moment::now_secs()).into_iter().filter(|f| f.key == "connections:musicbrainz").collect::<Vec<_>>();
        let held = (0..3).filter_map(|_| turn.heard_unreachable()).count();
        let shown = rows();
        turn.lift(None);
        let after = rows();
        assert_eq!(held, 1, "the third holds");
        assert_eq!(shown.len(), 1, "one row: {shown:?}");
        let f = &shown[0];
        assert_eq!((f.domain, f.level, f.state.as_deref(), f.name.as_str()), ("connections", Level::Warning, Some("failing"), "MusicBrainz"));
        assert!(f.title.starts_with("MusicBrainz · Failing · could not be reached"), "{}", f.title);
        assert_eq!(f.open, Some(Open { page: "settings", switch: None, thing: Some("musicbrainz") }));
        assert!(after.is_empty(), "the hold lifted, the row goes");

        let trouble = Some(Trouble { since: 1_800_000_000, failing: true, error: Some("503".into()) });
        let lidarr = Service { name: "lidarr".into(), label: "Lidarr".into(), kind: ServiceKind::Lidarr, on: true, trouble: trouble.clone() };
        let row = service_row(&lidarr).expect("Lidarr's row");
        assert_eq!((row.key.as_str(), row.level, row.title.as_str()), ("servers:lidarr", Level::Warning, "Lidarr · Can't be reached · 503"));
        let slskd = Service { name: "slskd".into(), label: "slskd".into(), kind: ServiceKind::Fetcher, on: true, trouble: trouble.clone() };
        assert_eq!(service_row(&slskd).map(|f| (f.key, f.level)), Some(("connections:slskd".to_string(), Level::Warning)));
        assert!(service_row(&Service { on: false, ..lidarr }).is_none(), "switched off: no row");
    }

    /// PC4: every source's turn is read for its trouble, the five paced in PC4 too: Spotify held for its limit answer is its row.
    #[test]
    fn every_turns_hold_is_its_row() {
        let _one = cratarr_store::app::switches::TEST_STATE.blocking_write();
        let shared = cratarr_outside::app::outside::Outside::for_tests();
        let turn = shared.turn(cratarr_outside::app::outside::Source::Spotify);
        let rows = || check_connections(&cratarr_outside::app::outside::Outside::for_tests(), &[], cratarr_core::app::moment::now_secs()).into_iter().filter(|f| f.key == "connections:spotify").count();
        turn.heard(true, None);
        let shown = rows();
        turn.lift(None);
        assert_eq!((shown, rows()), (1, 0), "held, its row; lifted, none");
    }

    /// W4 (E1): records arrived in Incoming and waiting to be added are one Health item, each opening its intake card ("Before
    /// adding" in it); those an upgrade's or a duplicate's verdict names stay on those items.
    #[test]
    fn health_lists_arrivals_waiting_to_be_added() {
        let w = |album: &str, judged: bool| Arrived { source: "cratarr".into(), album: album.into(), title: format!("Title {album}"), artist: "Glass Harbour".into(), judged };
        let f = arrived(&[w("al-1", false), w("al-2", true), w("al-3", false)]).unwrap();
        assert_eq!((f.key.as_str(), f.count), ("incoming:arrived", 2));
        assert_eq!(f.items.iter().filter_map(|i| i.album.clone()).map(|(_, id)| id).collect::<Vec<_>>(), ["al-1", "al-3"]);
        assert!(arrived(&[w("al-2", true)]).is_none(), "none waiting but those");
    }

    #[test]
    fn lidarr_adding_outside_its_incoming_is_said_with_the_root_folder_to_choose() {
        // The containers see one folder by different paths.
        assert!(same_folder("/data/media/lidarr-music/", "/media/lidarr-music"));
        assert!(same_folder("/media/lidarr-music", "/media/lidarr-music/"));
        assert!(!same_folder("/data/media/lidarr-music", "/media/music"), "another folder");
        assert!(!same_folder("/data/media/old-lidarr-music", "lidarr-music"), "only at a folder's edge");
        let (incoming, folders) = ("Lidarr", vec!["/media/lidarr-music".to_string()]);
        let roots = vec!["/data/media/Music/".to_string(), "/data/media/lidarr-music/".to_string()];
        assert_eq!(lidarr_root_finding("/data/media/lidarr-music/", &roots, incoming, &folders), None, "into its Incoming");
        let f = lidarr_root_finding("/data/media/Music/", &roots, incoming, &folders).unwrap();
        assert_eq!((f.key.as_str(), f.level), ("servers:lidarr-root", Level::Warning));
        assert_eq!(f.open, Some(Open { page: "settings", switch: None, thing: Some("lidarr") }), "Connections' Lidarr page");
        assert!(f.detail.as_deref().unwrap().ends_with("Choose /data/media/lidarr-music as its root folder."), "{:?}", f.detail);
        let none = lidarr_root_finding("/data/media/Music/", &roots[..1], incoming, &folders).unwrap();
        assert!(none.detail.unwrap().contains("Add that folder in Lidarr"), "Lidarr has no root folder there");
    }

    fn a_track(track: i64, title: Option<&str>) -> cratarr_catalogue::catalogue_ext::folders::MissingTrack {
        cratarr_catalogue::catalogue_ext::folders::MissingTrack { track, title: title.map(str::to_string), artist: Some("A".into()), album: Some("B".into()), rel: Some("A - B/01 One.flac".into()), since: 100 }
    }

    /// A4: a library, a track gone and a retired one that holds something, each with where it lay and since when. A retired track nobody
    /// holds anything on is nobody's loss, and with nothing left the list is no finding.
    #[test]
    fn the_missing_list_holds_what_someone_would_miss() {
        use cratarr_catalogue::catalogue_ext::folders::Missing;
        use cratarr_catalogue::catalogue_ext::folders::ParkedLibrary;
        let m = Missing {
            parked: vec![ParkedLibrary { path: "/media/drive".into(), since: Some(50), files: 3 }],
            gone: vec![a_track(1, Some("Gone"))],
            retired: vec![a_track(2, Some("Heard")), a_track(3, Some("Nobody's")), a_track(4, None)],
        };
        let held = ["tr-2".to_string(), "tr-4".to_string()].into();
        let f = missing_list(m, &held, &Default::default()).expect("a finding");
        assert_eq!((f.key.as_str(), f.domain, f.level, f.count), ("library:missing", "library", Level::Info, 4));
        assert_eq!(f.items.iter().map(|i| i.title.as_str()).collect::<Vec<_>>(), ["/media/drive", "Gone", "Heard", "01 One.flac"], "a library, then tracks; one with no title by its file");
        let row = &f.items[2];
        assert_eq!((row.track.as_deref(), row.since, row.line.as_deref(), row.files.as_slice()), (Some("tr-2"), Some(100), Some("A · B"), &["A - B/01 One.flac".to_string()][..]));
        assert_eq!((f.items[0].track.clone(), f.items[0].since), (None, Some(50)), "a library has no track to reconnect");
        assert!(missing_list(Missing { retired: vec![a_track(3, None)], ..Missing::default() }, &["tr-2".to_string()].into(), &Default::default()).is_none());
    }

    /// The owner, 2026-12-03 (the same-answers run of 0.19 found 18 of S4.14's retired orphans here as "A track · Nothing kept
    /// of it"): a retired track with nothing kept of it (no title, artist, album or file) is never shown in Missing, whatever it
    /// holds: there is nothing to look for. One with anything kept still shows, and its plays stay kept either way.
    #[test]
    fn a_retired_track_with_nothing_kept_is_never_shown_in_missing() {
        use cratarr_catalogue::catalogue_ext::folders::Missing;
        use cratarr_catalogue::catalogue_ext::folders::MissingTrack;
        let bare = MissingTrack { track: 38757, title: None, artist: None, album: None, rel: None, since: 100 };
        let held: std::collections::HashSet<String> = ["tr-38757".to_string(), "tr-2".to_string()].into();
        assert!(missing_list(Missing { retired: vec![bare.clone()], ..Missing::default() }, &held, &Default::default()).is_none(), "nothing kept of it: not shown");
        let named = MissingTrack { track: 2, title: Some("Kept".into()), ..bare };
        let f = missing_list(Missing { retired: vec![named], ..Missing::default() }, &held, &Default::default()).expect("a finding");
        assert_eq!(f.items.iter().map(|i| i.title.as_str()).collect::<Vec<_>>(), ["Kept"], "a title kept: shown");
    }

    /// The 0.19 foundation's "List values split": Missing's "by" is the track's artist line by the one rule, its kept artist read as
    /// the install's rules list it (a joined "Rowan Fell; Oda Brenn" is two artists' credit), never the text raw; a credit's phrase
    /// stays.
    #[test]
    fn missings_by_line_is_the_artists_credit_never_the_joined_text() {
        use cratarr_catalogue::catalogue_ext::folders::Missing;
        use cratarr_catalogue::catalogue_ext::folders::MissingTrack;
        let t = |track: i64, artist: &str| MissingTrack { track, title: Some("One".into()), artist: Some(artist.into()), album: Some("Night".into()), rel: None, since: 100 };
        let held: std::collections::HashSet<String> = ["tr-1".to_string(), "tr-2".to_string()].into();
        let m = Missing { retired: vec![t(1, "Rowan Fell; Oda Brenn"), t(2, "Rowan Fell feat. Oda Brenn")], ..Missing::default() };
        let f = missing_list(m, &held, &Default::default()).expect("a finding");
        assert_eq!(
            f.items.iter().map(|i| i.line.as_deref()).collect::<Vec<_>>(),
            [Some("Rowan Fell & Oda Brenn · Night"), Some("Rowan Fell feat. Oda Brenn · Night")]
        );
    }

    #[test]
    fn findings_are_worst_first_then_newest_and_keep_their_first_sight() {
        let f = |key: &str, level| finding("files", key, level, 1, key);
        let first = ordered(vec![f("a", Level::Info), f("b", Level::Critical)], 100);
        assert_eq!(first.iter().map(|x| x.key.as_str()).collect::<Vec<_>>(), ["b", "a"]);
        // Found again later, with a new one of the same level: the older keeps its first sight, the newer comes first.
        let again = ordered(vec![f("a", Level::Info), f("c", Level::Info), f("b", Level::Critical)], 200);
        assert_eq!(again.iter().map(|x| (x.key.as_str(), x.since)).collect::<Vec<_>>(), [("b", 100), ("c", 200), ("a", 100)]);
        // Gone, then back: found anew.
        ordered(vec![f("b", Level::Critical)], 300);
        let back = ordered(vec![f("a", Level::Info)], 400);
        assert_eq!(back[0].since, 400);
    }

    #[test]
    fn a_record_not_moved_is_said_with_why() {
        assert_eq!(not_moved(&[]), None);
        let one = Failed { source: "cratarr".into(), album: "al-1".into(), title: "Zebra".into(), why: Some("no room".into()) };
        let found = not_moved(std::slice::from_ref(&one));
        assert!(found.is_some(), "one is said");
        let f = found.unwrap();
        assert_eq!((f.title.as_str(), f.level, f.count, f.name.as_str()), ("1 record was not moved", Level::Warning, 1, "Records not moved"));
        assert_eq!(f.items, [Item { title: "Zebra".into(), line: Some("no room".into()), album: Some(("cratarr".into(), "al-1".into())), ..Item::default() }]);
        assert_eq!(not_moved(&[one.clone(), one]).unwrap().title, "2 records were not moved");
    }

    #[test]
    fn the_files_and_incoming_say_what_needs_the_owner() {
        let issues: BTreeMap<String, u64> = [("broken".to_string(), 2), ("no_length".to_string(), 1), ("no_tags".to_string(), 0)].into();
        let found = files(&issues);
        assert_eq!(found.iter().map(|f| (f.title.as_str(), f.level)).collect::<Vec<_>>(), [("2 files can't be read", Level::Critical), ("1 file has no length", Level::Info)]);
        let waiting = incoming(13, 0, 1);
        assert_eq!(waiting[0].title, "13 better copies wait to replace Music's");
        assert_eq!(waiting[0].open, None);
        assert_eq!(waiting[1].title, "1 conversion failed");
        assert_eq!(incoming(0, 17, 0)[0].title, "17 records are in two libraries at once");
        assert_eq!(incoming(1, 1, 0).iter().map(|f| f.title.as_str()).collect::<Vec<_>>(), ["1 better copy waits to replace Music's", "1 record is in two libraries at once"]);
        assert!(incoming(0, 0, 0).is_empty());
    }

    #[test]
    #[expect(clippy::type_complexity, reason = "over the limit when it was set (decision 0117)")]
    fn a_records_health_is_its_own_findings_and_files_and_no_other_records() {
        let own = ("cratarr".to_string(), "al-own".to_string());
        let item = |album: &str, title: &str| Item { title: title.into(), album: Some(("cratarr".into(), album.into())), ..Item::default() };
        let mut cover = finding("library", "library:cover", Level::Warning, 2, "2 records without a cover");
        cover.items = vec![item("al-other", "Other"), item("al-own", "Own")];
        let mut genre = finding("library", "library:genre", Level::Warning, 1, "1 record without a genre");
        genre.items = vec![item("al-other", "Other")];
        let mut cut = finding("files", "files:cut-short", Level::Critical, 2, "2 files are cut off");
        cut.detail = Some("Their files hold less than they say.".into());
        cut.items = vec![Item { track: Some("tr-3".into()), ..item("al-own", "Three") }, Item { track: Some("tr-9".into()), ..item("al-other", "Nine") }];
        // The same id on another server is another record.
        let mut failed = finding("incoming", "incoming:failed", Level::Warning, 1, "1 conversion failed");
        failed.items = vec![Item { album: Some(("jellyfin".into(), "al-own".into())), ..Item::default() }];
        let wrong = [("damaged_tag".to_string(), Item { track: Some("tr-1".into()), ..item("al-own", "One") }), ("no_length".to_string(), Item { track: Some("tr-2".into()), ..item("al-own", "Two") })];
        let health = record(&[cover, genre, cut, failed], &own, &wrong);
        let rows: Vec<(&str, Option<&str>, Option<&str>, Vec<&str>)> =
            health.findings.iter().map(|f| (f.key.as_str(), f.thing.as_deref(), f.state.as_deref(), f.items.iter().map(|i| i.title.as_str()).collect())).collect();
        assert_eq!(
            rows,
            [
                ("files:cut-short", Some("Files"), Some("cut off"), vec!["Three"]),
                ("files:damaged_tag", Some("Tags"), Some("damaged"), vec!["One"]),
                ("library:cover", Some("Covers"), Some("missing"), vec!["Own"]),
                ("files:no_length", Some("Lengths"), Some("missing"), vec!["Two"]),
            ]
        );
        assert_eq!(health.findings[0].detail.as_deref(), Some("Their files hold less than they say."));
        assert!(record(&[], &own, &[]).findings.is_empty());
    }

    #[test]
    fn a_records_gaps_reach_up_to_the_total_its_tags_agree_on() {
        let one_disc = |tracks: &[u32]| tracks.iter().map(|t| (Some(1), Some(*t))).collect::<Vec<_>>();
        let numbers = one_disc(&[1, 2, 3, 5]);
        assert_eq!(gaps_in(&numbers, &[6, 6, 6, 6]), ["04", "06"], "05/06: 06 is missing too");
        assert_eq!(gaps_in(&numbers, &[]), ["04"], "without a total, as before");
        assert_eq!(gaps_in(&numbers, &[5, 5]), ["04"], "a total no higher than the numbers adds nothing");
        assert_eq!(gaps_in(&numbers, &[6, 6, 6, 12]), ["04", "06"], "one track's slip is not the record's total");
        assert_eq!(gaps_in(&one_disc(&[1, 2, 3]), &[4]), ["04"], "one track saying it, the others none");
        assert!(gaps_in(&one_disc(&[1, 2, 3, 4, 5, 6]), &[6; 6]).is_empty(), "whole");
        let two_discs = [(Some(1), Some(1)), (Some(1), Some(2)), (Some(2), Some(1))];
        assert!(gaps_in(&two_discs, &[3, 3, 3]).is_empty(), "several discs: not this check's");
        assert!(gaps_in(&[(None, None), (None, None)], &[6, 6]).is_empty(), "numbered nowhere");
    }

    /// C37a: an Incoming copy of a kept record is a better copy Replace can take, or the record in two libraries at once, by its
    /// stand against the copy that plays the record for most; each item names that copy's library and folder, and why.
    #[test]
    fn an_incoming_album_says_which_library_its_other_copy_is_in() {
        let v = |library: &str, better: bool, replaces: bool| cratarr_core::source::Against {
            better,
            replaces,
            library: library.into(),
            dir: "Arp/Zebra".into(),
            why: "lossless, yours is 320 kbps".into(),
        };
        let library = |id: &str, name: &str| LibraryNamed { id: id.into(), name: name.into() };
        // Libraries are equal (0101 point 1): a main library is named by its own name, as any other.
        let libraries = [library("music", "Music"), library("new", "New music"), library("own", "Your music")];
        let album = |id: &str, title: &str, against: Option<cratarr_core::source::Against>| cratarr_core::source::Album {
            id: id.into(),
            title: title.into(),
            artist: Some("Glass Harbour".into()),
            copies: vec![
                cratarr_core::source::AlbumCopy { library: "music".into(), ..Default::default() },
                cratarr_core::source::AlbumCopy { library: "new".into(), against, ..Default::default() },
            ],
            ..Default::default()
        };
        let albums = [
            album("al-1", "Zebra", Some(v("music", true, true))),
            album("al-2", "Arp", Some(v("own", true, false))),
            album("al-3", "Mist", Some(v("music", false, false))),
            album("al-4", "Kept once", None),
        ];
        let (better, twice) = standing([("cratarr", libraries.as_slice(), albums.as_slice())].into_iter());
        let ids = |items: &[Item]| items.iter().map(|i| i.album.clone().unwrap().1).collect::<Vec<_>>();
        assert_eq!(ids(&better), ["al-1"], "better than Music's copy: Replace's");
        assert_eq!(ids(&twice), ["al-2", "al-3"], "better than someone's own, or no better: in two libraries at once");
        assert_eq!(better[0].line.as_deref(), Some("Glass Harbour · in Music as Arp/Zebra · lossless, yours is 320 kbps"));
        assert_eq!(twice[0].line.as_deref(), Some("Glass Harbour · in Your music as Arp/Zebra · lossless, yours is 320 kbps"));
        assert_eq!(paired_in(&v("gone", false, false), &libraries), "another library");
    }

    /// A row of the log about a player: its line, and how often it came.
    fn row(place: &str, what: &str, count: i64) -> cratarr_core::diagnostics::Row {
        cratarr_core::diagnostics::Row {
            id: 0,
            at: 0,
            last: 0,
            count,
            level: "warn".into(),
            area: "playon".into(),
            place: place.into(),
            what: what.into(),
            fields: serde_json::json!({}),
            origin: "server".into(),
        }
    }

    #[test]
    fn a_kodi_stopped_on_a_run_out_link_is_named_in_health() {
        use cratarr_base::app::playon_base::STOPPED_STUCK;
        // Stopped twice (one row, counted) and once more; another player's other line, and the server's, are not this.
        let rows = [row("Hall Kodi", STOPPED_STUCK, 2), row("Den", "playing", 1), row("Hall Kodi", STOPPED_STUCK, 1), row("server", "request refused", 5)];
        let found = stuck_players(&rows);
        let seen: Vec<_> = found.iter().map(|f| (f.key.as_str(), f.thing.as_deref(), f.count, f.level)).collect();
        assert_eq!(seen, [("players:stuck:Hall Kodi", Some("Hall Kodi"), 3, Level::Warning)], "the player named, its stops counted");
        assert_eq!(found[0].title, "Hall Kodi stopped on an expired link");
        assert_eq!(found[0].state.as_deref(), Some("stopped on an expired link"));
    }

    /// A player that played on a track its queue let go of is one line in Health, however often it was sent its queue again.
    #[test]
    fn a_player_that_strayed_from_its_queue_is_named_in_health() {
        use cratarr_base::app::playon_base::{STOPPED_STUCK, STRAYED};
        let found = stuck_players(&[row("Laptop", STRAYED, 2), row("Hall Kodi", STOPPED_STUCK, 1), row("Laptop", STRAYED, 1)]);
        let seen: Vec<_> = found.iter().map(|f| (f.key.as_str(), f.title.as_str(), f.thing.as_deref(), f.count, f.level)).collect();
        let strayed = ("players:strayed:Laptop", "Laptop played on a track its queue had let go of", Some("Laptop"), 3, Level::Warning);
        assert_eq!(seen, [("players:stuck:Hall Kodi", "Hall Kodi stopped on an expired link", Some("Hall Kodi"), 1, Level::Warning), strayed]);
    }
}

#[cfg(test)]
mod facts_failing_tests {
    use cratarr_domain::facts_due::Failing;

    /// SCENARIOS-FB FB4 (red first): failing facts are a warning in Library with the tries and the last error; none failing, none.
    #[test]
    fn the_failing_facts_are_a_warning_with_the_last_error() {
        assert!(super::facts_failing(None).is_none());
        let failing = Failing { failures: 3, since: 1_800_000_000, error: "the read failed".into() };
        let f = super::facts_failing(Some(&failing)).expect("failing");
        assert_eq!((f.domain, f.key.as_str(), f.name.as_str()), ("library", "library:facts-failing", "Crate facts failing"));
        assert_eq!(f.title, "The crate facts could not be built");
        assert!(matches!(f.level, cratarr_domain::issues::Level::Warning));
        let detail = f.detail.unwrap_or_default();
        assert!(detail.contains("3 times in a row") && detail.contains("the read failed") && detail.contains("still in use"), "{detail}");
    }
}

#[cfg(test)]
mod changes_tests {
    use cratarr_base::app::commands::Stuck;

    /// SE1b (f): each stuck change a row with its step and its cause, Try again on each, Drop where it is still being taken on (a
    /// stuck undo: Try again alone); one waiting behind, its line saying so, nothing to do; counted by the stuck. None stuck, none.
    #[test]
    fn stuck_changes_show_their_step_and_cause_with_try_again_and_drop() {
        assert!(super::changes_stuck(&[]).is_none());
        let s = |token: &str, what: Option<&str>, undoing: bool, behind: Option<&str>| Stuck {
            token: token.into(),
            name: format!("Change {token}"),
            what: what.map(str::to_string),
            cause: what.map(|_| "Lidarr is away.".to_string()),
            undoing,
            behind: behind.map(str::to_string),
        };
        let waiting = s("c-3", None, false, Some("Change c-1"));
        let f = super::changes_stuck(&[s("c-1", Some("Lidarr told"), false, None), s("c-2", Some("Lidarr told"), true, None), waiting.clone()]).expect("stuck");
        assert_eq!((f.key.as_str(), f.domain, f.count, f.level), ("changes:stuck", "changes", 2, cratarr_domain::issues::Level::Warning));
        let rows: Vec<_> = f.items.iter().map(|i| (i.title.as_str(), i.line.as_deref(), i.retry.as_deref(), i.drop.as_deref())).collect();
        assert_eq!(
            rows,
            [
                ("Change c-1", Some("Lidarr told · Lidarr is away."), Some("c-1"), Some("c-1")),
                ("Change c-2", Some("Undoing: Lidarr told · Lidarr is away."), Some("c-2"), None),
                ("Change c-3", Some("Waits behind Change c-1"), None, None),
            ]
        );
        assert!(super::changes_stuck(&[waiting]).is_none(), "nothing stuck, nothing shown");
    }
}
