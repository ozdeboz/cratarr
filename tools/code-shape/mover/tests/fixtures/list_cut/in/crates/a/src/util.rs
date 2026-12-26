//! a's file opens.

/// Opens the kept file.
pub fn keep() -> std::io::Result<std::fs::File> {
    std::fs::File::open("kept")
}

/// Opens the two going to b; File::open( in a comment is no call.
pub fn go() -> std::io::Result<(std::fs::File, std::fs::File)> {
    Ok((std::fs::File::open("a")?, std::fs::File::open("b")?))
}

/// What a guard reads as no call: a string's text.
pub fn said() -> &'static str {
    "File::open("
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_kept_file_is_not_there() {
        assert!(super::keep().is_err() && std::fs::File::open("x").is_err());
    }
}
