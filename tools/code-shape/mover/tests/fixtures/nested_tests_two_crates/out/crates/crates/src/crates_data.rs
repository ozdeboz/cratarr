//! Crates's methods on the user data, as an extension trait the move made.
use fix_store::userdata::UserData;

/// What crates asks of the user data.
pub trait CratesData {
    /// Whether it is left out, unnamed: crates'.
    fn excluded(&self) -> bool;
}

impl CratesData for UserData {
    fn excluded(&self) -> bool {
        self.name.is_empty()
    }
}

#[cfg(test)]
#[path = "crates_data_tests.rs"]
mod crates_data_tests;
