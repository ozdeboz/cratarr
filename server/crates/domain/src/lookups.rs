//! The outside lookups' small decisions (SCENARIOS-LOOKUPS; the owner's rule of 2026-11-21 04:43: a GET reads only what is stored,
//! every outside lookup is a job begun by an open or a schedule). Pure: the words, the times and what is kept are handed in.
//!
//! - **A typed search's key** ([`search_key`], LK.D8): one Cratarr-owned job a query, whoever asks: its words folded (case and
//!   spaces), its sources and kinds as a set, its page (`limit`, `offset`: Find's next page is another key). No words, no search.
//! - **Discover's look at its open** ([`look_due`], LK.D5; OQ-LK-1 (a)): begun when the last is over a day old and none runs, today's
//!   GET condition moved onto the open; after a look by night, the pages it left are read ([`open_begins`], LOOK-5).
//! - **Discover's look by night** ([`night_looks`], LOOK-5): for whom, and when.
//! - **A source that answers nothing now** ([`answers_nothing`], LOOK-1): when a look, or the job that asks again, asks it no more.

/// The sources a typed search asks by default, in their order (LK.D8).
pub const SEARCH_SOURCES: [&str; 2] = ["musicbrainz", "discogs"];
/// The kinds of row a typed search lists by default (LK.D8; SLB's labels the third).
pub const SEARCH_KINDS: [&str; 3] = ["albums", "artists", "labels"];

/// A query's words as they were asked, folded: lower case, one space between, none around. What is kept for a search is kept by them:
/// a source reads two spellings of the same letters ("r.e.m.", "rem") as two questions.
pub fn folded(q: &str) -> String {
    q.split_whitespace().map(str::to_lowercase).collect::<Vec<_>>().join(" ")
}

/// A typed search's key (LK.D8): `q`'s words folded (lower case, one space between, none around), the `sources` and `kinds` asked
/// (each a set, in the defaults' order; none given: the defaults; an unknown one dropped), and the page. None: no words, or no source
/// or kind left.
pub fn search_key(q: &str, sources: &[String], kinds: &[String], limit: usize, offset: usize) -> Option<String> {
    let words = folded(q);
    if words.is_empty() {
        return None;
    }
    // Each a set, in the defaults' order: none given, the defaults; an unknown one dropped.
    let pick = |given: &[String], all: &[&'static str]| -> String {
        let picked: Vec<&str> = all.iter().copied().filter(|a| given.is_empty() || given.iter().any(|g| g.trim().eq_ignore_ascii_case(a))).collect();
        picked.join(",")
    };
    let (sources, kinds) = (pick(sources, &SEARCH_SOURCES), pick(kinds, &SEARCH_KINDS));
    if sources.is_empty() || kinds.is_empty() {
        return None;
    }
    Some(format!("{words}|{sources}|{kinds}|{limit}|{offset}"))
}

/// Whether Discover's open begins the account's look (LK.D5): the last look over `fresh` seconds old at `now` (or none yet), and
/// none running.
pub fn look_due(last: Option<i64>, running: bool, now: i64, fresh: i64) -> bool {
    !running && last.is_none_or(|at| now - at > fresh)
}

/// Whether a source that left so many questions in a row unanswered is asked no more for now (LOOK-1): none after them would be
/// answered either.
pub fn answers_nothing(in_a_row: usize) -> bool {
    in_a_row >= 3
}

/// An account's look as kept: when it was made (epoch s), and how many nights in a row Cratarr made it by itself (none: it is
/// somebody's, or they have opened Discover since).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Looked {
    pub at: i64,
    pub nights: u32,
}

/// The night's hours, where the account is.
const NIGHT_HOURS: std::ops::Range<i64> = 2..6;
/// The hour the night reads no more artists' lists from.
const LISTS_END: i64 = 4;
/// A look younger than this is not made again by night.
const NIGHT_APART_SECS: i64 = 12 * 3600;
/// An account that has not opened Discover for so many days is not looked for by night.
const NIGHT_DAYS_MOST: u32 = 14;

/// Whether the night looks for the account now (LOOK-5): at night where it is (`zone`, seconds east of UTC), half a day after its last
/// look or more, but not once two weeks have passed without its opening Discover: so many nights in a row, or a last look so old.
pub fn night_looks(last: Looked, now: i64, zone: i64) -> bool {
    let hour = (now + zone).rem_euclid(86_400) / 3600;
    let age = NIGHT_APART_SECS..i64::from(NIGHT_DAYS_MOST) * 86_400;
    NIGHT_HOURS.contains(&hour) && last.nights < NIGHT_DAYS_MOST && age.contains(&(now - last.at))
}

