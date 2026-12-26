//! Crate e.

/// What is brought in whole.
pub mod prelude {
    /// What is spun of a count.
    pub trait Spun {
        /// It, spun.
        fn spun(&self) -> u32;
    }

    impl Spun for u32 {
        fn spun(&self) -> u32 {
            *self + 1
        }
    }
}
