//! a's mixed things.

use oddity::Odd;

/// Kept in a: odd by hand.
pub struct Kept;

impl Odd for Kept {}

/// Going to b: odd by its derive.
#[derive(Odd)]
pub struct Goes;
