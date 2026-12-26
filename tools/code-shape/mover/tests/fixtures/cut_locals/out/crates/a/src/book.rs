//! a's book.

/// Kept in a: reads its own row.
pub fn kept() -> u32 {
    struct Row {
        n: u32,
    }
    let row = Row { n: 1 };
    row.n
}
