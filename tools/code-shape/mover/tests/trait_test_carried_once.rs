//! A test moving with its owner's methods, its module importing again a name its source module imports privately:
//! joining the trait's tests, the module takes the source's import only where it does not import the name itself.

mod common;

#[test]
fn a_joined_tests_module_takes_no_import_it_has() {
    common::moves_as_expected("trait_test_carried_once");
}
