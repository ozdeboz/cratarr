//! A list naming a value and the files holding its copies (`NAME | FILE, FILE`, paths from the repository's root, as the
//! players' copies list is): a file moving whole is named where it goes; a cut file, by the piece holding the value.

mod common;

#[test]
fn a_values_files_follow_the_move() {
    let said = common::summary("list_copies");
    assert_eq!(said.lists, ["tests/copies.txt\tcrates/a/src/kinds.rs\tcrates/b/src/kinds.rs", "tests/copies.txt\tcrates/a/src/util.rs\tcrates/b/src/util.rs"]);
}
