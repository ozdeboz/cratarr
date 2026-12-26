//! A method another crate calls after the move is widened with its twins: the same method under the other side of a
//! `cfg` (production's and the tests'), which the index, reading with `test` on, never names. The census's
//! Journal::reader: its tests' twin widened, production's left `pub(crate)` for base's moved impl.

mod common;

#[test]
fn a_widened_method_s_cfg_twin_is_widened_with_it() {
    common::moves_as_expected("cfg_twin_widened");
}
