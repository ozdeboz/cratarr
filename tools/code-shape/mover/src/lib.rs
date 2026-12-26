//! The mover (docs/versions/0.20.md, "The mover"): executes the code-shape tool's plan on a copy of the tree, the code
//! changing only in its paths, visibility, receiver and name.

pub mod accessors;
pub mod cut;
pub mod deletions;
pub mod edges;
pub mod edit;
pub mod forwards;
pub mod gate_lists;
pub mod hold;
pub mod impls;
pub mod imports;
pub mod tiers;
pub mod index;
pub mod inner;
pub mod layout;
pub mod lifts;
pub mod macros;
pub mod made;
pub mod manifest;
pub mod members;
pub mod mods;
pub mod named;
pub mod outside;
pub mod paths;
pub mod plan;
pub mod receiver;
pub mod run;
pub mod syms;
pub mod test_moves;
pub mod traits;
pub mod tree;
pub mod units;
pub mod unread_lines;
pub mod unused;
pub mod vis;
