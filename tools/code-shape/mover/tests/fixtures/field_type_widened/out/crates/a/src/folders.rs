//! The folders.

/// A page's address.
pub struct Url {
    /// Where it is.
    pub resource: String,
}

/// A relation, with its page.
pub struct Relation {
    /// Its page, when it has one.
    pub url: Option<Url>,
}

impl Relation {
    /// A relation to a page at `resource`.
    pub fn to(resource: &str) -> Relation {
        Relation { url: Some(Url { resource: resource.to_string() }) }
    }
}
