//! Discover's pages, each its own room (LOOK-3, docs/reference/spec/discover.md): of all a look found, how many records each page
//! keeps, and how many of them by one artist. A record is on one page, decided before this (discover's `page_of`), so no page takes
//! another's places.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

/// Discover's pages: each suggestion shows once, on the page whose reason fits it best ("by how well it fits", not a fixed order).
/// Fresh: anyone's records out in the last three months that fit; Alike: records of any age that fit; Gaps: missing from the
/// library's artists' albums; Artists: artists new to the library, with their records.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Fresh,
    Gaps,
    Artists,
    Alike,
}

/// How many of an artist's records New artists lists.
pub const ARTIST_RECORDS: usize = 6;

/// A record as the rooms read it.
#[derive(Debug, Clone, Copy)]
pub struct Card<'a> {
    pub mode: Mode,
    /// Its artist's key.
    pub artist: &'a str,
    /// By an artist the library has.
    pub own: bool,
    /// How well it fits its page, 0 to 1.
    pub fit: f64,
}

impl Mode {
    /// How many records it keeps, and how many of them by one artist: the gaps a few, so many artists have their turn.
    fn room(self) -> (usize, usize) {
        match self {
            Self::Fresh => (80, usize::MAX),
            Self::Gaps => (240, 3),
            Self::Artists => (80, ARTIST_RECORDS),
            Self::Alike => (100, usize::MAX),
        }
    }
}

/// Which of `cards` their pages keep, in the order given: the best fit first, the one given first where even. Fresh keeps every
/// record by an artist the library has, past its room too; others' new records take what those leave.
pub fn kept(cards: &[Card]) -> Vec<bool> {
    let always = |c: &Card| c.mode == Mode::Fresh && c.own;
    let mut order: Vec<(usize, &Card)> = cards.iter().enumerate().collect();
    order.sort_by(|(_, a), (_, b)| always(b).cmp(&always(a)).then(b.fit.total_cmp(&a.fit)));
    let mut on_page: HashMap<Mode, usize> = HashMap::new();
    let mut by_artist: HashMap<(Mode, &str), usize> = HashMap::new();
    let mut kept = vec![false; cards.len()];
    for (i, c) in order {
        let (records, an_artist) = c.mode.room();
        let (page, artist) = (on_page.entry(c.mode).or_default(), by_artist.entry((c.mode, c.artist)).or_default());
        if always(c) || (*page < records && *artist < an_artist) {
            *page += 1;
            *artist += 1;
            kept[i] = true;
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `count` records of each of `artists` artists, alike in all else, and how many of them all are kept.
    #[derive(Deserialize)]
    struct Records {
        page: Mode,
        artists: usize,
        count: usize,
        #[serde(default)]
        own: bool,
        fit: f64,
        kept: usize,
    }

    #[derive(Deserialize)]
    struct Case {
        what: String,
        records: Vec<Records>,
    }

    /// LOOK-3: every page its own room, and an artist a few places in it (`tests/vectors/discover-rooms.json`).
    #[test]
    fn each_page_keeps_its_own_room() {
        let cases: Vec<Case> = serde_json::from_str(include_str!("../tests/vectors/discover-rooms.json")).unwrap();
        for Case { what, records } in &cases {
            let names: Vec<(usize, String)> = records.iter().enumerate().flat_map(|(i, r)| (0..r.artists).flat_map(move |a| (0..r.count).map(move |_| (i, format!("{i}-{a}"))))).collect();
            let cards: Vec<Card> = names.iter().map(|(i, artist)| Card { mode: records[*i].page, artist, own: records[*i].own, fit: records[*i].fit }).collect();
            let kept = kept(&cards);
            assert_eq!(kept.len(), cards.len(), "{what}");
            let mut of = vec![0; records.len()];
            for ((i, _), _) in names.iter().zip(kept).filter(|(_, k)| *k) {
                of[*i] += 1;
            }
            assert_eq!(of, records.iter().map(|r| r.kept).collect::<Vec<_>>(), "{what}");
        }
    }
}
