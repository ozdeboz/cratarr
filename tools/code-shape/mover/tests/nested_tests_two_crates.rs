//! A nested test module's tests (docs/versions/0.20.md, "The mover": the tests), each moving with its own methods to
//! a crate of its own, one crate above the other: each test lands in its own crate's tests file, inside the nested
//! module as it was written, and neither crate names the other upward.

mod common;

#[test]
fn a_nested_test_modules_tests_go_each_to_their_own_crate() {
    common::moves_as_expected("nested_tests_two_crates");
}
