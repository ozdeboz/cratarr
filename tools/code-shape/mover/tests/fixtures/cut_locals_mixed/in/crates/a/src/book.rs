//! a's book.

/// The book's own row, read by the function that goes.
struct Row {
    n: u32,
}

/// Kept in a: reads a row of its own.
pub fn kept() -> u32 {
    struct Row {
        n: u32,
    }
    let row = Row { n: 1 };
    row.n
}

/// Goes: reads the book's row.
pub fn gone() -> u32 {
    let row = Row { n: 2 };
    row.n
}
