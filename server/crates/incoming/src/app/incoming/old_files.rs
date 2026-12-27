//! The old files of a record moved while it played (CPY-8, docs/versions/0.20-new-files-first.md): both its old and its new files
//! stand, and each minute the old ones nobody plays from any more go. An old file waits until its track ends; for a player that is
//! paused, or whose server does not answer, an hour. The list is the journal's (`cratarr_store::old_files`), so it outlives a stop;
//! since when a player is quiet is kept in memory, so a start begins that hour again.
//!
//! Cratarr's own player asks each track by its id, so its next one comes from the new files: only the file it plays waits. Another
//! server's player goes on with the old items, so all of its record's old files wait. Only files converted on the way in still stop
//! the player (`carry_on`).

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, RwLock};

use anyhow::{Context, Result};
use cratarr_base::app::library::Library;
use cratarr_base::moves::{LetGo, Step, Was};
use cratarr_base::ports::Files;
use cratarr_base::turn::Turn;
use cratarr_catalogue::catalogue_ext::{CatalogueFolders, CatalogueLinks, CatalogueScan, CatalogueTracks};
use cratarr_catalogue::catalogue_in_use::CatalogueInUse;
use cratarr_core::app::library::epoch_now;
use cratarr_core::run::Blocking;
use cratarr_domain::rounds::{Reader, old_file_waits};
use cratarr_store::journal::{Entry, Event, EventId, Journal};
use cratarr_store::old_files::{OldFile, Place};

use super::{IncomingService, Told, tell_moved};

/// The list as this process keeps it beside the journal's.
#[derive(Default)]
pub(super) struct OldFiles {
    /// The journal's list, by each old file's place: what the reading of the folders asks for every file it finds.
    list: Arc<RwLock<HashMap<Place, OldFile>>>,
    /// Since when a player is quiet, epoch seconds: by its source and the track it is paused on, none where its server is silent.
    quiet: Mutex<HashMap<(String, Option<i64>), i64>>,
    /// The entries from before this start: a power cut may have emptied their new copies, so each is held against its old file.
    before_start: HashSet<Place>,
    /// The new places of moves the library has not followed yet: no row knows them, and none is to be made for them.
    unfinished: Arc<RwLock<HashSet<Place>>>,
}

/// What `stand` left: whether any old file waits. Kept until the library has followed, as it marks the new places meanwhile.
pub(super) struct Stood {
    pub(super) waits: bool,
    _marks: Marks,
}

/// New places marked as not followed yet (`OldFiles::unfinished`), for as long as this lives.
struct Marks {
    unfinished: Arc<RwLock<HashSet<Place>>>,
    places: Vec<Place>,
}

impl Drop for Marks {
    fn drop(&mut self) {
        let mut unfinished = self.unfinished.write().unwrap_or_else(|p| p.into_inner());
        self.places.iter().for_each(|p| {
            unfinished.remove(p);
        });
    }
}

/// What a player reads from, as one look finds it: the source's own player or another server's, and its track; no track where the
/// server does not answer or plays what Cratarr cannot place: it may be any old file.
struct Reading {
    own: bool,
    track: Option<i64>,
}

impl OldFiles {
    /// The journal's list taken up, and the reading of the folders told to pass over it.
    pub(super) fn taken_up(journal: &Journal, lib: &Library, files: &Arc<dyn Files>) -> Self {
        let mut it = Self::default();
        it.read_again(journal);
        it.before_start = it.all().into_iter().map(|f| f.old).collect();
        // Moves a stop cut short are finished at the first round, which the first reading does not wait for.
        match journal.intents() {
            Ok(intents) => it.unfinished.write().unwrap_or_else(|p| p.into_inner()).extend(intents.iter().flat_map(|e| news_of(&e.event))),
            Err(e) => tracing::warn!("journal: could not read which moves are unfinished: {e:#}"),
        }
        let (list, unfinished, folders, files) = (it.list.clone(), it.unfinished.clone(), lib.catalogue().folders_field().clone(), files.clone());
        lib.catalogue().set_waiting_files(Arc::new(move |folder, rel, _, _| {
            let place = (folder, rel.to_string());
            if unfinished.read().unwrap_or_else(|p| p.into_inner()).contains(&place) {
                return true;
            }
            let waiting = list.read().unwrap_or_else(|p| p.into_inner()).get(&place).cloned();
            waiting.is_some_and(|f| {
                let folders = folders.read().unwrap_or_else(|p| p.into_inner());
                step_of(&f, |k| folders.get(k).cloned()).is_some_and(|step| files.still_waits(&step, &was_of(&f)))
            })
        }));
        it
    }

    /// The list read again from the journal, after a write to it.
    pub(super) fn read_again(&self, journal: &Journal) {
        match journal.old_files() {
            Ok(files) => *self.list.write().unwrap_or_else(|p| p.into_inner()) = files.into_iter().map(|f| (f.old.clone(), f)).collect(),
            Err(e) => tracing::warn!("journal: could not read which old files wait: {e:#}"),
        }
    }

