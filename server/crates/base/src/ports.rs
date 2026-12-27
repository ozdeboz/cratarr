//! Ports (decision 0011): the outside things a feature acts on, as traits, so the services can be tested with fakes.
//! The media server's port is `source::Source` (decision 0005); the playlist files are `playlists::Store`.

use std::path::Path;

use anyhow::Result;

use cratarr_core::source::Fut;

use crate::turn::Turn;

/// Files on disk. Blocking: call from `spawn_blocking`. What changes a library's files asks for the one turn over them
/// (`crate::turn`); what only looks (`can_write`, `shares`) does not.
pub trait Files: Send + Sync {
    /// Move `rel` (an album folder or file) into the trash inside `folder`: a rename on the same file system, never a
    /// copy. Returns the token that restores it.
    fn trash(&self, turn: &Turn, folder: &Path, rel: &str, now_epoch: i64) -> Result<String>;
    /// Put a trashed item back where it was. Returns where that is.
    fn restore(&self, turn: &Turn, folder: &Path, token: &str) -> Result<String>;
    /// Empty what has been in the trash inside `folder` longer than `keep_days`. Returns how many went.
    fn purge(&self, turn: &Turn, folder: &Path, now_epoch: i64, keep_days: u32) -> Result<usize>;
    /// Whether Cratarr can create and remove a file in `folder` (decision 0010).
    fn can_write(&self, folder: &Path) -> bool;
    /// What Cratarr may do in `folder`, each right its own answer (SCENARIOS-WR K11), for an offer or an action (`Use`: an offer
    /// takes a fresh no as it is, an action tests it again, WR8, WR11). The disk asks the one owner (WR1); a port that answers
    /// `can_write` alone answers both rights by it.
    fn rights(&self, folder: &Path, use_: cratarr_domain::writability::Use) -> cratarr_domain::writability::Rights {
        use cratarr_domain::writability::{Answer, Rights};
        let _ = use_;
        if self.can_write(folder) { Rights::both(Answer::Yes) } else { Rights::both(Answer::No("cannot create a file here".into())) }
    }
    /// Move files between Cratarr's folders, all or none, nothing overwritten (Keep and Replace, decision 0013).
    fn move_all(&self, turn: &Turn, plan: &[crate::moves::Step]) -> Result<()>;
    /// Undo `move_all`.
    fn move_back(&self, turn: &Turn, plan: &[crate::moves::Step]) -> Result<()>;
    /// Take away what a `move_all` stopped before any file arrived left at its targets.
    fn clear_parts(&self, turn: &Turn, plan: &[crate::moves::Step]);
    /// Copy files between Cratarr's folders, all or none, nothing overwritten, safe to repeat (Copy to, C38): which copies share
    /// the original's blocks, in the plan's order.
    fn copy_all(&self, turn: &Turn, plan: &[crate::moves::Step]) -> Result<Vec<bool>>;
    /// `copy_all`, `told` how many of its files are there as each lands (RN's TU2). Where a port copies all at once: told at its end.
    fn copy_all_told(&self, turn: &Turn, plan: &[crate::moves::Step], told: &dyn Fn(usize)) -> Result<Vec<bool>> {
        let shared = self.copy_all(turn, plan)?;
        told(plan.len());
        Ok(shared)
    }
    /// Whether a copy from folder `from` into folder `to` shares its blocks: tried once, and kept. Read below the disk floor, where a
    /// Want's copy is made only if it takes no new space (AL03.1).
    fn shares(&self, from: &Path, to: &Path) -> bool;
    /// The plan's new files all standing, the old ones left where they are (CPY-8): each old file as it was, none where it is gone.
    /// Finishes one a stop cut short. A port that cannot moves them, so none is left to wait.
    fn stand(&self, turn: &Turn, plan: &[crate::moves::Step]) -> Result<Vec<Option<crate::moves::Was>>> {
        self.move_all(turn, plan)?;
        Ok(vec![None; plan.len()])
    }
    /// An old file `stand` left goes, if it is still the one that was moved; `look`: its new one is held against it first.
    fn let_go(&self, _turn: &Turn, _step: &crate::moves::Step, _was: &crate::moves::Was, _look: bool) -> Result<crate::moves::LetGo> {
        Ok(crate::moves::LetGo::Kept)
    }
    /// Whether an old file `stand` left still waits: no other file has its name.
    fn still_waits(&self, _step: &crate::moves::Step, _was: &crate::moves::Was) -> bool {
        false
    }
    /// A plan `stand` could not finish, as another file is in its way, taken back whole: the name that file has, from its folder.
    /// None where that is not what keeps it, or a port does not say; then nothing is touched.
    fn back_off(&self, _turn: &Turn, _plan: &[crate::moves::Step]) -> Result<Option<String>> {
        Ok(None)
    }
    /// How many bytes are missing on the disks the plan's files go to, where the plan does not fit (CPY-8): asked before a move is
    /// begun. None where it fits, or a port does not say.
    fn missing(&self, _plan: &[crate::moves::Step]) -> Option<u64> {
        None
    }
    /// As `missing`, for a plan of copies (`copy_all`): one that stays on its disk takes room too, unless it shares its original's
    /// blocks there.
    fn missing_for_copies(&self, _plan: &[crate::moves::Step]) -> Option<u64> {
        None
    }
}

