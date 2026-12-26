//! A test helper another crate's tests read after the move, opened to the test helpers' feature, reading `#[cfg(test)]`
//! consts of its file by name and in a format string alone (census 3: records' words/store.rs, `fixture()` opened and
//! the FIXTURE it reads left to the tests alone): what it reads is opened with it.

mod common;

#[test]
fn an_opened_helpers_own_reads_in_its_file_are_opened_with_it() {
    common::moves_as_expected("open_gates_reads");
}