    /// These new places marked; one marked already stays another's, which outlives this one's end.
    fn mark(&self, places: Vec<Place>) -> Marks {
        let mut unfinished = self.unfinished.write().unwrap_or_else(|p| p.into_inner());
        let places = places.into_iter().filter(|p| unfinished.insert(p.clone())).collect();
        Marks { unfinished: self.unfinished.clone(), places }
    }

    /// The library has followed a move from before this start, or the move is forgotten: its new places are marked no more.
    pub(super) fn followed(&self, event: &Event) {
        let mut unfinished = self.unfinished.write().unwrap_or_else(|p| p.into_inner());
        news_of(event).for_each(|p| {
            unfinished.remove(&p);
        });
    }

    fn all(&self) -> Vec<OldFile> {
        self.list.read().unwrap_or_else(|p| p.into_inner()).values().cloned().collect()
    }
}

/// Where a file was and where it is, as `tell_moved` takes them.
pub(super) type Went = ((i64, String), (i64, String));

/// An old file's step on disk; none while a folder of it is not in use.
fn step_of(f: &OldFile, root: impl Fn(cratarr_domain::ids::FolderKey) -> Option<std::path::PathBuf>) -> Option<Step> {
    Some(Step { from: (root(f.old.0)?, f.old.1.clone()), to: (root(f.new.0)?, f.new.1.clone()) })
}

/// The places a Keep or a Move gives its files; none for another action, whose old files go first.
fn news_of(event: &Event) -> impl Iterator<Item = Place> + '_ {
    let moves = if let Event::AlbumAdopted { moves, .. } = event { moves.as_slice() } else { &[] };
    moves.iter().map(|m| (cratarr_domain::ids::FolderKey::of_row(m.to.0), m.to.1.clone()))
}

fn was_of(f: &OldFile) -> Was {
    Was { size: f.size, modified: f.modified, copied: f.copied }
}

/// The old files that wait on: the one Cratarr's own player reads, every one of a record another server's player reads from, and all
/// while it is not known what is read. `tracks`: each file's track; one with none waits for anything that plays.
fn held(waiting: &[OldFile], tracks: &[Option<i64>], readings: &[Reading]) -> Vec<bool> {
    let playing = |i: usize, r: &Reading| r.track.is_none() || tracks[i].is_none() || tracks[i] == r.track;
    let record = |i: usize, r: &Reading| (0..waiting.len()).any(|j| waiting[j].event == waiting[i].event && playing(j, r));
    (0..waiting.len()).map(|i| readings.iter().any(|r| if r.own { playing(i, r) } else { record(i, r) })).collect()
}

impl IncomingService {
    /// The files of a Keep or a Replace that a stop cut short all at their places. Somebody may play from a
    /// Keep's, so they do; a Replace's went to the trash first.
    pub(super) async fn finish_moves(&self, turn: &Turn, entry: &Entry, held: impl Send + 'static) -> Result<Stood> {
        let Some(steps) = self.steps(&entry.event) else { return Ok(self.none_wait()) };
        if matches!(entry.event, Event::AlbumAdopted { .. }) {
            return self.stand(turn, entry.id, steps, held).await;
        }
        self.move_at_once(turn, steps, held).await
    }

    fn none_wait(&self) -> Stood {
        Stood { waits: false, _marks: self.old_files.mark(Vec::new()) }
    }

    /// The files moved with none left behind: where nobody may be playing from the old ones, or their player is stopped.
    pub(super) async fn move_at_once(&self, turn: &Turn, steps: Vec<Step>, held: impl Send + 'static) -> Result<Stood> {
        let (files, turn) = (self.files.clone(), turn.clone());
        cratarr_core::run::spawn_blocking(move || {
            let _held = held;
            files.move_all(&turn, &steps)
        })
        .await??;
        Ok(self.none_wait())
    }

