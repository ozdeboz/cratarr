//! The tests of app's methods on the moved, moved with them.

#[cfg(test)]
mod tests {
    use cratarr_store::moved::testing::{OLD, moved};
    use cratarr_store::moved::Walk;
    use crate::app::app_moved::AppMoved;

    /// A filter's condition can hold what the server does not read: the value alone is written, and only where it moved.
    #[test]
    fn a_filter_moves_its_ids_and_keeps_the_rest_of_itself() {
        let mut filters = serde_json::json!({
            "albums": { "on": ["a"], "conditions": [{ "axis": "album", "not": false, "value": { "kind": "any_of", "values": [OLD] }, "page": "keeps this" }] },
            "tracks": { "on": [], "conditions": [{ "axis": "genre", "not": false, "value": { "kind": "any_of", "values": [OLD] } }, { "half": "made" }] },
        });
        let mut walk = Walk::default();
        moved().filters(&mut filters, &mut walk);
        assert_eq!(filters["albums"]["conditions"][0]["value"]["values"], serde_json::json!(["al-7"]));
        assert_eq!(filters["albums"]["conditions"][0]["page"], "keeps this");
        assert_eq!(filters["tracks"]["conditions"][0]["value"]["values"], serde_json::json!([OLD]), "a genre's values are names, not ids");
        assert_eq!(filters["tracks"]["conditions"][1], serde_json::json!({ "half": "made" }));
        assert_eq!((walk.moved, walk.unmatched.len()), (1, 0));
    }
}
