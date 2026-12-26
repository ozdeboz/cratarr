//! A visibility written in a macro's tokens (a field's `pub(super)` or `pub(crate)` a macro passes on) names its
//! crate's own module, as written: a file that moves keeps it.

mod common;

#[test]
fn a_visibility_in_a_macros_tokens_stays_as_written() {
    common::moves_as_expected("macro_visibility");
}
