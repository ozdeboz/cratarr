//! a's book.

/// Kept in a: reads its own row.
pub fn kept() -> u32 {
    struct Row {
        n: u32,
    }
    let row = Row { n: 1 };
    row.n
}

/// Goes: reads its own row of the same name, up to its limit.
pub fn gone() -> u32 {
    const LIMIT: u32 = 2;
    struct Row {
        n: u32,
    }
    let row = Row { n: LIMIT };
    row.n
}
