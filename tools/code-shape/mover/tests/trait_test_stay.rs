//! A test staying where it is, calling an owner's method (docs/versions/0.20.md, "The mover": the traits; test-moves
//! `stay`): the trait's `use` goes in the test's own module, not the file's, which would not use it outside tests.

mod common;

#[test]
fn a_staying_test_imports_the_trait_in_its_module() {
    common::moves_as_expected("trait_test_stay");
}