/// When a night ends, its parts apart (LOOK-5), in epoch seconds: the artists' lists are read until `lists`, the looks ask until
/// `looks`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NightEnds {
    pub lists: i64,
    pub looks: i64,
}

/// When the night at `now` ends where the account is (`zone`, seconds east of UTC): its lists at four, so the looks have two hours, and
/// its looks at six.
pub fn night_ends(now: i64, zone: i64) -> NightEnds {
    let midnight = (now + zone).div_euclid(86_400) * 86_400 - zone;
    NightEnds { lists: midnight + LISTS_END * 3600, looks: midnight + NIGHT_HOURS.end * 3600 }
}

/// What Discover's open begins for the account (LK.D5, LOOK-5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Begins {
    Nothing,
    /// A look.
    Look,
    /// The Bandcamp pages a look by night left to somebody's open.
    Pages,
}

/// What Discover's open begins, `last` its last look: a look where one is due (`look_due`); else, after a look by night, the reading of
/// the pages it left; nothing beside a look that runs.
pub fn open_begins(last: Option<Looked>, running: bool, now: i64, fresh: i64) -> Begins {
    if look_due(last.map(|l| l.at), running, now, fresh) {
        Begins::Look
    } else if !running && last.is_some_and(|l| l.nights > 0) {
        Begins::Pages
    } else {
        Begins::Nothing
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// LOOK-1: three questions in a row not answered are enough to ask no more for now.
    #[test]
    fn three_in_a_row_not_answered_are_enough() {
        assert_eq!([0, 1, 2, 3, 4].map(answers_nothing), [false, false, false, true, true]);
    }

    /// LOOK-5: the night looks from two to six where the account is, for one whose last look is half a day old or more; never for one
    /// who has not opened Discover for two weeks, by the nights since or by the last look's age.
    #[test]
    fn a_night_looks_for_who_opens_discover() {
        const HOUR: i64 = 3600;
        /// Two at night, UTC.
        const TWO: i64 = 20_000 * 86_400 + 2 * HOUR;
        let cases = [
            (20, 0, TWO, 0, true, "looked yesterday morning"),
            (20, 13, TWO, 0, true, "the fourteenth night in a row"),
            (20, 14, TWO, 0, false, "two weeks of nights, Discover not opened"),
            (3 * 24, 2, TWO, 0, true, "three days ago, Cratarr off since"),
            (14 * 24, 0, TWO, 0, false, "the last look two weeks old: not opened since"),
            (3, 0, TWO, 0, false, "looked late in the evening"),
            (20, 0, TWO - 1, 0, false, "not two yet"),
            (20, 0, TWO + 4 * HOUR - 1, 0, true, "before six"),
            (20, 0, TWO + 4 * HOUR, 0, false, "six"),
            (20, 0, TWO, HOUR, true, "three where they are"),
            (20, 0, TWO, -HOUR, false, "one where they are"),
            (20, 0, TWO + 20 * HOUR, 5 * HOUR, true, "three the next day where they are"),
        ];
        for (hours, nights, now, zone, want, case) in cases {
            assert_eq!(night_looks(Looked { at: now - hours * HOUR, nights }, now, zone), want, "{case}");
        }
    }

    /// LOOK-5: a night's lists end at four and its looks at six, where the account is and on the day it is there.
    #[test]
    fn a_nights_lists_end_at_four_and_its_looks_at_six() {
        const HOUR: i64 = 3600;
        const DAY: i64 = 20_000 * 86_400;
        let cases = [
            (DAY + 2 * HOUR, 0, DAY, "two at night, UTC"),
            (DAY + 6 * HOUR - 1, 0, DAY, "a second before six"),
            (DAY + HOUR, HOUR, DAY - HOUR, "two an hour to the east"),
            (DAY + 23 * HOUR, 5 * HOUR, DAY + 19 * HOUR, "four the next day, five hours to the east"),
            (DAY + 8 * HOUR, -5 * HOUR, DAY + 5 * HOUR, "three, five hours to the west"),
        ];
        for (now, zone, midnight, case) in cases {
            assert_eq!(night_ends(now, zone), NightEnds { lists: midnight + 4 * HOUR, looks: midnight + 6 * HOUR }, "{case}");
        }
    }

    /// LOOK-5: opened after a look by night, Discover begins the reading of what that look left to somebody, not another look; a look
    /// over a day old is made again whoever made it, and nothing begins beside a look that runs.
    #[test]
    fn an_open_reads_what_a_night_left() {
        const DAY: i64 = 86_400;
        const NOW: i64 = 1_800_000_000;
        let last = |hours: i64, nights: u32| Some(Looked { at: NOW - hours * 3600, nights });
        let cases = [
            (last(5, 1), false, Begins::Pages, "this night's"),
            (last(5, 0), false, Begins::Nothing, "their own, or opened since"),
            (last(25, 3), false, Begins::Look, "a night's, a day old"),
            (last(25, 0), false, Begins::Look, "their own, a day old"),
            (None, false, Begins::Look, "never looked"),
            (last(5, 1), true, Begins::Nothing, "one runs"),
            (last(25, 1), true, Begins::Nothing, "one runs, the last a day old"),
        ];
        for (last, running, want, case) in cases {
            assert_eq!(open_begins(last, running, NOW, DAY), want, "{case}");
        }
    }

    fn v(s: &[&str]) -> Vec<String> {
        s.iter().map(|x| (*x).to_string()).collect()
    }

    /// LK.D8: one key a query, whoever asks and however they typed it ("warp" and "WARP " are one job); the sources and kinds a set, the
    /// defaults where none is given; "warp films" and "warp records" two keys, neither the other's; Find's next page another key; no
    /// words, no search. Red first: the stub keys nothing.
    #[test]
    fn a_typed_search_is_keyed_by_its_folded_words() {
        let warp = search_key("warp", &[], &[], 20, 0);
        assert!(warp.is_some(), "a query of words is keyed");
        assert_eq!(search_key("  WARP ", &[], &[], 20, 0), warp, "carol's \"WARP \" is alice's \"warp\"");
        assert_eq!(search_key("warp", &v(&["discogs", "musicbrainz"]), &v(&["labels", "artists", "albums"]), 20, 0), warp, "the defaults, in any order");
        assert_eq!(search_key("warp", &v(&["musicbrainz", "musicbrainz", "spotify"]), &[], 20, 0), search_key("warp", &v(&["musicbrainz"]), &[], 20, 0), "a set; an unknown source dropped");
        assert_ne!(search_key("warp", &v(&["musicbrainz"]), &[], 20, 0), warp, "\"Find more music\" (MusicBrainz alone) is its own key");
        assert_ne!(search_key("warp films", &[], &[], 20, 0), search_key("warp records", &[], &[], 20, 0), "two queries, two keys");
        assert_eq!(search_key("warp  films", &[], &[], 20, 0), search_key("Warp Films", &[], &[], 20, 0));
        assert_ne!(search_key("warp", &[], &[], 20, 20), warp, "Find's next page is another key");
        assert_eq!(search_key("   ", &[], &[], 20, 0), None, "no words, no search");
        assert_eq!(search_key("warp", &v(&["spotify"]), &[], 20, 0), None, "no source left");
    }

    /// LK.D5 (OQ-LK-1 (a)): Discover's open begins the look when the last is over a day old, or none was made, and none runs; within the
    /// day, or while one runs, none (Look again stays its own POST). Red first: the stub begins none.
    #[test]
    fn discovers_open_begins_its_look_when_a_day_old() {
        const DAY: i64 = 86_400;
        const NOW: i64 = 1_800_000_000;
        let cases = [
            (None, false, true, "never looked: begun"),
            (Some(NOW - 25 * 3600), false, true, "alice's, 25 hours old: begun"),
            (Some(NOW - 2 * 3600), false, false, "bob's, 2 hours old: none"),
            (Some(NOW - 25 * 3600), true, false, "one running: none"),
            (None, true, false, "one running, never ended: none"),
        ];
        for (last, running, want, case) in cases {
            assert_eq!(look_due(last, running, NOW, DAY), want, "{case}");
        }
    }

    /// A search is kept by its words as they were asked: case and gaps aside, a point never.
    #[test]
    fn a_searchs_words_are_folded_and_keep_their_points() {
        assert_eq!([folded("  R.E.M.   Live "), folded("rem live"), folded(" ")], ["r.e.m. live", "rem live", ""]);
    }
}
