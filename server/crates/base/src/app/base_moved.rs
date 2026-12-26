//! Base's methods on the moved, as an extension trait the move made.
use serde_json::Value as Json;
use cratarr_store::moved::Moved;
use cratarr_store::moved::Walk;
use cratarr_store::moved::each;

/// What base asks of the moved.
pub trait BaseMoved {
    /// One field of `item` that holds a crate's id.
    fn crate_field(&self, item: &mut Json, name: &str, walk: &mut Walk);

    /// A left-out list as `Change::LeftOut` kept it, `lines` until the tracks.
    fn left_out(&self, left: &mut Json, walk: &mut Walk);

    /// A kept change of the journal (`Change`, as JSON), as it must read after the move: Undo holds a store against what the
    /// change left, so it must say what the store says. What names no album, artist or track of these stores is left.
    fn change(&self, change: &mut Json, walk: &mut Walk);
}

impl BaseMoved for Moved {
    fn crate_field(&self, item: &mut Json, name: &str, walk: &mut Walk) {
        if let Some(new) = item.get(name).and_then(Json::as_str).and_then(|id| self.crate_id(id, walk)) {
            item[name] = new.into();
        }
    }

    fn left_out(&self, left: &mut Json, walk: &mut Walk) {
        let Some(map) = left.as_object_mut() else { return };
        if let Some(lines) = map.remove("lines") {
            map.insert("tracks".to_string(), lines);
        }
        if let Some(tracks) = map.get_mut("tracks") {
            each(tracks, |held| self.track(held, walk));
        }
        if let Some(albums) = map.get_mut("albums") {
            each(albums, |id| self.id(id, walk));
        }
    }

    fn change(&self, change: &mut Json, walk: &mut Walk) {
        match change.get("kind").and_then(Json::as_str) {
            Some("crate") => {
                for side in ["before", "after"] {
                    if let Some(conditions) = change.get_mut(side).and_then(|c| c.get_mut("conditions")) {
                        self.conditions(conditions, walk);
                    }
                }
            }
            Some("left_out") => {
                self.crate_field(change, "crate_id", walk);
                for side in ["before", "after"] {
                    if let Some(left) = change.get_mut(side) {
                        self.left_out(left, walk);
                    }
                }
            }
            Some("excluded") => {
                for side in ["before", "after"] {
                    if let Some(tracks) = change.get_mut(side) {
                        each(tracks, |held| self.track(held, walk));
                    }
                }
            }
            Some("added") => {
                self.crate_field(change, "crate_id", walk);
                for side in ["before", "after"] {
                    if let Some(conditions) = change.get_mut(side) {
                        self.conditions(conditions, walk);
                    }
                }
            }
            _ => {}
        }
    }

}
