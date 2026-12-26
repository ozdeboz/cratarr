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
