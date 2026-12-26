//! A moved fn reading a private field no moved method reads (census 1's `cat.catalogue_file` in a test the
//! discography's tests took): the field stays private and gains an accessor, as the owner's ruling for hubs' fields
//! says (2026-12-17), and the read calls it. A private field read from another crate cannot compile as it is.

mod common;

#[test]
fn a_private_field_read_from_another_crate_reads_its_accessor() {
    common::moves_as_expected("field_read_from_afar");
}
