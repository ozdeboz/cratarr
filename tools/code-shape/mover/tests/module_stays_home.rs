//! A module's file holding no unit (its declarations and a testing module), one testing helper going up: the file keeps
//! its piece at home, its module and what stays there, the helper going in a piece of its own; nothing naming the module
//! reads it as moved.

mod common;

#[test]
fn a_module_file_holding_no_unit_keeps_its_home_piece() {
    common::moves_as_expected("module_stays_home");
}
