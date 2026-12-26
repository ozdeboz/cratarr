//! a's address book.

/// Kept in a.
pub fn kept() -> u32 {
    1
}

/// The platform's own reading, built where no index looked.
#[cfg(any())]
mod platform {
    /// Its size.
    pub fn size() -> u64 {
        0
    }
}
