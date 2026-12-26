//! An item defined twice under opposite cfgs (a behaviour switch: production's twin and the tests') is under no
//! feature: its name is in every build. The index's build reads its namings as the twin it compiled (the tests'); a
//! file naming it that moves brings its crate a plain library line, never the feature that turns the tests' twin on in
//! production.

mod common;

#[test]
fn an_item_with_a_twin_the_library_compiles_is_under_no_feature() {
    common::moves_as_expected("twin_feature");
}