/// A write's outcome, its failure told to the one owner (SCENARIOS-WR WR14, WR9): where the disk refused it, the folders `blamed`
/// names turn No at once, so the next offer hides what needs them; the turn has rolled the write back already. Every write of a
/// library's files passes here, so no caller marks a folder of its own.
pub fn blame<T>(outcome: Result<T>, wrote: cratarr_domain::writability::Wrote, from: &[&Path], to: &[&Path]) -> Result<T> {
    if let Err(e) = &outcome {
        let kind = e.chain().find_map(|c| c.downcast_ref::<std::io::Error>()).map(std::io::Error::kind);
        let (source, target) = cratarr_domain::writability::blamed(wrote, kind);
        let mut folders: Vec<&Path> = from.iter().filter(|_| source).chain(to.iter().filter(|_| target)).copied().collect();
        folders.sort();
        folders.dedup();
        let why = format!("{e:#}");
        for folder in folders {
            cratarr_core::writability::owner().failed(folder, &why);
        }
    }
    outcome
}

/// A plan's source folders and target folders (its libraries'), for `blame`.
pub fn folders_of(plan: &[crate::moves::Step]) -> (Vec<&Path>, Vec<&Path>) {
    (plan.iter().map(|s| s.from.0.as_path()).collect(), plan.iter().map(|s| s.to.0.as_path()).collect())
}

/// Where new music comes from (Lidarr). Best effort: an action Cratarr takes stands when this fails. A read and a
/// write, so a caller can record what it will change before changing it (plan, then act: a retry after a crash
/// re-applies the recorded plan instead of reading a state it already changed).
pub trait Acquisition: Send + Sync {
    /// What is being fetched now for this MusicBrainz release group (empty when nothing is).
    fn fetching<'a>(&'a self, release_group: &'a str) -> Fut<'a, Vec<i64>>;
    /// Fetch, or stop fetching, these. Safe to repeat.
    fn set_fetching<'a>(&'a self, ids: &'a [i64], on: bool) -> Fut<'a, ()>;
}

impl Acquisition for cratarr_fetchers::lidarr::Lidarr {
    fn fetching<'a>(&'a self, release_group: &'a str) -> Fut<'a, Vec<i64>> {
        Box::pin(self.monitored(release_group))
    }

    fn set_fetching<'a>(&'a self, ids: &'a [i64], on: bool) -> Fut<'a, ()> {
        Box::pin(self.set_monitored(ids, on))
    }
}

/// What carries out an approved request (decision 0070): Lidarr first; slskd directly, say, could take its place without
/// the requests, their queue or their statuses changing. An album is named by its MusicBrainz release group where known.
pub trait Fetcher: Send + Sync {
    /// Fetch this album into Incoming. What was done, in words, and its release group. `credited`: its record's credited artists,
    /// each by its one name, a fetcher's search may try after the whole credit (F54.4 (5)).
    fn want<'a>(&'a self, release_group: Option<&'a str>, artist: &'a str, credited: &'a [String], album: &'a str) -> Fut<'a, cratarr_fetchers::lidarr::Handed>;
    /// How far it is with each of these albums, all asked at once (the Requests page shows many).
    fn statuses<'a>(&'a self, release_groups: &'a [String]) -> Fut<'a, std::collections::HashMap<String, cratarr_fetchers::lidarr::Progress>>;
    /// Stop fetching it (what is there already stays).
    fn cancel<'a>(&'a self, release_group: &'a str) -> Fut<'a, ()>;
    /// A deleted copy lying in `folder` (`Artist/Album (Year)`), as its history has it (U5, T9): whether it imported there, and the
    /// grab of the album's newest import marked failed where that import went there, so that release is not taken again and another
    /// is looked for.
    fn fail_grab<'a>(&'a self, release_group: &'a str, folder: &'a str) -> Fut<'a, cratarr_fetchers::lidarr::Imported>;
}

/// Lidarr as the fetcher: Want with the profiles and root folder chosen on its page in Connections.
pub struct LidarrFetcher {
    pub lidarr: cratarr_fetchers::lidarr::Lidarr,
    pub with: cratarr_fetchers::lidarr::AddWith,
}

impl Fetcher for LidarrFetcher {
    fn want<'a>(&'a self, release_group: Option<&'a str>, artist: &'a str, credited: &'a [String], album: &'a str) -> Fut<'a, cratarr_fetchers::lidarr::Handed> {
        Box::pin(self.lidarr.want(&self.with, release_group, artist, credited, album))
    }

    fn statuses<'a>(&'a self, release_groups: &'a [String]) -> Fut<'a, std::collections::HashMap<String, cratarr_fetchers::lidarr::Progress>> {
        Box::pin(self.lidarr.progress(release_groups))
    }

    fn cancel<'a>(&'a self, release_group: &'a str) -> Fut<'a, ()> {
        Box::pin(self.lidarr.unwant(release_group))
    }

    fn fail_grab<'a>(&'a self, release_group: &'a str, folder: &'a str) -> Fut<'a, cratarr_fetchers::lidarr::Imported> {
        Box::pin(self.lidarr.fail_grab(release_group, folder))
    }
}
