//! The build.

/// A moving of three.
pub fn moving() -> crate::folders::Moving {
    crate::folders::Moving(3)
}

/// A place, as given.
pub fn place(p: &crate::folders::Place) -> &crate::folders::Place {
    p
}
