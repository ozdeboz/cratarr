//! a's utilities.

/// One, kept in a.
pub fn keep() -> u32 {
    1
}

/// Three, kept in a.
pub const THREE: u32 = 3;

/// What a's utilities lend by another path.
pub mod lent {
    pub use super::{THREE, keep};

    /// What a's tests read of it.
    #[cfg(test)]
    pub mod testing {
        /// Every value lent.
        pub fn all() -> Vec<u32> {
            vec![super::THREE, super::keep()]
        }
    }
}

/// Two, going to b.
pub fn go() -> u32 {
    2
}
