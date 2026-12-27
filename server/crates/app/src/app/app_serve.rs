//! App's own work on the server: the library's builder, and what an account new here is given.
#[cfg(test)]
use cratarr_domain::ids::ArtistId;
use cratarr_domain::ids::AccountId;
use cratarr_domain::ids::served as ids;
use cratarr_index::serve::library;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;

use cratarr_store::catalogue::Catalogue;
use cratarr_store::catalogue::normalise::FolderRules;
use cratarr_served::serve::ANALYSES_EVERY;
use cratarr_served::serve::Serve;
use cratarr_core::serve::now;
use cratarr_served::serve::whole_of;
use cratarr_catalogue::catalogue_ext::{CatalogueChanges, CatalogueFolders, CatalogueScan, CatalogueTracks, CatalogueCrateFacts};
use cratarr_index::index_data::IndexData;
use cratarr_crates::app::crates_data::CratesData;
use cratarr_discography::discography_catalogue::{CatalogueArtists, CatalogueRecordRows};
use cratarr_catalogue::catalogue_data::CatalogueData;
use cratarr_discography::discography_data::{UserDataOverrides, UserDataReleaseTypes, UserDataDiscogs, UserDataReleaseMatches, UserDataWorks};
use cratarr_discography::log::RecordLog;
use crate::app::app_catalogue::AppCatalogue;
use crate::app::app_library::AppLibrary;
use cratarr_catalogue::serve::served_catalogue::ServedCatalogue;
use cratarr_discography::serve::served_library::ServedLibrary;
use crate::app::app_data::AppData;

/// Everyone else's own music switched off for `account`, new here (0101 point 6: others' start off), all of it as one change
/// (`UserData::switch_library_off`).
pub fn others_own_off(data_dir: Option<&std::path::Path>, userdata: &cratarr_store::userdata::UserData, cat: &Catalogue, account: &str) {
    let Some(own) = data_dir.and_then(cratarr_store::settings::own_music) else { return };
    let mut folders = Vec::new();
    for folder in std::fs::read_dir(own).map(|d| d.flatten().map(|e| e.path()).collect::<Vec<_>>()).unwrap_or_default() {
        let Some(name) = folder.file_name().map(|n| n.to_string_lossy().into_owned()) else { continue };
        if !folder.is_dir() || name.starts_with('.') || name == account {
            continue;
        }
        folders.push(folder.display().to_string());
    }
    // Each by its folder's id for life (CU17, LI11), one made by hand on the disk given its id first.
    let ids = match cat.file().write_blocking(|cat_tx| cat.give_ids(cat_tx, &folders)).and_then(|()| cat.ids_by_path()) {
        Ok(ids) => ids,
        Err(e) => {
            tracing::warn!("others' own music not switched off for {account}: {e:#}");
            return;
        }
    };
    let others: Vec<String> = folders.iter().filter_map(|f| ids.get(f.trim_end_matches('/'))).map(|id| format!("{}/{id}", cratarr_core::source::CRATARR)).collect();
    if let Err(e) = userdata.file().write_blocking(|ud_tx| userdata.switch_library_off(ud_tx, &[account.to_string()].iter().map(AccountId::from_raw).collect::<Vec<_>>() /* I2: served next */, &others)) {
        tracing::warn!("others' own music not switched off for {account}: {e:#}");
    }
}

/// What app asks of the serve.
pub trait AppServe {
    /// Tests: its library checked and built as `LibraryBuilder::refresh` does, by a builder of the server alone (`of_server`).
    #[cfg(any(test, feature = "test-utils"))]
    fn refresh(&self, by: cratarr_core::run::job::Builder) -> Result<bool>;
}

impl AppServe for Arc<Serve> {
    #[cfg(any(test, feature = "test-utils"))]
    fn refresh(&self, by: cratarr_core::run::job::Builder) -> Result<bool> {
        LibraryBuilder::of_server(self.clone()).refresh(by)
    }
}

/// How often the library is checked against the catalogue (a cheap check; it is built again only when files changed).
const CHECK_EVERY: Duration = Duration::from_secs(60);
/// The first check after Cratarr starts.
const FIRST_AFTER: Duration = Duration::from_secs(90);

