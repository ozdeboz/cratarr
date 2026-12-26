//! A cut file's items holding no unit follow what they name in it: a tests' module goes where the items it tests go,
//! an impl of no unit where its type goes; a module's declaration stays with the module's home.

mod common;

#[test]
fn a_cut_files_tests_and_impls_follow_what_they_name() {
    common::moves_as_expected("cut_tests");
}
