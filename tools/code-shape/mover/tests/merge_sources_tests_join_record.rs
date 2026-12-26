//! A source's tests alone joining another crate's trait tests read what their `use super::*` brought in: a private use
//! whose name a test's own body binds again (census 12's requests tests: `On`, bound in one test's body by its own use,
//! read by the others through the file's), and a re-export to the source's crate alone (`pub(crate)`: `cover_kept`),
//! which a glob of the source module cannot reach from the crate they land in.

mod common;

#[test]
fn a_joining_tests_module_takes_its_sources_uses_its_body_binds_again_and_its_crates_re_exports() {
    common::moves_as_expected("merge_sources_tests_join_record");
}
