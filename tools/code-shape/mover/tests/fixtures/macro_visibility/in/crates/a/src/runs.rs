//! A run's entries, moving to b.

/// Its steps' own items, as written (`pub(super)`), through a macro.
macro_rules! step {
    ($(#[$m:meta])* pub(super) $($item:tt)*) => { $(#[$m])* pub(super) $($item)* };
}

step! {
    /// A run's entry.
    pub(super) struct Entry {
        pub(super) id: u32,
        pub(crate) run: u32,
    }
}

/// The first entry's id and run.
pub fn first() -> (u32, u32) {
    let e = Entry { id: 1, run: 2 };
    (e.id, e.run)
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_first_entry_is_one_of_two() {
        assert_eq!(super::first(), (1, 2));
    }
}
