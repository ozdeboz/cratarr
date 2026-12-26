//! Crate d.

/// What is brought in whole.
pub mod prelude {
    /// What is read of a count.
    pub trait Read {
        /// It, read.
        fn read(&self) -> u32;
    }

    impl Read for u32 {
        fn read(&self) -> u32 {
            *self + 1
        }
    }
}
