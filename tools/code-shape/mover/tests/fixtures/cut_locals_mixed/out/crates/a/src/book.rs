//! a's book.

/// Kept in a: reads a row of its own.
pub fn kept() -> u32 {
    struct Row {
        n: u32,
    }
    let row = Row { n: 1 };
    row.n
}
