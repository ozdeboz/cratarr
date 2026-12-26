//! Which new file is a gone file that moved (decision 0011 §4). Only for changes made outside Cratarr: Cratarr's own
//! moves and replacements write the track id themselves. Pure.
//!
//! A pair is made only when it is unambiguous both ways: one new file and one gone file fit, and no other. The gone
//! files of one track are one fit: they are its copies, and any of them gives the new file the same id. The surest fit
//! comes first: a `mv` keeps a file's size and modified time, which together with its length say it is that file, whatever it is
//! called now and whatever it says of itself. Short of that, tags alone never pair two files, so retagging or a format
//! change made elsewhere gives a new id rather than a wrong one.
use cratarr_catalogue::catalogue::identity::FileNumbers;
use cratarr_catalogue::catalogue::identity::Judged;
use cratarr_catalogue::catalogue::identity::Lacks;

/// Whether a copy lacks tracks, for copying (S.1, OQ-Q (b)): fewer of its record's tracks than its copies together; else a track of
/// the counting list; else what MusicBrainz's check found missing. Where a list or the check says it is all there, it is whole.
/// Else its files' tags, only where they are clean (`tags_say`): fewer files than their total is short, all of it whole; tags
/// that cannot say, or no files, are Unknown. Pure: `copies.short`, and what plays, are not this.
pub fn lacks(c: &Judged) -> Lacks {
    if c.fewer_than_its_copies || c.short_of_list == Some(true) || c.checked.is_some_and(|m| m.has < m.of) {
        return Lacks::Short;
    }
    if c.short_of_list == Some(false) || c.checked.is_some() {
        return Lacks::Whole;
    }
    match tags_say(&c.files) {
        Some(true) => Lacks::Short,
        Some(false) => Lacks::Whole,
        None => Lacks::Unknown,
    }
}

/// Whether a copy's files say it lacks tracks, where they can: every file numbered and carrying a total; numbered discs on all or
/// none; on each disc one total, its numbers distinct and none beyond it. Then short where a disc holds fewer files than its
/// total. None where they cannot say (a file with no total, two numbered alike, more numbers than the total, totals that
/// disagree), or there are no files.
fn tags_say(files: &[FileNumbers]) -> Option<bool> {
    if files.is_empty() || files.iter().any(|f| f.number.is_none() || f.total.is_none()) {
        return None;
    }
    if files.iter().any(|f| f.disc.is_some()) && files.iter().any(|f| f.disc.is_none()) {
        return None;
    }
    let mut discs: std::collections::BTreeMap<Option<u32>, Vec<&FileNumbers>> = std::collections::BTreeMap::new();
    for f in files {
        discs.entry(f.disc).or_default().push(f);
    }
    let mut short = false;
    for on in discs.values() {
        let total = on[0].total?;
        let numbers: std::collections::BTreeSet<u32> = on.iter().filter_map(|f| f.number).collect();
        if on.iter().any(|f| f.total != Some(total)) || numbers.len() != on.len() || numbers.iter().any(|n| *n > total) {
            return None;
        }
        short |= (on.len() as u32) < total;
    }
    Some(short)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cratarr_catalogue::catalogue::identity::FileNumbers;
    use cratarr_catalogue::catalogue::identity::Judged;
    use cratarr_catalogue::catalogue::identity::Lacks;
    use cratarr_catalogue::catalogue::identity::Missing;

    /// S.1: a copy lacks tracks by its copies, its counting list, MusicBrainz's check, or its clean tags, in that order; tags that
    /// cannot say are Unknown, which copies.
    #[test]
    fn a_copy_lacks_tracks_by_its_copies_its_list_its_check_or_its_clean_tags() {
        let lone = Judged::default;
        let tagged = |n: u32, total: u32| (1..=n).map(|t| FileNumbers { disc: Some(1), number: Some(t), total: Some(total) }).collect::<Vec<_>>();
        assert_eq!(lacks(&Judged { files: tagged(3, 8), ..lone() }), Lacks::Short, "3 of 8, every file agreeing");
        assert_eq!(lacks(&Judged { files: tagged(8, 8), ..lone() }), Lacks::Whole);
        let mut twice = tagged(8, 8);
        twice[1].number = Some(1);
        assert_eq!(lacks(&Judged { files: twice, ..lone() }), Lacks::Unknown, "two files numbered 1: the tags cannot say");
        assert_eq!(lacks(&Judged { files: vec![FileNumbers { total: None, ..tagged(1, 8)[0] }], ..lone() }), Lacks::Unknown);
        assert_eq!(lacks(&Judged { checked: Some(Missing { has: 14, of: 15 }), files: tagged(14, 14), ..lone() }), Lacks::Short, "the check wins over tags");
        assert_eq!(lacks(&Judged { fewer_than_its_copies: true, files: tagged(10, 10), ..lone() }), Lacks::Short, "relative first");
        // The list: a listed track lacking is short; a list held whole is whole, whatever the tags say.
        assert_eq!(lacks(&Judged { short_of_list: Some(true), files: tagged(10, 10), ..lone() }), Lacks::Short);
        assert_eq!(lacks(&Judged { short_of_list: Some(false), files: tagged(3, 8), ..lone() }), Lacks::Whole);
        assert_eq!(lacks(&Judged { checked: Some(Missing { has: 15, of: 15 }), ..lone() }), Lacks::Whole, "the check found nothing missing");
        // Totals that disagree, more numbers than the total, a number past it: Unknown, never short.
        let mut disagree = tagged(3, 8);
        disagree[2].total = Some(9);
        assert_eq!(lacks(&Judged { files: disagree, ..lone() }), Lacks::Unknown);
        assert_eq!(lacks(&Judged { files: tagged(9, 8), ..lone() }), Lacks::Unknown);
        // Two discs, each whole by its own total; one short of its own.
        let disc = |d: u32, n: u32, total: u32| (1..=n).map(move |t| FileNumbers { disc: Some(d), number: Some(t), total: Some(total) });
        assert_eq!(lacks(&Judged { files: disc(1, 5, 5).chain(disc(2, 4, 4)).collect(), ..lone() }), Lacks::Whole);
        assert_eq!(lacks(&Judged { files: disc(1, 5, 5).chain(disc(2, 3, 4)).collect(), ..lone() }), Lacks::Short);
        assert_eq!(lacks(&lone()), Lacks::Unknown, "nothing to go by");
        assert!(cratarr_base::catalogue::identity::copies(Lacks::Unknown) && cratarr_base::catalogue::identity::copies(Lacks::Whole) && !cratarr_base::catalogue::identity::copies(Lacks::Short), "Unknown counts as whole for copying");
        assert_eq!(FileNumbers::of(Some("05/08"), None, Some("1/2")), FileNumbers { disc: Some(1), number: Some(5), total: Some(8) });
        assert_eq!(FileNumbers::of(Some("5"), Some("8"), None), FileNumbers { disc: None, number: Some(5), total: Some(8) });
    }
}
