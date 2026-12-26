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
}

/// The real adapters, as the services hold them.
pub fn disk() -> Arc<dyn Files> {
    Arc::new(Disk)
}

/// Tests elsewhere: files as the disk has them, but a Copy to's files copied by `copy` (a copy failing, every copy sharing its
/// original's blocks), and told at its end, as by a port that copies all at once (`copy_all_told`'s default).
#[cfg(any(test, feature = "test-utils"))]
pub struct CopiedBy<C> {
    inner: Arc<dyn Files>,
    copy: C,
}

#[cfg(any(test, feature = "test-utils"))]
impl<C: Fn(&Turn, &dyn Files, &[cratarr_base::moves::Step]) -> Result<Vec<bool>> + Send + Sync + 'static> CopiedBy<C> {
    /// The disk, its copies made by `copy`, given the turn, the disk and the plan.
    pub fn on_disk(copy: C) -> Arc<dyn Files> {
        Arc::new(Self { inner: disk(), copy })
    }
}

#[cfg(any(test, feature = "test-utils"))]
impl<C: Fn(&Turn, &dyn Files, &[cratarr_base::moves::Step]) -> Result<Vec<bool>> + Send + Sync> Files for CopiedBy<C> {
    fn trash(&self, turn: &Turn, folder: &Path, rel: &str, now_epoch: i64) -> Result<String> {
        self.inner.trash(turn, folder, rel, now_epoch)
    }

    fn restore(&self, turn: &Turn, folder: &Path, token: &str) -> Result<String> {
        self.inner.restore(turn, folder, token)
    }

    fn purge(&self, turn: &Turn, folder: &Path, now_epoch: i64, keep_days: u32) -> Result<usize> {
        self.inner.purge(turn, folder, now_epoch, keep_days)
    }

    fn can_write(&self, folder: &Path) -> bool {
        self.inner.can_write(folder)
    }

    fn move_all(&self, turn: &Turn, plan: &[cratarr_base::moves::Step]) -> Result<()> {
        self.inner.move_all(turn, plan)
    }

    fn move_back(&self, turn: &Turn, plan: &[cratarr_base::moves::Step]) -> Result<()> {
        self.inner.move_back(turn, plan)
    }

    fn clear_parts(&self, turn: &Turn, plan: &[cratarr_base::moves::Step]) {
        self.inner.clear_parts(turn, plan)
    }

    fn copy_all(&self, turn: &Turn, plan: &[cratarr_base::moves::Step]) -> Result<Vec<bool>> {
        (self.copy)(turn, self.inner.as_ref(), plan)
    }

    fn shares(&self, from: &Path, to: &Path) -> bool {
        self.inner.shares(from, to)
    }
}
