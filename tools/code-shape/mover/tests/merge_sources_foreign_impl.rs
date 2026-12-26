//! A file the move makes from two sources, one holding a generic newtype of its own and another crate's trait's impl
//! for it (docs/versions/0.20.md, "The mover": the traits): the impl goes with its type, to the source's stem.

mod common;

#[test]
fn a_foreign_traits_impl_goes_with_its_type_to_its_sources_stem() {
    common::moves_as_expected("merge_sources_foreign_impl");
}
