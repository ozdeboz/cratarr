//! A file the move makes from two sources, each holding a private item of one name (`fn tidy`; docs/versions/
//! 0.20.md, "The mover": the traits): a folder, its `mod.rs` holding the trait and its impl, each source's own
//! items in a module of the source's stem beside it, `pub(super)`, the bodies reading them as `<stem>::item`.

mod common;

#[test]
fn a_file_made_from_two_sources_keeps_each_ones_own_items_apart() {
    common::moves_as_expected("merge_sources_apart");
}
