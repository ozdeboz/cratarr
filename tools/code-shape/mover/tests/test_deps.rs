//! What a moving file's tests alone name is a dev-dependency where it goes. A test helper it names brings the helpers'
//! feature: on the dev line when its tests name it, and through its own helpers' feature when its helpers do. An
//! outside crate's dev line comes with the features a plain line there lacks. The crate it leaves loses what only that
//! file named, wherever its manifest lists it, but for a dev line its tests' build had a helper's feature through alone
//! (of a package it lists still); and a crate above whose tests name the moved helper follows it.

mod common;

#[test]
fn a_moving_files_test_namings_make_dev_dependencies_with_the_helpers_features() {
    common::moves_as_expected("test_deps");
}
