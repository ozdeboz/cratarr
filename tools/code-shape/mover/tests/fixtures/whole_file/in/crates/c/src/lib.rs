//! Crate c.
use fix_a::serve::foo::Foo;

pub fn make() -> Foo {
    Foo::new()
}

pub fn also() -> fix_a::serve::foo::Foo {
    fix_a::serve::foo::Foo(3)
}
