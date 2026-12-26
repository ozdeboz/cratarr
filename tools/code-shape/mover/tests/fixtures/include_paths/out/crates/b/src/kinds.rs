//! The kinds.

/// The words the kinds are named with.
pub const WORDS: &str = include_str!("../../a/src/words.txt");

/// One.
pub fn x() -> u32 {
    1
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    #[test]
    fn the_notes_and_the_crates_are_there() {
        let notes = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../a/src/notes.rs")).unwrap();
        assert!(notes.contains("include_str!"));
        assert!(Path::new(env!("CARGO_MANIFEST_DIR")).join("../a/src/notes.rs").is_file());
        assert!(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").is_dir());
        assert!(super::WORDS.starts_with("genre"));
    }
}
