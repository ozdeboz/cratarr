//! The objects as their views read them (DC1a, OBJECT-MAP-2): each object's facts read once, for the domain to work out.

pub mod artists;
pub mod credit_hand;
pub mod labels;
pub mod records;

use cratarr_base::app::commands::{Failed, Undone};
use cratarr_core::app::error::ToggleError;

/// What a command reads or writes at the stores, off the async workers.
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> anyhow::Result<T> + Send + 'static) -> Result<T, ToggleError> {
    Ok(cratarr_core::run::spawn_blocking(f).await.map_err(|e| anyhow::anyhow!("{e}"))??)
}

/// An Undo's write at the stores: whether it found what its Change left. Another Change since on top of it (CP5): refused, nothing
/// changed.
async fn undone(write: impl FnOnce() -> anyhow::Result<bool> + Send + 'static) -> Result<Undone, Failed> {
    if !blocking(write).await.map_err(Failed::Error)? {
        return Err(Failed::Refused(cratarr_domain::change::Refusal::ChangedSince(None)));
    }
    Ok(Undone::default())
}

/// The page's generated types (ts-rs), checked as the test utilities check them for every package's tests.
#[cfg(test)]
pub(crate) use cratarr_test_utils::generated;
