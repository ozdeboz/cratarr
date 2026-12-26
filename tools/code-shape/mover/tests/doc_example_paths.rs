//! A doc example's paths lead where their items go, wherever the doc stands: on a method made a trait's, whose doc goes to
//! the trait's declaration, and through a re-export the item leaves behind (the landing's dry run: `build_crate_facts`
//! naming `ServeView`, and `settle_and_build` named as store's catalogue re-exports it). A `compile_fail` example whose
//! path leads nowhere passes, and guards nothing.

mod common;

#[test]
fn a_doc_carried_to_a_traits_declaration_names_what_moved() {
    common::moves_as_expected("trait_doc_paths");
}

#[test]
fn a_path_through_a_re_export_follows_its_item() {
    common::moves_as_expected("doc_through_reexport");
}
