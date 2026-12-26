//! The moving file: the page's types it writes carry n's mark.

/// A card the page shows: its tests write it.
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Card {
    pub mark: fix_n::Mark,
}

/// A badge the tests of the crates above write too.
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
pub struct Badge {
    pub mark: fix_n::Mark,
}