/// Keeps the library in step with the catalogue, in the background. The first check waits a little, so it does not
/// add to the work Cratarr does as it starts (the playlist sync reads every playlist then), unless the library is
/// empty.
/// `notices`: the library's builder, as the top made it.
pub fn follow(library: Arc<library::Library>, catalogue: Arc<Catalogue>, notices: Arc<dyn cratarr_core::serve::notices::Notices>) {
    // Background work (H2): its builds a job's, each waiting for the whole-library turn.
    cratarr_core::run::job::background(move |job| async move {
        // An empty library (the first start, or a new layout) is built at once: until then the built-in source
        // has no albums to show.
        if library.counts().map(|(songs, _, _)| songs > 0).unwrap_or(true) {
            tokio::time::sleep(FIRST_AFTER).await;
        }
        let mut first = true;
        loop {
            let builder = notices.clone();
            // Built as every change of the library is, by the top's builder (core's `Notices`, OWN-1 S4).
            // No runner's job, so what it holds is counted here, by the name it has in memory's lines.
            let build = cratarr_core::run::held::on(Some(cratarr_core::run::held::Held::named("library build")), || {
                cratarr_core::run::spawn_blocking(move || builder.library_changed(cratarr_core::run::job::Builder::Job(job)))
            });
            match build.await {
                Ok(Err(e)) => tracing::error!(target: "library", reason = %format!("{e:#}"), "library not built"),
                Err(e) => tracing::error!(target: "library", reason = %e, "library build stopped"),
                // Once ready after a start, the catalogue links the built-in source's ids without waiting for its
                // next pass (a build pokes it too).
                Ok(Ok(built)) if first && !built => catalogue.poke(),
                Ok(Ok(_)) => {}
            }
            first = false;
            // Files Cratarr wrote and read again at once (`reread`), and what a pass read as it ends, are built without waiting
            // for the next check, and the words store's genres as it hands them (FINDINGS-SF).
            tokio::select! {
                _ = tokio::time::sleep(CHECK_EVERY) => {}
                _ = catalogue.reread_done() => {}
                _ = library.genres_handed() => {}
            }
        }
    });
}

/// Builds the served library, whoever says it changed: the check of what changed, the build, and what follows one (what names taken
/// tracks, the covers, the records' types, copies joined, those who wait told). The top makes one a server, with what a build needs of
/// what stands above it, and hands it on as core's `Notices` (OWN-1 core rows 3, 5 and 6; decision 0115 point 7).
pub struct LibraryBuilder {
    serve: Arc<Serve>,
    /// The change log's writer: what the catalogue owes it, moved after each check.
    log: Arc<RecordLog>,
    /// The crates, whose stores follow the tracks a build took; none only for a test's server without an app.
    crates: Option<Arc<cratarr_crates::app::crates::CrateService>>,
    /// The libraries as Settings has them, their folders' kinds and tag rules read at each check; none only for such a server.
    libraries: Option<Arc<cratarr_base::app::library::Library>>,
}

impl LibraryBuilder {
    pub fn new(serve: Arc<Serve>, log: Arc<RecordLog>, crates: Arc<cratarr_crates::app::crates::CrateService>, libraries: Arc<cratarr_base::app::library::Library>) -> Self {
        Self { serve, log, crates: Some(crates), libraries: Some(libraries) }
    }

    /// Tests: a builder of a server without an app: no crates to follow, the tag rules as Settings saved them.
    #[cfg(any(test, feature = "test-utils"))]
    pub fn of_server(serve: Arc<Serve>) -> Self {
        Self { log: testing::log_of(&serve), serve, crates: None, libraries: None }
    }

    /// Builds the library again when the catalogue's files changed; after a rebuilt catalogue, user data follows its
    /// songs to their new ids. Then what the catalogue owes the change log is moved into it, now that the library the views read
    /// has it (LV11): at a start, what a crash left owed too (LV10). Blocking.
    pub fn refresh(&self, by: cratarr_core::run::job::Builder) -> Result<bool> {
        let built = self.check(by);
        // Checked, built or not, failed or not: the crates' facts waited for it, and are looked at now.
        self.serve.library.checked_now();
        self.serve.catalogue().library_checked();
        let built = built?;
        self.log.records_logged();
        self.log.artists_logged();
        if built {
            self.out_resolved();
        }
        self.log.labels_logged();
        Ok(built)
    }

