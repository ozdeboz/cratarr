//! Moving an album's files between Cratarr's folders (Keep and Replace, decision 0013): every file of a plan goes, or
//! none does. A rename where the two folders share a file system (instant); a copy then delete where they do not.
//! Folders left empty behind are removed, up to the folder's root. Copying one (Copy to, C38): every file of a plan is
//! copied, or none is, each by the kernel's copy (`copy_file_range`, which btrfs makes a copy sharing the original's blocks,
//! across bind mounts of one file system too, where FICLONE answers EXDEV), else byte by byte. Blocking file operations.

use std::path::PathBuf;

/// One file to move: (root folder, path relative to it) → (root folder, path relative to it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub from: (PathBuf, String),
    pub to: (PathBuf, String),
}

/// An old file as it was when its new one was made: what tells later whether it is still the file that was moved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Was {
    pub size: u64,
    /// Its modification time, nanoseconds since 1970.
    pub modified: i64,
    /// Whether the new one is a copy, a file of its own; else a second name of the same file.
    pub copied: bool,
}

/// What became of an old file whose turn it was to go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LetGo {
    /// It is gone, now or before.
    Removed,
    /// It stays, a file of its own again: changed since it was moved, or its new one is no longer there.
    Kept,
    /// Both stay: its new one, a copy, did not hold what it held (a power cut), and was made again from it.
    Torn,
}
