//! The build.

/// Where a relation's page is.
pub fn resource(r: crate::folders::Relation) -> Option<String> {
    r.url.map(|u| u.resource)
}
