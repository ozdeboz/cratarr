//! A method the plan sends to a crate holding an owner's handle (the tool's handles table: each crate's handle, by its
//! struct's unit) goes to that handle: the impl's piece there names the handle as its receiver, the rest of the body
//! unchanged, `Self::m` of a method going to the same handle included. A call site the tool's table names (its receiver's
//! span, and what it becomes) is written as it says. A moved method naming its hub as Self (building or returning it)
//! is refused: a finding for the tool. A crate with no handle keeps the impl's refusal (impl_split).

mod common;

#[test]
fn methods_go_to_their_owners_handle_and_their_callers_reach_it() {
    common::moves_as_expected("impl_receiver");
}

#[test]
fn a_method_building_its_hub_is_refused() {
    common::refuses(
        "impl_receiver_self",
        "crates/a/src/extra.rs: line 6: a method going to b's handle (BDb) names its hub as Self: building or returning it",
    );
}

/// A member holding no unit (a macro's call, making nothing the index reads) follows what it names in the file, as an
/// item holding none does, and stays with the type when it names nothing there.
#[test]
fn a_member_holding_no_unit_stays_with_the_type() {
    common::moves_as_expected("impl_member_less");
}
