//! A test of a file the move cuts that the test-moves table does not name is refused by its name (docs/versions/0.20.md,
//! "The mover": the tests): the table names every test, so a missing row is the table's to mend. The refused cut
//! leaves its file as read, and the stages after it pass over its trait methods: the one refusal is all that is said.

mod common;

#[test]
fn a_cut_files_test_the_table_does_not_name_is_refused() {
    common::refuses_only("trait_test_unlisted", "crates/store/src/userdata.rs: test counted: not in the test moves");
}
