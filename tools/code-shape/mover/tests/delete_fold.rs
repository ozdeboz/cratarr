//! Deleting a file's every unit (docs/versions/0.20.md, "The mover": the deletions) deletes the file only where nothing
//! of it is kept: a crate's root stays with its crate, and a file declaring a module the plan keeps stays declaring it;
//! each loses its units as a cut does. A crate the plan empties is refused: the move drops no crate. One whose own files
//! all leave while others' units arrive is not emptied: its root stays, cut, and declares what arrives.

mod common;

#[test]
fn a_root_and_a_kept_modules_declarer_lose_their_units_and_stay() {
    common::moves_as_expected("delete_fold_kept");
}

#[test]
fn a_renamed_crate_whose_files_all_leave_keeps_its_root_for_what_arrives() {
    common::moves_as_expected("delete_fold_arrivals");
}

#[test]
fn a_crate_the_plan_empties_is_refused() {
    common::refuses("delete_fold_emptied", "crates/b/src/lib.rs: the plan empties crate b; dropping a crate is not built yet");
}
