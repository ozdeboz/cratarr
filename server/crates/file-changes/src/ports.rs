//! Ports (decision 0011): the outside things a feature acts on, as traits, so the services can be tested with fakes.
//! The media server's port is `source::Source` (decision 0005); the playlist files are `playlists::Store`.

use std::path::Path;
use std::sync::Arc;

use anyhow::Result;

use cratarr_base::turn::Turn;
use cratarr_base::ports::Files;
use cratarr_base::ports::blame;
use cratarr_base::ports::folders_of;

/// The disk itself.
pub struct Disk;

impl Files for Disk {
    fn trash(&self, turn: &Turn, folder: &Path, rel: &str, now_epoch: i64) -> Result<String> {
        blame(crate::trash::trash(turn, folder, rel, now_epoch), cratarr_domain::writability::Wrote::Trash, &[folder], &[])
    }

    fn restore(&self, turn: &Turn, folder: &Path, token: &str) -> Result<String> {
        blame(crate::trash::restore(turn, folder, token), cratarr_domain::writability::Wrote::Trash, &[folder], &[])
    }

    fn purge(&self, turn: &Turn, folder: &Path, now_epoch: i64, keep_days: u32) -> Result<usize> {
        blame(crate::trash::purge(turn, folder, now_epoch, keep_days), cratarr_domain::writability::Wrote::Trash, &[folder], &[])
    }

    fn can_write(&self, folder: &Path) -> bool {
        let r = self.rights(folder, cratarr_domain::writability::Use::Act);
        r.create.is_yes() && r.remove.is_yes()
    }

    fn rights(&self, folder: &Path, use_: cratarr_domain::writability::Use) -> cratarr_domain::writability::Rights {
        cratarr_core::writability::owner().rights(folder, use_)
    }

    fn move_all(&self, turn: &Turn, plan: &[cratarr_base::moves::Step]) -> Result<()> {
        let (from, to) = folders_of(plan);
        blame(crate::moves::apply(turn, plan), cratarr_domain::writability::Wrote::Move, &from, &to)
    }

    fn move_back(&self, turn: &Turn, plan: &[cratarr_base::moves::Step]) -> Result<()> {
        let (from, to) = folders_of(plan);
        blame(crate::moves::revert(turn, plan), cratarr_domain::writability::Wrote::Move, &from, &to)
    }

    fn clear_parts(&self, turn: &Turn, plan: &[cratarr_base::moves::Step]) {
        crate::moves::clear_parts(turn, plan)
    }

    fn copy_all(&self, turn: &Turn, plan: &[cratarr_base::moves::Step]) -> Result<Vec<bool>> {
        let (from, to) = folders_of(plan);
        blame(crate::moves::copy(turn, plan), cratarr_domain::writability::Wrote::Copy, &from, &to)
    }

    fn copy_all_told(&self, turn: &Turn, plan: &[cratarr_base::moves::Step], told: &dyn Fn(usize)) -> Result<Vec<bool>> {
        let (from, to) = folders_of(plan);
        blame(crate::moves::copy_told(turn, plan, told), cratarr_domain::writability::Wrote::Copy, &from, &to)
    }

    fn shares(&self, from: &Path, to: &Path) -> bool {
        crate::moves::shares(from, to)
    }

    fn stand(&self, turn: &Turn, plan: &[cratarr_base::moves::Step]) -> Result<Vec<Option<cratarr_base::moves::Was>>> {
        let (from, to) = folders_of(plan);
        blame(crate::beside::stand(turn, plan), cratarr_domain::writability::Wrote::Copy, &from, &to)
    }

    fn let_go(&self, turn: &Turn, step: &cratarr_base::moves::Step, was: &cratarr_base::moves::Was, look: bool) -> Result<cratarr_base::moves::LetGo> {
        let (from, to) = folders_of(std::slice::from_ref(step));
        blame(crate::beside::let_go(turn, step, was, look), cratarr_domain::writability::Wrote::Move, &from, &to)
    }

    fn still_waits(&self, step: &cratarr_base::moves::Step, was: &cratarr_base::moves::Was) -> bool {
        crate::beside::still_waits(step, was)
    }

