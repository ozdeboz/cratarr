//! Several sources' tests and testing modules joining one trait, each module parted between the trait's crate and its
//! own (some of its tests and helpers stay), so each lands in the trait's file with its source's text (census 3's
//! discography_catalogue/tests.rs: five plain `mod tests` and four `pub mod testing`): each is named by its source's
//! stem in the tests' file, and the trait's testing re-exports every testing one.

mod common;

#[test]
fn parted_sources_tests_and_testing_are_named_by_their_stems() {
    common::moves_as_expected("merge_sources_tests_parted");
}
