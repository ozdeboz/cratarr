//! The page's types a moving file writes (ts-rs's derive, under the tests or the test helpers' feature) carry a type of
//! another crate's, whose writer that crate's feature turns on: where they go, each build that writes them turns that
//! feature on (the tests' by a dev line, the test helpers' by its feature's entry), with ts-rs as the crate it leaves
//! declared it; the crate they leave turns it on no more by its feature, and keeps its dev line, its tests' build
//! having had the feature through that alone.

mod common;

#[test]
fn the_page_types_a_moving_file_writes_turn_on_their_fields_writers_where_they_go() {
    common::moves_as_expected("ts_fields");
}