    /// Every account's Out entries by a name (T-NAMES-8) resolved to the artists of the name a build has made: each such entry one
    /// entry an artist, kept by its id from then on (NAMES.17 (e)). A failure is logged; the entries stay by name until the next
    /// build. Blocking.
    fn out_resolved(&self) {
        let resolve = || -> Result<()> {
            let named = self.serve.userdata.excluded_by_name()?;
            if named.is_empty() {
                return Ok(());
            }
            let artists = self.serve.catalogue().artists_shown()?;
            let keys: Vec<String> = named.iter().map(|(_, key, _)| key.clone()).collect();
            let found = cratarr_rules::excluded_artists::resolved(&keys, &artists);
            for (user, key, _) in &named {
                if let Some(of) = found.get(key) {
                    self.serve.userdata.file().write_blocking(|ud_tx| self.serve.userdata.resolve_excluded(ud_tx, &AccountId::from_raw(user.clone()) /* I2: served next */, key, &of.iter().map(|(id, _)| id.clone()).collect::<Vec<_>>()))?;
                }
            }
            Ok(())
        };
        if let Err(e) = resolve() {
            tracing::warn!(target: "library", reason = %format!("{e:#}"), "the Out entries by name were not resolved: by name until the next build");
        }
    }

    /// `refresh`'s check and build. Blocking.
    fn check(&self, by: cratarr_core::run::job::Builder) -> Result<bool> {
        // The libraries as they are now, with each folder's tag rules (OQ-GEN-22): `main` set them before the first build, a
        // change in Settings arrives here.
        let cat = self.serve.catalogue();
        if let Some(libraries) = &self.libraries {
            self.serve.library.set_kinds(libraries.folder_kinds());
            cat.set_folder_rules(libraries.folder_rules());
        } else if let Some(dir) = &self.serve.data_dir
            && let Ok(Some(saved)) = cratarr_store::settings::load(&dir.join("settings.json"))
        {
            // Without the app (a test), the install's tag rules as saved in Settings, so a change there needs no restart.
            cat.set_folder_rules(FolderRules::from(saved.tag_rules));
        }
        // Left over from a build that could not finish it: with nothing changed there may be no other build to ask.
        if let Err(e) = self.follow_taken() {
            tracing::warn!(target: "library", reason = %format!("{e:#}"), "what names taken tracks has not followed them yet");
        }
        // The catalogue holds them, as the crates' facts split each file's words by its library's rules too.
        let rules = cat.folder_rules();
        // The types the library was last built with, at a start's first check (RF1): a library built before it may not be built
        // again for a while, and the had rule classes a had record by its album's type.
        if !self.serve.library.build().looked() {
            self.types_built();
        }
        let added = self.serve.userdata.added()?;
        let originals = self.serve.userdata.original_years()?;
        let extra_genres = self.serve.userdata.discogs_genres()?;
        let release_types = self.serve.userdata.release_types()?;
        // A record's facts set by hand, and the albums found missing tracks (0.13: typed as their whole release).
        let overrides = self.serve.userdata.overrides()?;
        let set = self.serve.userdata.overrides_stamp(None)?;
        let mut incomplete: Vec<(String, String)> = self.serve.userdata.albums_incomplete(None)?;
        incomplete.sort_unstable();
        // The tracks a work names (decision 0110): the work-titles job's, a kept fact as the others.
        let work_titles = self.serve.userdata.work_titles()?;
        let titled = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            work_titles.iter().collect::<std::collections::BTreeMap<_, _>>().hash(&mut h);
            h.finish()
        };
        // The catalogue is only looked at after it finished a pass or told of a change (or the rules, added dates or original
        // years changed): reading its files' summary every minute kept its 200 MB file in memory for nothing. By how many it
        // told, never by the second of the last (RF8): one told in the second of a look was taken for one that look had seen.
        let inputs = (
            self.serve.catalogue().told(),
            format!(
                "{:?}|{}|{}|{}|{}|{}|{}|{}|{:x}|{}",
                self.serve.library.kinds(),
                serde_json::to_string(&rules)?,
                added.len() as i64 + added.values().sum::<i64>(),
                originals.len() as u64 + originals.values().map(|y| u64::from(*y)).sum::<u64>(),
                extra_genres.len() + extra_genres.values().map(Vec::len).sum::<usize>(),
                release_types.len() + release_types.values().map(|t| usize::from(t.0.is_some()) + t.1.len()).sum::<usize>(),
                incomplete.iter().map(|(a, f)| format!("{a}={f}")).collect::<Vec<_>>().join(","),
                set,
                titled,
                // The words store's genres (FINDINGS-SF): its build hands them, and the library is built with them.
                self.serve.library.store_genres_print()
            ),
        );
        if self.serve.library.build().looked_from(&inputs) {
            return Ok(false);
        }
        self.serve.library.set_added(added);
        self.serve.library.set_originals(originals);
        self.serve.library.set_extra_genres(extra_genres);
        self.serve.library.set_release_types(release_types);
        self.serve.library.set_incomplete(incomplete.iter().filter_map(|(a, f)| Some((a.clone(), whole_of(f)?))).collect());
        let (hand, others) = cratarr_discography::discography_data::overrides::for_the_build(&overrides);
        self.serve.library.set_hand_facts(hand, others);
        self.serve.library.set_work_titles(work_titles);
        let (change, print) = self.serve.library.change(self.serve.catalogue(), &rules)?;
        // New analyses alone wait for their gap: not noted as checked, so the next check looks again, and builds once
        // the gap has passed (with every analysis that came meanwhile).
        if change == library::Change::Analyses && now() - self.serve.library.built_at() < ANALYSES_EVERY {
            return Ok(false);
        }
        // Noted as checked before the build, so a check meanwhile builds nothing again; put back if the build fails, so the next
        // check builds again (as new analyses waiting their gap are looked at again), a failed build never taken as done (S4.14).
        let was = self.serve.library.build().look(inputs.clone());
        if change == library::Change::None {
            return Ok(false);
        }
        // One big build at a time (SCENARIOS-S4 S4.6; the owner 2026-11-29): a job's build waits for the whole-library turn, so it
        // never runs beside the crate facts build or a whole-library read (speed-7p died with the two side by side). A hand edit's
        // does not (H2: `ByHand`): a whole-library read may hold the turn and wait on it.
        let _turn = match by {
            cratarr_core::run::job::Builder::Job(job) => cratarr_core::run::whole::turn_blocking(&job),
            cratarr_core::run::job::Builder::ByHand(_) => None,
        };
        // What moved, read before the build notes the new print: a build of no folder says it (0.19: Songs judged after an empty folder
        // pass, its cause unseen).
        let moved = self.serve.library.print_differs(&print);
        let built = crate::app::app_catalogue::record_glue::settle_and_build(&self.serve.library, by, self.serve.catalogue(), &rules, &print);
        let (whole, folders) = built.inspect_err(|_| self.serve.library.build().look_undone(&inputs, was))?;
        if folders == 0 {
            tracing::info!(target: "library", whole, change = ?change, moved = %moved.join(", "), "a build of no folder: what moved since the last");
        }
        // The words store's genres alone, and nothing that came while it built.
        let genres_alone = moved == [library::GENRES_PART] && self.serve.library.change(self.serve.catalogue(), &rules)?.0 == library::Change::None;
        let why = if change == library::Change::Analyses { "new analyses" } else { Self::why_built(genres_alone) };
        self.built_now(why, whole, folders, change == library::Change::Songs, genres_alone)?;
        // The backup's list of shared copies anew (C41): what a Delete, a move or an emptied trash changed of the copies' originals,
        // the build has read.
        if let Err(e) = cratarr_base::app::backup_list_write::write_for(&self.serve.library, self.serve.catalogue(), self.serve.data_dir.as_deref()) {
            tracing::warn!(target: "library", "the backup's list of shared copies was not written: {e:#}");
        }
        Ok(true)
    }

    /// Why a build of more than new analyses was made, for the log.
    fn why_built(genres_alone: bool) -> &'static str {
        if genres_alone { "the words' genres" } else { "files, tags or rules changed" }
    }

    /// What names a track the build's take retired follows the track that took it (N1: a retired id can come back with its
    /// plays, and then be taken). The one place for it: another store that names tracks joins here, before the mark. Marked
    /// once all have, so a stop before it goes over them again, and each must change nothing the second time. Blocking.
    fn follow_taken(&self) -> Result<()> {
        let moved = self.serve.catalogue().tracks_to_follow()?;
        if !moved.is_empty() {
            let rows = self.serve.userdata.file().write_blocking(|ud_tx| self.serve.userdata.move_tracks(ud_tx, &moved))?;
            let songs = cratarr_store::moved::Moved { ids: moved.iter().map(|(old, id)| (cratarr_rules::ids::song(*old), cratarr_rules::ids::song(*id))).collect(), ..Default::default() };
            self.serve.userdata.file().write_blocking(|ud_tx| self.serve.userdata.move_filters(ud_tx, &songs))?;
            // Only a test's server without an app has no crates. A store's lock is a task's, and every way here is a blocking
            // thread, which can wait for one.
            if let Some(crates) = &self.crates {
                tokio::runtime::Handle::current().block_on(crates.follow_tracks(&songs))?;
            }
            { let cat = self.serve.catalogue(); cat.file().write_blocking(|cat_tx| cat.tracks_followed(cat_tx, &moved)) }?;
            tracing::info!(target: "library", tracks = moved.len(), rows = ?rows, "what named taken tracks followed them");
        }
        Ok(())
    }

    /// After the library was built (whole, or `folders` of it): when, the plays and stars that follow songs to new ids, a
    /// line in the log; with changed songs, the catalogue links the built-in source's ids and those who keep its covers'
    /// stamps are told; and those who wait on a build. `genres_alone`: a build for the words store's genres and nothing else. Blocking.
    pub(crate) fn built_now(&self, why: &str, whole: bool, folders: usize, songs_changed: bool, genres_alone: bool) -> Result<()> {
        let at = self.serve.library.build().end(whole, folders, genres_alone);
        // Before the persistent ids: they would move what the merge means to add up. Failing, the next check goes over it.
        if let Err(e) = self.follow_taken() {
            tracing::warn!(target: "library", reason = %format!("{e:#}"), "what names taken tracks has not followed them yet");
        }
        // A track away with its library is still that track: no song holds it for now, and one tagged alike is another record's.
        let mut songs: std::collections::HashSet<String> = self.serve.library.all_song_ids()?.into_iter().collect();
        songs.extend(self.serve.catalogue().tracks_alive()?.into_iter().map(cratarr_rules::ids::song));
        // Everything keyed to a song follows its key (COU.9, T-COU-19), and the rows on each song carry its key now (T-COU-6).
        let keys = self.serve.library.pids()?;
        let followed = self.serve.userdata.file().write_blocking(|ud_tx| self.serve.userdata.follow_pids(ud_tx, &keys, &songs))?;
        if followed.moved > 0 || followed.apart > 0 {
            tracing::info!(target: "library", moved = followed.moved, apart = followed.apart, "plays and stars followed songs to new ids; a key two songs share moved none");
        }
        self.serve.userdata.file().write_blocking(|ud_tx| self.serve.userdata.carry_pids(ud_tx, &keys))?;
        let (songs, albums, artists) = self.serve.library.counts()?;
        if whole {
            tracing::info!(target: "library", why, songs, albums, artists, "library built");
        } else {
            tracing::info!(target: "library", why, folders, songs, albums, artists, "library built again where it changed");
        }
        // The built-in Cratarr source's ids are this library's: have the catalogue link them now (new analyses change no
        // id, and a poke is a full pass of the folders), and tell those who keep what it listed. Only where the build built
        // something: a look that judged the songs changed and then built no folder has no new ids to link, and its poke woke
        // the next pass, whose end looked again (the pass that chained itself on production, 2026-12-07).
        if songs_changed && (whole || folders > 0) {
            self.serve.catalogue().poke();
            self.serve.library.covers_built();
        }
        self.types_built();
        self.join_arrived_copies();
        self.serve.library.build().tell(at);
        Ok(())
    }

    /// The types the library's albums were built with, kept on their records (RF1, `Catalogue::keep_types`): the had rule classes a
    /// had record by its album's type, set by hand or an incomplete album's whole release among what typed it. A failure is told,
    /// and the next build hands them again. Blocking.
    fn types_built(&self) {
        if let Err(e) = self.serve.library.record_types().and_then(|types| { let cat = self.serve.catalogue(); cat.file().write_blocking(|cat_tx| cat.keep_types(cat_tx, &types)) }) {
            tracing::warn!(target: "library", reason = %format!("{e:#}"), "the albums' types not kept on their records: the next build hands them again");
        }
    }

    /// F11.1 (the owner: "One record, two copies"), as a copy arrives: what `join_paired_copies` joins, a failure told (the next build
    /// tries again). Blocking.
    fn join_arrived_copies(&self) {
        if let Err(e) = self.join_paired_copies() {
            tracing::warn!(target: "library", reason = %format!("{e:#}"), "copies arrived not joined to the records they are copies of: the next build tries again");
        }
    }

    /// Each Incoming copy of a record kept nowhere else whose tracks pair one for one with another record's copy in a main library
    /// (`paired_editions`, RF2's rule: production's untagged MP3 in Music against Lidarr's FLAC) is that record's copy: the catalogue
    /// joins the two where they are one artist's (by id) and nothing contradicts (`Catalogue::join_copies`: the newer's tracks taken by
    /// the older's, then merged into it), what the user data names by the one that went follows (`UserData::follow_records`; what names
    /// its tracks at the next build, `follow_taken`), and the library is told to build them again. Incoming's badge and Replace then read
    /// one record's two copies, as for any copy (C37a). How many were joined. Blocking.
    fn join_paired_copies(&self) -> Result<usize> {
        let kinds = self.serve.library.kinds();
        let mains: Vec<i64> = kinds.iter().filter(|(_, kind)| *kind == cratarr_domain::settings::LibraryKind::Main).map(|(folder, _)| *folder).collect();
        if mains.is_empty() {
            return Ok(0);
        }
        let mut alone = Vec::new();
        for album in self.serve.library.waiting_copies()?.into_keys() {
            let held = self.serve.library.copies_of(&album)?;
            if held.iter().all(|c| c.kind == cratarr_domain::settings::LibraryKind::Incoming)
                && let Some(copy) = held.into_iter().next()
            {
                alone.push((album, copy));
            }
        }
        if alone.is_empty() {
            return Ok(0);
        }
        let mut merged = Vec::new();
        for (album, (other, _)) in cratarr_discography::stands::paired_editions(&self.serve.library, self.serve.catalogue(), &alone, &mains)? {
            let (Some(a), Some(b)) = (ids::record_number(&album), ids::record_number(&other)) else { continue };
            if let Some((from, into)) = { let cat = self.serve.catalogue(); cat.file().write_blocking(|cat_tx| cat.join_copies(cat_tx, a, b, &kinds)) }? {
                merged.push((ids::record(from), ids::record(into)));
            }
        }
        if merged.is_empty() {
            return Ok(0);
        }
        self.serve.userdata.file().write_blocking(|ud_tx| self.serve.userdata.follow_records(ud_tx, &merged))?;
        tracing::info!(target: "library", joined = merged.len(), "copies arrived joined the records they are copies of");
        self.serve.catalogue().changed_outside_pass();
        Ok(merged.len())
    }

    /// Files Cratarr wrote itself (0.9.7: Renumber, a cover, a tempo), read again now, and the library built from them
    /// at once: an album shows its change in seconds, not at the next pass. Where that fails, the next pass reads them.
    /// Blocking.
    pub fn reread(&self, by: cratarr_core::run::job::Builder, paths: &[PathBuf]) {
        if let Err(e) = self.serve.catalogue().reread(paths) {
            tracing::warn!(target: "library", reason = %format!("{e:#}"), "written files not read again at once");
            self.serve.catalogue().poke();
            return;
        }
        // Their albums built again at once (0.9.8): they show in a moment, not after a whole build.
        match crate::app::app_catalogue::record_glue::settle_and_update(&self.serve.library, by, self.serve.catalogue(), &self.serve.catalogue().folder_rules(), paths) {
            Ok(0) => {}
            Ok(folders) => {
                if let Err(e) = self.built_now("Cratarr wrote to them", false, folders, true, false) {
                    tracing::warn!(target: "library", reason = %format!("{e:#}"), "after building written albums again");
                }
            }
            Err(e) => tracing::warn!(target: "library", reason = %format!("{e:#}"), "written albums not built again at once: the next check builds them"),
        }
    }
}

