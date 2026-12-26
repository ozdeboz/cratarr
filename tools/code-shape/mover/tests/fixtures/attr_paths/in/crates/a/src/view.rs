//! A view.

/// The view, its kind's shape written out.
#[derive(shape_derive::Shape)]
pub struct View {
    /// Its kind, by the crate's path.
    #[ts(as = "Option<crate::kinds::Kind>")]
    pub kind: crate::kinds::Kind,
    /// Its kind again, by its parent's path, its shape for the tests alone.
    #[cfg_attr(test, ts(as = "Option<super::kinds::Kind>"))]
    pub again: super::kinds::Kind,
}
