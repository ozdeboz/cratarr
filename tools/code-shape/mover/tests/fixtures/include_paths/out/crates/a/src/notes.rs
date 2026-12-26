//! Notes on the kinds, read from their file.

/// The kinds' text.
pub const KINDS: &str = include_str!("../../b/src/kinds.rs");

/// How long the kinds' text is.
pub fn length() -> usize {
    KINDS.len()
}
