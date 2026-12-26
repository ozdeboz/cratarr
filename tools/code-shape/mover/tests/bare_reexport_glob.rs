//! A name read bare through a glob of another crate's module (`use fix_a::steps::*;`), bound there by a re-export the
//! move takes away (census 6: incoming's tests reading `BeatThisRow` through `use cratarr_store::catalogue::*;`): the
//! item where it is, its path in full in the name's place, as for a re-export binding it in the reading module.

mod common;

#[test]
fn a_name_read_through_a_glob_of_a_leaving_reexport_is_written_in_full() {
    common::moves_as_expected("bare_reexport_glob");
}
