//! The hub.
use fix_a::hub::Ended;
use fix_a::hub::Kind;

/// Its name.
pub fn ended_as_str(ended: &Ended) -> &'static str {
    match ended {
        Ended::Done => "done",
        Ended::Cut => "cut",
    }
}

/// Its name.
pub fn kind_as_str(kind: &Kind) -> &'static str {
    match kind {
        Kind::Track => "track",
        Kind::Mix => "mix",
    }
}
