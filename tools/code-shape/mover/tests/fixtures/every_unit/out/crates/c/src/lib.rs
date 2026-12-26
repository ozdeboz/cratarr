//! Crate c.
use fix_b::serve::foo::{Foo, MOST};

pub fn make() -> Foo {
    Foo::new()
}

pub fn also() -> fix_b::serve::foo::Foo {
    fix_b::serve::foo::most()
}

pub fn most() -> u32 {
    MOST
}
