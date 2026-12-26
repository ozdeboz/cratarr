//! Crate c: twice what a's utilities give.

use fix_b::util;

/// Twice go's two.
pub fn twice() -> u32 {
    util::go().unwrap() * 2
}

#[cfg(test)]
mod tests {
    use fix_b::util;

    #[test]
    fn twice_is_go_twice() {
        assert_eq!(super::twice(), util::go().unwrap() * 2);
    }
}
