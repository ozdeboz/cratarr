//! Crate c.
use fix_a::serve::foo::{Foo, MOST};

pub fn make() -> Foo {
    Foo::new()
}

pub fn also() -> fix_a::serve::foo::Foo {
    fix_a::serve::foo::most()
}

pub fn most() -> u32 {
    MOST
}
