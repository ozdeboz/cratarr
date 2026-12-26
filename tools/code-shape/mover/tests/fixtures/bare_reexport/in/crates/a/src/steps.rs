//! The steps, by the names the top gives them.

pub use crate::keep::OPEN as KEEP;
pub use crate::sync::Choice;
pub use crate::sync::OPEN as SYNC;

/// The steps as the top lists them, for tests: read by their names here.
#[cfg(test)]
pub fn listed() -> [u32; 2] {
    [SYNC, KEEP]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sync_step_comes_first() {
        assert_eq!(listed(), [SYNC, KEEP]);
        let choice: Choice = Choice::Two;
        assert!(matches!(choice, Choice::Two));
    }
}
