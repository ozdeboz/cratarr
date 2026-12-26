use std::sync::atomic::Ordering;
use cratarr_store::catalogue::parts::record_glue::FactsWrites;

/// What app asks of the facts writes.
pub trait AppFactsWrites {
    fn since(&self) -> Option<cratarr_domain::facts_due::Writes>;

    fn cleared(&self);
}

impl AppFactsWrites for FactsWrites {
    fn since(&self) -> Option<cratarr_domain::facts_due::Writes> {
        let (first, last) = (self.first().load(Ordering::Relaxed), self.last().load(Ordering::Relaxed));
        (first > 0).then_some(cratarr_domain::facts_due::Writes { first, last })
    }

    fn cleared(&self) {
        self.first().store(0, Ordering::Relaxed);
    }
}
