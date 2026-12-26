//! A tests' file of its own whose every helper the plan sends up, its tests parting ways (one going with them, one
//! staying, its crate left blank), each test documented above its attribute: no test is a unit, so the plan moves the
//! file whole, cut by its tests: the moving one goes up with the units, the staying one keeps its file's crate.

mod common;

#[test]
fn a_tests_file_whose_helpers_all_go_is_cut_by_its_tests() {
    common::moves_as_expected("tests_file_by_plan");
}
