//! A file the move makes from two sources, one of whose private const a method of its reads in a format string alone
//! (docs/versions/0.20.md, "The mover": the traits): the const goes to its stem, the method to the trait's file, and
//! the const is made `pub(super)` there, as a read by name would make it.

mod common;

#[test]
fn a_stems_const_the_traits_file_reads_in_a_format_string_is_widened() {
    common::moves_as_expected("merge_sources_format_const");
}
