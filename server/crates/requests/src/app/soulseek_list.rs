//! Soulseek's list as its server keeps it (`soulseek.json` in the data folder; R24, N4): the file and what was read from it, one
//! lock over both. A part of its own, made by the top before Soulseek's fetching, which changes it: what else reads the list (what
//! keeps a record not had from being forgotten, RT01) reads this same one.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use cratarr_core::run::clock::Clock;

use super::soulseek::{Kept, folders_named_once, now};

/// Soulseek's list of one server, read from its file at its first use, never at its making.
pub struct SoulseekList {
    /// Where it is kept: the data folder's `soulseek.json` (none without a data folder: the list in memory alone).
    file: Option<PathBuf>,
    /// Its App's clock, where a test gave one (PRF-1): the time an unreadable list is set aside under.
    clock: Option<Clock>,
    /// The list, read from `file` at its first use (R24, N4: an unreadable one set aside, `load`).
    list: Mutex<Option<Kept>>,
    /// Tests: how many times it was written (`keep_in`), since it was made (0.18.1: a read writes nothing).
    #[cfg(any(test, feature = "test-utils"))]
    writes: std::sync::atomic::AtomicUsize,
}

impl SoulseekList {
    /// The list kept in `data_dir` (none: in memory alone), its time `outside`'s clock where that has one.
    pub fn of(outside: &cratarr_outside::app::outside::Outside, data_dir: &Option<std::path::PathBuf>) -> Arc<Self> {
        Self::kept_in(data_dir.as_deref(), outside.clock())
    }

    /// The list kept in the data folder `data` (none: in memory alone), its time `clock`'s where one is given, else the store's.
    pub(super) fn kept_in(data: Option<&Path>, clock: Option<Clock>) -> Arc<Self> {
        Arc::new(Self {
            file: data.map(|d| d.join("soulseek.json")),
            clock,
            list: Mutex::new(None),
            #[cfg(any(test, feature = "test-utils"))]
            writes: Default::default(),
        })
    }

    /// Whether it is kept in a file: not without a data folder.
    pub(super) fn has_file(&self) -> bool {
        self.file.is_some()
    }

    /// The list as read from its file, at its first use.
    fn read(&self) -> Kept {
        self.file.as_deref().map(|p| load(p, self.clock.map_or_else(now, |c| c.now_secs()))).unwrap_or_default()
    }

    /// The list changed by `f`, and kept in its file.
    pub fn kept<T>(&self, f: impl FnOnce(&mut Kept) -> T) -> T {
        let mut g = self.list.lock().unwrap_or_else(|e| e.into_inner());
        let k = g.get_or_insert_with(|| self.read());
        let out = f(k);
        k.items.iter_mut().for_each(super::soulseek::Item::let_go_named);
        if let Some(p) = &self.file
            && keep_in(p, k)
        {
            self.wrote();
        }
        out
    }

    /// The list looked at, nothing written: what a schedule's question reads every few seconds (`schedule_follow`), so the file is
    /// written only where something changes.
    pub fn looked<T>(&self, f: impl FnOnce(&Kept) -> T) -> T {
        let mut g = self.list.lock().unwrap_or_else(|e| e.into_inner());
        f(g.get_or_insert_with(|| self.read()))
    }

    /// The records on it (RT01: a record not had is never forgotten while an item of it is there); an item 0.16 kept with no
    /// record yet (0) is left out: its request keeps its record. The list as read from its file at its first use, at the server's
    /// start or before (0.18's step asks ahead of Soulseek's `start`): it knows its file from its making, so no empty list is ever
    /// kept.
    pub fn item_records(&self) -> BTreeSet<i64> {
        self.looked(|k| k.items.iter().map(|i| i.record.record).filter(|record| *record != 0).collect())
    }

