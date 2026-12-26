//! Several sources' testing modules landing in one trait's tests file, one defining its crate's helpers alone
//! (`pub(crate)`: census 3's playing_testing, `open_at`), read from another file of the crate they land in through the
//! trait's `testing`: it re-exports that module too.

mod common;

#[test]
fn a_testing_module_of_crate_helpers_is_re_exported_too() {
    common::moves_as_expected("merge_sources_tests_crate_vis");
}
