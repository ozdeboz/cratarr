//! What turned a feature on in a build stays where the build would lose it: a dev line's features and a feature's
//! entry the move makes needless (no code of their crate needs them after it) stay while a build of the tree's crates
//! had that feature through them alone, of a package still in that build: here a test reading a's tests' twin, in c's
//! own tests and in d's, whose dev line turns c's feature on.
//! A crate only feature-gated code reads is an optional line, the feature turning it on (`dep:`).

mod common;

#[test]
fn a_dev_line_and_an_entry_that_turned_a_feature_on_stay_where_a_build_would_lose_it() {
    common::moves_as_expected("turned_on");
}
