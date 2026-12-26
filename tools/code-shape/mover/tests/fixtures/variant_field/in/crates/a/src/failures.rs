//! a's failures.

/// A failure's state.
pub enum State {
    /// Paused until a time.
    Paused { until: i64 },
    /// Done with.
    Done,
}

/// The time a state waits until: going to b.
pub fn until(s: &State) -> Option<i64> {
    match s {
        State::Paused { until } => Some(*until),
        State::Done => None,
    }
}
