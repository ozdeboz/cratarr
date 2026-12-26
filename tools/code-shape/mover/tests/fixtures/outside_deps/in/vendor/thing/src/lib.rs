//! An outside crate whose library is named apart from its package.
pub struct Thing(u32);

impl Thing {
    pub fn new(value: u32) -> Thing {
        Thing(value)
    }

    pub fn value(&self) -> u32 {
        self.0
    }
}
