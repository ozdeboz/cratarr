//! The playlists (decisions 0012, 0101): kept in the user data (`crate::userdata::playlists`), each one's `.m3u` copy
//! written out after every change into a folder of its own, never read back. Until 0.15 they were `.m3u` files in
//! Music's playlist folder; those are brought in once (`import`) and left where they are.

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("unknown playlist")]
    Unknown,
    #[error("that repair is no longer offered")]
    NotOffered,
    #[error("there is no earlier version to go back to")]
    NothingToUndo,
    #[error("a playlist with that name already exists")]
    Exists,
    #[error("that is not a usable playlist name")]
    BadName,
    #[error(transparent)]
    Io(#[from] anyhow::Error),
}
