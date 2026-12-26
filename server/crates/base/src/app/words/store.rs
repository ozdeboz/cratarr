//! The one store of words (decision 0097, the owner 2026-11-02: "We need a North Star"): each record's genres, styles,
//! moods and tags, and a track's own where they differ, each word with the sources that say it. Every reader reads
//! this: crate conditions, the filter and 0095's reasons (a track's facts), search, the word crates, similarity, a
//! record's rows.
//!
//! - **Layers.** By hand wins for its kind (0089's fields, with Reset); then the files' tags; then AudioMuse (styles,
//!   and moods: mood is AudioMuse's alone); then the services (MusicBrainz, Discogs, Last.fm, Bandcamp, the household's
//!   tags), weighted, a word below the floor left out.
//! - **Record and track.** A word of the files is the record's where half its tracks have it, AudioMuse's where its
//!   average score over the heard tracks reaches [`RISE`] (a mood: half those heard); else the tracks that have it own it.
//!   A track reads its record's words and its own; its mood is its own measure where it was heard.
//! - **Kind by the word (GEN, decision 0097 amended 2026-11-20).** Every word from every source is sorted alike, never by
//!   the field or the service it came from: an ID3v1 number named first, the genre aliases next; a word of the 26
//!   (`shared/genres.json`) is a genre, named as the list names it; one a caller (Discogs' genres and styles, MusicBrainz's
//!   genres, a file's GENRE) names is a style; any other a tag. Digits alone are no word, and so is a word only a file's
//!   STYLE uses that no caller knows (GEN-DESIGN §8). Mood is AudioMuse's and the hand's alone. A service's stored word is
//!   split by that service's rule as it is read (GEN.4).
//! - **Links** (GEN-DESIGN §5). After the merge, a record's genres and each track's are its genre words and the genre of each
//!   style linked to exactly one (`shared/genres.json`'s links; a blend, linked to several, gives none: GEN.64), by one
//!   function, `with_links`: never shown, naming no source, never held to the services' three; a hand genre list final. A track's start from its record's genre words, not its record's
//!   link-given genres, so a track's own hand style list gives its genres alone (OQ-GEN-15).
//! - **One spelling.** A word's key folds case, spaces and hyphens, and an "and" or "n" between two words as "&"
//!   (`super::key`, 0.18.5); a kind's aliases name the word it is; its shown spelling is the 26's name, the alias's, else
//!   the most written with a capital, else the most written capitalised (`genres::spelling`, 0.18.5).
use serde::Serialize;

/// The kinds, in the order every answer gives them.
pub const KINDS: [Kind; 4] = [Kind::Genre, Kind::Style, Kind::Mood, Kind::Tag];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
#[cfg_attr(any(test, feature = "test-utils"), derive(ts_rs::TS))]
#[cfg_attr(any(test, feature = "test-utils"), ts(rename = "WordKind"))]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Genre,
    Style,
    Mood,
    Tag,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Genre => "genre",
            Kind::Style => "style",
            Kind::Mood => "mood",
            Kind::Tag => "tag",
        }
    }

    pub fn of(name: &str) -> Option<Self> {
        KINDS.into_iter().find(|k| k.name() == name)
    }

    /// The most words a record keeps of it from the services (0.9.7: the strongest only; the files', AudioMuse's and
    /// the hand's are always kept).
    pub fn most(self) -> usize {
        match self {
            Kind::Genre | Kind::Mood => 3,
            Kind::Style | Kind::Tag => 5,
        }
    }
}
