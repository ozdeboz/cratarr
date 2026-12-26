//! The mover's first kind of move, whole files (docs/versions/0.20.md, "The mover"): a fixture workspace's file goes to
//! another crate, its paths, visibility, declarations and manifests following.

mod common;

#[test]
fn a_whole_file_moves_to_its_owners_crate_and_the_workspace_checks() {
    common::moves_as_expected("whole_file");
}
