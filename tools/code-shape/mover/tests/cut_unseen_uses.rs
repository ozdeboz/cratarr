//! A cut file's uses the index sees no path read: a trait read by its method (through an impl the index names with
//! its generics), a name read in a format string alone, a use a child module reads through `super`. The piece staying
//! keeps each; none goes as unread.

mod common;

#[test]
fn uses_read_where_the_index_does_not_see_stay_with_the_piece_staying() {
    common::moves_as_expected("cut_unseen_uses");
}