    /// A plan's new files all standing and its old ones on the list, for `let_old_files_go`. Written down before the
    /// library follows, so a stop in between forgets none. A file listed as old that the plan goes back to is one no more. Where a file
    /// takes the place another leaves, both cannot stand: such a plan is moved at once. `held` is kept for as long as files are made.
    pub(super) async fn stand(&self, turn: &Turn, event: EventId, steps: Vec<Step>, held: impl Send + 'static) -> Result<Stood> {
        let (files, journal, folders, turn) = (self.files.clone(), self.journal.clone(), self.lib.catalogue().folders(), turn.clone());
        let place = |(root, rel): &(std::path::PathBuf, String)| -> Result<Place> {
            Ok((folders.id_of(root).with_context(|| format!("{} is not in use any more", root.display()))?, rel.clone()))
        };
        let places = steps.iter().map(|s| Ok((place(&s.from)?, place(&s.to)?))).collect::<Result<Vec<_>>>()?;
        let marks = self.old_files.mark(places.iter().map(|(_, new)| new.clone()).collect());
        let waits = cratarr_core::run::spawn_blocking(move || -> Result<bool> {
            let _held = held;
            if steps.iter().any(|s| steps.iter().any(|other| other.from == s.to)) {
                files.move_all(&turn, &steps)?;
                return Ok(false);
            }
            let was = files.stand(&turn, &steps)?;
            let at = epoch_now();
            let listed: Vec<OldFile> = places
                .iter()
                .zip(&was)
                .filter_map(|((old, new), was)| was.as_ref().map(|w| OldFile { old: old.clone(), new: new.clone(), size: w.size, modified: w.modified, copied: w.copied, event, at }))
                .collect();
            let written = journal.write_blocking(|tx| {
                for (_, new) in &places {
                    journal.old_file_ended(tx, new)?;
                }
                journal.old_files_wait(tx, &listed)
            });
            if let Err(e) = written {
                // Unlisted, the old files would come up as an arrival: the new ones go again, each while its old one stands.
                for (s, was) in steps.iter().zip(&was).filter_map(|(s, was)| Some((s, was.as_ref()?))) {
                    let back = Step { from: s.to.clone(), to: s.from.clone() };
                    if let Err(e) = files.let_go(&turn, &back, was, false) {
                        tracing::error!("could not take {} away again: {e:#}", back.from.1);
                    }
                }
                return Err(e);
            }
            Ok(!listed.is_empty())
        })
        .await??;
        self.old_files.read_again(&self.journal);
        Ok(Stood { waits, _marks: marks })
    }

    /// The players an old file still waits for: every one, each source asked once.
    async fn readings(&self, acting: &cratarr_domain::serve::who::Acting) -> Vec<Reading> {
        let (c, now) = (self.lib.catalogue(), epoch_now());
        let mut quiet = HashMap::new();
        let mut out = Vec::new();
        for (source, s) in self.lib.connected_sources() {
            let found: Vec<(Reader, Option<i64>)> = match s.loaded(acting).await {
                Err(_) => vec![(Reader::Silent, None)],
                Ok(loaded) => {
                    let from = source.clone();
                    let read = c.blocking(move |cat| {
                        // Not known for one of Cratarr's: it may be an old file all the same, as a server's item is linked by its file's
                        // place, and the library follows the new one.
                        let track = |id: &str| cat.track_of_source(&from, id).map(|t| t.number());
                        Ok(loaded.iter().map(|l| (if l.paused { Reader::Paused } else { Reader::Plays }, track(&l.track))).collect())
                    });
                    read.await.unwrap_or_else(|_| vec![(Reader::Silent, None)])
                }
            };
            for (reader, track) in found {
                let mut since = now;
                if reader != Reader::Plays {
                    let key = (source.clone(), track);
                    since = self.old_files.quiet.lock().unwrap_or_else(|p| p.into_inner()).get(&key).copied().unwrap_or(now);
                    quiet.insert(key, since);
                }
                if old_file_waits(reader, now - since) {
                    out.push(Reading { own: source == cratarr_core::source::cratarr::KIND.id, track });
                }
            }
        }
        *self.old_files.quiet.lock().unwrap_or_else(|p| p.into_inner()) = quiet;
        out
    }

    /// The old files nobody plays from any more go, in the one turn over the libraries' files, and the other servers hear of it. One
    /// that cannot be removed is tried again at the next round. `acting` says whose players are asked: Cratarr's own work, so every one.
    #[allow(clippy::await_holding_invalid_type, reason = "0092's one turn over the libraries' files: one change at a time by design")]
    pub(super) async fn let_old_files_go(&self, acting: &cratarr_domain::serve::who::Acting) {
        if self.old_files.all().is_empty() {
            return;
        }
        let turn = self.turn().await;
        // Asked with the turn held: what an action before this one listed is among them, and its player with it.
        let (waiting, readings) = (self.old_files.all(), self.readings(acting).await);
        let free = self.lib.catalogue().blocking(move |c| {
            let tracks: Vec<Option<i64>> = waiting.iter().map(|f| c.track_of(f.new.0, &f.new.1)).collect();
            let held = held(&waiting, &tracks, &readings);
            Ok(waiting.into_iter().zip(held).filter(|(_, held)| !held).map(|(f, _)| f).collect())
        });
        match free.await {
            Ok(free) => self.remove(&turn, free).await,
            Err(e) => tracing::warn!("old files: {e:#}"),
        }
    }

