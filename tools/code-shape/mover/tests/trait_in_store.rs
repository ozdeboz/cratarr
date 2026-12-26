//! A trait's method its hub's crate still calls (docs/versions/0.20.md, "The mover": the traits; B1b's list): a call
//! site the trait does not reach (`in_store` in `trait-uses.tsv`) keeps the method's body in the hub's crate, renamed
//! `<name>_in_store`, and called by that name there; the trait declares it after its moved methods, and its impl
//! forwards to it.

mod common;

#[test]
fn a_method_its_hubs_crate_still_calls_keeps_its_body_there_and_the_trait_forwards() {
    common::moves_as_expected("trait_in_store");
}
