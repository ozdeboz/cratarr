//! a's failures.

/// A failure's state.
pub enum State {
    /// Paused until a time.
    Paused { until: i64 },
    /// Done with.
    Done,
}
