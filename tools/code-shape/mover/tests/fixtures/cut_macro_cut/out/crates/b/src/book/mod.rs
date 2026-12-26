//! a's book.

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
