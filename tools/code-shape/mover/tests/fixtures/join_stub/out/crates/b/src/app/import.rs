//! One import: what a source brings, matched.
pub mod history;
pub use history::{Listened, into_history};
use std::collections::HashMap;

/// A source's items by their number.
pub fn matcher() -> HashMap<u32, u32> {
    HashMap::new()
}
