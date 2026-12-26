//! An owner's methods on a hub, moved into its extension trait (docs/versions/0.20.md, "The mover": the traits; the
//! owner's ruling): `traits.tsv` names each method's trait, crate and file. The body lands in `impl <Trait> for <Type>`
//! there, a private field read through an accessor the type gains; the method's doc goes on the trait's declaration, and
//! each file calling one in a crate that sees the trait imports it.

mod common;

#[test]
fn an_owners_methods_move_into_its_extension_trait() {
    common::moves_as_expected("trait_method");
}
