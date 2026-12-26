//! A test helper another crate's tests read after the move, opened to the test helpers' feature, setting a
//! `#[cfg(test)]` field its file builds its struct with under `#[cfg(test)]` (census 3: accounts' sessions.rs,
//! `fail_next_read`): the field opens with it, and so does where the struct is built with it.

mod common;

#[test]
fn an_opened_field_opens_where_its_file_builds_its_struct() {
    common::moves_as_expected("open_gates_field");
}
