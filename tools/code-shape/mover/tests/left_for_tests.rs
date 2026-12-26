//! A crate a file leaves names a crate from its tests alone after the move: its library line for that crate goes, and a
//! dev line takes its place, though its tests named that crate before the move too.

mod common;

#[test]
fn a_crate_left_naming_a_crate_from_its_tests_alone_lists_it_as_a_dev_dependency() {
    common::moves_as_expected("left_for_tests");
}
