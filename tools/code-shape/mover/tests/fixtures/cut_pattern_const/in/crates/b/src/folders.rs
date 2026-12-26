//! The folders.

/// The incoming folder's number.
pub const IN: i64 = 1;

/// A folder's kind: 1 for the incoming folder, else 0.
pub fn judge(folder: i64) -> u8 {
    match folder {
        IN => 1,
        _ => 0,
    }
}
