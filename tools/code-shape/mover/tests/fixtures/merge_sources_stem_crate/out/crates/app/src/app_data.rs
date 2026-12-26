//! App's methods on the user data, as an extension trait the move made.
use fix_store::userdata::UserData;

/// What app asks of the user data.
pub trait AppData {
    /// The name, said loud: the app's.
    fn loud(&self) -> String;
}

impl AppData for UserData {
    fn loud(&self) -> String {
        self.name.to_uppercase()
    }
}
