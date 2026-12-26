//! What the trait's methods from `store`'s `userdata::parts::served` read of their own file, as it held it.

/// A name held.
#[derive(Debug, PartialEq)]
pub struct Held {
    pub name: String,
}

/// A name, held.
pub fn held_of(name: &str) -> String {
    format!("{name} (held)")
}
