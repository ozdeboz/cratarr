//! A cut file's use of a name that is a derive and a trait (`serde::Serialize`), one piece reading it in a derive
//! alone, the other as the trait (docs/versions/0.20.md, "The mover": the cuts): each piece keeps the use, a
//! derive's names read as paths are.

mod common;

#[test]
fn a_piece_reading_a_use_in_a_derive_alone_keeps_it() {
    common::moves_as_expected("cut_derive_use");
}
