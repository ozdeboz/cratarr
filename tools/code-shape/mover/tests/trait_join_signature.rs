//! One trait joined from two files, the second's moved method naming in its signature a type defined in its own private
//! module, which stays there and is reached only by a re-export: the joined trait takes a use of it by that re-export,
//! for its declaration and its impl alike, widening nothing.

mod common;

#[test]
fn a_joined_traits_signature_naming_a_type_its_file_keeps_takes_its_use() {
    common::moves_as_expected("trait_join_signature");
}
