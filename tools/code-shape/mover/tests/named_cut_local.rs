//! A local item's name after a cut file's path (a scan's helper inside a test) names the piece holding the item
//! around it.

mod common;

#[test]
fn a_local_items_name_after_a_cut_files_path_leads_to_its_piece() {
    common::moves_as_expected("named_cut_local");
}