    /// The old files of the record in `dir`, about to be deleted, go at once (table 6): the music does go, so nobody is waited for.
    pub(super) async fn old_files_go_too(&self, turn: &Turn, folder: cratarr_domain::ids::FolderKey, dir: &str) {
        let within = format!("{dir}/");
        self.remove(turn, self.old_files.all().into_iter().filter(|f| f.new.0 == folder && f.new.1.starts_with(&within)).collect()).await;
    }

    /// New files gone elsewhere (from, to) while old ones wait: those wait on by the new place. Safe to repeat.
    pub(super) async fn old_files_follow(&self, moved: &[Went]) {
        if self.old_files.all().is_empty() {
            return;
        }
        let place = |(folder, rel): &(i64, String)| (cratarr_domain::ids::FolderKey::of_row(*folder), rel.clone());
        let (journal, moved) = (self.journal.clone(), moved.iter().map(|(from, to)| (place(from), place(to))).collect::<Vec<_>>());
        let written = cratarr_core::run::spawn_blocking(move || journal.write_blocking(|tx| journal.old_files_follow(tx, &moved)));
        if let Err(e) = written.await.map_err(anyhow::Error::from).and_then(|w| w) {
            tracing::warn!("journal: could not follow the new files of old ones that wait: {e:#}");
        }
        self.old_files.read_again(&self.journal);
    }

    /// These old files removed, each as `let_go` finds it, and their entries ended.
    async fn remove(&self, turn: &Turn, free: Vec<OldFile>) {
        if free.is_empty() {
            return;
        }
        let (c, journal, files, turn) = (self.lib.catalogue(), self.journal.clone(), self.files.clone(), turn.clone());
        let look: Vec<bool> = free.iter().map(|f| self.old_files.before_start.contains(&f.old)).collect();
        let ended = cratarr_core::run::spawn_blocking(move || {
            let folders = c.folders();
            let mut ended: Vec<(OldFile, LetGo)> = Vec::new();
            for (f, look) in free.iter().zip(look) {
                // A folder out of use, or its disk away: nothing is known of its files, so they wait.
                let Some(step) = step_of(f, |k| folders.get(k).cloned()).filter(|s| s.from.0.is_dir() && s.to.0.is_dir()) else { continue };
                let gone = files.let_go(&turn, &step, &was_of(f), look).and_then(|gone| {
                    if gone != LetGo::Torn {
                        journal.write_blocking(|tx| journal.old_file_ended(tx, &f.old))?;
                    }
                    Ok(gone)
                });
                match gone {
                    Ok(LetGo::Torn) => tracing::warn!("{} was not whole after a stop: copied again", step.to.1),
                    Ok(gone) => ended.push((f.clone(), gone)),
                    Err(e) => tracing::warn!("could not remove the old file {}: {e:#}", step.from.1),
                }
            }
            ended
        })
        .await;
        let ended = match ended {
            Ok(ended) => ended,
            Err(e) => return tracing::warn!("old files: {e}"),
        };
        if ended.is_empty() {
            return;
        }
        self.old_files.read_again(&self.journal);
        self.tell_gone(&ended).await;
        if ended.iter().any(|(_, gone)| *gone == LetGo::Kept) {
            self.lib.catalogue().poke();
        }
    }

