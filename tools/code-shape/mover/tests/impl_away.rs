//! An impl the move would put in neither its type's crate nor its trait's is refused: Rust allows an inherent impl only
//! in its type's crate, a trait's in its trait's or its type's. The methods the plan sends away from their types go to
//! the handle of the crate they go to where the tool's table gives one (impl_receiver); here b has none.

mod common;

#[test]
fn a_method_moving_away_from_its_type_is_refused() {
    common::refuses("impl_away", "crates/a/src/extra.rs: an impl of Kind would be in b, its type in a");
}
