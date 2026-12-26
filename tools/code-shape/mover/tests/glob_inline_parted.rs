//! A tests' file reading a cut module's inline testing module by a glob, the testing module parted between crates
//! (census 3: store's library.rs's testing, its helpers gone with served_library's tests): a glob of each part it reads.

mod common;

#[test]
fn a_glob_of_a_parted_inline_testing_reads_each_part() {
    common::moves_as_expected("glob_inline_parted");
}