    /// The other servers told which old files went, a record at a time.
    async fn tell_gone(&self, ended: &[(OldFile, LetGo)]) {
        let mut by_move: std::collections::BTreeMap<i64, Vec<Went>> = Default::default();
        for (f, _) in ended.iter().filter(|(_, gone)| *gone == LetGo::Removed) {
            by_move.entry(f.event).or_default().push(((f.old.0.number(), f.old.1.clone()), (f.new.0.number(), f.new.1.clone())));
        }
        for (event, moved) in by_move {
            let title = self.journal.get(event).ok().flatten().map(|e| e.event.album().0.to_string()).unwrap_or_default();
            tell_moved(&self.lib, &title, &moved, Told::Gone).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::testing::{copy_at, put};
    use cratarr_catalogue::catalogue_ext::CatalogueFiles;
    use super::super::tests::{folder, on_server};
    use cratarr_base::app::library::Active;
    use cratarr_core::source::{Fut, Loaded, Playing, Progress, Source, Track};
    use cratarr_domain::ids::FolderKey;
    use cratarr_store::journal::TrackMove;
    use std::path::PathBuf;

    const ACTING: cratarr_domain::serve::who::Acting = cratarr_domain::serve::who::Acting::Cratarr;

    /// What the player does: a track by its item, paused or not; nothing; or its server does not answer.
    #[derive(Clone)]
    enum Now {
        Plays(String, bool),
        Rests,
        Silent,
        /// Two players on it: the followed one plays the first, another the second.
        Two(String, String),
    }

    struct Player(Arc<Mutex<Now>>);

    impl Source for Player {
        cratarr_core::says_nothing!(status, options, libraries, sample_paths, track, playlists_changed);
        fn now_playing<'a>(&'a self, _acting: &'a cratarr_domain::serve::who::Acting) -> Fut<'a, Option<Playing>> {
            let now = self.0.lock().unwrap().clone();
            Box::pin(async move {
                let (id, paused) = match now {
                    Now::Plays(id, paused) => (id, paused),
                    Now::Two(id, _) => (id, false),
                    Now::Rests => return Ok(None),
                    Now::Silent => anyhow::bail!("no answer"),
                };
                let track = Track { id, title: "One".into(), artist: None, album: None, album_id: None, path: None, library_id: None };
                let progress = Some(Progress { position_secs: 1.0, duration_secs: None, paused, estimated: false, rewinding: false, starting: false, speed_x: None });
                Ok(Some(Playing { track, progress, player: None, started_at: None, favorite: None, upcoming: Vec::new() }))
            })
        }
        fn loaded<'a>(&'a self, acting: &'a cratarr_domain::serve::who::Acting) -> Fut<'a, Vec<Loaded>> {
            let now = self.0.lock().unwrap().clone();
            Box::pin(async move {
                if let Now::Two(a, b) = now {
                    return Ok([a, b].map(|track| Loaded { track, paused: false }).into());
                }
                Ok(Loaded::of(self.now_playing(acting).await?))
            })
        }
    }

    /// A record of two tracks moved from Incoming's A to Music's B, both standing, the old files on the list; `source`'s player.
    struct Moved {
        svc: IncomingService,
        music: PathBuf,
        inc: PathBuf,
        now: Arc<Mutex<Now>>,
    }

    impl Drop for Moved {
        fn drop(&mut self) {
            for d in [&self.music, &self.inc] {
                std::fs::remove_dir_all(d).ok();
            }
        }
    }

    async fn moved(tag: &str, source: &str) -> Moved {
        let (music, inc) = (folder(&format!("{tag}-music")), folder(&format!("{tag}-inc")));
        let svc = on_server(&music, &inc).await;
        for t in ["1", "2"] {
            super::super::testing::put(&inc, &format!("A/{t}.flac"), format!("sound {t}").as_bytes());
        }
        let plan = ["1", "2"].map(|t| Step { from: (inc.clone(), format!("A/{t}.flac")), to: (music.clone(), format!("B/{t}.flac")) });
        let was = svc.files.stand(&cratarr_base::turn::Turn::for_tests(), &plan).unwrap();
        let moves = plan.iter().map(|s| TrackMove { track: None, from: (1, s.from.1.clone()), to: (0, s.to.1.clone()), was: None }).collect();
        let event = Event::AlbumAdopted {
            source: "cratarr".into(), album_id: "al-1".into(), title: "Zebra".into(), from_dir: (1, "A".into()), to_dir: (0, "B".into()),
            moves, release_group: None, converted: Vec::new(),
        };
        let at = |folder: i64, rel: &str| (FolderKey::of_row(folder), rel.to_string());
        svc.journal.write_blocking(|tx| {
            let event = svc.journal.record(tx, 1, &event, None)?;
            let files: Vec<OldFile> = plan.iter().zip(was.iter().flatten()).map(|(s, w)| OldFile {
                old: at(1, &s.from.1), new: at(0, &s.to.1), size: w.size, modified: w.modified, copied: w.copied, event, at: 1,
            }).collect();
            assert_eq!(files.len(), 2);
            svc.journal.old_files_wait(tx, &files)
        }).unwrap();
        svc.old_files.read_again(&svc.journal);
        let c = svc.lib.catalogue();
        c.walk_all();
        c.pretend_read_for_tests();
        c.file().write_blocking(|tx| c.identify(tx)).unwrap();
        c.file().write_blocking(|tx| c.record_links(tx, "jf", "music", &[("j-1".into(), 0, "B/1.flac".into())], 1)).unwrap();
        let now = Arc::new(Mutex::new(Now::Rests));
        let live = svc.lib.live()[0].clone();
        let mut cfg = live.cfg.clone();
        cfg.id = source.into();
        svc.lib.switch_to(vec![Arc::new(Active { cfg, source: Some(Arc::new(Player(now.clone()))), placement: live.placement.clone(), error: None })]).await.unwrap();
        Moved { svc, music, inc, now }
    }

    impl Moved {
        /// Which old files are there after a round with the player so.
        async fn after(&self, now: Now) -> Vec<&'static str> {
            *self.now.lock().unwrap() = now;
            self.svc.let_old_files_go(&ACTING).await;
            ["1", "2"].into_iter().filter(|t| self.inc.join(format!("A/{t}.flac")).exists()).collect()
        }

        /// The first track, as Cratarr's own player names it.
        fn song(&self) -> String {
            cratarr_rules::ids::song(self.svc.lib.catalogue().track_of(FolderKey::of_row(0), "B/1.flac").unwrap())
        }

        /// The player has been quiet for this long.
        fn quiet_for(&self, secs: i64) {
            let mut quiet = self.svc.old_files.quiet.lock().unwrap();
            assert!(!quiet.is_empty(), "a quiet player is remembered");
            quiet.values_mut().for_each(|since| *since -= secs);
        }

        fn whole(&self) -> bool {
            ["1", "2"].iter().all(|t| std::fs::read(self.music.join(format!("B/{t}.flac"))).is_ok_and(|b| b == format!("sound {t}").as_bytes()))
        }
    }

    /// Table 4 for Cratarr's own player: the file it plays waits to its track's end, the next track comes from the new files.
    #[tokio::test]
    async fn an_old_file_goes_once_its_track_has_ended() {
        let m = moved("old-own", "cratarr").await;
        assert_eq!(m.after(Now::Plays(m.song(), false)).await, ["1"]);
        assert_eq!(m.after(Now::Plays(m.song(), false)).await, ["1"], "however long");
        assert!(m.after(Now::Rests).await.is_empty());
        assert!(!m.inc.join("A").exists() && m.whole(), "its folder with the last, the new files as they were");
        assert!(m.svc.journal.old_files().unwrap().is_empty(), "every entry ended");
    }

    #[tokio::test]
    async fn a_paused_player_keeps_its_old_file_an_hour() {
        let m = moved("old-paused", "cratarr").await;
        assert_eq!(m.after(Now::Plays(m.song(), true)).await, ["1"]);
        m.quiet_for(3_500);
        assert_eq!(m.after(Now::Plays(m.song(), true)).await, ["1"]);
        assert_eq!(m.after(Now::Plays(m.song(), false)).await, ["1"], "it plays again");
        assert_eq!(m.after(Now::Plays(m.song(), true)).await, ["1"], "and is paused: an hour from now");
        m.quiet_for(3_600);
        assert!(m.after(Now::Plays(m.song(), true)).await.is_empty());
    }

    /// Another server's player goes on with the old items: the whole record waits, and an hour while its server is silent.
    #[tokio::test]
    async fn another_servers_player_keeps_all_of_its_records_old_files() {
        let m = moved("old-other", "jf").await;
        assert_eq!(m.after(Now::Plays("j-1".into(), false)).await, ["1", "2"]);
        assert_eq!(m.after(Now::Silent).await, ["1", "2"]);
        m.quiet_for(3_600);
        assert!(m.after(Now::Silent).await.is_empty());
        assert!(m.whole());
    }

    /// A server's item is linked by its file's place: the old one's names no track once the library has followed. What plays may
    /// be an old file, so none goes.
    #[tokio::test]
    async fn an_item_no_track_is_known_for_keeps_every_old_file() {
        let m = moved("old-unplaced", "jf").await;
        let c = m.svc.lib.catalogue();
        c.file().write_blocking(|tx| c.record_links(tx, "jf", "music", &[("j-1".into(), 1, "A/1.flac".into())], 2)).unwrap();
        assert_eq!(c.track_of_source("jf", "j-1"), None);
        assert_eq!(m.after(Now::Plays("j-1".into(), false)).await, ["1", "2"]);
        assert!(m.after(Now::Rests).await.is_empty());
    }

    /// Table 6: an Undo while the old files wait. The library goes back to them at once, and the new ones are the ones that wait.
    #[tokio::test]
    async fn an_undo_while_old_files_wait_goes_back_at_once() {
        let m = moved("old-undo", "cratarr").await;
        let c = m.svc.lib.catalogue();
        let id = m.svc.journal.old_files().unwrap()[0].event;
        let song = m.song();
        *m.now.lock().unwrap() = Now::Plays(song.clone(), false);
        m.svc.undo(&id.to_string(), &ACTING).await.unwrap();
        assert!(c.track_of(FolderKey::of_row(1), "A/1.flac").is_some() && c.track_of(FolderKey::of_row(0), "B/1.flac").is_none(), "the library went back");
        assert!(m.music.join("B/1.flac").exists() && !m.music.join("B/2.flac").exists(), "what plays waits, the other went");
        assert_eq!(m.after(Now::Plays(song, false)).await, ["1", "2"]);
        assert_eq!(m.after(Now::Rests).await, ["1", "2"], "the old ones stay for good");
        assert!(!m.music.join("B").exists() && m.svc.journal.old_files().unwrap().is_empty());
    }

    /// Table 6: the music does go, so what waited goes with it, whoever plays it.
    #[tokio::test]
    async fn a_deleted_records_waiting_files_go_with_it() {
        let m = moved("old-deleted", "cratarr").await;
        *m.now.lock().unwrap() = Now::Plays(m.song(), false);
        m.svc.delete_listed("cratarr", copy_at("al-1", 0, &m.music.to_string_lossy(), "B"), &ACTING).await.unwrap();
        assert!(!m.music.join("B").exists() && !m.inc.join("A").exists());
        assert!(m.svc.journal.old_files().unwrap().is_empty());
    }

    /// Table 6: moved on while the first old files wait, those wait for the same track at its third place, and the second's beside them.
    #[tokio::test]
    async fn old_files_wait_on_when_their_record_moves_again() {
        let m = moved("old-again", "cratarr").await;
        let song = m.song();
        let moves = ["1", "2"].map(|t| TrackMove { track: None, from: (0, format!("B/{t}.flac")), to: (0, format!("C/{t}.flac")), was: None }).to_vec();
        let event = Event::AlbumAdopted {
            source: "cratarr".into(), album_id: "al-1".into(), title: "Zebra".into(), from_dir: (0, "B".into()), to_dir: (0, "C".into()),
            moves, release_group: None, converted: Vec::new(),
        };
        let stood = m.svc.stand(&Turn::for_tests(), 99, m.svc.steps(&event).unwrap(), ()).await.unwrap();
        m.svc.finish_adopt(&event, false, stood.waits).await;
        drop(stood);
        assert_eq!(m.after(Now::Plays(song, false)).await, ["1"], "the other's track is not played");
        assert!(m.music.join("B/1.flac").exists() && !m.music.join("B/2.flac").exists());
        assert!(m.after(Now::Rests).await.is_empty());
        assert!(!m.music.join("B").exists() && m.music.join("C/1.flac").exists() && m.music.join("C/2.flac").exists());
        assert!(m.svc.journal.old_files().unwrap().is_empty());
    }

    /// Table 6: a better copy takes the new files' place, which go to the trash. The old ones are no arrival meanwhile, and go after.
    #[tokio::test]
    async fn old_files_wait_on_when_their_record_is_replaced() {
        let m = moved("old-replaced", "cratarr").await;
        let (c, song) = (m.svc.lib.catalogue(), m.song());
        ["1", "2"].iter().for_each(|t| put(&m.inc, &format!("N/{t}.flac"), format!("better {t}").as_bytes()));
        c.walk_all();
        c.pretend_read_for_tests();
        c.file().write_blocking(|tx| c.identify(tx)).unwrap();
        let track = |t: &str| c.track_of(FolderKey::of_row(0), &format!("B/{t}.flac"));
        let step = |t: &str, from: (i64, String), to: String| TrackMove { track: track(t), from, to: (0, to), was: None };
        let event = Event::AlbumReplaced {
            source: "cratarr".into(), album_id: "al-1".into(), title: "Zebra".into(), from_dir: (1, "N".into()), to_dir: (0, "B".into()),
            moves: ["1", "2"].map(|t| step(t, (1, format!("N/{t}.flac")), format!("B/{t} better.flac"))).to_vec(),
            replaced: ["1", "2"].map(|t| step(t, (0, format!("B/{t}.flac")), format!(".cratarr-trash/9/B/{t}.flac"))).to_vec(),
            token: "9/B".into(), release_group: None, converted: Vec::new(),
        };
        m.svc.files.move_all(&Turn::for_tests(), &m.svc.steps(&event).unwrap()).unwrap();
        c.walk_all();
        assert!(!c.has_row(FolderKey::of_row(1), "A/1.flac"), "no arrival in between");
        m.svc.finish_replace(&event, false, false).await;
        assert!(m.after(Now::Plays(song, false)).await.contains(&"1"));
        assert!(m.after(Now::Rests).await.is_empty());
        assert!(m.music.join("B/1 better.flac").exists() && m.music.join(".cratarr-trash/9/B/1.flac").exists());
        assert!(m.svc.journal.old_files().unwrap().is_empty());
    }

    #[tokio::test]
    async fn every_player_is_waited_for() {
        let m = moved("old-every", "cratarr").await;
        let second = cratarr_rules::ids::song(m.svc.lib.catalogue().track_of(FolderKey::of_row(0), "B/2.flac").unwrap());
        assert_eq!(m.after(Now::Two(m.song(), second.clone())).await, ["1", "2"]);
        assert_eq!(m.after(Now::Two(second.clone(), second)).await, ["2"]);
    }

    /// Table 7, step 4: a new copy a power cut emptied is made again from its old file, which goes at the round after.
    #[tokio::test]
    async fn after_a_start_an_emptied_copy_is_made_again() {
        let mut m = moved("old-torn", "cratarr").await;
        let new = m.music.join("B/1.flac");
        let time = std::fs::metadata(&new).unwrap().modified().unwrap();
        std::fs::remove_file(&new).unwrap();
        std::fs::write(&new, b"").unwrap();
        std::fs::File::options().write(true).open(&new).unwrap().set_modified(time).unwrap();
        let files: Vec<OldFile> = m.svc.journal.old_files().unwrap().into_iter().map(|f| OldFile { copied: true, ..f }).collect();
        m.svc.journal.write_blocking(|tx| m.svc.journal.old_files_wait(tx, &files)).unwrap();
        m.svc.old_files = OldFiles::taken_up(&m.svc.journal, &m.svc.lib, &m.svc.files);
        assert_eq!(m.after(Now::Rests).await, ["1"], "the whole one went, the other's copy is made again");
        assert!(m.whole());
        assert!(m.after(Now::Rests).await.is_empty());
        assert!(m.whole());
    }

    /// One track known in Incoming's A, and the move that puts it in Music's B.
    async fn known(tag: &str) -> (IncomingService, [PathBuf; 2], Event, i64) {
        let (music, inc) = (folder(&format!("{tag}-music")), folder(&format!("{tag}-inc")));
        let svc = on_server(&music, &inc).await;
        super::super::testing::put(&inc, "A/1.flac", b"sound 1");
        let c = svc.lib.catalogue();
        c.walk_all();
        c.pretend_read_for_tests();
        c.file().write_blocking(|tx| c.identify(tx)).unwrap();
        let track = c.track_of(FolderKey::of_row(1), "A/1.flac").unwrap();
        let event = Event::AlbumAdopted {
            source: "cratarr".into(), album_id: "al-1".into(), title: "Zebra".into(), from_dir: (1, "A".into()), to_dir: (0, "B".into()),
            moves: vec![TrackMove { track: Some(track), from: (1, "A/1.flac".into()), to: (0, "B/1.flac".into()), was: None }],
            release_group: None, converted: Vec::new(),
        };
        (svc, [music, inc], event, track)
    }

    /// Table 5, step 2: the new files have their names and no row yet, and a reading makes none.
    #[tokio::test]
    async fn what_stands_before_the_library_follows_is_no_arrival() {
        let (svc, folders, event, track) = known("old-between").await;
        let c = svc.lib.catalogue();
        let stood = svc.stand(&Turn::for_tests(), 1, svc.steps(&event).unwrap(), ()).await.unwrap();
        assert!(stood.waits && folders[0].join("B/1.flac").is_file());
        c.walk_all();
        assert_eq!(c.status().unwrap().files, 1, "the one it was");
        svc.finish_adopt(&event, false, stood.waits).await;
        drop(stood);
        c.walk_all();
        assert_eq!((c.status().unwrap().files, c.track_of(FolderKey::of_row(0), "B/1.flac")), (1, Some(track)));
        assert!(svc.old_files.unfinished.read().unwrap().is_empty());
        folders.iter().for_each(|d| drop(std::fs::remove_dir_all(d)));
    }

    /// Table 7: the first reading after a stop in step 2 comes before the move is finished.
    #[tokio::test]
    async fn a_start_passes_over_a_move_it_has_still_to_finish() {
        let (mut svc, folders, event, track) = known("old-start-between").await;
        svc.journal.write_blocking(|tx| svc.journal.intend(tx, 1, &event, None)).unwrap();
        svc.files.stand(&Turn::for_tests(), &svc.steps(&event).unwrap()).unwrap();
        svc.old_files = OldFiles::taken_up(&svc.journal, &svc.lib, &svc.files);
        let c = svc.lib.catalogue();
        c.walk_all();
        assert_eq!(c.status().unwrap().files, 1, "the one it was");
        svc.catch_up().await;
        c.walk_all();
        assert_eq!((c.status().unwrap().files, c.track_of(FolderKey::of_row(0), "B/1.flac")), (1, Some(track)));
        assert!(!folders[1].join("A").exists() && svc.old_files.unfinished.read().unwrap().is_empty());
        folders.iter().for_each(|d| drop(std::fs::remove_dir_all(d)));
    }

    /// Table 5: what waits is no arrival, after a start too; a new download under its name is one, and never removed.
    #[tokio::test]
    async fn a_start_takes_the_list_up_and_an_arrival_ends_an_entry() {
        let m = moved("old-start", "cratarr").await;
        let c = m.svc.lib.catalogue();
        assert_eq!(c.status().unwrap().files, 2, "the new ones alone");
        c.set_waiting_files(Arc::new(|_, _, _, _| false));
        let again = OldFiles::taken_up(&m.svc.journal, &m.svc.lib, &m.svc.files);
        c.walk_all();
        assert_eq!(c.status().unwrap().files, 2, "a start: the same");
        drop(again);
        std::fs::remove_file(m.inc.join("A/1.flac")).unwrap();
        std::fs::write(m.inc.join("A/1.flac"), b"a new download").unwrap();
        c.walk_all();
        assert_eq!(c.status().unwrap().files, 3, "an arrival");
        assert_eq!(m.after(Now::Rests).await, ["1"], "it stays, the other goes");
        assert_eq!(std::fs::read(m.inc.join("A/1.flac")).unwrap(), b"a new download");
        assert!(m.svc.journal.old_files().unwrap().is_empty());
    }
}
