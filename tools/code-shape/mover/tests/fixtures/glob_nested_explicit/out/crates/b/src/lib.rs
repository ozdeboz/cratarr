//! Crate b.

pub mod hub;
/// Five, of a's hub of five.
pub fn five() -> u32 {
    fix_a::hub::ruled(&fix_a::hub::Hub(5), &fix_a::rules::Rule(1))
}

#[cfg(test)]
mod tests {
    use fix_a::hub::*;
    use crate::hub::testing::one;

    /// One and two, ruled by two: the glob reads the hub's staying items and its testing module, one by a use.
    #[test]
    fn one_ruled() {
        assert_eq!(ruled(&one(), &fix_a::rules::Rule(2)), 2);
        assert_eq!(ruled(&testing::two(), &fix_a::rules::Rule(2)), 4);
    }
}
