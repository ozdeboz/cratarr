//! A crate only a deleted file named (`-`; docs/versions/0.20.md, "The mover": the deletions): its line leaves the
//! manifest of the crate that file was in, as one no file names after a move does; the crate's other lines stay.

mod common;

#[test]
fn a_crate_only_a_deleted_file_named_leaves_the_manifest() {
    common::moves_as_expected("delete_dependency");
}
