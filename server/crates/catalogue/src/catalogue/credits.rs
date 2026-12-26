//! A record's credits as the services said them (SCENARIOS-CRED; DC3c): MusicBrainz's and Discogs' credits, one row per credit, by
//! record, source and the reference they were read for, in the source's own order (`n`), each with where the source places it, who
//! by the source's own id, the name and the credited-as name it gives, its word for the role, MusicBrainz's attributes, and the
//! phrase printed after it in an artist credit (CRED.24). A typed table, since it joins ids (G6, as REL's `artist_relations`). The
//! files' credits are not kept here: their home is the catalogue's tags, read with the record (`credits_read_in`). What a record's
//! credits are, merged by id with no source ranked, is the domain's (`cratarr_domain::credits::credits_of`).
//!
//! - **One source's answer at a time** (CRED.7): its rows for a reference replace what it said before, only where they differ, so
//!   the same answer writes nothing and owes nothing; a credit it no longer names goes. "Asked, none" is FA15's facts row (`credits`,
//!   value none), and takes that source's rows for the reference away.
//! - **A guess's credits** (T-CRED-13): kept, unshown (`guess`), merged with nothing, until the pairing or a hand confirms the match.
//! - **Every write owes the record's change-log row** (LV1): the triggers in `record_log`, on this table too; and a reference an
//!   artist comes to hold owes every record whose credits name it (CRED.8 (b): one credit once both ids are one artist's).

/// One credit as a service said it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CreditRow {
    /// Where the source's list places it: (disc, position) items; empty on every track.
    pub track: Vec<(u32, u32)>,
    /// The source's own words for where (Discogs' "A4, B3", "A1 to A3").
    pub tracks_said: Option<String>,
    pub person: Option<String>,
    pub name: String,
    pub credited_as: Option<String>,
    pub word: String,
    pub attributes: Vec<String>,
    pub phrase: Option<String>,
}

/// A credit row as kept, with its source and reference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    pub source: String,
    pub of: String,
    pub row: CreditRow,
    pub guess: bool,
}

/// The role tags a file's credits are read from (CRED.4: the reader's names, Picard's vocabulary).
pub const ROLE_TAGS: [&str; 11] = ["composer", "lyricist", "writer", "arranger", "conductor", "performer", "producer", "engineer", "mixer", "djmixer", "remixer"];

pub type Presents = std::collections::BTreeMap<i64, Vec<(i64, cratarr_domain::facts::Present)>>;
