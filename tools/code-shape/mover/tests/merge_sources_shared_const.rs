//! A file the move makes from two sources, one of them parted with another trait reading the source's own const
//! (docs/versions/0.20.md, "The mover": the traits): the const goes to its stem, and is made `pub` there, where
//! the other trait's file reads it.

mod common;

#[test]
fn a_stems_const_another_traits_file_reads_is_widened_in_the_stem() {
    common::moves_as_expected("merge_sources_shared_const");
}
