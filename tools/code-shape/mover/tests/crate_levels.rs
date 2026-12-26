//! The crate graph's ratchet (`crate_graph.rs`'s `LEVELS`, the longest chain of packages by their `[dependencies]`, and
//! `HEAVIEST_PERCENT`, the heaviest chain's share of the production lines): lowered to what the moved workspace
//! measures where the move lowers it; never raised.

mod common;

#[test]
fn the_crate_graphs_levels_fall_with_the_move() {
    let said = common::summary("crate_levels");
    assert_eq!(
        said.edges,
        ["crates/c/tests/crate_graph.rs\tLEVELS\t3 -> 2", "crates/c/tests/crate_graph.rs\tHEAVIEST_PERCENT\t100 -> 78"]
    );
}
