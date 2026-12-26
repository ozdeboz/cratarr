//! A cut file's uses: each piece keeps those its code needs and no more (a trait for its methods, a leaf of a use with
//! braces alone), each written from where the piece lands.

mod common;

#[test]
fn each_piece_of_a_cut_file_keeps_the_uses_it_needs() {
    common::moves_as_expected("cut_uses");
}
