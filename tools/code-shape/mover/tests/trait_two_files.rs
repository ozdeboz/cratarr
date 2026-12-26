//! One trait's methods from two files of a hub (docs/versions/0.20.md, "The mover": the traits): their pieces join in
//! the trait's one file, one declaration and one impl, the first file's methods first; the uses of both, each once.
//! Methods of one trait on two types are refused: which type the trait is for is not built yet.

mod common;

#[test]
fn one_traits_methods_from_two_files_join_in_its_file() {
    common::moves_as_expected("trait_two_files");
}

#[test]
fn one_traits_methods_on_two_types_are_refused() {
    common::refuses_only(
        "trait_two_types",
        "crates/store/src/userdata/words.rs: line 8: ListeningData's methods on Shout, its others on UserData; a trait of two types is not built yet",
    );
}
