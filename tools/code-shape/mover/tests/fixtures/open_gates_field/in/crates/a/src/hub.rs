//! The hub.

/// The hub: a count, and its tests' failure.
pub struct Hub {
    pub n: u32,
    /// The tests' failure: the next read fails.
    #[cfg(test)]
    failing: bool,
}

/// A hub of `n`.
pub fn new(n: u32) -> Hub {
    Hub {
        n,
        #[cfg(test)]
        failing: false,
    }
}

/// The hub's count, doubled: going to b.
pub fn doubled(hub: &Hub) -> u32 {
    hub.n * 2
}

/// The hub's count, as written: staying.
pub fn written(hub: &Hub) -> String {
    hub.n.to_string()
}

/// The hub, failing: the tests', here and above.
#[cfg(test)]
pub(crate) fn failed(n: u32) -> Hub {
    let mut hub = new(n);
    hub.failing = true;
    hub
}

#[cfg(test)]
#[path = "hub_tests.rs"]
mod tests;
