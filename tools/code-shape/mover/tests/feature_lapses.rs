//! A feature turned on only through a crate that no longer depends on its package after the move lapses: no crate
//! still reading that package under it is left to keep it on, so nothing is refused and no line is added for it.

mod common;

#[test]
fn a_feature_turned_on_through_a_crate_that_left_its_package_lapses() {
    common::moves_as_expected("feature_lapses");
}
