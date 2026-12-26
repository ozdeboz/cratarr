//! A source named as a crate one of its pieces goes to (`userdata/app.rs`, a method to the app's trait), its own items
//! apart in another trait's folder (`listening_data/app.rs`): the stem is a piece of its own, not the app crate's piece
//! (census 2: `parts/served.rs`'s stem `served` took the key of its piece going to the served crate, and the items the
//! references were rewritten to were written into the served trait's file instead).

mod common;

#[test]
fn a_stem_named_as_a_crate_is_a_piece_of_its_own() {
    common::moves_as_expected("merge_sources_stem_crate");
}
