//! Uses a file keeps after its production readers moved away, read by its tests or its test helpers alone through
//! `use super::*` (census 13e: seventeen, discography's artists.rs `Catalogue` among them, dropped by the import fixes
//! as the library's build leaves them unread, and four crates' tests built no more): each takes its readers' gate, a
//! name of a use others still read on a line of its own; one nothing reads goes. A trait only
//! type-checking finds unread, a method of a type's own having its method's name, is said on its own and with no fix
//! (census 13: store's placement.rs `Source`): it is judged and cut out the same,
//! in one edit with the other names of its use (census 13f: `Library` and `Source`, each edited alone, left `Source` twice).

mod common;

#[test]
fn a_use_only_tests_read_after_the_move_takes_their_gate() {
    common::moves_as_expected("import_gated");
}
