//! a's file opens.

/// Opens the kept file.
pub fn keep() -> std::io::Result<std::fs::File> {
    std::fs::File::open("kept")
}

/// Opens the two going to b.
pub fn go() -> std::io::Result<(std::fs::File, std::fs::File)> {
    Ok((std::fs::File::open("a")?, std::fs::File::open("b")?))
}

/// Opens what nothing opens any more: the plan deletes it.
pub fn old() -> std::io::Result<std::fs::File> {
    std::fs::File::open("old")
}
