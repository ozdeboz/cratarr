use cratarr_domain::ids::FolderKey;
use std::path::{Path, PathBuf};

// SE2: the meta keys a folder's moves and walks keep are the catalogue's.
use cratarr_store::catalogue::parts::folders::InUse;

/// What catalogue asks of the in use.
pub trait CatalogueInUse {
    /// A folder by its id.
    fn get(&self, id: FolderKey) -> Option<&PathBuf>;

    /// Each folder with its id, by id.
    fn iter(&self) -> impl Iterator<Item = (FolderKey, &PathBuf)>;

    /// The folders' ids, in order.
    fn ids(&self) -> impl Iterator<Item = FolderKey> + '_;

    /// The folders' paths, by id.
    fn paths(&self) -> impl Iterator<Item = &PathBuf>;

    /// The id of the folder at `path`.
    fn id_of(&self, path: &Path) -> Option<FolderKey>;

    /// The folder playlist lines are made from, and its id: the lowest in use.
    fn first(&self) -> Option<(FolderKey, &PathBuf)>;
}

impl CatalogueInUse for InUse {
    fn get(&self, id: FolderKey) -> Option<&PathBuf> {
        self.0.get(&id)
    }

    fn iter(&self) -> impl Iterator<Item = (FolderKey, &PathBuf)> {
        self.0.iter().map(|(id, p)| (*id, p))
    }

    fn ids(&self) -> impl Iterator<Item = FolderKey> + '_ {
        self.0.keys().copied()
    }

    fn paths(&self) -> impl Iterator<Item = &PathBuf> {
        self.0.values()
    }

    fn id_of(&self, path: &Path) -> Option<FolderKey> {
        self.0.iter().find(|(_, p)| p.as_path() == path).map(|(id, _)| *id)
    }

    fn first(&self) -> Option<(FolderKey, &PathBuf)> {
        self.0.iter().next().map(|(id, p)| (*id, p))
    }
}
