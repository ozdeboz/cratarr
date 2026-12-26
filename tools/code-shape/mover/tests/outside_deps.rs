//! A moving file's outside crates follow it as it names them: by its library a dependency, by its tests alone a
//! dev-dependency, by its test helpers an optional one its feature turns on, each written as the crate it left wrote it.
//! A crate is named by the first segment of a path, so a re-export's crate is not; and a library may be named apart from
//! its package. The feature comes too, with what of it the crate it goes to has. The crate it left keeps only what its
//! own files still name.

mod common;

#[test]
fn a_moving_files_outside_crates_and_feature_follow_it_and_its_crate_keeps_only_what_it_still_names() {
    common::moves_as_expected("outside_deps");
}
