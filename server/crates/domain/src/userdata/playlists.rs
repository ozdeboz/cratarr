//! The playlists (decision 0101 point 12): each one a row of its own, its entries rows of theirs. A Music folder's `.m3u`
//! files are brought in once (`import_playlists`), when the folder is first known. The store (`crate::playlists::Store`)
//! writes a `.m3u` copy out after each change and never reads one back.
//!
//! A playlist is known by its id everywhere outside its store (the API, Subsonic, the change log, favourites, its
//! spoken names), so a rename changes nothing there; its store addresses it by its owner and its name, unique per
//! owner whatever the case. The keys 0.15 knew it by (its name, `owner/name` another's) lead to its id
//! (`playlist_moved`). Every write matches the new lines to the entries kept (crate::playlist_ops: by order and
//! content), so an entry keeps its id and when it came, and is logged (decision 0087) in the same transaction. An
//! entry is the record's track (decision 0101 point 11), its line where its file was last seen: one whose file went is
//! kept, missing, with its track, and leads to the track's file again where it is found (`relink_playlists`).

/// Whether `text` has the shape of a playlist's id (`new_id`).
pub fn is_id(text: &str) -> bool {
    text.strip_prefix("pl-").is_some_and(|h| h.len() == 12 && h.bytes().all(|b| b.is_ascii_hexdigit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_playlists_id_is_pl_and_twelve_hex_digits() {
        assert!(is_id("pl-0123456789ab"));
        for other in ["0123456789ab", "pl-", "pl-0123456789a", "pl-0123456789abc", "pl-0123456789xy"] {
            assert!(!is_id(other), "{other}");
        }
    }
}
