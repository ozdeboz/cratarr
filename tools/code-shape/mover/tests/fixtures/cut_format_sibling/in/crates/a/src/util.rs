//! a's utilities.

/// The columns read.
const COLUMNS: &str = "one, two";

/// The columns' count, kept in a.
pub fn keep() -> u32 {
    COLUMNS.split(", ").count() as u32
}

/// The query, going to b: the columns named in its format string alone.
pub fn go() -> String {
    format!("select {COLUMNS}")
}
