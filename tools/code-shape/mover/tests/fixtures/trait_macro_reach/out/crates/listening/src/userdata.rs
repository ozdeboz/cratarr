//! The user data.

/// A name, loud.
macro_rules! loud {
    ($s:expr) => {
        $s.to_uppercase()
    };
}
pub(crate) use loud;

/// A name, quiet: listening's.
pub fn quiet(name: &str) -> String {
    name.to_lowercase()
}
