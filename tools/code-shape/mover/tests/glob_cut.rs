//! A glob of a cut module, written outside it, takes a glob of each piece whose items its scope names by their bare
//! names.

mod common;

#[test]
fn a_glob_of_a_cut_module_takes_a_glob_of_each_piece_it_reads() {
    common::moves_as_expected("glob_cut");
}
