//! Crate a.

pub mod sync;

/// The service.
pub fn service() -> fix_b::sync::SyncService {
    fix_b::sync::SyncService
}

/// The service, said.
pub fn said() -> String {
    format!("{:?}", fix_b::sync::SyncService)
}
