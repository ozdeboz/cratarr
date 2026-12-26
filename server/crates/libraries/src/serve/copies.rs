//! Which copy of a record plays (docs/explanation/records-and-copies.md): the one place that decides. Pure.
//!
//! A copy is one folder's files of a record. Whoever asks, a copy in a library switched off never plays. Then the copy this
//! one request names; then the best quality among the kept libraries, the viewer's own music as any of them, a whole copy before
//! one short of tracks. An Incoming copy of a kept record plays only when named. Nothing here is remembered. Whether a record or
//! a track shows is another question, and has its own one answer: `crates::on_for`.
pub use cratarr_domain::settings::LibraryKind as Kind;
use cratarr_index::serve::copies::Copy;

/// A record's copies as copying judges them (S.1, `identity::lacks`): `short` where it says Short, whatever `copies.short` said; a
/// copy it cannot tell of (Unknown) counts as whole (OQ-Q). What RY01's offer reads, never what plays.
pub fn judged(copies: &[(Copy, cratarr_catalogue::catalogue::identity::Lacks)]) -> Vec<Copy> {
    copies.iter().map(|(c, l)| Copy { short: *l == cratarr_catalogue::catalogue::identity::Lacks::Short, ..c.clone() }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use cratarr_index::serve::copies::testing::{copy, flac, mp3, folder};
    use cratarr_index::serve::copies::Copy;
    use cratarr_index::serve::copies::replace_offers;
    use cratarr_index::serve::copies::replacing_copy;

    /// RY01.2: the own copy offered against Music's is the best one above it, as copying judges copies (S.1): never a short one
    /// beside Music's whole one, a tie, one switched off or parked, an Incoming copy or another main library's, nor a lossy one over
    /// Music's lossless (OQ-C); of two better, the best. One line per main library it beats (OQ-N). S.2 cases 3 and 4, through
    /// `lacks`: both short alike by their clean tags, Bob's is offered by its quality; Bob's short beside Music's whole, never.
    #[test]
    fn the_own_copy_offered_is_the_best_whole_one_above_musics() {
        use crate::catalogue::identity::lacks;
        use cratarr_catalogue::catalogue::identity::FileNumbers;
        use cratarr_catalogue::catalogue::identity::Judged;
        let music = mp3(0, Kind::Main, 320);
        let bob = flac(3, Kind::Own);
        assert_eq!(folder(replacing_copy(&[music.clone(), bob.clone()], &music, &[])), Some(3));
        assert_eq!(replacing_copy(&[music.clone(), Copy { short: true, ..bob.clone() }], &music, &[]), None, "short: never");
        assert_eq!(replacing_copy(&[music.clone(), mp3(2, Kind::Own, 320)], &music, &[]), None, "a tie is no better");
        assert_eq!(folder(replacing_copy(&[music.clone(), mp3(2, Kind::Own, 320), bob.clone()], &music, &[])), Some(3), "Bob's, beside Ann's tie");
        let hires = copy(2, Kind::Own, "FLAC", 3000, Some(24), Some(96_000));
        assert_eq!(folder(replacing_copy(&[music.clone(), bob.clone(), hires], &music, &[])), Some(2), "the best of two better");
        assert_eq!(replacing_copy(&[music.clone(), bob.clone()], &music, &[3]), None, "switched off or parked");
        assert_eq!(replacing_copy(&[music.clone(), flac(1, Kind::Incoming)], &music, &[]), None, "Incoming is today's Replace");
        assert_eq!(replacing_copy(&[music.clone(), flac(4, Kind::Main)], &music, &[]), None, "another main library's is Move's");
        let short_music = Copy { short: true, ..mp3(0, Kind::Main, 320) };
        assert_eq!(folder(replacing_copy(&[short_music.clone(), mp3(3, Kind::Own, 320)], &short_music, &[])), Some(3), "whole before short");
        assert_eq!(replacing_copy(std::slice::from_ref(&music), &music, &[]), None, "another record's FLAC is no copy of this one (OQ1)");
        let unread = copy(0, Kind::Main, "FLAC", 900, None, None);
        assert_eq!(replacing_copy(&[unread.clone(), mp3(3, Kind::Own, 320)], &unread, &[]), None, "OQ-C: lossy never over lossless");
        let waiting = flac(1, Kind::Incoming);
        assert_eq!(replacing_copy(&[waiting.clone(), bob.clone()], &waiting, &[]), None, "never against what is not a main library's");
        // OQ-N: one line per main library the own copy beats, none for one it does not; never two for one library.
        let second = Copy { order: 4, ..flac(4, Kind::Main) };
        let record = [music.clone(), Copy { dir: "A/C".into(), ..mp3(0, Kind::Main, 128) }, second, bob.clone()];
        let offers = replace_offers(&record, &[]);
        assert_eq!(offers.iter().map(|(o, m)| (o.folder.number(), m.folder.number(), m.dir.as_str())).collect::<Vec<_>>(), [(3, 0, "A/B")]);
        // Shortness as S.1 judges it, not `copies.short` alone.
        let tagged = |n: u32, total: u32| (1..=n).map(|t| FileNumbers { disc: Some(1), number: Some(t), total: Some(total) }).collect::<Vec<_>>();
        let said = |fewer: bool, files: Vec<FileNumbers>| lacks(&Judged { fewer_than_its_copies: fewer, files, ..Judged::default() });
        let lone = judged(&[(music.clone(), said(false, tagged(10, 10))), (bob.clone(), said(false, tagged(8, 10)))]);
        assert_eq!(replacing_copy(&lone, &lone[0], &[]), None, "Bob's short by his clean tags beside Music's whole, though copies.short says whole");
        let both = judged(&[(music.clone(), said(false, tagged(8, 10))), (bob.clone(), said(false, tagged(8, 10)))]);
        assert_eq!(folder(replacing_copy(&both, &both[0], &[])), Some(3), "S.2 case 3: both short alike, Bob's offered by quality");
        let fewer = judged(&[(music.clone(), said(false, tagged(10, 10))), (bob.clone(), said(true, tagged(8, 10)))]);
        assert_eq!(replacing_copy(&fewer, &fewer[0], &[]), None, "S.2 case 4: Bob's 8 of Music's 10, never");
        let untidy = judged(&[(music.clone(), said(false, tagged(10, 10))), (bob.clone(), said(false, vec![FileNumbers { total: None, ..tagged(1, 8)[0] }]))]);
        assert_eq!(folder(replacing_copy(&untidy, &untidy[0], &[])), Some(3), "tags that cannot say count as whole (OQ-Q)");
    }
}
