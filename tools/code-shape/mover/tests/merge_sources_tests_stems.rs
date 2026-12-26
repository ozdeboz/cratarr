//! Several sources' tests and testing modules landing in one trait's tests file (census 1's discography_catalogue_tests,
//! 33 and 23): each named by its source's stem, `<stem>_tests` and `<stem>_testing`, and the trait's module declaring one
//! `testing` re-exporting theirs, so a caller's `…::testing::<helper>` reads as before.

mod common;

#[test]
fn several_sources_tests_and_testing_are_named_by_their_stems() {
    common::moves_as_expected("merge_sources_tests_stems");
}

#[test]
fn two_sources_testing_modules_defining_one_name_are_refused() {
    common::refuses(
        "merge_sources_tests_stems_clash",
        concat!(
            "crates/listening/src/listening_data/mod.rs: ",
            "its tests' counts_testing and words_testing both define three; refused",
        ),
    );
}
