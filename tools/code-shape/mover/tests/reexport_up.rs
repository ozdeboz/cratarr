//! A re-export pointing up or across after the move (its item goes to a crate not below the re-exporting file's) goes,
//! as the code-shape tool's plan reads it: its readers read the item where it is. A re-export pointing down stays, and
//! reads the item where it is too.

mod common;

#[test]
fn a_reexport_pointing_up_goes_and_its_readers_read_the_item_where_it_is() {
    common::moves_as_expected("reexport_up");
}
