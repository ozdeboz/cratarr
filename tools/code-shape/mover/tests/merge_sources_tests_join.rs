//! A file the move makes from two sources, one's tests joining the trait's (docs/versions/0.20.md, "The mover":
//! the traits): the trait a folder, its tests land in its tests.rs, declared from its mod.rs.

mod common;

#[test]
fn a_folder_traits_tests_land_in_its_tests_file() {
    common::moves_as_expected("merge_sources_tests_join");
}

#[test]
fn a_folder_holding_a_tests_module_already_is_refused() {
    common::refuses(
        "merge_sources_tests_taken",
        "crates/store/src/shouting.rs: its tests going to listening join the tests of \
         crates/listening/src/listening_data/mod.rs at crates/listening/src/listening_data/tests.rs, and \
         crates/listening/src/listening_data/tests.rs is there; refused",
    );
}
