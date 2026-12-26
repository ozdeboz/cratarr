//! a's parts.

pub mod sync;
use fix_b::two;

/// The service.
pub fn service() -> fix_c::parts::sync::SyncService {
    fix_c::parts::sync::SyncService
}

/// The service, said.
pub fn said() -> String {
    format!("{:?}", fix_c::parts::sync::SyncService)
}

/// Two, from b.
pub fn both() -> u32 {
    two()
}
