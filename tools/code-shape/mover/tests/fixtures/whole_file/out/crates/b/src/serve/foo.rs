//! Foo, moved to b.
use fix_a::serve::helper;

/// A foo.
pub struct Foo(pub u32);

impl Foo {
    pub fn new() -> Self {
        Foo(helper() + fix_a::serve::helper())
    }
}
