//! The hub.

/// How a play ended.
pub enum Ended {
    /// Played out.
    Done,
    /// Cut short.
    Cut,
}

/// What a play was.
pub enum Kind {
    /// A track.
    Track,
    /// A mix.
    Mix,
}
