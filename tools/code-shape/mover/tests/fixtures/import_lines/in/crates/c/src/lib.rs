//! Crate c.

/// What is brought in whole.
pub mod prelude {
    /// What is shown of a count.
    pub trait Shown {
        /// It, shown.
        fn shown(&self) -> u32;
    }

    impl Shown for u32 {
        fn shown(&self) -> u32 {
            *self + 1
        }
    }
}
