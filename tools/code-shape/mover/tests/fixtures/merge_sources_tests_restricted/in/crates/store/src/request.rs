//! What a request is.

/// Which fetchers are on.
#[derive(Debug, PartialEq)]
pub struct On {
    /// Lidarr's.
    pub lidarr: bool,
}

/// What Lidarr says.
#[derive(Debug, PartialEq)]
pub enum Lidarr {
    /// Nothing heard.
    Unknown,
}

/// Whether a name is kept.
pub fn kept(name: &str) -> bool {
    !name.is_empty()
}
