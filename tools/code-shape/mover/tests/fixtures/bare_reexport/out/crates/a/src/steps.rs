//! The steps, by the names the top gives them.

pub use crate::keep::OPEN as KEEP;

/// The steps as the top lists them, for tests: read by their names here.
#[cfg(test)]
pub fn listed() -> [u32; 2] {
    [fix_b::sync::OPEN, KEEP]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sync_step_comes_first() {
        assert_eq!(listed(), [fix_b::sync::OPEN, KEEP]);
        let choice: fix_b::sync::Choice = fix_b::sync::Choice::Two;
        assert!(matches!(choice, fix_b::sync::Choice::Two));
    }
}
