//! The hub.
use fix_a::hub::Lack;

/// Whether a copy lacking it is copied: lifted to b.
pub fn copies(lack: &Lack) -> bool {
    *lack != Lack::Short
}
