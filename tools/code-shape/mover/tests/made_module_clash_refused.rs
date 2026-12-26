//! A module the move declares where a use binds its name already is refused by the file and the name
//! (docs/versions/0.20.md, "The mover"): the two would clash, whichever stage wrote either.

mod common;

#[test]
fn a_declared_module_beside_a_use_of_its_name_is_refused() {
    common::refuses("made_module_clash_refused", "crates/listening/src/lib.rs: userdata is bound by a use and declared a module");
}
