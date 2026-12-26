//! A cut file's macro holding no unit, called from a child file the plan cuts too (docs/versions/0.20.md, "The mover":
//! the cuts): each call is judged by the unit holding it, and the macro goes where those units go, one crate.

mod common;

#[test]
fn a_macro_called_from_a_cut_file_goes_with_the_units_calling_it() {
    common::moves_as_expected("cut_macro_cut");
}
