//! Who asks.

/// Who asks: a name, and whether they are an administrator.
#[derive(Debug)]
pub struct Who {
    pub name: String,
    pub admin: bool,
}
