//! A cut file's macro holding no unit (docs/versions/0.20.md, "The mover": the cuts): it follows the units invoking it
//! when they all go to one crate, keeping its place before the module declaring them (a macro is seen below its
//! definition alone); its callers in several crates refuse it.

mod common;

#[test]
fn a_cut_files_macro_goes_with_its_callers() {
    common::moves_as_expected("cut_macro");
}
