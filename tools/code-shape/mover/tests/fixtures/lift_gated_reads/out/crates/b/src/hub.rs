//! The hub.
#[cfg(any(test, feature = "test-utils"))]
use fix_a::hub::Hub;

/// A fresh hub, attached: lifted to b.
#[cfg(any(test, feature = "test-utils"))]
pub fn fresh() -> Hub {
    fix_a::hub::testing::attached(Hub(0))
}
