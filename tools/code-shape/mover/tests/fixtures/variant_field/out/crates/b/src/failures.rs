//! a's failures.
use fix_a::failures::State;

/// The time a state waits until: going to b.
pub fn until(s: &State) -> Option<i64> {
    match s {
        State::Paused { until } => Some(*until),
        State::Done => None,
    }
}
