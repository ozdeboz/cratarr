//! Which new file is a gone file that moved (decision 0011 §4). Only for changes made outside Cratarr: Cratarr's own
//! moves and replacements write the track id themselves. Pure.
//!
//! A pair is made only when it is unambiguous both ways: one new file and one gone file fit, and no other. The gone
//! files of one track are one fit: they are its copies, and any of them gives the new file the same id. The surest fit
//! comes first: a `mv` keeps a file's size and modified time, which together with its length say it is that file, whatever it is
//! called now and whatever it says of itself. Short of that, tags alone never pair two files, so retagging or a format
//! change made elsewhere gives a new id rather than a wrong one.

// SE2: the folds are the domain's, pure, below the records that read them too.
pub use cratarr_domain::identity::{fold, title_key};
use cratarr_catalogue::catalogue::identity::Known;
use cratarr_catalogue::catalogue::identity::Ref;
use cratarr_catalogue::catalogue::identity::same_tracks;

/// Whether two listings are one record (decision 0100 point 4; the map's `same_release`, named apart from [`same_release`], the
/// very same MusicBrainz release). A link from either side to the other's decides, both ways: a release or an album page names
/// one record, so the same value is one record and another is two; two release groups or masters that differ are two, and the
/// same one says nothing, as a deluxe edition and the standard one share theirs (G1). Without a link, the artist, the title and
/// the tracks, by [`same_tracks`]. Else two: a name alone never merges, nor a list with no lengths (OQ8 (a)).
pub fn same_listing(a: &Known, b: &Known) -> bool {
    let links = |k: &Known| k.refs.iter().chain(&k.says).cloned().collect::<Vec<Ref>>();
    let (left, right) = (links(a), links(b));
    let pairs = || left.iter().flat_map(|x| right.iter().filter(move |y| x.source == y.source && x.kind == y.kind).map(move |y| (x, y)));
    if pairs().any(|(x, y)| matches!(x.kind.as_str(), "release" | "album") && x.value == y.value) {
        return true;
    }
    if pairs().any(|(x, y)| x.value != y.value) {
        return false;
    }
    !a.title.is_empty() && a.artist == b.artist && a.title == b.title && same_tracks(&a.tracks, &b.tracks)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cratarr_catalogue::catalogue::identity::Known;
    use cratarr_catalogue::catalogue::identity::Listed;
    use cratarr_catalogue::catalogue::identity::Ref;

    fn known(refs: &[(&str, &str, &str)], says: &[(&str, &str, &str)], title: &str, tracks: &[(&str, i64)]) -> Known {
        let links = |l: &[(&str, &str, &str)]| l.iter().map(|(s, k, v)| Ref::new(s, k, v)).collect();
        Known { refs: links(refs), says: links(says), artist: fold("Glass Harbour"), title: fold(title), tracks: tracks.iter().map(|(t, ms)| Listed::of(t, *ms)).collect() }
    }

    const TWO: [(&str, i64); 2] = [("Slack Water", 200_000), ("Neap", 180_000)];

    /// 0100 point 4: a link from one side to the other's names the very record, whatever either calls it.
    #[test]
    fn a_link_decides_yes() {
        let mb = known(&[("musicbrainz", "release", "r1"), ("musicbrainz", "release-group", "g1")], &[("discogs", "release", "2000001")], "Tide Tables", &[]);
        let discogs = known(&[("discogs", "release", "2000001"), ("discogs", "master", "1000001")], &[], "Tide Tables (Remastered)", &[]);
        assert!(same_listing(&mb, &discogs) && same_listing(&discogs, &mb), "MusicBrainz's link to Discogs' release, either way round");
        let page = known(&[("bandcamp", "album", "https://glassharbour.bandcamp.com/album/tide-tables")], &[], "Tide Tables", &[]);
        let linked = known(&[("musicbrainz", "release", "r1")], &[("bandcamp", "album", "https://glassharbour.bandcamp.com/album/tide-tables")], "Another Name", &[]);
        assert!(same_listing(&page, &linked), "MusicBrainz's link to a Bandcamp album");
        let pressing = known(&[("musicbrainz", "release", "r1")], &[("discogs", "release", "2000009")], "Tide Tables", &[]);
        assert!(same_listing(&mb, &pressing), "the same release, whatever another source's pressing");
    }

    #[test]
    fn a_link_decides_no() {
        let a = known(&[("musicbrainz", "release", "r1")], &[("discogs", "release", "2000001")], "Tide Tables", &TWO);
        assert!(!same_listing(&a, &known(&[("discogs", "release", "2000002")], &[], "Tide Tables", &TWO)), "another release: two, though name and tracks are one");
        let group = |g: &str| known(&[("musicbrainz", "release-group", g)], &[], "Tide Tables", &TWO);
        assert!(!same_listing(&group("g1"), &group("g2")), "another release group");
        let deluxe = known(&[("musicbrainz", "release-group", "g1")], &[], "Tide Tables", &[("Slack Water", 200_000), ("Neap", 180_000), ("Bonus", 90_000)]);
        assert!(!same_listing(&group("g1"), &deluxe), "one group says nothing (a deluxe edition shares it, G1), and the tracks are others");
    }

    #[test]
    fn a_tracklist_merges() {
        let bandcamp = known(&[("bandcamp", "album", "https://glassharbour.bandcamp.com/album/tide-tables")], &[], "Tide Tables", &[("Slack Water", 201_000), ("Neap (feat. A Guest)", 180_000)]);
        assert!(same_listing(&known(&[("musicbrainz", "release-group", "g1")], &[], "Tide Tables", &TWO), &bandcamp), "no link between them: artist, title and tracks");
        let group = known(&[("musicbrainz", "release-group", "g1")], &[], "Tide Tables", &TWO);
        assert!(same_listing(&group, &group.clone()), "one group says nothing, and the tracks do");
    }

    #[test]
    fn a_name_alone_never_merges() {
        let (mb, discogs) = (known(&[("musicbrainz", "release-group", "g1")], &[], "Tide Tables", &[]), known(&[("discogs", "master", "1000001")], &[], "Tide Tables", &[]));
        assert!(!same_listing(&mb, &discogs), "no link, no tracks: two");
        assert!(!same_listing(&known(&[], &[], "Tide Tables", &[]), &known(&[], &[], "Tide Tables", &[])));
        assert!(!same_listing(&known(&[], &[], "", &TWO), &known(&[], &[], "", &TWO)), "nor tracks with no name");
    }
}
