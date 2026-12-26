//! A moving test whose call site the trait-uses table has import the trait (`use`): its tests' module joins the trait's
//! tests in the trait's crate, and the import reads the trait there, `crate::`, not from the crate the module left.

mod common;

#[test]
fn a_moving_tests_trait_import_reads_the_trait_where_it_lands() {
    common::moves_as_expected("trait_test_use");
}
