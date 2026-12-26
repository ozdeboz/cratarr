//! B1a, the move's first half (docs/versions/0.20.md, "The mover"): with it on, each method bound for an owner's handle
//! (an inherent impl's member of a hub staying where it is, going to a crate the handles table gives a handle, and not
//! among the tool's lifts) stays where it is, its impl block kept in the hub's file, and all else moves. A whole file
//! holding such a method is cut: its hub impls stay, the rest goes. The callers moving up still call the hub's methods,
//! down; the call sites and the hubs' fields wait for B1b.

mod common;

#[test]
fn a_hub_s_methods_bound_for_handles_stay_and_all_else_moves() {
    common::moves_as_expected("b1a_hold");
}

#[test]
fn b1a_without_a_handles_table_is_refused() {
    // With no handles table the hold would keep nothing back, every handle-bound method moving in B1a.
    common::refuses("b1a_no_handles", "--b1a needs the handles table");
}
