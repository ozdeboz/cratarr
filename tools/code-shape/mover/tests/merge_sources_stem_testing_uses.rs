//! A source's testing module going to its stem beside a trait's mod.rs (docs/versions/0.20.md, "The mover": the
//! traits): the stem keeps the source's use it reads under the testing module's own gate, the test-utils
//! feature's, so its build with the feature finds the hub's type as the tests' build does.

mod common;

#[test]
fn a_stems_testing_glob_sees_its_sources_uses_under_its_gate() {
    common::moves_as_expected("merge_sources_stem_testing_uses");
}
