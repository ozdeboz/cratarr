//! A tests' module's glob of its testing module, both cut: a helper and the test reading it go up, the rest staying.
//! Each piece's glob reads its own piece's testing module, and only what that piece holds counts as read: the staying
//! piece takes no glob of the piece gone up.

mod common;

#[test]
fn a_split_tests_glob_reads_its_own_piece() {
    common::moves_as_expected("glob_reads_its_piece");
}
