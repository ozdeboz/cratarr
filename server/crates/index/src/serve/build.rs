//! When the served library was built, and what the last look at it was made from: what a running server knows of its library's
//! builds, kept with the library (decision 0115 point 7). The top builds, and writes it here; a reader asks the library.

use std::sync::{Mutex, PoisonError, RwLock};

/// What a look at the library is made from: how many changes the catalogue had told (`Catalogue::told`), and the rules, the added dates
/// and what else a build reads, as one text.
pub type Inputs = (u64, String);

/// The builds of one library, since it opened.
pub struct Build {
    /// When the last one ended, epoch seconds (`getIndexes`' `lastModified`).
    ended: RwLock<i64>,
    /// When one last built something (a folder, or the whole library) for more than the words store's genres: what the crate facts
    /// and the words read, as neither a build of no folder (issue #12) nor one for those genres changes anything of them.
    facts_changed: RwLock<i64>,
    /// How many were for the words store's genres alone.
    for_genres: std::sync::atomic::AtomicU64,
    /// Told each time the library is built (its time): views kept from the built-in source can read it again.
    told: tokio::sync::watch::Sender<i64>,
    /// What the last look was made from. The same again: no need to look at the catalogue.
    looked: Mutex<Option<Inputs>>,
}

impl Build {
    /// A library opened at `now`: as built then, as what it was kept from may be newer.
    pub(super) fn opened(now: i64) -> Self {
        Build { ended: RwLock::new(now), facts_changed: RwLock::new(now), for_genres: Default::default(), told: tokio::sync::watch::channel(0).0, looked: Mutex::default() }
    }

    /// When the last build ended.
    pub fn ended(&self) -> i64 {
        *self.ended.read().unwrap_or_else(PoisonError::into_inner)
    }

    /// When a build last built something the crates' facts and the words read: a build of no folder leaves it, and so does one for
    /// the words store's genres alone.
    pub fn facts_changed(&self) -> i64 {
        *self.facts_changed.read().unwrap_or_else(PoisonError::into_inner)
    }

    /// How many builds were for the words store's genres alone: the crates' facts, whose build handed them, read no other thing anew.
    pub fn for_genres(&self) -> u64 {
        self.for_genres.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Changes each time the library is built (to the time it was): for views kept from the built-in source.
    pub fn subscribe(&self) -> tokio::sync::watch::Receiver<i64> {
        self.told.subscribe()
    }

    /// A build ends, of the whole library or of `folders`: its time, past the build before even inside one second, as what was read
    /// between the two is kept by this, and would pass for read after both. A reading of the crates so kept stands for five minutes, and
    /// a device's rows with it. [`Build::facts_changed`] moves only where it built something (issue #12: empty passes rebuilt the crate
    /// facts back to back), and more moved than the genres the facts' own build gave (`genres_alone`; 2026-12-24: every new album's
    /// facts were built twice, the second time the same).
    pub fn end(&self, whole: bool, folders: usize, genres_alone: bool) -> i64 {
        let at = {
            let mut ended = self.ended.write().unwrap_or_else(PoisonError::into_inner);
            *ended = cratarr_core::now().max(*ended + 1);
            *ended
        };
        if genres_alone {
            self.for_genres.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
        if !genres_alone && (whole || folders > 0) {
            *self.facts_changed.write().unwrap_or_else(PoisonError::into_inner) = at;
        }
        at
    }

    /// The build that ended `at`, told to everyone who waits for one: after what follows a build has followed it.
    pub fn tell(&self, at: i64) {
        self.told.send_replace(at);
    }

    /// Whether the library was looked at since it opened.
    pub fn looked(&self) -> bool {
        self.looked.lock().unwrap_or_else(PoisonError::into_inner).is_some()
    }

    /// Whether the last look was made from `inputs`.
    pub fn looked_from(&self, inputs: &Inputs) -> bool {
        self.looked.lock().unwrap_or_else(PoisonError::into_inner).as_ref() == Some(inputs)
    }

    /// A look made from `inputs`, noted: what the one before was made from, for [`Build::look_undone`].
    pub fn look(&self, inputs: Inputs) -> Option<Inputs> {
        self.looked.lock().unwrap_or_else(PoisonError::into_inner).replace(inputs)
    }

    /// The note of the look made from `inputs` put back to `was` after its build failed (S4.14), unless a later look noted its own.
    pub fn look_undone(&self, inputs: &Inputs, was: Option<Inputs>) {
        let mut looked = self.looked.lock().unwrap_or_else(PoisonError::into_inner);
        if looked.as_ref() == Some(inputs) {
            *looked = was;
        }
    }

    /// Tests elsewhere: the time of the last build put at `at`, as two servers opened either side of a second's edge stand at one.
    #[cfg(any(test, feature = "test-utils"))]
    pub fn ended_for_tests(&self, at: i64) {
        *self.ended.write().unwrap_or_else(PoisonError::into_inner) = at;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_build_of_no_folder_ends_later_and_changes_nothing() {
        let b = Build::opened(1);
        let first = b.end(true, 0, false);
        assert_eq!((b.ended(), b.facts_changed()), (first, first), "the whole library");
        let empty = b.end(false, 0, false);
        assert!(empty > first, "past the one before, inside one second too");
        assert_eq!((b.ended(), b.facts_changed()), (empty, first), "a build of no folder");
        let two = b.end(false, 2, false);
        assert_eq!((b.ended(), b.facts_changed()), (two, two), "two folders");
        let genres = b.end(false, 1, true);
        assert_eq!((b.ended(), b.facts_changed(), b.for_genres()), (genres, two, 1), "for the words' genres alone: nothing the facts read");
    }

    #[test]
    fn a_failed_builds_look_is_put_back_unless_a_later_one_was_made() {
        let b = Build::opened(1);
        let (one, two, three) = ((1, "a".to_string()), (2, "b".to_string()), (3, "c".to_string()));
        assert!(!b.looked() && !b.looked_from(&one));
        assert_eq!(b.look(one.clone()), None);
        let was = b.look(two.clone());
        assert_eq!(was.as_ref(), Some(&one));
        b.look_undone(&two, was.clone());
        assert!(b.looked() && b.looked_from(&one), "looked at again by the next check");
        b.look(three.clone());
        b.look_undone(&two, was);
        assert!(b.looked_from(&three), "a later look's own note stands");
    }
}
