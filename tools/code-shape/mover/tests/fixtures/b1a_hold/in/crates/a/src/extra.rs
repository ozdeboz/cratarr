//! Kind's extra methods, bound for b's handle, and a free function going to b.
use crate::kind::Kind;

impl Kind {
    /// Twice n.
    pub fn double(&self, n: u32) -> u32 {
        n * 2
    }

    /// Twice n, by double.
    pub fn twice(&self, n: u32) -> u32 {
        Self::double(self, n)
    }
}

/// Half of n.
pub fn halve(n: u32) -> u32 {
    n / 2
}

#[cfg(test)]
mod tests {
    use crate::kind::Kind;

    #[test]
    fn doubles() {
        assert_eq!(Kind(1).double(2), 4);
    }
}
