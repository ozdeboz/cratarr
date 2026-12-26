//! The moving file: it names outside crates by their roots, in its library, its tests and its test helpers.
use thing::Thing;

/// A thing, made by the outside crate whose library is named apart from its package.
pub fn made() -> Thing {
    Thing::new(fix_c::one())
}

/// A value named through an outside crate's re-export of another: only the one named first is a dependency.
pub fn wrapped() -> u32 {
    wrap::inner::deep_value()
}

/// A sample for the tests above, with the test helpers' feature.
#[cfg(any(test, feature = "test-utils"))]
pub fn sampled() -> sample::Sample {
    sample::Sample::default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thing_is_made_probed_and_sampled() {
        assert!(probe::probes(made().value()));
        assert_eq!(sampled().0, 0);
        assert_eq!(wrapped(), 7);
    }
}
