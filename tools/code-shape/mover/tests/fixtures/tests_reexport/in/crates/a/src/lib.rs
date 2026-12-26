//! Crate a.
pub mod keep;
pub mod moving;

/// The helpers' checks, for a's tests.
#[cfg(test)]
pub(crate) use fix_t::generated;

/// The moving thing, for a's tests.
#[cfg(test)]
pub(crate) use moving::Thing;

#[cfg(test)]
mod tests {
    #[test]
    fn the_thing_holds_a_number() {
        assert!(crate::generated::checked());
        assert_eq!(crate::Thing::made().0, crate::keep::stay());
    }
}
