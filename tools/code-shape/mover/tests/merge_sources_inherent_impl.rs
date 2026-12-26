//! A file the move makes from two sources, one holding a struct of its own and the struct's inherent impl (docs/
//! versions/0.20.md, "The mover": the traits): the impl goes with its type, to the source's stem beside mod.rs.

mod common;

#[test]
fn an_inherent_impl_goes_with_its_type_to_its_sources_stem() {
    common::moves_as_expected("merge_sources_inherent_impl");
}
