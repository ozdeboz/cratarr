//! The objects as their views read them (DC1a, OBJECT-MAP-2): each object's facts read once, for the domain to work out.

pub mod artists;
pub mod credit_hand;
pub mod labels;
pub mod records;

/// The page's generated types (ts-rs), checked as the test utilities check them for every package's tests.
#[cfg(test)]
pub(crate) use cratarr_test_utils::generated;
