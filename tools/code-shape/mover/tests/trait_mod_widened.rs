//! A trait's file declared as its source module was (crate-wide), its trait imported from a crate above by a call site
//! the trait-uses table names: the declaration is made `pub`, as a path going through it from another crate needs.

mod common;

#[test]
fn a_traits_module_imported_from_above_is_declared_pub() {
    common::moves_as_expected("trait_mod_widened");
}
