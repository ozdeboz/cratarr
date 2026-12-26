//! The meter.

/// A meter: a count, and for the tests a failed next read.
pub struct Meter {
    /// What it counted.
    pub count: u32,
    /// The tests' failed read: the next read answers nothing.
    #[cfg(test)]
    fail_next: std::cell::Cell<bool>,
}

impl Meter {
    /// A meter at nothing: what opening it spent, given back.
    pub fn open() -> Meter {
        Meter {
            count: cost::spent() - 1,
            #[cfg(test)]
            fail_next: std::cell::Cell::new(false),
        }
    }

    /// Its count; nothing where the tests failed the read.
    pub fn read(&self) -> u32 {
        #[cfg(test)]
        if self.fail_next.replace(false) {
            return 0;
        }
        self.count
    }
}

/// What a request spent.
pub mod cost {
    /// One, spent.
    pub fn spent() -> u32 {
        1
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// Spent, through a helper of these tests alone.
        fn spin() -> u32 {
            spent()
        }

        #[test]
        fn one_is_spent() {
            assert_eq!(spin(), 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_read_answers_nothing() {
        let m = Meter { count: 3, fail_next: std::cell::Cell::new(true) };
        assert_eq!((m.read(), m.read()), (0, 3));
    }
}
