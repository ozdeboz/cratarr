//! Foo, moved to b with the files it declares.
pub mod inner;

pub fn foo() -> u32 {
    inner::one() + 1
}

#[cfg(test)]
#[path = "foo_tests.rs"]
mod tests;
