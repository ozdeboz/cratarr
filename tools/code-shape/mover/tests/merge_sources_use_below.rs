//! A file the move makes from two sources, one with a use below its own items (docs/versions/0.20.md, "The
//! mover": the traits): the stem holds its own items and the use, in the order the source has them.

mod common;

#[test]
fn a_use_below_a_sources_own_items_keeps_them_in_its_stem() {
    common::moves_as_expected("merge_sources_use_below");
}
