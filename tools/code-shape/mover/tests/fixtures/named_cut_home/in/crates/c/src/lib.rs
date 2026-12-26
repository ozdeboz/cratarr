//! Crate c.
use fix_a::util::keep;

pub fn three() -> u32 {
    keep() + fix_a::util::go()
}

/// Where a scan reads `a`'s utilities, by their file.
pub const SCANNED: &str = "crates/a/src/util.rs";
