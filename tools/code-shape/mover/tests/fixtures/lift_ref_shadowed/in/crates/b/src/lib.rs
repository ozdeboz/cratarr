//! Crate b.

use fix_a::hub::Lack;

/// Whether a copy lacking `lack` is copied, asked of a copy of its own.
pub fn one(lack: &Lack) -> bool {
    let lack = *lack;
    lack.copies()
}
