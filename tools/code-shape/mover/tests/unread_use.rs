//! A use the move leaves read by nothing goes, with the crate it named: every path that read through it is written
//! elsewhere (in full, to where its module went). One a path still reads through stays, and so does one no path read
//! before the move (a trait, read by its methods).

mod common;

#[test]
fn a_use_the_move_leaves_read_by_nothing_goes() {
    common::moves_as_expected("unread_use");
}
