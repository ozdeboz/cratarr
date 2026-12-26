//! What Records asks of the services above it, each a narrow trait implemented where the service is, and what it hands up.

use anyhow::Result;

/// What hearing a record's copy found, as records' references read it (the last heard of the record, of any copy), from the user
/// data `ud` it is kept in: the requests', handed by the top to Records' handle (`DiscographyDb`; OWN-1 S6). Blocking.
pub trait HeardRead: Send + Sync {
    fn heard(&self, ud: &cratarr_store::userdata::UserData, album: &str) -> Result<Option<cratarr_domain::intake_heard::Heard>>;
}

/// What a read of a record not had's list taught besides its list, as records' judging hands it up (OWN-1 records row 20): the
/// reference read, the references its answer names (`also`: a Discogs master, MusicBrainz's links), its artists (a reference, a
/// name, whether the name may decide, CI.4) and its labels (RLB.1-.3).
#[derive(Debug, Clone, Default)]
pub struct Taught {
    pub record: i64,
    pub read: cratarr_catalogue::catalogue::identity::Ref,
    pub also: Vec<cratarr_catalogue::catalogue::identity::Ref>,
    pub artists: Vec<(cratarr_catalogue::catalogue::identity::Ref, String, bool)>,
    pub labels: Vec<crate::discography_catalogue::labels::ReadLabel>,
}

/// Where what a read taught is written, in the catalogue `cat` it was read for: the top's (OWN-1 records row 20), handed to
/// records' judging beside its reader and to Records' handle for its own reads (`DiscographyDb`; OWN-1 S6). Called right after each
/// read, so the same read reads what it taught (RLB.2 (b)). Blocking.
pub trait Learn: Send + Sync {
    fn taught(&self, cat: &cratarr_store::catalogue::Catalogue, taught: &Taught) -> Result<()>;
}

/// What keeps a record not had from being forgotten, beside what the catalogue holds itself (RT01, Z5): the requests, Soulseek's
/// list, what the user data and the data folder's stores name. The top's, handed to Records' handle (`DiscographyDb`), read by the
/// day's pass and by a read of an artist's list.
pub trait Protected: Send + Sync {
    /// The records nothing may forget; an error where one of them cannot be read, and then nothing is forgotten. Blocking.
    fn protected_records(&self) -> Result<std::collections::BTreeSet<i64>>;
    /// Why more records than those may have to be kept, where one of what keeps them is known to lack some it held: no record not had
    /// is forgotten while so, and no list lets go of a credit on one. Blocking.
    fn protects_more(&self) -> Option<&'static str>;
}
