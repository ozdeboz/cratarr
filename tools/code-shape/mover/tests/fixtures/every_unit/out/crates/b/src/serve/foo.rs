//! Foo, every unit of it moving to b.
use std::fmt;

use fix_a::serve::helper;

/// How many foos at most.
pub const MOST: u32 = 9;

/// A foo.
pub struct Foo(pub u32);

impl Foo {
    pub fn new() -> Self {
        Foo(helper() + fix_a::serve::helper())
    }
}

impl fmt::Display for Foo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "foo {}", self.0)
    }
}

/// The most foo.
pub fn most() -> Foo {
    Foo(MOST)
}

/// Foos for tests elsewhere: a unit, as the tool reads its first line (its doc comes before its test attribute).
#[cfg(any(test, feature = "test-utils"))]
pub fn some_foos() -> Vec<Foo> {
    vec![Foo(1), most()]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn two() -> Foo {
        Foo::new()
    }

    #[test]
    fn a_new_foo_is_two() {
        assert_eq!(two().0, 2);
        assert_eq!(most().to_string(), "foo 9");
        assert_eq!(some_foos().len(), 2);
    }
}
