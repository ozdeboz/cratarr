//! a's utilities.

/// The columns read.
pub const COLUMNS: &str = "one, two";

/// The columns' count, kept in a.
pub fn keep() -> u32 {
    COLUMNS.split(", ").count() as u32
}
