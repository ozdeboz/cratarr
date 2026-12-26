//! A test moving with its owner's methods, its module reading the source file's testing module by a glob and a helper
//! of its own bare: the module joining the trait's tests reads the testing module where it stays, and takes no glob of
//! itself for its own helper.

mod common;

#[test]
fn a_joined_tests_glob_of_testing_takes_no_glob_of_itself() {
    common::moves_as_expected("trait_test_glob_testing");
}
