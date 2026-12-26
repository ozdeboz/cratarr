//! A name read bare where a re-export the move takes away binds it (in the re-exporting module, or a module whose glob of
//! it brings the name in) reads the item where it is, its path in full in the name's place: in plain code and in a
//! macro's tokens, by the item's own name when the re-export renames it.

mod common;

#[test]
fn a_name_read_bare_through_a_reexport_that_goes_is_written_in_full() {
    common::moves_as_expected("bare_reexport");
}
