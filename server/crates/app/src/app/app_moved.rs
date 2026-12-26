//! App's methods on the moved, as an extension trait the move made.
use serde_json::Value as Json;
use cratarr_store::moved::Moved;
use cratarr_store::moved::Walk;

/// What app asks of the moved.
pub trait AppMoved {
    /// The preference `filters`: every list's filter, by the list.
    fn filters(&self, filters: &mut Json, walk: &mut Walk);
}

impl AppMoved for Moved {
    fn filters(&self, filters: &mut Json, walk: &mut Walk) {
        for filter in filters.as_object_mut().into_iter().flat_map(|f| f.values_mut()) {
            if let Some(conditions) = filter.get_mut("conditions") {
                self.conditions(conditions, walk);
            }
        }
    }

}

#[cfg(test)]
#[path = "app_moved_tests.rs"]
mod app_moved_tests;
