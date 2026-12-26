//! A tests' file of its own whose tests part ways (docs/versions/0.20.md, "The mover": the traits; test-moves `move`):
//! it is cut by its tests, as a source file is by its items. A moving test lands with the helpers it alone calls in its
//! owner's crate, in a module of the file's name below its trait's file, declared there as it was; the tests that stay
//! keep their place.

mod common;

#[test]
fn a_tests_file_is_cut_by_its_tests() {
    common::moves_as_expected("trait_test_file");
}
