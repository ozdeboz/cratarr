//! A source's own items and its tests going to its stem beside a trait's mod.rs (docs/versions/0.20.md, "The
//! mover": the traits): the stem keeps the source's uses they read, so a test's glob of the stem sees what its
//! glob of the source saw (the hub's type, here), and the const its format string names.

mod common;

#[test]
fn a_stems_tests_glob_sees_its_sources_uses() {
    common::moves_as_expected("merge_sources_stem_tests_uses");
}
