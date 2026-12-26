//! Four times a kind, going up to b, calling its hub's method below it.
use crate::kind::Kind;

/// Four times the kind, by its double.
pub fn quad(kind: &Kind) -> u32 {
    kind.double(kind.0) * 2
}
