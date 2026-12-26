//! A cut file refused while its trait methods have call sites (docs/versions/0.20.md, "The mover": the traits): the
//! stages after the cut pass over the refused file's methods and their call sites; its refusal is all that is said.

mod common;

#[test]
fn a_refused_cut_files_trait_call_sites_say_nothing_more() {
    common::refuses_only(
        "trait_cut_refused",
        "crates/store/src/userdata.rs: line 30: a helper of tests going to listening, store; copying it is not built yet",
    );
}
