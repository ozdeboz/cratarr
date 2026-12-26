//! Foo, moved to b.
pub fn foo() -> u32 {
    2
}

/// Its name, by paths in a macro's tokens.
pub fn named() -> String {
    format!("{}-{}", fix_a::serve::helper(), crate::serve::foo::foo())
}
