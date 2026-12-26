//! A path written in an attribute's string (a type ts-rs reads from `ts(as = "...")`, under a `cfg_attr` too) changes
//! as the paths written in code do, though the index reads no string.

mod common;

#[test]
fn a_path_in_an_attributes_string_changes_as_a_written_one() {
    common::moves_as_expected("attr_paths");
}
