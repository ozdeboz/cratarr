//! An artist's id for life (docs/explanation/records-and-copies.md, step 8): a number given once per name, as a track's and a record's
//! are, and served as `ar-<id>`. The hash of the name it replaces could only ever be one id per name; a number can be split
//! when references say two people share one. Until then one name is one artist, and a row stays when nothing credits them
//! any more, so they come back to their id, and to what the user data holds under it.
use std::collections::HashMap;

/// What the served library serves artists by (NAMES.25): each record's credited artists in order, (artist, its name's key), and each
/// MusicBrainz artist id's holder.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Credits {
    pub records: HashMap<i64, Vec<(i64, String)>>,
    pub musicbrainz: HashMap<String, i64>,
    /// Each record's stored title, where it has one: what a copy whose files name no album shows (WM.3, WM.12, COU.3).
    pub titles: HashMap<i64, String>,
    /// Each record's kept cover's stamp, and whether it is a choice (above the files) or a service's first (below them): what the
    /// served album's cover names (COU.11, the one resolver).
    pub pictures: HashMap<i64, (String, bool)>,
    /// DC3a: each credited artist's name as the catalogue keeps it; each record's phrases printed after its artists, by position; and
    /// what its credit prints beside them (`record_credit_extra`): what the served line and the album's artists read.
    pub names: HashMap<i64, String>,
    pub phrases: HashMap<i64, Vec<Option<String>>>,
    pub extras: HashMap<i64, Vec<crate::serve::library::CreditExtra>>,
    /// 3a-3 (MATCH.2): each artist's aliases, what search finds it by besides its one name.
    pub aliases: HashMap<i64, Vec<String>>,
    /// 3a-3 (MATCH.8): each artist's own MusicBrainz id, the first it held (after a join, the remaining artist's own).
    pub first_mbid: HashMap<i64, String>,
    /// 3a-3 (MATCH.11, MATCH.12): each record's hand credit, as (the key of the files' spelling a main stands for, the artist): what a
    /// track's entry of that spelling is credited to, each artist standing for it.
    pub hand: HashMap<i64, Vec<(String, i64)>>,
}
