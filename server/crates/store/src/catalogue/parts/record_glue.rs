use std::sync::atomic::Ordering;
use std::sync::Arc;

/// The crates' facts as last built (`Catalogue::build_crate_facts`), what they were built from and when (SCENARIOS-S3.1).
pub struct KeptFacts {
    pub kept: cratarr_domain::facts_due::Kept,
    pub facts: Arc<Vec<cratarr_rules::crates::Facts>>,
    /// The one similarity's account-free core over these very facts (SCENARIOS-S3.1, a2), built with them and swapped in with them:
    /// a pair, never one version's facts with another's core.
    pub core: Arc<cratarr_rules::crates::AlikeCore>,
}

/// The catalogue's writes to what the facts are read from since they were last built (SCENARIOS-S3.2): the first's time and the
/// last's (epoch s; 0: none since).
#[derive(Default)]
pub struct FactsWrites {
    pub(crate) first: std::sync::atomic::AtomicI64,
    pub(crate) last: std::sync::atomic::AtomicI64,
}

impl FactsWrites {
    /// Its `first`, read by a handle's method (an accessor the move made).
    pub fn first(&self) -> &std::sync::atomic::AtomicI64 {
        &self.first
    }

    /// Its `last`, read by a handle's method (an accessor the move made).
    pub fn last(&self) -> &std::sync::atomic::AtomicI64 {
        &self.last
    }
}

impl FactsWrites {
    pub(crate) fn wrote(&self, at: i64) {
        let _ = self.first.compare_exchange(0, at, Ordering::Relaxed, Ordering::Relaxed);
        self.last.store(at, Ordering::Relaxed);
    }
}

/// What the crates' facts are read from (`read_crate_facts`): a table read there goes here too, or a write to it shows
/// only at the next build.
pub(super) const FACTS_TABLES: [&str; 6] = ["files", "tags", "tracks", "analysis", "beat_this", "audiomuse"];
