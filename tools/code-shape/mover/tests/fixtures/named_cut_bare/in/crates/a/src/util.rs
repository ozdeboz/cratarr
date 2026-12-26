//! a's utilities.

/// One, kept in a.
pub fn keep() -> u32 {
    1
}

/// Two, going to b.
pub fn go() -> Result<u32, Failed> {
    Ok(2)
}

/// go's failure.
#[derive(Debug)]
pub struct Failed;

impl std::fmt::Display for Failed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("failed")
    }
}

impl std::error::Error for Failed {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn go_is_two() {
        assert!(include_str!("util.rs").contains("fn go("));
        assert_eq!(go().unwrap(), 2);
    }
}

#[cfg(test)]
mod keep_tests {
    use super::*;

    #[test]
    fn keep_is_one() {
        assert!(include_str!("util.rs").contains("fn keep("));
        assert_eq!(keep(), 1);
    }
}
