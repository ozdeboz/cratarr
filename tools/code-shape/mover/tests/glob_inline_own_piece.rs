//! A cut file's inline tests reading its inline testing module by a glob, the testing module parted between crates and
//! the tests going to a crate holding no part of it (census 3: base's follow.rs and sync.rs, their tests' playlists
//! piece): a glob of each part they read.

mod common;

#[test]
fn a_cut_files_tests_holding_no_part_of_its_testing_read_each_part() {
    common::moves_as_expected("glob_inline_own_piece");
}
