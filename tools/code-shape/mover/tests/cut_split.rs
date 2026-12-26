//! A cut file's tests' module whose tests name items going to several crates splits by its tests: each goes where what
//! it names goes, a helper with the tests using it, and each piece's module keeps the module's uses it needs.

mod common;

#[test]
fn a_tests_module_splits_by_its_tests_each_with_its_helpers() {
    common::moves_as_expected("cut_split");
}
