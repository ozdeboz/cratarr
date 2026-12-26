//! Crate c.
use fix_b::serve::foo::Foo;

pub fn make() -> Foo {
    Foo::new()
}

pub fn also() -> fix_b::serve::foo::Foo {
    fix_b::serve::foo::Foo(3)
}
