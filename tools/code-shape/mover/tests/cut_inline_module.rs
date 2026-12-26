//! A cut file's inline module holding no unit, re-exports and a tests' module of its own: it stays with the file's home,
//! as written, where what it names stays (the open steps: decision 0115 point 3, kept in store until 0.21).

mod common;

#[test]
fn an_inline_module_holding_no_unit_stays_home() {
    common::moves_as_expected("cut_inline_module");
}
