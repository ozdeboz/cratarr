//! A testing module's helper the plan sends up, the testing module inside an inline module holding units that stay:
//! each module parts by its items, the helper's piece holding both modules' braces around it.

mod common;

#[test]
fn a_helper_in_a_testing_module_inside_a_staying_module_goes_up() {
    common::moves_as_expected("nested_testing_parts");
}
