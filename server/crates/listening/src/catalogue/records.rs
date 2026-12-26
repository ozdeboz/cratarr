//! A record's references (decision 0100, step 7 of docs/explanation/records-and-copies.md): its id at each source that knows it, and the
//! tracklist each gives, beside the record's own row. A record had or not, one a discography names, the same rows.
//!
//! - **A link finds its subject.** A source's release, album page, artist or label is one subject's alone, so the record a pasted
//!   link or a file's tag names is found by it. A release group or a master is not: a deluxe edition and the standard one are one
//!   group and one master, and two records by the same-record rule, so every record of one is found (G1).
//! - **Kept as found, the hand first.** A reference is kept with when it was first found and how (`files`, `link`, `search`,
//!   `hand`): found again it stays as it was, but for a surer way, and a hand never gives way to a guess. A reference one subject
//!   holds alone goes to another by hand, or to a certain match where no hand holds it; a retired record holds none.
//! - **The tracklist that counts** is the record's `counting`: worked out from the lists and the files (`identity::counting`)
//!   until one is chosen by hand (0.14's "Use this"), which a worked-out one never replaces.
//!
//! The table is `"references"`, quoted in every statement: REFERENCES is SQLite's keyword, with no fallback to a name.

#[cfg(test)]
mod tests {

    /// R28 (N11): of two albums under one loose name, the import matcher's loose step finds the older, as its exact step does, the
    /// albums being added newest first (the step's look-alikes, W2).
    #[test]
    fn the_loose_matcher_keeps_the_older_record() {
        let mut m = crate::app::import::Matcher::default();
        m.add_album("2", "Tide Tables (Live)", Some("Glass Harbour"));
        m.add_album("1", "Tide Tables (Remaster)", Some("Glass Harbour"));
        assert_eq!(m.find_album_by("Tide Tables (Deluxe)", "The Glass Harbour"), Some("1"));
    }
}
