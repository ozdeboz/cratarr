//! Crate a.

use fix_b::sync;

/// The service.
pub fn service() -> sync::SyncService {
    sync::SyncService
}

/// The service, said.
pub fn said() -> String {
    format!("{:?}", sync::SyncService)
}
