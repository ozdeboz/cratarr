//! A cut file's tests naming items going to two crates, one on a higher tier than the other (the spec's): they go to the
//! higher, which may use the lower, with a use of each item of the lower they name.

mod common;

#[test]
fn tests_naming_two_tiers_go_to_the_higher_with_uses_of_the_lower() {
    common::moves_as_expected("cut_tiers");
}
