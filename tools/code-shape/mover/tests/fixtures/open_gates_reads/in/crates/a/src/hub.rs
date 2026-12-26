//! The hub.

/// The hub: a count.
pub struct Hub(pub u32);

/// The hub's count, doubled: going to b.
pub fn doubled(hub: &Hub) -> u32 {
    hub.0 * 2
}

/// The hub's count, as written: staying.
pub fn written(hub: &Hub) -> String {
    hub.0.to_string()
}

/// The fixture's words, its tests' alone.
#[cfg(test)]
const FIXTURE: &str = "two";

/// What the fixture's words are joined with, read by a format string alone.
#[cfg(test)]
const SEP: &str = ":";

/// The fixture, read once: the tests', here and above.
#[cfg(test)]
pub(crate) fn fixture() -> String {
    format!("{SEP}{}", FIXTURE)
}

#[cfg(test)]
#[path = "hub_tests.rs"]
mod tests;
