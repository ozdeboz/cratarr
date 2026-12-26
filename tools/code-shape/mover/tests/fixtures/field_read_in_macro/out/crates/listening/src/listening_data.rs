//! Listening's methods on the user data, as an extension trait the move made.
use fix_store::userdata::UserData;

/// What listening asks of the user data.
pub trait ListeningData {
    /// The name's length and the count: listening's.
    fn weight(&self) -> u32;

    /// The weight, doubled: listening's.
    fn doubled(&self) -> u32;
}

impl ListeningData for UserData {
    fn weight(&self) -> u32 {
        self.name.len() as u32 + self.count()
    }

    fn doubled(&self) -> u32 {
        let other: &UserData = self;
        other.weight() + other.count()
    }
}

/// The count and one more, through a shared hold: listening's.
pub fn counted(ud: &std::sync::Arc<UserData>) -> u32 {
    ud.count() + 1
}

/// The count and one more, listed inside a macro's call: listening's.
pub fn listed(ud: &std::sync::Arc<UserData>) -> Vec<u32> {
    vec![ud.count() + 1]
}