    /// Whether the queue could be neither read nor set aside at this start (`load`), so nothing is written to it: Health's
    /// "Soulseek's queue can't be kept" (P7). Not read yet: not.
    pub fn frozen(&self) -> bool {
        self.list.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|k| k.frozen)
    }

    /// Why it may lack items it had, where it may (P7): a copy that could not be read lies set aside in the data folder, this start's
    /// or an earlier one's, an empty list begun in its place; or it can be neither read nor set aside (`frozen`). None: it is whole.
    /// Read first, where nothing read it yet, as its read is what finds that out. Blocking.
    pub fn lacks(&self) -> Option<&'static str> {
        if self.looked(|k| k.frozen) {
            return Some("Soulseek's list, which keeps its records, can be neither read nor set aside");
        }
        let folder = self.file.as_deref()?.parent()?;
        (!queues_set_aside(folder).is_empty()).then_some("Soulseek's list, which keeps its records, lies set aside in the data folder")
    }

    /// It was written once more (`keep_in`): what a test counts.
    fn wrote(&self) {
        #[cfg(any(test, feature = "test-utils"))]
        self.writes.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }

    /// Tests: how many times it was written (`keep_in`), since it was made.
    #[cfg(any(test, feature = "test-utils"))]
    pub fn writes_for_tests(&self) -> usize {
        self.writes.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// Tests: the server stopped, what was read let go of: its next use reads the file again.
    #[cfg(any(test, feature = "test-utils"))]
    pub fn stopped_for_tests(&self) {
        *self.list.lock().unwrap() = None;
    }
}

/// The list written whole to `p` (through a part file), unless nothing may be written to it (`frozen`, R24) or nothing changed
/// since its last write. Whether it was written.
fn keep_in(p: &Path, k: &mut Kept) -> bool {
    if k.frozen {
        return false;
    }
    let Ok(b) = serde_json::to_vec(&*k) else { return false };
    // Nothing changed since its last write (0.18.1, the 2.9 MB list written every 4 s on production): nothing written.
    let mark = {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        b.hash(&mut h);
        (h.finish(), b.len())
    };
    if k.written == Some(mark) {
        return false;
    }
    let part = p.with_extension("json.part");
    if std::fs::write(&part, b).and_then(|_| std::fs::rename(&part, p)).is_err() {
        tracing::warn!(target: "soulseek", file = %p.display(), "the Soulseek queue could not be kept");
        return false;
    }
    k.written = Some(mark);
    true
}

/// The queue as the data folder keeps it (`soulseek.json`); none yet, an empty one (R24, N4). One that
/// cannot be read is set aside whole (`soulseek.json.unreadable-<time>`) and said in the log as an error, and on Health while the
/// file lies there (P7), never emptied; where it cannot be set aside either, nothing is written to it (`frozen`, on Health too).
pub(super) fn load(p: &Path, now: i64) -> Kept {
    let bytes = match std::fs::read(p) {
        Ok(bytes) => bytes,
        // A new queue.
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Kept::default(),
        Err(e) => return set_aside_unreadable(p, &format!("{e}"), now),
    };
    match serde_json::from_slice::<Kept>(&bytes) {
        Ok(mut k) => {
            folders_named_once(&mut k.items);
            k
        }
        Err(e) => set_aside_unreadable(p, &format!("{e}"), now),
    }
}

/// The queues set aside in the data folder `dir` (`set_aside_unreadable`), as the folder holds them now, at this start or an
/// earlier one: each file's name and when it was set aside (the time in its name; None where that was changed), the latest first.
/// Health's "Soulseek's queue was set aside" while any is there (P7, W7). Blocking.
pub fn queues_set_aside(dir: &Path) -> Vec<(String, Option<i64>)> {
    cratarr_store::data_file::set_aside_in(dir, "soulseek.json")
}

/// Tests elsewhere: a start's load of the queue at `p` (`load`): how many items it holds, and whether it froze.
#[cfg(any(test, feature = "test-utils"))]
pub fn load_for_tests(p: &Path) -> (usize, bool) {
    let k = load(p, now());
    (k.items.len(), k.frozen)
}

/// An unreadable queue set aside under its time (`load`), a new one begun in its place.
fn set_aside_unreadable(p: &Path, why: &str, now: i64) -> Kept {
    match cratarr_store::data_file::set_aside(p, now) {
        Ok(aside) => {
            tracing::error!(target: "soulseek", file = %p.display(), aside = %aside.display(), reason = why, "the Soulseek queue could not be read: set aside, a new one begun");
            Kept::default()
        }
        Err(e) => {
            tracing::error!(target: "soulseek", file = %p.display(), reason = why, error = %e, "the Soulseek queue could not be read nor set aside: nothing is written to it");
            Kept { frozen: true, ..Kept::default() }
        }
    }
}
