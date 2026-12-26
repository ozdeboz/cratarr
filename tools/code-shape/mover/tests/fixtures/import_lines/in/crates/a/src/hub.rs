//! The hub.

use fix_c::prelude::*;
use fix_d::prelude::*;
use fix_e::prelude::*;

/// The hub: a count.
pub struct Hub(pub u32);

impl Hub {
    /// The hub's own, named as the traits' are.
    pub fn shown(&self) -> u32 {
        self.0
    }

    /// Its own too.
    pub fn read(&self) -> u32 {
        self.0
    }

    /// And its own.
    pub fn spun(&self) -> u32 {
        self.0
    }
}

/// All of a count, by the traits: going to b.
pub fn all_of(count: u32) -> u32 {
    count.shown() + count.read() + count.spun()
}

/// All of a hub, by its own: staying.
pub fn all_of_hub(hub: &Hub) -> u32 {
    hub.shown() + hub.read() + hub.spun()
}

/// What the tests above build on.
#[cfg(any(test, feature = "test-utils"))]
pub mod testing {
    use super::*;

    /// A hub of one, spun.
    pub fn spun_hub() -> Hub {
        Hub(1u32.spun())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hub_is_read_thrice() {
        assert_eq!(all_of_hub(&testing::spun_hub()), 3 * 1u32.read());
    }
}
