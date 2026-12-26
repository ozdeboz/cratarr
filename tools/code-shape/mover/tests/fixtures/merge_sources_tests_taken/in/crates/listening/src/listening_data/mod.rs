//! What listening reads of the user data.
pub mod tests;
use fix_store::userdata::UserData;

/// What listening asks of the user data.
pub trait ListeningData {
    /// Whether listening is ready for it.
    fn ready(&self) -> bool;
}

impl ListeningData for UserData {
    fn ready(&self) -> bool {
        true
    }
}
