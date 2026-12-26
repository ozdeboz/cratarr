//! A doctest's paths follow the items they name: written from outside the crate, as every doctest's are, to where
//! each goes, in a file that moves and in one that stays; the doctests' crate lists the crates they now name for its
//! tests. `cargo check` never compiles a doctest: left as it was, one would fail `cargo test`, and a compile_fail one
//! would pass on a path naming nothing.

mod common;

#[test]
fn a_doctests_paths_follow_the_items_they_name() {
    common::moves_as_expected("doctest_paths");
}
