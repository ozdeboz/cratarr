//! A file the move makes from two sources, one of whose `pub fn` goes to its stem and is read by another file of the
//! trait's crate (docs/versions/0.20.md, "The mover": the traits): the fn is public already, so the stem's module is
//! what must be seen past the trait's folder, and is declared `pub(crate)`.

mod common;

#[test]
fn a_stems_pub_fn_read_past_the_traits_folder_opens_the_stem() {
    common::moves_as_expected("merge_sources_stem_pub_read");
}