impl cratarr_core::serve::notices::Notices for LibraryBuilder {
    fn library_changed(&self, by: cratarr_core::run::job::Builder) -> Result<bool> {
        self.refresh(by)
    }

    fn files_written(&self, by: cratarr_core::run::job::Builder, paths: &[PathBuf]) {
        self.reread(by, paths);
    }

    fn label_lists_ended(&self, labels: &[i64]) {
        for label in labels {
            self.log.label_list_ended(*label);
        }
    }

    fn artist_lists_ended(&self, artists: &[cratarr_domain::ids::ArtistId]) {
        for artist in artists {
            self.log.artist_list_ended(*artist);
        }
    }

    fn cover_stamp(&self, album: &str) -> Option<String> {
        self.serve.library.cover_stamps().get(album).cloned()
    }
}

/// The builder as those who tell it of a change hold it (Records' handle, and through it Soulseek, whose schedules are the process's):
/// asked for at each telling, as the app alone owns it. Held for good it would keep its app's server open. Its app gone, nothing is
/// built.
pub struct ToBuilder(Box<dyn Fn() -> Option<Arc<LibraryBuilder>> + Send + Sync>);

impl ToBuilder {
    pub fn of(builder: &Arc<LibraryBuilder>) -> Self {
        let builder = Arc::downgrade(builder);
        Self(Box::new(move || builder.upgrade()))
    }

