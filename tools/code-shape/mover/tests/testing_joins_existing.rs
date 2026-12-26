//! A testing module's helper going up, calling no moved method, to a crate where a file holds its path: it joins that
//! file, its testing module at the end, as no file of its own can take the path.

mod common;

#[test]
fn a_testing_helper_going_to_a_path_a_file_holds_joins_that_file() {
    common::moves_as_expected("testing_joins_existing");
}
