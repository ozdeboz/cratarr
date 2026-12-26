//! A hub's tests module split between crates, one of its tests moving with the trait and reading bare an item of a
//! source re-exported by the hub (`pub use self::parts::served::Held;`, as census 5's `pub use self::parts::visuals::
//! Learned`): the re-export leaving, the read is written in full, and the stem's `served::` is not written before it
//! (`visuals::crate::…::Learned`, census 5's playing tests).

mod common;

#[test]
fn a_reexported_stem_item_a_moved_test_reads_bare_takes_one_prefix() {
    common::moves_as_expected("merge_sources_reexport_stem");
}
