//! A file the move makes from two sources, one of whose `pub(super)` const a sibling source reads, and that sibling
//! parted with another trait of the same crate (docs/versions/0.20.md, "The mover": the traits): the const goes to its
//! stem, where `pub(super)` reaches only the trait's folder, so it is made `pub(crate)` for the other trait's file.

mod common;

#[test]
fn a_stems_pub_super_const_another_traits_file_reads_is_widened_to_its_crate() {
    common::moves_as_expected("merge_sources_super_const");
}