    /// Tests: to a builder of `serve` alone (`LibraryBuilder::of_server`), while the server stands.
    #[cfg(any(test, feature = "test-utils"))]
    pub fn of_server(serve: &Arc<Serve>) -> Self {
        let serve = Arc::downgrade(serve);
        Self(Box::new(move || serve.upgrade().map(|s| Arc::new(LibraryBuilder::of_server(s)))))
    }
}

impl cratarr_core::serve::notices::Notices for ToBuilder {
    fn library_changed(&self, by: cratarr_core::run::job::Builder) -> Result<bool> {
        (self.0)().map_or(Ok(false), |b| b.library_changed(by))
    }

    fn files_written(&self, by: cratarr_core::run::job::Builder, paths: &[PathBuf]) {
        if let Some(b) = (self.0)() {
            b.files_written(by, paths);
        }
    }

    fn label_lists_ended(&self, labels: &[i64]) {
        if let Some(b) = (self.0)() {
            b.label_lists_ended(labels);
        }
    }

    fn artist_lists_ended(&self, artists: &[cratarr_domain::ids::ArtistId]) {
        if let Some(b) = (self.0)() {
            b.artist_lists_ended(artists);
        }
    }

    fn cover_stamp(&self, album: &str) -> Option<String> {
        (self.0)().and_then(|b| b.cover_stamp(album))
    }
}

/// Tests: a server of its own over `catalogue` (nothing on disk), as a start that opened it holds it: what is begun for it is
/// told to its pages. Nothing builds its facts (OWN-1: app's `testing::with_catalogue_watched` does).
#[cfg(any(test, feature = "test-utils"))]
pub fn with_catalogue_for_tests(catalogue: Arc<Catalogue>) -> Arc<Serve> {
    Serve::open_on(None, &|_| None, catalogue).expect("a server of its own")
}

#[cfg(any(test, feature = "test-utils"))]
#[path = "app_serve_tests.rs"]
mod app_serve_tests;

/// Test support of the trait's sources, beside their tests: as each source named its own.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    pub use super::app_serve_tests::testing::*;
    pub use super::app_serve_tests::commands_testing::*;
    pub use super::app_serve_tests::track_fetch_testing::*;
}
