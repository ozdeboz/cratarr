//! The files a moving file declares (its children, a `#[path]` test module too) go with it when the plan places them
//! nowhere: tests are placed with what they test.

mod common;

#[test]
fn the_files_a_moving_file_declares_go_with_it() {
    common::moves_as_expected("children_follow");
}
