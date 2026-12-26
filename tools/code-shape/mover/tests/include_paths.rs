//! A path written from somewhere else, include_str!'s from its file's folder and one joined to CARGO_MANIFEST_DIR from
//! its crate's, leads after the move where it led before: to the file read, where that file goes.

mod common;

#[test]
fn a_path_written_from_a_file_or_its_crate_leads_where_it_led() {
    common::moves_as_expected("include_paths");
}
