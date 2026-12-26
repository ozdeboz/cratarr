//! A source-reading test (`production(include_str!(…))`) of a file cut into several production pieces reads all of
//! them, in their source's order, each by its path from the test's file: `production(concat!(include_str!(…), …))`
//! (census 1's holding.rs reading incoming.rs, cut to domain and incoming).

mod common;

#[test]
fn a_source_reading_test_of_a_cut_file_reads_every_production_piece() {
    common::moves_as_expected("named_cut_production");
}
