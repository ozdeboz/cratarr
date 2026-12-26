//! A path naming a cut file: with an item's name after it (`<file>::<name>`), it names the piece holding that item; a
//! piece's own include of its file reads that piece. A cut file named bare, by a string or another file's include,
//! names its one production piece; with several it stays as written, and the run reports it with them. Another file's
//! include stays only where a piece keeps the file's path; where none does (no unit stays in its crate) it is
//! refused: which piece it means is not built yet.

mod common;

#[test]
fn a_name_after_a_cut_files_path_leads_to_its_piece() {
    common::moves_as_expected("named_cut");
}

#[test]
fn a_string_naming_a_cut_file_bare_whose_home_keeps_its_path_stays_reported() {
    let said = common::summary("named_cut_home");
    let why = "several production pieces: crates/a/src/util.rs, crates/b/src/util.rs";
    assert_eq!(said.kept, [format!("crates/c/src/lib.rs:9\tcrates/a/src/util.rs\t{why}")]);
}

#[test]
fn a_string_naming_a_cut_file_bare_with_several_production_pieces_stays_reported() {
    let (_, moved) = common::moved("named_cut_bare");
    let said = moved.unwrap_or_else(|e| panic!("the plan applies: {e}"));
    let why = "several production pieces: crates/b/src/util.rs, crates/c/src/util.rs";
    assert_eq!(said.kept, [format!("crates/a/src/place.rs:4\tcrates/a/src/util.rs\t{why}")]);
}

#[test]
fn an_include_of_a_cut_file_whose_home_leaves_is_refused() {
    common::refuses("named_cut_include", "crates/a/src/notes.rs: line 4: a path to crates/a/src/util.rs, cut; which piece it means is not built yet");
}
