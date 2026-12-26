//! a's parts.

use fix_b::{parts::sync, two};

/// The service.
pub fn service() -> sync::SyncService {
    sync::SyncService
}

/// The service, said.
pub fn said() -> String {
    format!("{:?}", sync::SyncService)
}

/// Two, from b.
pub fn both() -> u32 {
    two()
}
