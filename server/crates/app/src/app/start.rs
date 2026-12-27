//! The server's start (SCENARIOS-LOOKUPS LK.S1; R-N1/N2, R-N3; SCENARIOS-RN2 RN2.1): the one function that begins
//! every repeating lookup and background pass, each a schedule on the runner (`Runner::every_with`, `schedules()`), called once by
//! `main` after the boot's setups (Spotify's store, Soulseek's state, Discogs' `sources` provider stay in the boot). A test's boot calls
//! none of it, so no loop runs there (LK.0's harness 3).
//!
//! It begins schedules only: the records' due read (RV12 (d)), Soulseek's round and its downloads followed (LK.B4), Spotify's look
//! (LK.E1), retention, the artist builder, MusicBrainz' pass, Discogs' round, harvest, what offline writes keep, the servers' albums,
//! the analysis pass and its look ahead, the players' leases, the background pass that keeps Cratarr in step, the requests' round, the
//! bulk queue's worker and carry-on. Besides, the arrival's job, which has no period: the record pass's watch begins it when it finds an
//! arrival (F53.7); and NAMES.16's round, once. The directory's hourly check (the api's) is a schedule `main` begins beside it.

use std::sync::Arc;
use std::time::Duration;

use cratarr_domain::ids::AccountId;

use super::App;
use crate::app::app_data::AppData;

/// Every repeating lookup and background pass, begun as schedules (LK.S1, RN2.1). Once a server: a schedule refuses a second of its
/// kind.
pub fn loops(app: &Arc<App>) {
    // The records' due read: one record a tick, no Bandcamp (RV12 (d), lane A's).
    if let (Some(reader), Some(records)) = (&app.record_reader, &app.records) {
        warn_unbegun("the records' due read", cratarr_records::app::references::start_due_reads(reader, records));
    }
    // Soulseek in Cratarr (0.15): its round and its downloads followed, schedules on the runner (LK.B4).
    cratarr_requests::app::soulseek::start(app);
    // Spotify's lists read again every 6 hours, MusicBrainz asked about them (0073): its look a schedule (LK.E1).
    if let Some(sp) = app.spotify.get() {
        cratarr_requests::app::spotify::start(sp);
    }
    // The crate facts built by their job behind the requests, the first at once (SCENARIOS-S3.1, S3.2): from now on no request
    // builds them.
    // Their server: the one over the catalogue (none: they answer `CATALOGUE_UNSERVED`).
    let server: std::sync::Weak<dyn cratarr_index::serve::view::ServeView> = match &app.facts_view {
        Some(v) => std::sync::Arc::<crate::app::app_served::FactsView>::downgrade(v),
        None => std::sync::Weak::<crate::app::app_served::FactsView>::new(),
    };
    crate::app::facts_job::watch(app.library.catalogue().clone(), server);
    // SE1b: the changes' steps taken on as they come due (at start too: `settle` began them), a schedule.
    cratarr_base::app::commands::start_steps(app.commands.clone());
    // The arrivals the record pass finds: each one's matching and Discogs' search, its job (F53.7, LK.B1).
    if let (Some(served), Some(reader)) = (&app.served, &app.record_reader) {
        cratarr_incoming::app::arrival_job::watch(reader);
        // Records not had that nothing keeps, forgotten once a day (RT01), and its paced re-read of the library artists' lists:
        // after Soulseek's list is read, whose items keep theirs.
        if let Some(records) = &app.records {
            crate::app::retention::start(crate::app::retention::Forgetting::of(served, records.clone()));
        }
        // What offline writes keep (decision 0087) forgotten after its 30 days, hourly.
        offline(served.clone());
    }
    // The artist builder: library artists' facts and photos from TheAudioDB.
    if let (Some(a), Some(served), Some(records)) = (&app.artists, &app.served, &app.records) {
        a.build_slowly(&served.library, &served.catalogue, records);
    }
    if let Some(reader) = &app.record_reader {
        // MusicBrainz' years and types, the records' lists, the works.
        cratarr_records::app::originals::start(reader);
        // Discogs' round, 6-hourly.
        cratarr_records::app::discogs::start(reader);
    }
    // The records MusicBrainz did not answer for in a look of Discover's, asked again (LOOK-1).
    if let Some(served) = &app.served {
        cratarr_discover::app::owed::start(served.userdata.clone(), app.outside());
    }
    // Discover's look for each account that opens it, every night (LOOK-5).
    if let Some(looks) = night_looks(app) {
        cratarr_discover::app::night::start(looks);
    }
    // The library's words: MusicBrainz, Discogs and Last.fm asked in the background (lane C's GEN).
    if let Some(reader) = &app.record_reader {
        cratarr_records::app::harvest::start(reader);
    }
    // A Last.fm key refused its reads asked again once a day (SCENARIOS-LF LF.4).
    cratarr_listening::app::lastfm::schedule_pro_check(app.outside());
    // The tracks a work names (decision 0110): the work-titles job, a job only where the library, a mark or the works facts moved.
    if let (Some(served), Some(records)) = (&app.served, &app.records) {
        cratarr_records::app::classical::start_work_titles(served.library.clone(), served.userdata.clone(), records.clone());
    }
    // The servers' albums read again a minute after an album action.
    app.collection.follow(&app.journal);
    // Decision 0035: the NAS keeps the analysis up to date (after a PC's first pass, or all of it); the visuals' signals for the next
    // tracks in each queue, before they play (decision 0046, amended).
    cratarr_analyses::app::analysis_pass::run(app.library.catalogue());
    cratarr_analyses::app::analysis_pass::look_ahead(app.library.catalogue(), app.play_on.queues(), app.library.clone());
    // The 0.19 foundation's "analyse again", once: the analysed files whose genres, split, take another tempo rule, as a job.
    cratarr_analyses::app::analysis_again::once_for_genres(app.library.catalogue());
    // A player whose lease runs out goes offline without a word from it.
    app.play_on.watch_leases();
    // One background pass keeps Cratarr in step with the sources and the library (`App::sync`), the first at once.
    sync(app.clone());
    // The requests' round (X1), the bulk queue's worker, carry-on.
    cratarr_requests::app::requests::start(app);
    warn_unbegun("the bulk queue's worker", cratarr_requests::app::track_intake::schedule(&app.bulk_queue));
    warn_unbegun("carry-on", cratarr_incoming::app::incoming::schedule_carry_on());
}

