//! A package's tests and binaries name its crates with what compiles them, as its library does: after a file leaves
//! a, a's tests still name p and an outside crate (dev lines, its library naming neither), its binary still names q (its
//! line stays).

mod common;

#[test]
fn a_packages_tests_and_binaries_name_its_crates_with_what_compiles_them() {
    common::moves_as_expected("itest_heads");
}
