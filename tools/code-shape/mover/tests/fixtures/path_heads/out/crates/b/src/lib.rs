//! Crate b: a type with a method.
pub mod thing;
pub struct S;

impl S {
    pub fn m(&self) -> u32 {
        3
    }
}
