//! A string naming a file by its path from the workspace (alone, or before `::` and a name) names it where it goes;
//! a list of such strings sorted before the move stays sorted.

mod common;

#[test]
fn a_string_naming_a_file_that_moves_names_its_new_place() {
    common::moves_as_expected("named_paths");
}
