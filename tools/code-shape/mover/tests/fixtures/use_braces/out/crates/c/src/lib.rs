//! Crate c.
use fix_b::serve::foo::{Bar, Foo};
use fix_a::serve::helper;
use fix_b::serve::foo::Foo as Renamed;
use fix_a::other::three;
use fix_b::serve::foo::*;

pub fn make() -> (Foo, Bar, Renamed) {
    (Foo::new(), Bar, Foo(helper() + three() + SEVEN))
}

#[cfg(test)]
mod tests {
    #[cfg(test)]
    use fix_a::serve::helper;
    #[cfg(test)]
    use fix_b::serve::foo;

    #[test]
    fn makes() {
        assert_eq!(foo::Foo::new().0 + helper(), 3);
    }
}
