//! A method made a trait's is in scope only through the trait, for its doc's examples too: each example imports the trait
//! of every method of the type it calls, a neighbour's as the documented one's (census 14's doctests: `crate_facts`'
//! comment calling `crate_facts_for_request`). Without it a `compile_fail` example fails for the missing method and
//! guards nothing. One calling a method that goes to another crate's trait is refused: its place is that method's doc.

mod common;

#[test]
fn an_example_calling_a_neighbour_imports_its_trait() {
    common::moves_as_expected("trait_doc_neighbour");
}

#[test]
fn an_example_calling_another_crates_method_is_refused() {
    common::refuses(
        "trait_doc_away",
        "crates/store/src/journal.rs: line 20: Journal::weight's doc calls Journal::label, whose trait is another crate's; the example belongs with label",
    );
}
