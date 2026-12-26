//! Foo, moved to a crate of its own.
pub fn foo() -> u32 {
    super::helper() + 1
}
