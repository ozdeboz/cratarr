//! A guard list's line naming a cut file one of whose units the plan deletes: the deleted unit's calls go with it, and
//! the line is split by the pieces' counts, where those with the deleted ones make the one listed.

mod common;

#[test]
fn a_deleted_units_calls_leave_a_cut_files_line() {
    let said = common::summary("list_cut_deleted");
    assert_eq!(
        said.lists,
        [
            "tests/calls.txt\tcrates/a/src/util.rs\tcrates/a/src/util.rs\tFile::open( 1",
            "tests/calls.txt\tcrates/a/src/util.rs\tcrates/b/src/util.rs\tFile::open( 2",
            "tests/calls.txt\tcrates/a/src/util.rs\tdeleted\tFile::open( 1",
        ]
    );
}
