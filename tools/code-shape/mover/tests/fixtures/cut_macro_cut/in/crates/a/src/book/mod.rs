//! a's book.

/// Kept in a.
pub fn kept() -> u32 {
    1
}

/// To b.
pub fn going() -> u32 {
    2
}

/// The shelf's test, as text: a row's count is one.
macro_rules! counted_once {
    ($row:literal) => {
        concat!($row, ".count = 1")
    };
}

/// The shelf.
pub mod shelf;
