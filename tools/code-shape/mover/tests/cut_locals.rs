//! A local item (one in a block, as a function's own types) is no unit of its own: it goes with the item holding it,
//! though the index gives local items of one name in one module one symbol, the module's own item of that name
//! included; the plan moving one apart is refused.

mod common;

#[test]
fn a_cut_files_local_items_go_with_the_items_holding_them() {
    common::moves_as_expected("cut_locals");
}

#[test]
fn a_local_item_the_plan_moves_apart_from_the_item_holding_it_is_refused() {
    common::refuses("cut_locals_apart", "crates/a/src/book.rs#book/LIMIT.: a local item goes with the item holding it");
}

#[test]
fn a_cut_files_local_item_and_the_modules_item_of_its_name_part_ways() {
    common::moves_as_expected("cut_locals_mixed");
}
