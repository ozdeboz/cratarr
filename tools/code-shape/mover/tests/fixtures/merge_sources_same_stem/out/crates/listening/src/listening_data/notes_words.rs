//! What the trait's methods from `store`'s `userdata::notes::words` read of their own file, as it held it.

/// A name's first letter, its spaces around it left out.
pub(super) fn tidy(name: &str) -> String {
    name.trim().chars().take(1).collect()
}
