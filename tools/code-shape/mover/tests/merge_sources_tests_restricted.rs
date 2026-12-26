//! A hub's tests module split between crates, a test going reading through `use super::*` a name of a private use's
//! braces (`use crate::request::{Lidarr, On};`, read as `On { .. }`) and one of a `pub(crate)` re-export (`kept`),
//! neither of which the hub's glob reaches from another crate (census 6: app's requests tests reading `On` and
//! `cover_kept`): each is carried as an import where the test lands.

mod common;

#[test]
fn a_moved_tests_reads_of_private_and_crate_visible_uses_are_carried() {
    common::moves_as_expected("merge_sources_tests_restricted");
}
