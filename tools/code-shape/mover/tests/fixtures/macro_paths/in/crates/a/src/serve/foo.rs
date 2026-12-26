//! Foo, moved to b.
pub fn foo() -> u32 {
    2
}

/// Its name, by paths in a macro's tokens.
pub fn named() -> String {
    format!("{}-{}", super::helper(), crate::serve::foo::foo())
}
