//! A file the move makes from three sources, two of them named alike in different folders (docs/versions/
//! 0.20.md, "The mover": the traits): each source's stem is the shortest end of its module's path telling it
//! apart from the others' (`userdata`, `userdata_words`, `notes_words`), the bodies reading each through its own.

mod common;

#[test]
fn sources_named_alike_take_the_shortest_path_ends_telling_them_apart() {
    common::moves_as_expected("merge_sources_same_stem");
}
