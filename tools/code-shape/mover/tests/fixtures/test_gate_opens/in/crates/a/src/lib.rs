//! Crate a.
pub mod hub;

/// Waits, read by the tests.
#[cfg(test)]
pub(crate) mod busy_reads;

/// Four.
pub fn four() -> u32 {
    4
}
