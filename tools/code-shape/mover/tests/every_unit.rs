//! A file every unit of which the plan sends to one crate, item by item, moves as a whole file: what holds no unit (its
//! uses, its tests) goes with what does.

mod common;

#[test]
fn a_file_whose_every_unit_goes_to_one_crate_moves_whole() {
    common::moves_as_expected("every_unit");
}
