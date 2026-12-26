//! What the trait's methods from `store`'s `userdata::served` read of their own file, as it held it.

/// A name, held.
pub fn held_of(name: &str) -> String {
    format!("{name} (held)")
}
