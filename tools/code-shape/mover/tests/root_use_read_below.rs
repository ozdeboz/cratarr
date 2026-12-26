//! A crate root's use of another crate's module (docs/versions/0.20.md, "The mover": paths), read by the root's
//! own code, whose target moves, and by its tests' module below it through `crate::`, whose target stays: the use
//! stays for the module below, under that module's gate, or the library's build reads it nowhere.

mod common;

#[test]
fn a_root_use_read_below_through_crate_stays_gated() {
    common::moves_as_expected("root_use_read_below");
}
