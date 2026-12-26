//! What only a deleted file read (`-`; docs/versions/0.20.md, "The mover": the deletions): a deleted file reads
//! nothing after the move, so an item it alone read across the move keeps its visibility.

mod common;

#[test]
fn what_only_a_deleted_file_read_keeps_its_visibility() {
    common::moves_as_expected("delete_reader");
}
