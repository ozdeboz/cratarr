//! The folders.

/// A journal of moves.
pub struct Journal {
    /// How many it holds.
    count: u32,
}

impl Journal {
    /// A journal of `count` moves.
    pub fn of(count: u32) -> Journal {
        Journal { count }
    }

    /// Its reading: the count.
    #[cfg(not(any(test, feature = "test-utils")))]
    pub(crate) fn reader(&self) -> u32 {
        self.count
    }

    /// As above, doubled where a test reads it.
    #[cfg(any(test, feature = "test-utils"))]
    pub(crate) fn reader(&self) -> u32 {
        self.count * 2
    }
}
