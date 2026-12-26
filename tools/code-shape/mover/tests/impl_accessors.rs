//! A method going to a handle that reads its hub (the owner, 2026-12-17, by question): the handle holds its hub, under
//! the name the tool's hubs table gives (the mover checks it, and never adds it). A read `self.f` of a private field
//! becomes `self.<hub>.f()`, the hub gaining that accessor (`pub fn f(&self) -> &T`, the field staying private, the
//! accessor listed for the ratchet); a call `self.m()` of a method staying with the hub becomes `self.<hub>.m()`, the
//! method widened. A write to the hub's field is refused: not built yet.

mod common;

#[test]
fn a_moved_method_reads_its_hub_through_the_handles_hub_and_an_accessor() {
    common::moves_as_expected("impl_accessors");
}

#[test]
fn a_moved_method_writing_its_hubs_field_is_refused() {
    common::refuses(
        "impl_accessor_write",
        "crates/a/src/extra.rs: line 7: a method going to b's handle (BDb) writes its hub's field n: not built yet",
    );
}
