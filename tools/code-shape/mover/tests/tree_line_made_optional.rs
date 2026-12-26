//! A crate whose library no longer reads a crate below once the move takes its last reader, its test helpers still
//! reading it, takes that line optional, its helpers' feature turning it on (census 12: incoming's line of requests,
//! read then by its `testing` alone): a production build lists no crate its library reads nothing of.

mod common;

#[test]
fn a_line_only_the_test_helpers_need_after_the_move_is_made_optional() {
    common::moves_as_expected("tree_line_made_optional");
}
