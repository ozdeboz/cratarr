//! Listening's methods on the rows, as an extension trait the move made.
use fix_store::journal::Rows;

/// What listening asks of the rows.
pub trait ListeningRows {
    /// The name's length: listening's.
    fn length(&self) -> u32;
}

impl ListeningRows for Rows<'_> {
    fn length(&self) -> u32 {
        self.name.len() as u32
    }
}
