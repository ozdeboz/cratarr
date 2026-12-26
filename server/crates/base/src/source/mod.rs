//! Music sources (decision 0005): the plugins and their list here; the types, the `Source` trait and two plugins below, in
//! cratarr-store and cratarr-outside (SPLIT-PLAN 5.2).

use cratarr_core::{source::Kind, source::Source, source::Values};

pub mod kinds;

pub use kinds::{KINDS, kind};

/// How Cratarr's own source is made from its settings (OWN-1 base tier, row 12): the app's, holding what the source reads, handed in
/// where the library is made (`Library::new`); a test below the app hands in its own.
pub type OwnSource = std::sync::Arc<dyn Fn(&Values) -> anyhow::Result<Box<dyn Source>> + Send + Sync>;

/// A source made from its settings (`Kind::connect`), Cratarr's own as `own` makes it (SCENARIOS-S3 G2c: a trait object holds what it
/// reads, set where it is made).
pub fn connect_handed(kind: &Kind, values: &Values, partial: bool, own: &OwnSource) -> anyhow::Result<Box<dyn Source>> {
    if kind.id == cratarr_core::source::cratarr::KIND.id { own(values) } else { (kind.connect)(values, partial) }
}

/// Cratarr's own source as a test below the app has it: none, a source of its kind set up there says so.
#[cfg(any(test, feature = "test-utils"))]
pub fn none_of_its_own() -> OwnSource {
    std::sync::Arc::new(|_| anyhow::bail!("no source of Cratarr's own below the app"))
}
