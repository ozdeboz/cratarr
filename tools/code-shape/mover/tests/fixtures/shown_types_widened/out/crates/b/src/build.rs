//! The build.

/// A moving of three.
pub fn moving() -> fix_a::folders::Moving {
    fix_a::folders::Moving(3)
}

/// A place, as given.
pub fn place(p: &fix_a::folders::Place) -> &fix_a::folders::Place {
    p
}