/// What Discover's looks by night read and write (LOOK-5): none without Cratarr's own library, as no look runs there.
pub fn night_looks(app: &App) -> Option<cratarr_discover::app::night::Looks> {
    let (served, records) = (app.served.as_ref()?, app.records.as_ref()?);
    let accounts = served.clone();
    Some(cratarr_discover::app::night::Looks {
        library: served.library.clone(),
        catalogue: served.catalogue.clone(),
        userdata: served.userdata.clone(),
        data_dir: served.data_dir.clone(),
        records: records.clone(),
        artists: app.artists.clone(),
        accounts: Arc::new(move || accounts.accounts.users.all().into_iter().filter(|u| u.active).map(|u| AccountId::from_raw(u.name)).collect()),
        zone: |account| cratarr_crates::app::moment::tz_for(cratarr_crates::app::moment::told(cratarr_core::app::moment::now_secs()).as_ref(), account),
        clock: cratarr_core::run::clock::Clock::real(),
    })
}

/// A start `loops` makes that failed, in the log (`library`), the other loops begun as ever: one warning for them all, as each
/// warn! scores the branches it expands to (0114).
fn warn_unbegun(what: &str, begun: Result<(), String>) {
    if let Err(e) = begun {
        tracing::warn!(target: "library", "{what}: {e}");
    }
}

/// What `loops` begins, each by the call that begins it, in its order, with the schedule's kind where it begins one (SCENARIOS-RN2
/// RN2.1: `loops()` begins schedules only; the arrival's watch begins its jobs as the record pass finds arrivals): LK.S1's every-schedule test reads this list against the function's own text, so a call taken out of it is named.
pub const BEGINS: [(&str, Option<&str>); 26] = [
    ("references::start_due_reads(", Some(cratarr_records::app::references::READ_KIND)),
    ("soulseek::start(app)", Some(cratarr_requests::app::soulseek::ROUND)),
    ("spotify::start(sp)", Some(cratarr_requests::app::spotify::LOOK_KIND)),
    ("facts_job::watch(", None),
    ("commands::start_steps(", Some(cratarr_base::app::commands::STEPS_KIND)),
    ("arrival_job::watch(", None),
    ("retention::start(", Some(crate::app::retention::KIND)),
    ("offline(served.clone())", Some(OFFLINE_KIND)),
    ("a.build_slowly(", Some(cratarr_records::app::artists::KIND)),
    ("originals::start(", Some(cratarr_records::app::originals::KIND)),
    ("discogs::start(", Some(cratarr_records::app::discogs_facts::PASS_KIND)),
    ("owed::start(", Some(cratarr_discover::app::owed::KIND)),
    ("night::start(", Some(cratarr_discover::app::night::KIND)),
    ("harvest::start(", Some(cratarr_records::app::harvest::KIND)),
    ("lastfm::schedule_pro_check(app.outside())", Some(cratarr_listening::app::lastfm::PRO_KIND)),
    ("classical::start_work_titles(", Some(cratarr_records::app::classical::WORK_TITLES_KIND)),
    ("app.collection.follow(&app.journal)", Some(cratarr_base::app::collection::KIND)),
    ("analysis_pass::run(", Some(cratarr_analyses::app::analysis_pass::KIND)),
    ("analysis_pass::look_ahead(", Some(cratarr_analyses::app::analysis_pass::AHEAD_KIND)),
    ("analysis_again::once_for_genres(", None),
    ("app.play_on.watch_leases()", Some(cratarr_playing::app::playon::WATCH_KIND)),
    ("sync(app.clone())", Some(SYNC_KIND)),
    ("requests::start(app)", Some(cratarr_requests::app::requests::ROUND_KIND)),
    ("track_intake::schedule(&app.bulk_queue)", Some(cratarr_requests::app::track_intake::KIND)),
    ("incoming::schedule_carry_on()", Some(cratarr_incoming::app::incoming::CARRY_KIND)),
    ("soulseek::start(app)", Some(cratarr_requests::app::soulseek::FOLLOW_KIND)),
];

