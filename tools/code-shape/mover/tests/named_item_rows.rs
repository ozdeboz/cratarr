//! A guard list's line naming a cut file's item (`<file>::<name> | CALL | COUNT | WHY`) names the piece holding it, its
//! count as it was; so does a string naming one from the crates' folder (`a/src/util.rs::go`), from there as well.

mod common;

#[test]
fn a_cut_files_item_is_carried_to_its_piece_in_lists_and_strings() {
    let said = common::summary("named_item_rows");
    assert_eq!(said.lists, ["tests/calls.txt\tcrates/a/src/util.rs::go\tcrates/b/src/util.rs::go"]);
}
