//! Foo, moved to b.
use super::helper;

/// A foo.
pub struct Foo(pub u32);

impl Foo {
    pub fn new() -> Self {
        Foo(helper() + crate::serve::helper())
    }
}
