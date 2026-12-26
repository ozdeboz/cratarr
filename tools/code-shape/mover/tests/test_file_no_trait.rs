//! A tests' file of its own going to a crate above while calling no moved method (docs/versions/0.20.md, "The mover":
//! test-moves `move`): with no trait's file to sit below, it lands at its own module path in that crate, a file of its
//! source's name, declared there as it was.

mod common;

#[test]
fn a_tests_file_calling_no_moved_method_keeps_its_path_above() {
    common::moves_as_expected("test_file_no_trait");
}
