//! A view.

/// The view, its kind's shape written out.
#[derive(shape_derive::Shape)]
pub struct View {
    /// Its kind, by the crate's path.
    #[ts(as = "Option<fix_b::kinds::Kind>")]
    pub kind: fix_b::kinds::Kind,
    /// Its kind again, by its parent's path, its shape for the tests alone.
    #[cfg_attr(test, ts(as = "Option<fix_b::kinds::Kind>"))]
    pub again: fix_b::kinds::Kind,
}
