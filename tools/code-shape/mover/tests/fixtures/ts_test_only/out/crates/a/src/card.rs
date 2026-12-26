//! What stays: a card the page shows, carrying the mode that goes to n; its tests write it.

/// A card the page shows: its tests write it.
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct Card {
    pub mode: fix_n::mode::Mode,
}

/// A card on.
pub fn on() -> Card {
    Card { mode: fix_n::mode::Mode::On }
}
