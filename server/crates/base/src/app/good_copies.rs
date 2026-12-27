//! A good copy looked for of a track that is damaged where it lies, for a Keep that waits for it (the owner, 2026-12-26: "Look first,
//! then add everything"): what Incoming asks of whoever fetches tracks (Requests), handed in at the top, and what it is told back
//! (`RequestsHost::good_copy`). Neither names the other.

/// The damaged track, as the library knows it: its record and the track, by their ids, and the queued Keep that waits for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Damaged {
    pub job: u64,
    pub album: String,
    /// The damaged file: its catalogue folder and its path there.
    pub file: (i64, String),
    /// Who queued the Keep; none, Cratarr's own.
    pub by: Option<String>,
}

/// Who fetches tracks, as a Keep asks it.
pub trait GoodCopies: Send + Sync {
    /// A good copy of `damaged` looked for until one lies in its place (each found is heard first, as every fetched track is), then the
    /// Keep told. Refused, with why, where none can be: no Soulseek, or a track the library doesn't know there. Blocking.
    fn look_for(&self, damaged: &Damaged) -> Result<(), String>;
    /// The Keep `job` was taken back: nothing is looked for or put in place for it any more. Blocking.
    fn let_go(&self, job: u64);
}
