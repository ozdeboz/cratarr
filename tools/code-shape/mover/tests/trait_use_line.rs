//! A crate calling a moved method imports its trait (docs/versions/0.20.md, "The mover": the traits): that use
//! names the trait's crate, so the caller's manifest gains its line, as for any path naming it.

mod common;

#[test]
fn a_trait_import_brings_its_crates_line() {
    common::moves_as_expected("trait_use_line");
}
