//! Crate d.
use fix_a::{keep, source};

/// a's number and the inner source's.
pub fn sum() -> u32 {
    keep::stay() + source::inner::number()
}

/// Both sources, through a use still read.
pub mod both {
    use fix_a::source;

    /// The kept source's number and the inner one's.
    pub fn sum() -> u32 {
        source::kept() + source::inner::number()
    }
}
