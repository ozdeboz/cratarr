//! A renamed re-export the move takes away (`pub use crate::sync::OPEN as SYNC;`, its item moving above the re-exporting
//! crate) is read, through every path, by its item's own name where it is: through a module's alias, by a crate path
//! going on past the name, and by uses binding the name, with braces and without, which keep the name they bound.

mod common;

#[test]
fn a_renamed_reexport_that_goes_is_read_by_its_items_own_name() {
    common::moves_as_expected("renamed_reexport");
}
