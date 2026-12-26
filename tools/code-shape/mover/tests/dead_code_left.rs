//! What lands in another crate leaves behind the dead code allowed for it, by a module above it or by the head of the
//! file it is cut from: there the compiler says what is dead. Any other lint goes along, and what stays keeps both.

mod common;

#[test]
fn what_lands_elsewhere_leaves_its_allowed_dead_code_behind() {
    common::moves_as_expected("dead_code_left");
}
