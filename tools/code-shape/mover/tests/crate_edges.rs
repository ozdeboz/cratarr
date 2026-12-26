//! The list of the crates' edges against the owner order (`crate-edges.txt`, beside the workspace or above it: the
//! server's crate_edges test's): a listed edge the move takes away leaves it; an edge the move makes against the order
//! (up or across a tier, or to or from a crate with none) joins it; no other.

mod common;

#[test]
fn the_crate_edges_list_follows_the_moves_manifests() {
    let said = common::summary("crate_edges");
    assert_eq!(said.edges, ["crate-edges.txt\tgone\tfix-b -> fix-c", "crate-edges.txt\tmade\tfix-a -> fix-c"]);
}
