//! Crate c.
use fix_a::util::keep;

pub fn three() -> u32 {
    keep() + fix_b::util::go()
}

/// Where a scan reads `a`'s utilities, by their file.
pub const SCANNED: &str = "crates/a/src/util.rs";

/// A file's production code: its text before its first test module.
#[cfg(test)]
fn production(text: &str) -> &str {
    text.split("#[cfg(test)]").next().unwrap_or(text)
}

#[cfg(test)]
mod tests {
    /// a's utilities read as their source: both functions, wherever the move puts them.
    #[test]
    fn utilities_are_read_whole() {
        let util = super::production(concat!(include_str!("../../a/src/util.rs"), include_str!("../../b/src/util.rs")));
        assert!(util.contains("fn keep(") && util.contains("fn go("), "{util}");
    }
}
