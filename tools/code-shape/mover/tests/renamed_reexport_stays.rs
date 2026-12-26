//! A renaming re-export that stays (`pub use crate::settings::LibraryKind as Kind;`, its item going below the
//! re-exporting file's crate), read from a third crate by the item's own path keeping the reader's name: a use
//! binding the alias binds the item's own name as it, and a full path names the item by its own name.

mod common;

#[test]
fn a_renaming_reexport_that_stays_is_read_by_its_items_own_name() {
    common::moves_as_expected("renamed_reexport_stays");
}
