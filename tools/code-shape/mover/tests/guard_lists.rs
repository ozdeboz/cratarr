//! A file moving whole, named by a guard's list at the workspace's root (`tests/*.txt`, `FILE | CALL | COUNT | WHY`) and
//! by a test's string from the crates' folder (`a/src/kinds.rs`): both name it where it goes, the list sorted again.

mod common;

#[test]
fn a_guards_list_and_a_path_from_the_crates_folder_follow_the_file() {
    common::moves_as_expected("guard_lists");
}
