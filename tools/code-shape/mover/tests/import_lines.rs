//! Dependencies whose production readers moved away, which only the uses left behind still named: a use says a crate is
//! read, and the import fixes drop or gate it (census 13e: store's `lofty`, cargo's unused-dependency stop). The line
//! goes with the last read; where the tests alone still read, it is theirs (`[dev-dependencies]`); where the test
//! helpers do, optional, by their feature. The list of the crates' edges is written after: an edge gone with its line
//! leaves it (the edge's own check fails on one listed and not there).

mod common;

#[test]
fn a_dependency_goes_with_its_last_reader_or_is_its_tests() {
    common::moves_as_expected("import_lines");
}
