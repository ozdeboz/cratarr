//! The hub.

/// How a play ended.
pub enum Ended {
    /// Played out.
    Done,
    /// Cut short.
    Cut,
}

impl Ended {
    /// Its name.
    pub fn as_str(&self) -> &'static str {
        match self {
            Ended::Done => "done",
            Ended::Cut => "cut",
        }
    }
}

/// What a play was.
pub enum Kind {
    /// A track.
    Track,
    /// A mix.
    Mix,
}

impl Kind {
    /// Its name.
    pub fn as_str(&self) -> &'static str {
        match self {
            Kind::Track => "track",
            Kind::Mix => "mix",
        }
    }
}
