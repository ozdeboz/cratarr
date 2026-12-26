//! A file moving out of a crate whose root allows a lint (`#![allow(non_snake_case)]`, with its reason): it lands with
//! that allow, as nothing above it in the crate it lands in allows it.

mod common;

#[test]
fn a_file_landing_elsewhere_keeps_the_allows_above_it() {
    common::moves_as_expected("allows_carried");
}
