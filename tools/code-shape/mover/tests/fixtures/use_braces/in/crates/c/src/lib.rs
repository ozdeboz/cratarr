//! Crate c.
use fix_a::serve::foo::{Bar, Foo};
use fix_a::serve::{foo::Foo as Renamed, helper};
use fix_a::{other::three, serve::foo::*};

pub fn make() -> (Foo, Bar, Renamed) {
    (Foo::new(), Bar, Foo(helper() + three() + SEVEN))
}

#[cfg(test)]
mod tests {
    #[cfg(test)]
    use fix_a::serve::{foo, helper};

    #[test]
    fn makes() {
        assert_eq!(foo::Foo::new().0 + helper(), 3);
    }
}
