//! A playlist's entries by id, and its edits as operations on them (0.12, decision 0087). Pure.
//!
//! - Every line has an entry id: a page makes an added line's, Cratarr gives each other line one (`matched`). The
//!   `.m3u` stays the truth: lines it gained elsewhere get new ids, lines it lost become removed entries.
//! - Membership merges as a set: an add of an entry known (there, or removed) changes nothing; a remove of one not there
//!   changes nothing. A removed entry is remembered with the entry before it then, so an add after it goes after its
//!   last known neighbour; an add after an entry never known goes at the end.
//! - The order: the last move by its time wins; a move older than the entry's last move or add changes nothing.

/// An entry id Cratarr makes: `s` and 12 hex digits from the system's random source.
pub fn new_id() -> String {
    format!("s{}", cratarr_core::random::random_hex(6))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_id_made_here_is_s_and_twelve_digits_never_the_same() {
        let (a, b) = (new_id(), new_id());
        assert!(a.starts_with('s') && a.len() == 13 && a != b);
    }
}
