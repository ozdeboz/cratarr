//! a's utilities.
use fix_a::util::COLUMNS;

/// The query, going to b: the columns named in its format string alone.
pub fn go() -> String {
    format!("select {COLUMNS}")
}
