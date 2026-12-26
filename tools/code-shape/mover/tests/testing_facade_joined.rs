//! A file's tests and its testing module going up into a file of the same path that holds its own (census 3: incoming's
//! app/mod.rs into app's): the two testing modules named apart by their sources' stems, and the file declaring one
//! `testing` re-exporting each, so a caller's `crate::hub::testing::<helper>` reads as before.

mod common;

#[test]
fn testing_modules_joined_apart_are_reached_through_one_testing() {
    common::moves_as_expected("testing_facade_joined");
}
