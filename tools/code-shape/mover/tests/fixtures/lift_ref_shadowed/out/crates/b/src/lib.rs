//! Crate b.

pub mod hub;
use fix_a::hub::Lack;

/// Whether a copy lacking `lack` is copied, asked of a copy of its own.
pub fn one(lack: &Lack) -> bool {
    let lack = *lack;
    crate::hub::copies(&lack)
}
