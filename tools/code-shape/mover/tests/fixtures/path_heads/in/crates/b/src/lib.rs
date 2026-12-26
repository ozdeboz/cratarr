//! Crate b: a type with a method.
pub struct S;

impl S {
    pub fn m(&self) -> u32 {
        3
    }
}
