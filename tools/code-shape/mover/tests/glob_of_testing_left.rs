//! A test going up whose tests' module reads its file's testing module by a glob, that module staying whole: the piece
//! gone up holds no testing module of its own, so its glob reads the one left home, by its crate's path.

mod common;

#[test]
fn a_glob_of_a_testing_module_left_home_reads_it_there() {
    common::moves_as_expected("glob_of_testing_left");
}
