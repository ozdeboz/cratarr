//! A file the plan moves item by item, some of its units staying: the units going are cut out by their spans into the
//! same module of the crate they go to, the module's docs with them, and the paths naming them follow them.

mod common;

#[test]
fn a_function_cut_out_of_its_file_goes_to_its_crate_and_its_paths_follow() {
    common::moves_as_expected("cut_fn");
}
