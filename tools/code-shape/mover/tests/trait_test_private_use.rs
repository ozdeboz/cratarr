//! A test moving with its owner's methods reads a name its source module imports privately, through its module's
//! `use super::*`: the import stays in the trait's file under the tests' gate, which the library's build would leave
//! unread, and the tests' module reads it by its glob (the import fixes add a missing name's import only where its
//! candidates are one: census 6's `On` had more).

mod common;

#[test]
fn a_joined_tests_module_takes_its_sources_private_uses() {
    common::moves_as_expected("trait_test_private_use");
}
