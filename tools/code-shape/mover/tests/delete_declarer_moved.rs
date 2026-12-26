//! A file the plan deletes whose module's own file the plan moves whole to another crate (docs/versions/0.20.md, "The
//! mover": the deletions): the deletion leaves it to its place there, declared as any file moving whole is.

mod common;

#[test]
fn a_deleted_files_child_moving_to_another_crate_goes_there() {
    common::moves_as_expected("delete_declarer_moved");
}
