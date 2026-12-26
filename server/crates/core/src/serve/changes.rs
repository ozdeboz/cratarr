//! The change log as the one path writes to it (SCENARIOS-GF CP9): where it stands, and a Change's records logged at once.
//! The served library keeps it, above the path; the path holds it by this (OWN-1, code shape's cut 23).

/// The change log the one path reads its revs from and logs a Change's records in.
pub trait ChangeLog: Send + Sync {
    /// Where the change log stands now (unreadable: 0).
    fn rev(&self) -> i64;
    /// The records a Change just wrote, logged now at one rev, before its answer: the rev, none where none was owed. Blocking.
    fn log_records_now(&self, records: &[i64]) -> anyhow::Result<Option<i64>>;
}
