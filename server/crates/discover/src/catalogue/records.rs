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
use cratarr_domain::ids::ArtistId;
#[cfg(test)]
use cratarr_store::catalogue::Catalogue;

pub use cratarr_catalogue::catalogue::identity::Ref;
use cratarr_discography::discography_catalogue::records::LISTLESS_MBIDS;

/// Whether an artist has no list of their own (Z1, 0.16's rule carried: Discover never read one): a compilation's album artist,
/// "Various Artists", by their name (`crates::various`) or by the id MusicBrainz knows them by (`refs`), and MusicBrainz's
/// "[unknown]". Their list is never read, and their records not had are listed nowhere.
pub fn listless<'r>(name: &str, refs: impl IntoIterator<Item = &'r cratarr_catalogue::catalogue::identity::Ref>) -> bool {
    cratarr_rules::crates::various(name) || refs.into_iter().any(|r| r.source == "musicbrainz" && r.kind == "artist" && LISTLESS_MBIDS.contains(&r.value.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use cratarr_discography::discography_catalogue::testing::listed_not_had;
    use cratarr_discography::discography_catalogue::records::Listing;
    use cratarr_discography::discography_catalogue::DiscographyCatalogue;
    use crate::discover_catalogue::DiscoverCatalogue;

    /// SCENARIOS-CI CI.6: a list row goes to the record holding its release group, credited or not, before any record of its title.
    /// Garden City Movement's two "Entertainment" rows: the digital edition's group held by a record nobody is credited on; the CD a
    /// Discogs release, credited. Both show; the EP's row joins the CD by its title, as before.
    #[test]
    fn a_row_goes_to_its_groups_holder_before_a_namesake() {
        let (digital_group, ep_group) = ("6f1c8b03-1576-4f27-bd9d-cb209328895d", "2fc2fe97-597c-45f4-99c6-87261b00d4ee");
        let cat = Catalogue::open(None).unwrap();
        let artist = cat.file().write_blocking(|cat_tx| cat.artist_for(cat_tx, "Garden City Movement")).unwrap();
        let digital = listed_not_had(&cat, "Entertainment", Some("ep"), &[("musicbrainz", "release-group", digital_group)]);
        let cd = listed_not_had(&cat, "Entertainment", Some("ep"), &[("discogs", "release", "5316677")]);
        assert!(cat.file().write_blocking(|cat_tx| cat.credit_listed(cat_tx, cd, ArtistId::from_raw(artist))).unwrap());
        let row = |g: &str| Listing {
            title: "Entertainment".into(),
            artist: "Garden City Movement".into(),
            kind: Some("ep".into()),
            refs: vec![cratarr_catalogue::catalogue::identity::Ref::new("musicbrainz", "release-group", g)],
            ..Listing::default()
        };
        cat.file().write_blocking(|cat_tx| cat.keep_artist_rows(cat_tx, ArtistId::from_raw(artist), "musicbrainz", &[row(digital_group), row(ep_group)], true)).unwrap();
        let shown: Vec<Option<i64>> = cat
            .not_had_of(ArtistId::from_raw(artist))
            .unwrap()
            .iter()
            .map(|n| match n {
                cratarr_discography::discography_catalogue::artist_rows::NotHad::Record(q) => Some(q.row.id),
                cratarr_discography::discography_catalogue::artist_rows::NotHad::Row(_) => None,
            })
            .collect();
        assert!(shown.contains(&Some(digital)), "the group's holder shows, credited or not: {shown:?}");
        assert!(shown.contains(&Some(cd)), "{shown:?}");
        assert_eq!(shown.len(), 2, "the EP's row joins the CD by its title: {shown:?}");
    }
}
