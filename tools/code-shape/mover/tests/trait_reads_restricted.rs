//! An item a moved reader reads within one crate, beyond the item's restricted visibility (a `pub(super)` const
//! read from the trait's file at the crate's root; docs/versions/0.20.md, "The mover": the traits): it is made
//! `pub(crate)`, as are the modules on the way, no further.

mod common;

#[test]
fn an_item_read_beyond_its_restricted_visibility_is_seen_in_its_crate() {
    common::moves_as_expected("trait_reads_restricted");
}