    fn back_off(&self, turn: &Turn, plan: &[cratarr_base::moves::Step]) -> Result<Option<String>> {
        let (from, to) = folders_of(plan);
        blame(crate::beside::back_off(turn, plan), cratarr_domain::writability::Wrote::Move, &from, &to)
    }

    fn missing(&self, plan: &[cratarr_base::moves::Step]) -> Option<u64> {
        // A file that is not there is the move's own to say.
        crate::beside::missing(plan, crate::moves::renames, cratarr_base::folders::free).ok().flatten()
    }

    fn missing_for_copies(&self, plan: &[cratarr_base::moves::Step]) -> Option<u64> {
        crate::beside::missing(plan, crate::moves::shares, cratarr_base::folders::free).ok().flatten()
    }
}

/// The real adapters, as the services hold them.
pub fn disk() -> Arc<dyn Files> {
    Arc::new(Disk)
}

/// A test's answer to a plan of the disk's.
#[cfg(any(test, feature = "test-utils"))]
type Does<R> = Box<dyn Fn(&Turn, &[cratarr_base::moves::Step]) -> Result<R> + Send + Sync>;
/// And to whether a plan fits.
#[cfg(any(test, feature = "test-utils"))]
type Fits = Box<dyn Fn(&[cratarr_base::moves::Step]) -> Option<u64> + Send + Sync>;

/// Tests: files as the disk has them, but what a test sets of it (`DiskWith { move_all: …, ..Default::default() }`): a disk that goes
/// away midway, a folder not written to, too little room. It moves where the disk itself lets the old files stand (`Files::stand`'s
/// default), and a copy is told at its end (`copy_all_told`'s).
#[cfg(any(test, feature = "test-utils"))]
pub struct DiskWith {
    pub can_write: Box<dyn Fn(&Path) -> bool + Send + Sync>,
    pub move_all: Does<()>,
    pub copy_all: Does<Vec<bool>>,
    pub missing: Fits,
}

#[cfg(any(test, feature = "test-utils"))]
impl Default for DiskWith {
    fn default() -> Self {
        DiskWith {
            can_write: Box::new(|folder| Disk.can_write(folder)),
            move_all: Box::new(|turn, plan| Disk.move_all(turn, plan)),
            copy_all: Box::new(|turn, plan| Disk.copy_all(turn, plan)),
            missing: Box::new(|_| None),
        }
    }
}

#[cfg(any(test, feature = "test-utils"))]
impl Files for DiskWith {
    fn trash(&self, turn: &Turn, folder: &Path, rel: &str, now_epoch: i64) -> Result<String> {
        Disk.trash(turn, folder, rel, now_epoch)
    }

    fn restore(&self, turn: &Turn, folder: &Path, token: &str) -> Result<String> {
        Disk.restore(turn, folder, token)
    }

    fn purge(&self, turn: &Turn, folder: &Path, now_epoch: i64, keep_days: u32) -> Result<usize> {
        Disk.purge(turn, folder, now_epoch, keep_days)
    }

    fn can_write(&self, folder: &Path) -> bool {
        (self.can_write)(folder)
    }

    fn move_all(&self, turn: &Turn, plan: &[cratarr_base::moves::Step]) -> Result<()> {
        (self.move_all)(turn, plan)
    }

    fn move_back(&self, turn: &Turn, plan: &[cratarr_base::moves::Step]) -> Result<()> {
        Disk.move_back(turn, plan)
    }

    fn clear_parts(&self, turn: &Turn, plan: &[cratarr_base::moves::Step]) {
        Disk.clear_parts(turn, plan)
    }

    fn copy_all(&self, turn: &Turn, plan: &[cratarr_base::moves::Step]) -> Result<Vec<bool>> {
        (self.copy_all)(turn, plan)
    }

    fn shares(&self, from: &Path, to: &Path) -> bool {
        Disk.shares(from, to)
    }

    fn missing(&self, plan: &[cratarr_base::moves::Step]) -> Option<u64> {
        (self.missing)(plan)
    }

    fn missing_for_copies(&self, plan: &[cratarr_base::moves::Step]) -> Option<u64> {
        (self.missing)(plan)
    }
}
