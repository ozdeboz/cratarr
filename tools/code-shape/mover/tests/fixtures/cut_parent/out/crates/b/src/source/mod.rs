//! a's sources.

pub mod feed;
/// Goes to b, with the feed.
pub fn gone() -> u32 {
    feed::read() + 1
}
