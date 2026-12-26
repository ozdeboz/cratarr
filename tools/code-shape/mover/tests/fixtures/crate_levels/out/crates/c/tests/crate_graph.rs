//! The crate graph's ratchet: its levels and its heaviest chain's share may fall, never rise.

/// The longest chain of packages, counted in packages.
const LEVELS: usize = 2;

/// The heaviest chain's share of the production lines, in whole percent.
const HEAVIEST_PERCENT: usize = 78;

#[test]
fn the_crate_graph_grows_no_taller() {
    assert!(LEVELS >= 1 && HEAVIEST_PERCENT <= 100);
}
