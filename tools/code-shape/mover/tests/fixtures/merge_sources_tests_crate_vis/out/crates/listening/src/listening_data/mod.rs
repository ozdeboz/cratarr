//! Listening's methods on the user data, as an extension trait the move made.
use fix_store::userdata::UserData;

mod userdata;
/// What listening asks of the user data.
pub trait ListeningData {
    /// The name's length and the count: listening's.
    fn weight(&self) -> u32;

    /// The weight, doubled: listening's.
    fn doubled(&self) -> u32;

    /// The count, tripled: listening's.
    fn tripled(&self) -> u32;

    /// The name, shouted with its count and its weight: listening's.
    fn shouted(&self) -> String;
}

impl ListeningData for UserData {
    fn weight(&self) -> u32 {
        userdata::tidy(&self.name) + self.count()
    }

    fn doubled(&self) -> u32 {
        self.weight() * 2
    }

    fn tripled(&self) -> u32 {
        self.count() * 3
    }

    fn shouted(&self) -> String {
        self.name.trim().to_uppercase() + userdata::MARK + &(self.count() + self.weight()).to_string() + userdata::MARK
    }
}

#[cfg(any(test, feature = "test-utils"))]
mod tests;

/// Test support of the trait's sources, beside their tests: as each source named its own.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    pub use super::tests::counts_testing::*;
    #[allow(unused_imports, reason = "its crate's tests read it; the test helpers' build alone reads none")]
    pub(crate) use super::tests::words_testing::*;
}
