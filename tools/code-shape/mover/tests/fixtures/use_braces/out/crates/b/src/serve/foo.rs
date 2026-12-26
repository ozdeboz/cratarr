//! Foo and Bar, moved to b.
use fix_a::{other::Kind, serve::helper};

pub struct Foo(pub u32);

pub struct Bar;

/// Seven, reached through a glob.
pub const SEVEN: u32 = 7;

impl Foo {
    pub fn new() -> Self {
        Foo(helper() + Kind::One as u32)
    }
}
