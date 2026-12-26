//! A trait's sources' tests parted between the trait's crate and their own, one reading its source's private const in
//! a format string alone, through its glob (docs/versions/0.20.md, "The mover": the traits): the const goes to its
//! source's stem, the test to the trait's tests, which import it, a format string's name taking no path.

mod common;

#[test]
fn a_parted_test_reading_its_sources_const_in_a_format_string_imports_it() {
    common::moves_as_expected("merge_sources_tests_format");
}
