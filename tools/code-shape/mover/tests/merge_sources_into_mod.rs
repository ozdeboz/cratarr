//! A file the move makes from two sources into an existing mod.rs (docs/versions/0.20.md, "The mover": the
//! traits): the trait and its impl join the file, each source's own items in a stem beside it, in its folder.

mod common;

#[test]
fn sources_joining_an_existing_mod_rs_put_their_stems_beside_it() {
    common::moves_as_expected("merge_sources_into_mod");
}
