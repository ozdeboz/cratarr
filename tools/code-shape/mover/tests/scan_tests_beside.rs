//! A string naming a test by its file (`<file>::<function>`, as a scan's list does) whose test moves with its methods
//! (test-moves `move`) into `<trait file>_tests.rs`: it names that file, where the test is, not the trait's.

mod common;

#[test]
fn a_moved_tests_name_follows_it_beside_its_traits_file() {
    common::moves_as_expected("scan_tests_beside");
}
