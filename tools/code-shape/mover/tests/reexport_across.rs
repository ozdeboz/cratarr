//! A re-export pointing across after the move (its item goes to a crate on the re-exporting file's tier) goes, as
//! one pointing up does: its readers read the item where it is.

mod common;

#[test]
fn a_reexport_pointing_across_goes_and_its_readers_read_the_item_where_it_is() {
    common::moves_as_expected("reexport_across");
}
