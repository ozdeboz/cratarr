//! A guard list's line naming a cut file (`FILE | CALL | COUNT | WHY`): split by the pieces holding its calls, each with
//! its count, where those counts make the one listed (a call counted in production code, no comment's, no string's, no
//! test's); else kept as written, and the run says so.

mod common;

#[test]
fn a_cut_files_line_is_split_by_its_pieces_counts() {
    let said = common::summary("list_cut");
    assert_eq!(
        said.lists,
        [
            "tests/calls.txt\tcrates/a/src/util.rs\tcrates/a/src/util.rs\tFile::open( 1",
            "tests/calls.txt\tcrates/a/src/util.rs\tcrates/b/src/util.rs\tFile::open( 2",
            "tests/calls.txt\tcrates/a/src/util.rs\tkept\tfs::read(: 0 in its pieces, 2 listed",
        ]
    );
}
