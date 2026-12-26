//! A file the plan moves whole whose tests part ways (docs/versions/0.20.md, "The mover": the traits; test-moves `move`):
//! it is cut, its units and the tests staying with it going where the plan sends it, at its path there; a tests' module
//! moving elsewhere lands with the helpers it alone calls beside its trait's file, in `<trait file>_tests.rs`, as a
//! module of its file's name.

mod common;

#[test]
fn a_file_moving_whole_leaves_its_moving_tests_to_their_owner() {
    common::moves_as_expected("trait_test_whole");
}
