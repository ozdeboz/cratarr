//! A test helper another crate's tests read after the move reads a private fn of its file whose format string captures
//! its own parameter, named as a function of an inline `#[cfg(test)]` module of the file is (census 7: rules'
//! index.rs, `artist_id(artist)`'s `{artist}` opening `mod tests` for its `artist()`, and the `#[global_allocator]` in
//! it): a capture a binding of the item names is no read of the file's, nor one of an item in another module of it.

mod common;

#[test]
fn a_format_capture_of_a_parameter_opens_no_gate() {
    common::moves_as_expected("open_gates_format_param");
}
