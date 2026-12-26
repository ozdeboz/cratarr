//! The store of words.
use fix_a::words::store::Kind;

/// The library of words: goes to b.
pub struct Library {
    /// Its kinds.
    pub kinds: Vec<Kind>,
}