/// What offline writes keep, forgotten after its 30 days (decision 0087): a schedule on the runner (SCENARIOS-RN2 RN2.1), hourly.
pub const OFFLINE_KIND: &str = "offline";
pub const OFFLINE_EVERY: std::time::Duration = std::time::Duration::from_secs(3600);
/// The background pass that keeps Cratarr in step with the sources and the library (`App::sync`), a schedule on the runner.
pub const SYNC_KIND: &str = "sync";

/// What offline writes keep (decision 0087), forgotten after its 30 days: a schedule on the runner, hourly from a minute after the
/// start, its round a job only where a row is past its time (`UserData::offline_past`, asked without a job).
fn offline(served: Arc<cratarr_served::serve::Serve>) {
    let ud = served.userdata.clone();
    let due = move || {
        let ud = ud.clone();
        async move {
            let (u, now) = (ud.clone(), cratarr_core::app::moment::now_secs());
            cratarr_core::run::spawn_blocking(move || u.offline_past(now)).await.ok()?.ok()?.then(|| (OFFLINE_KIND.to_string(), ud))
        }
    };
    let work = |ud: Arc<cratarr_store::userdata::UserData>, _| async move {
        let now = cratarr_core::app::moment::now_secs();
        match cratarr_core::run::spawn_blocking(move || ud.file().write_blocking(|ud_tx| ud.forget_old_offline(ud_tx, now))).await {
            Ok(Ok(n)) => tracing::debug!("offline writes: {n} kept rows past their time forgotten"),
            Ok(Err(e)) => tracing::warn!("offline writes: what is kept could not be pruned: {e:#}"),
            Err(e) => tracing::warn!("offline writes: {e}"),
        }
        Ok(())
    };
    // A poll (RN2.3, the reading of 2026-11-23): one row for its kind, "last looked at", never a row each round.
    let when = cratarr_runner::When::every(OFFLINE_EVERY).first(Duration::from_secs(60)).polls();
    if let Err(e) = cratarr_runner::runner().every_with(OFFLINE_KIND, when, due, work) {
        tracing::warn!("offline writes: not scheduled: {e}");
    }
}

/// The background pass that keeps Cratarr in step with the sources and the library (`App::sync`): a schedule on the runner, every
/// `SYNC_SECS`, the first at once, so the incoming lists are ready soon after start. Sources offer no reliable change notifications, so
/// it looks: every round has its look due, by its period.
fn sync(app: Arc<App>) {
    use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
    /// The passes made, as `App::sync` counts them (which parts each pass looks at).
    static PASS: AtomicU64 = AtomicU64::new(0);
    let due = || async { Some((SYNC_KIND.to_string(), ())) };
    let work = move |(), _| {
        let app = app.clone();
        async move {
            app.sync(PASS.fetch_add(1, SeqCst)).await;
            Ok(())
        }
    };
    // A poll (RN2.3): one row for its kind, "last looked at", never a row each round.
    let when = cratarr_runner::When::every(Duration::from_secs(super::SYNC_SECS)).first(Duration::ZERO).polls();
    if let Err(e) = cratarr_runner::runner().every_with(SYNC_KIND, when, due, work) {
        tracing::warn!("the background pass: not scheduled: {e}");
    }
}
