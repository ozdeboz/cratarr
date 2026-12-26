//! A cut file's inline testing module parted between crates (census 3's playlists.rs: `stores_for_tests` staying, the
//! service going up), a moving test reading through it by path the helper that stayed (`testing::stores()`): the
//! piece's testing part holds it by an import alone, which the path must still reach.

mod common;

#[test]
fn a_path_through_a_parted_testing_module_to_a_helper_left_home_reaches_it() {
    common::moves_as_expected("testing_path_parted");
}
