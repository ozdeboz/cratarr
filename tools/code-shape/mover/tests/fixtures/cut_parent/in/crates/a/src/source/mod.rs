//! a's sources.
pub mod feed;

/// Kept in a.
pub fn kept() -> u32 {
    1
}

/// Goes to b, with the feed.
pub fn gone() -> u32 {
    feed::read() + 1
}
