//! What the trait's methods from `store`'s `catalogue::parts::record_glue` read of their own file, as it held it.
/// What a request is told while no version of the crate facts is kept (SCENARIOS-S3 ruling 5: a request answers that they are
/// being prepared, never waits for the job; the page keeps its loader and asks again). The answer maps it to `{ "preparing": true }`.
#[derive(Debug, Clone, Copy)]
pub struct FactsPreparing;

impl std::fmt::Display for FactsPreparing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(FactsPreparing::WORDS)
    }
}

impl std::error::Error for FactsPreparing {}

impl FactsPreparing {
    /// Its words, the same however the error is carried on.
    pub const WORDS: &'static str = "the crate facts are being prepared";
}
