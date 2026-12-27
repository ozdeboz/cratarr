//! A move a stop cut short while it made its new files begins again at the start (docs/versions/0.20-new-files-first.md, table 7):
//! somebody asked for it, and no file has its new place yet. One whose folder is away waits for it. One that cannot begin again
//! ends, its record where it was, and Health says why. A Keep that converted is its queue's to begin again (`queue::run_job`), as its originals go back
//! first.

use cratarr_base::turn::Turn;
use cratarr_catalogue::catalogue_ext::{CatalogueFolders, CatalogueScan};
use cratarr_catalogue::catalogue_in_use::CatalogueInUse;
use cratarr_core::app::library::epoch_now;
use cratarr_domain::ids::FolderKey;
use cratarr_store::journal::{Entry, Event};

use super::{IncomingService, PLAYDATA_PLAN, PutBy};

/// How long Health says that a record was not moved, unless somebody acts on it before.
const SAID_SECS: i64 = 7 * 86_400;

/// Whether a move no file of which has its new place begins again here.
pub(super) fn begins(event: &Event) -> bool {
    matches!(event, Event::AlbumAdopted { converted, .. } if converted.is_empty())
}

/// What a move cut short comes to.
enum Now {
    /// Everything is as when it was asked: its files can be made.
    Goes,
    /// A folder of it is not there, or reads empty as a share not up yet does: asked again at the next round.
    Waits,
    /// It cannot be done any more, and why.
    Ends(String),
}

impl IncomingService {
    /// Whether the move of `entry`, none of whose files has its new place, goes on to make them all now. One that ends is given up
    /// in the journal here, and Health says so.
    pub(super) async fn begin_again(&self, turn: &Turn, entry: &Entry) -> bool {
        match self.now_of(turn, entry).await {
            Now::Goes => {
                tracing::info!("began the move of {} again, cut short by a stop", entry.event.album().0);
                true
            }
            Now::Waits => false,
            Now::Ends(why) => {
                self.end_move(entry, &why);
                false
            }
        }
    }

    /// The moves given up in the last week, each with why: what Health says of them. Blocking.
    pub fn moves_given_up(&self) -> anyhow::Result<Vec<(Entry, String)>> {
        self.journal.given_up(epoch_now() - SAID_SECS)
    }

    /// The move of `entry` is over with its record where it was.
    pub(super) fn end_move(&self, entry: &Entry, why: &str) {
        tracing::warn!("{} was not moved: {why}", entry.event.album().0);
        self.old_files.followed(&entry.event);
        if let Err(e) = self.journal.write_blocking(|tx| self.journal.gave_up(tx, entry.id, epoch_now(), why)) {
            tracing::warn!("journal: {e:#}");
        }
        self.lib.catalogue().poke();
    }

    /// The move of `entry` could not be finished, by `e`. `begun`: again just now, so none of its files stands and it is over, as
    /// where it was asked for (`keep_moving`). One stopped further on is over where another file is in its way by now, its new files
    /// taken back; else it is tried again at the next round.
    pub(super) async fn not_finished(&self, turn: &Turn, entry: &Entry, begun: bool, e: &anyhow::Error) {
        if begun {
            return self.end_move(entry, &format!("{e:#}"));
        }
        if let Some(steps) = self.steps(&entry.event).filter(|_| begins(&entry.event)) {
            let (files, turn) = (self.files.clone(), turn.clone());
            match cratarr_core::run::spawn_blocking(move || files.back_off(&turn, &steps)).await.map_err(anyhow::Error::from).and_then(|r| r) {
                Ok(Some(way)) => return self.end_move(entry, &format!("another file is at {way} by now")),
                Ok(None) => {}
                Err(e) => tracing::warn!("could not take a move back: {e:#}"),
            }
        }
        tracing::warn!("could not finish keeping {}: {e:#}", entry.event.album().0);
    }

    /// Asked as when it was begun: its files there, the right to write, the room. What the stop left half made goes first, as it
    /// takes room.
    async fn now_of(&self, turn: &Turn, entry: &Entry) -> Now {
        let Event::AlbumAdopted { album_id, from_dir, to_dir, moves, .. } = &entry.event else { return Now::Waits };
        let from = FolderKey::of_row(from_dir.0);
        let folders = self.lib.catalogue().folders();
        let roots = (folders.get(from).cloned(), folders.get(FolderKey::of_row(to_dir.0)).cloned());
        let (Some(steps), (Some(from_root), Some(to_root))) = (self.steps(&entry.event), roots) else {
            return Now::Ends("a folder of it is not in use any more".into());
        };
        let (files, turn, plan) = (self.files.clone(), turn.clone(), steps.clone());
        let (cat, keys) = (self.lib.catalogue(), [from, FolderKey::of_row(to_dir.0)]);
        let looked = cratarr_core::run::spawn_blocking(move || {
            for key in keys {
                match cat.reads_empty(key) {
                    Ok(false) => {}
                    Ok(true) => return Now::Waits,
                    Err(e) => {
                        tracing::warn!("could not ask whether a library is there: {e:#}");
                        return Now::Waits;
                    }
                }
            }
            files.clear_parts(&turn, &plan);
            match plan.iter().find(|s| !s.from.0.join(&s.from.1).is_file()) {
                Some(s) => Now::Ends(format!("{} is not there any more", s.from.1)),
                None => Now::Goes,
            }
        });
        match looked.await {
            Ok(Now::Goes) => {}
            Ok(other) => return other,
            Err(e) => return Now::Ends(e.to_string()),
        }
        for asked in [self.writes_in(&from_root).await, self.writes_in(&to_root).await, self.fits(&steps, PutBy::Moves, &to_root).await] {
            if let Err(e) = asked {
                return Now::Ends(e.to_string());
            }
        }
        // The two steps between the intent and the first file, which the stop may have come before; each safe to repeat.
        if self.journal.result(entry.id, PLAYDATA_PLAN).ok().flatten().is_none() {
            let play = self.play_before_keep(from, moves).await;
            if let Err(e) = self.keep_play_plan(entry.id, epoch_now(), &play).await {
                tracing::warn!("journal: {e:#}");
            }
        }
        self.place(album_id, (from, from_dir.1.clone()), to_dir.0, &to_dir.1).await;
        Now::Goes
    }
}
