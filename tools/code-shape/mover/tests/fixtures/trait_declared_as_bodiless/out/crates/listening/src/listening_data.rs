//! Listening's methods on the user data, as an extension trait the move made.
use fix_store::userdata::UserData;

/// What listening asks of the user data.
pub trait ListeningData {
    /// The name's length and the count: listening's.
    fn weight(&self) -> u32;

    /// The weight, doubled: listening's.
    fn doubled(&self) -> u32;

    /// The weight and `more`, for tests: listening's.
    #[cfg(test)]
    fn heavier(&self, more: u32) -> u32;
}

impl ListeningData for UserData {
    fn weight(&self) -> u32 {
        self.name.len() as u32 + self.count()
    }

    fn doubled(&self) -> u32 {
        self.weight() * 2
    }

    #[cfg(test)]
    fn heavier(&self, mut more: u32) -> u32 {
        more += self.weight();
        more
    }
}
