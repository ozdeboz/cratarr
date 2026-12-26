//! The run's report of the trait methods keeping their bodies in their hub's crate (docs/versions/0.20.md, "The
//! mover": the traits; B1b's list): each one once, for B1b's count beside the tables'. A file of its own, as a fixture's
//! work folder is one per name.

mod common;

#[test]
fn the_run_reports_each_method_keeping_its_body_in_the_hubs_crate() {
    let said = common::summary("trait_in_store");
    assert_eq!(said.in_store, ["crates/store/src/userdata.rs#userdata/impl#[UserData]weight()."]);
}
